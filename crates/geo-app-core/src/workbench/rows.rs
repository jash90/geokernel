//! The algebra rows, kept up to date with as little work as each change
//! needs.
//!
//! A row's texts follow from the object's label, its definition line and
//! its value. So:
//!
//! - after the construction was replaced or rebuilt (open, undo, redo,
//!   delete) the objects are renumbered: an object keeps its row (with the
//!   new id) when its label, kind, definition line, the other objects of
//!   that line and its value are those the row was made from, and only the
//!   other rows are made anew. Telling which is one pass over the journal
//!   and one comparison per object, without formatting a number;
//! - objects added at the end (a typed line, a tool) get new rows, and the
//!   rows before them stay;
//! - after a move or a new number only the rows whose value changed (by its
//!   bits, as the kernel compares) are made anew, and nothing when no value
//!   changed. Telling which values changed is one comparison of plain
//!   values per object, without formatting or allocating. A conic's value
//!   holds only its type, so its matrix is compared as well;
//! - an object given another definition in place (a line typed over it, a
//!   rigid polygon made on it) gets a new row, whether its value changed or
//!   not. The kernel counts these definitions
//!   (`Construction::redefinition_count`), so the moves of a drag compare
//!   one more number per object.

use super::{Row, Workbench};
use crate::describe;
use crate::options::Opt;
use crate::scriptlog::{GrownOutputs, Log};
use geo_import::options::Section;
use geo_kernel::kernel::{Construction, Def, Id, Kind, Value};
#[cfg(test)]
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

mod definition;

pub(super) use definition::public as public_definition;

/// Whether two values are the same bit for bit (`0` and `-0` differ, a
/// `NaN` equals itself). A kind of value this function does not know is
/// taken as changed.
pub(crate) fn same_value(a: Value, b: Value) -> bool {
    let s = |x: f64, y: f64| x.to_bits() == y.to_bits();
    match (a, b) {
        (Value::Point { x, y }, Value::Point { x: x2, y: y2 })
        | (Value::Vector { x, y }, Value::Vector { x: x2, y: y2 }) => s(x, x2) && s(y, y2),
        (
            Value::Line { a, b, c },
            Value::Line {
                a: a2,
                b: b2,
                c: c2,
            },
        ) => s(a, a2) && s(b, b2) && s(c, c2),
        (
            Value::Segment { x1, y1, x2, y2 },
            Value::Segment {
                x1: u1,
                y1: v1,
                x2: u2,
                y2: v2,
            },
        ) => s(x1, u1) && s(y1, v1) && s(x2, u2) && s(y2, v2),
        (Value::Circle { cx, cy, r }, Value::Circle { cx: x, cy: y, r: q }) => {
            s(cx, x) && s(cy, y) && s(r, q)
        }
        (Value::Number(n), Value::Number(m)) => s(n, m),
        (
            Value::Ray { x, y, a, b, c },
            Value::Ray {
                x: x2,
                y: y2,
                a: a2,
                b: b2,
                c: c2,
            },
        ) => s(x, x2) && s(y, y2) && s(a, a2) && s(b, b2) && s(c, c2),
        (Value::Bool(p), Value::Bool(q)) => p == q,
        (Value::Polygon { area }, Value::Polygon { area: a2 }) => s(area, a2),
        (Value::PolyLine { length }, Value::PolyLine { length: l2 }) => s(length, l2),
        (Value::Function, Value::Function)
        | (Value::Image, Value::Image)
        | (Value::FunctionNVar, Value::FunctionNVar)
        | (Value::Undefined, Value::Undefined) => true,
        _ => false,
    }
}

/// A row's value, conic matrix, coordinate style or inputs of a function
/// ([`function_key`]), equation display revision and number of
/// redefinitions.
pub(crate) type RowKey = (Value, [u64; 6], Option<u64>, u64);

/// The key of a formula to make again whenever the construction changes.
const REMAKE: [u64; 6] = [u64::MAX; 6];

/// The value of a function says nothing about its formula. Take the
/// variables, the numbers that it reads and the checkbox instead, and make
/// the formula of any other tree again.
fn function_key(c: &Construction, id: Id) -> [u64; 6] {
    let Some(inputs) = c.function_text_inputs(id) else {
        return REMAKE;
    };
    let mut look = DefaultHasher::new();
    (c.simplifies_coefficients(id), c.function_variable(id)).hash(&mut look);
    for &input in inputs {
        let kind = c.kind(input);
        let number = match c.value(input) {
            Value::Number(number) => number,
            // shown as `?`
            Value::Undefined if kind.is_number() => f64::NAN,
            _ => return REMAKE,
        };
        // an angle is shown in degrees
        (number.to_bits(), kind == Kind::Angle).hash(&mut look);
    }
    // never the mark of a formula to make again
    [look.finish() >> 1; 6]
}

fn formula(c: &Construction, id: Id) -> Option<Box<str>> {
    c.algebra_formula_with_substitution(id, !matches!(describe::algebra_style(), 1 | 2))
        .map(String::into_boxed_str)
}

/// The [`RowKey`] of `id`, without allocating.
fn row_key(c: &Construction, id: Id) -> RowKey {
    let value = c.value(id);
    let matrix = match value {
        // also an undefined one, whose formula shows its other inputs
        _ if matches!(c.kind(id), Kind::Function | Kind::FunctionNVar) => function_key(c, id),
        Value::Conic { .. } => c
            .conic(id)
            .map_or([u64::MAX; 6], |d| d.matrix.map(f64::to_bits)),
        Value::Point { .. } | Value::Vector { .. } => c
            .coordinate_mode(id)
            .map_or([0; 6], |mode| [mode as u64 + 1; 6]),
        // a number in symbolic mode shows a fraction or a surd
        Value::Number(_) => [c.symbolic_key(id); 6],
        _ => [0; 6],
    };
    let display = match value {
        Value::Line { .. }
        | Value::Ray { .. }
        | Value::Circle { .. }
        | Value::Conic { .. }
        | Value::Undefined => c.equation_display_revision(id),
        _ => None,
    };
    (value, matrix, display, c.redefinition_count(id))
}

/// Whether two row keys are the same bit for bit, apart from the numbers of
/// redefinitions, which compare only within a construction.
fn same_key(a: RowKey, b: RowKey) -> bool {
    if a.2 != b.2 {
        return false;
    }
    match (a.0, b.0) {
        (Value::Function, Value::Function)
        | (Value::FunctionNVar, Value::FunctionNVar)
        | (Value::Undefined, Value::Undefined) => a.1 != REMAKE && a.1 == b.1,
        (Value::Conic { ty }, Value::Conic { ty: ty2 }) => ty == ty2 && a.1 == b.1,
        _ => a.1 == b.1 && same_value(a.0, b.0),
    }
}

fn same_row_value(c: &Construction, id: Id, row: &Row, old: RowKey, new: RowKey) -> bool {
    if matches!((old.0, new.0), (Value::Text, Value::Text)) {
        if row.free {
            is_joined(
                &row.head,
                &[&row.label, " = ", c.text(id).unwrap_or_default()],
            )
        } else {
            row.value.as_deref() == c.text(id)
        }
    } else if same_key(old, new) {
        // A conditional conic's typed equation can change even when
        // both branches have the same normalized coefficients.
        !matches!(
            c.def(id),
            geo_kernel::Def::Conditional {
                kind: geo_kernel::Kind::Circle | geo_kernel::Kind::Conic,
                ..
            }
        ) || row.value.as_deref() == Some(describe::object_text(c, id).as_str())
    } else {
        false
    }
}

fn has_no_row(c: &Construction, id: Id) -> bool {
    crate::scriptlog::is_internal(c, id) || c.awaits_first_label(id)
}

fn is_free(c: &Construction, id: Id) -> bool {
    c.def(id).is_free() || c.is_independent_text(id) || c.is_independent_list(id)
}

/// The number of a free number or angle, edited in place.
fn free_number(c: &Construction, id: Id) -> Option<f64> {
    match c.value(id) {
        // a number in symbolic mode shows its fraction or surd as text
        Value::Number(n) if c.def(id).is_free() && c.symbolic_display_string(id).is_none() => {
            Some(n)
        }
        _ => None,
    }
}

/// What a row takes from the journal: the definition of the line that made
/// the object and, when that line made several objects, its labels.
#[derive(Clone, Copy, Default)]
struct Source<'a> {
    rhs: Option<&'a str>,
    group: Option<&'a [String]>,
}

/// The sources of the objects of `c` from index `from` on, in one pass
/// over the journal and as a search of it by label finds them: the
/// definition of the newest line that names the object, and the labels of
/// the oldest line with several outputs that names it.
fn sources<'a>(
    c: &Construction,
    log: &'a Log,
    grown: &'a [GrownOutputs<'a>],
    from: usize,
) -> Vec<Source<'a>> {
    let mut out = vec![Source::default(); c.len().saturating_sub(from)];
    let current = log.line_labels.current();
    for e in log.entries_rev() {
        let multi = e.labels.len() > 1;
        for l in &e.labels {
            let name = current.get(l.as_str()).copied();
            let Some(s) = name
                .unwrap_or(Some(l))
                .and_then(|l| c.id(l))
                .and_then(|id| id.index().checked_sub(from))
                .and_then(|i| out.get_mut(i))
            else {
                continue;
            };
            if s.rhs.is_none() {
                s.rhs = Some(e.rhs());
            }
            if multi {
                s.group = Some(e.labels.as_slice());
            }
        }
    }
    for command in grown {
        for label in &command.labels {
            if let Some(src) = c
                .id(label)
                .and_then(|id| id.index().checked_sub(from))
                .and_then(|i| out.get_mut(i))
            {
                src.rhs = Some(command.rhs);
                src.group = Some(&command.labels);
            }
        }
    }
    out
}

/// The pieces of the first line of a dependent object's row: `label =
/// definition`, or for a side made by a polygon the side with the polygon
/// named, as in the reference: `a = Segment(A, B, q1)`.
fn head_parts<'a>(
    c: &'a Construction,
    id: Id,
    label: &'a str,
    src: Source<'a>,
) -> ([&'a str; 8], usize) {
    let polygon = src
        .group
        .filter(|g| g[0] != label)
        .map(|g| g[0].as_str())
        .filter(|&p| c.id(p).is_some_and(|p| c.kind(p) == Kind::Polygon));
    match (c.def(id), polygon) {
        (Def::Image(_), _) => ([label, "", "", "", "", "", "", ""], 1),
        (Def::Segment(p, q), Some(poly)) => {
            let end = |point| vertex_text(c, point, poly, src.rhs);
            (
                [label, " = Segment(", end(p), ", ", end(q), ", ", poly, ")"],
                8,
            )
        }
        _ => match src.rhs {
            Some(rhs) => ([label, " = ", rhs, "", "", "", "", ""], 3),
            None => ([label, "", "", "", "", "", "", ""], 1),
        },
    }
}

fn row_definition<'a>(c: &Construction, id: Id, source: &'a str) -> std::borrow::Cow<'a, str> {
    let source = public_definition(c, id, source);
    if matches!(c.kind(id), Kind::Number | Kind::Angle) {
        if let Some(text) = c.algebra_scalar_definition(&source) {
            return text.into();
        }
    }
    source
}

/// The first line of a dependent object's row: [`head_parts`], or in the
/// description style the words of what made it after the label
/// (`AlgebraViewCellRenderer`: `addLabelText(getDefinitionDescription)`,
/// `label: ` when the words hold a `=`).
fn dependent_head(c: &Construction, id: Id, label: &str, src: Source) -> String {
    let public = src.rhs.map(|rhs| row_definition(c, id, rhs));
    let src = Source {
        rhs: public.as_deref(),
        ..src
    };
    match (describe::algebra_style(), src.rhs) {
        (1, Some(rhs)) if c.kind(id) != Kind::Image => {
            let words = if c.kind(id) == Kind::Point && rhs.starts_with("Point") {
                crate::protocol::point_sentence(c, rhs)
            } else {
                None
            }
            .unwrap_or_else(|| crate::tooltip::made_by(c, rhs));
            if words.contains('=') {
                if words.starts_with(&format!("{label}(")) {
                    words
                } else {
                    format!("{label}: {words}")
                }
            } else {
                format!("{label} = {words}")
            }
        }
        _ => {
            let (parts, n) = head_parts(c, id, label, src);
            parts[..n].concat()
        }
    }
}

/// How the side of the polygon `poly` names its end `point`
/// (`AlgoJoinPointsSegment` with the polygon): by its label, or, for a
/// vertex without one, by the polygon's argument it came from
/// (`Segment((1,-1), (2,-2), t1)`). `rhs` is the polygon's definition.
fn vertex_text<'a>(c: &'a Construction, point: Id, poly: &str, rhs: Option<&'a str>) -> &'a str {
    let label = c.label(point);
    if !label.starts_with('\0') {
        return label;
    }
    let argument = || {
        let polygon = c.id(poly)?;
        let index = c.inputs(polygon).position(|vertex| vertex == point)?;
        let (_, args) = geo_kernel::script::split_call(rhs?)?;
        args.get(index).map(|arg| arg.trim())
    };
    argument().unwrap_or(label)
}

/// The editable definition, as in GeoElement.getDefinitionForInputBar.
/// A side made by a polygon names the polygon after the two vertices.
pub(crate) fn shown_definition(log: &Log, c: &Construction, id: Id) -> Option<String> {
    let label = c.label(id);
    let rhs = public_definition(c, id, log.rhs_of(label)?);
    if !matches!(c.def(id), Def::Segment(..)) {
        return Some(rhs.into_owned());
    }
    let written = log.line_labels.written(label)?;
    let group = log
        .entries_rev()
        .filter(|entry| entry.labels.len() > 1 && entry.labels.iter().any(|name| name == written))
        .last()
        .map(|entry| entry.labels.as_slice());
    let (parts, n) = head_parts(
        c,
        id,
        label,
        Source {
            rhs: Some(&rhs),
            group,
        },
    );
    Some(if n == 8 {
        format!("Segment({}", parts[2..n].concat())
    } else {
        rhs.into_owned()
    })
}

/// Whether `text` is `parts` joined, without joining them.
fn is_joined(text: &str, parts: &[&str]) -> bool {
    let mut rest = text;
    for p in parts {
        match rest.strip_prefix(p) {
            Some(r) => rest = r,
            None => return false,
        }
    }
    rest.is_empty()
}

/// The value text of `id` and, for a free number or angle, its number.
fn value_parts(c: &Construction, id: Id) -> (String, Option<f64>) {
    let text = match (c.kind(id), c.value(id)) {
        // Angles are kept in radians and shown in degrees.
        (Kind::Angle, Value::Number(n)) => describe::degrees(n),
        _ => describe::object_text(c, id),
    };
    // A free angle is a free number shown and set in degrees.
    (text, free_number(c, id))
}

/// The row of `id` made from scratch.
fn make_row(c: &Construction, id: Id, src: Source) -> Row {
    let label = c.label(id);
    let free = is_free(c, id);
    let mut row = Row {
        id,
        kind: c.kind(id),
        free,
        head: String::new(),
        value: None,
        formula: formula(c, id),
        free_number: None,
        angle: c.kind(id) == Kind::Angle,
        label: label.to_owned(),
    };
    let (text, free_number) = value_parts(c, id);
    if free_number.is_none() && !free {
        // `label = definition` for every kind, as in the reference.
        row.head = dependent_head(c, id, label, src);
    }
    set_value(&mut row, text, free_number);
    row
}

/// Makes room for `n` items in `v` as pushing them one by one would: a
/// capacity that is a power of two, so that the next objects added do not
/// move the whole list at once.
fn room_for<T>(v: &mut Vec<T>, n: usize) {
    if v.capacity() < n {
        v.reserve(n.next_power_of_two() - v.len());
    }
}

/// A row that holds nothing, to fill a place until its row is put there.
fn placeholder(id: Id) -> Row {
    Row {
        id,
        label: String::new(),
        kind: Kind::Point,
        free: false,
        head: String::new(),
        value: None,
        formula: None,
        free_number: None,
        angle: false,
    }
}

/// Whether `row`, made for an object of an earlier construction from
/// `made_from`, is the row of `id` in `c` with `src` and the key `key`:
/// the same label (the caller's match), kind, definition line and value
/// texts.
fn still_fits(
    c: &Construction,
    id: Id,
    src: Source,
    row: &Row,
    made_from: RowKey,
    key: RowKey,
) -> bool {
    let free = is_free(c, id);
    let number = free_number(c, id);
    // A free object's or number's head follows from its label and value.
    let same_head = free
        || number.is_some()
        || if describe::algebra_style() == 1 {
            row.head == dependent_head(c, id, &row.label, src)
        } else {
            let (parts, n) = head_parts(c, id, &row.label, src);
            is_joined(&row.head, &parts[..n])
                || (matches!(c.kind(id), Kind::Number | Kind::Angle)
                    || src.rhs.is_some_and(|rhs| rhs.contains('$')))
                    && row.head == dependent_head(c, id, &row.label, src)
        };
    row.kind == c.kind(id)
        && row.free == free
        && row.angle == (c.kind(id) == Kind::Angle)
        && row.free_number == number
        && same_row_value(c, id, row, made_from, key)
        && same_head
        // Revision counters identify changes only within a construction.
        && (key.2.is_none() || row.value.as_deref() == Some(&describe::object_text(c, id)))
}

/// An Algebra tree heading in its sort order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlgebraGroup {
    Dependency(usize),
    Type(&'static str),
    Layer(u8),
}

impl AlgebraGroup {
    pub fn title(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Dependency(index) => DEPENDENCY_HEADINGS[index].into(),
            Self::Type(name) => name.into(),
            Self::Layer(layer) => layer.to_string().into(),
        }
    }
}

const DEPENDENCY_HEADINGS: [&str; 3] =
    ["Obiekty swobodne", "Obiekty zależne", "Obiekty pomocnicze"];

fn algebra_type(c: &Construction, id: Id) -> &'static str {
    match c.kind(id) {
        Kind::Circle | Kind::Conic => "Stożkowa",
        Kind::Polygon => "Wielokąt",
        Kind::Point => "Punkt",
        Kind::Function | Kind::FunctionNVar => "Funkcja",
        _ => crate::tooltip::type_name(c, id),
    }
}

/// Numbers within labels compare as numbers: `A_2` before `A_{10}`.
fn compare_labels(a: &str, b: &str) -> std::cmp::Ordering {
    let split = |label: &str| {
        let digits = label
            .trim_end_matches('}')
            .bytes()
            .rev()
            .take_while(u8::is_ascii_digit)
            .count();
        let stem = label.trim_end_matches('}').len() - digits;
        let number = label[stem..]
            .trim_end_matches('}')
            .parse::<u64>()
            .unwrap_or(0);
        (stem, number)
    };
    let ((stem_a, number_a), (stem_b, number_b)) = (split(a), split(b));
    a[..stem_a]
        .cmp(&b[..stem_b])
        .then(number_a.cmp(&number_b))
        .then_with(|| a.cmp(b))
}

/// Puts the value parts into `row`, whose definition part is in place: a
/// free number's head ends at the `=`, a free object shows its value in the
/// head, a dependent one on the second line. Returns whether a text or the
/// number changed.
fn set_value(row: &mut Row, text: String, free_number: Option<f64>) -> bool {
    let mut changed = row.free_number != free_number;
    row.free_number = free_number;
    if free_number.is_some() {
        let head = format!("{} =", row.label);
        changed |= row.head != head;
        row.head = head;
    } else if matches!(
        row.kind,
        Kind::Function | Kind::FunctionNVar | Kind::Image | Kind::PieChart
    ) {
        // A function's value is the expression its definition shows.
        changed |= row.value.is_some();
        row.value = None;
    } else if row.free {
        let head = if row.kind == Kind::Point {
            format!("{}{text}", describe::point_sign(&row.label))
        } else {
            format!("{} = {text}", row.label)
        };
        changed |= row.head != head;
        row.head = head;
    } else {
        match describe::algebra_style() {
            // the value alone, as a free object has it
            0 => {
                let head = match row.kind {
                    Kind::Point => format!("{}{text}", describe::point_sign(&row.label)),
                    _ => format!("{} = {text}", row.label),
                };
                changed |= row.head != head || row.value.is_some();
                row.head = head;
                row.value = None;
            }
            1 | 2 => {
                changed |= row.value.is_some();
                row.value = None;
            }
            _ => {
                changed |= row.value.as_deref() != Some(text.as_str());
                row.value = Some(text);
            }
        }
    }
    changed
}

impl Workbench {
    /// The rows of the algebra list by the ids of their objects, brought up
    /// to date first. [`Workbench::shown_rows`] has the order of the view.
    pub fn rows(&mut self) -> &[Row] {
        self.refresh_rows();
        &self.rows
    }

    /// The rows as the last [`Workbench::rows`] or
    /// [`Workbench::refresh_rows`] left them, for a frame that refreshed them
    /// first and then draws them while reading the rest of the document.
    pub fn current_rows(&self) -> &[Row] {
        &self.rows
    }

    /// The other objects created by the same line as `id` (deleted together
    /// with it). Not kept in the rows: a line with n outputs would hold n²
    /// names.
    pub fn siblings(&self, id: Id) -> Vec<String> {
        let c = &self.construction;
        let grown = self.log.grown_groups();
        sources(c, &self.log, &grown, id.index())
            .first()
            .and_then(|src| src.group)
            .unwrap_or_default()
            .iter()
            .filter(|label| *label != c.label(id))
            .cloned()
            .collect()
    }

    /// How many times the object list changed: a refresh that replaced,
    /// added or removed at least one row (read by the window's tests and its
    /// frame benchmark). A move that changes no value counts nothing.
    pub fn rows_built(&self) -> u64 {
        self.rows_built
    }

    /// How many rows were made, in total: each row whose texts were made
    /// anew counts once.
    pub fn rows_formatted(&self) -> u64 {
        self.rows_formatted
    }

    /// Brings the rows up to date with the construction (see the module
    /// docs for how much that costs).
    pub fn refresh_rows(&mut self) {
        let now = (self.rebuilds, self.version);
        if self.rows_at == Some(now) {
            return;
        }
        let _format = describe::in_format(self.rows_format);
        let replaced = self.rows_at.is_none_or(|(r, _)| r != self.rebuilds);
        let mut changed = false;
        if replaced {
            changed = !self.rows.is_empty() || !self.construction.is_empty();
            self.carry_rows_over();
        } else if self.rows.len() > self.construction.len() {
            changed = true;
            self.rows.clear();
            self.row_values.clear();
        }
        let c = &self.construction;
        // Rows whose value changed.
        let mut redefined = Vec::new();
        for (at, (row, old)) in self.rows.iter_mut().zip(&mut self.row_values).enumerate() {
            let id = row.id;
            let key = row_key(c, id);
            // A new definition can change every part of a row, and make a
            // reader an angle or a number.
            if old.3 != key.3 || row.kind != c.kind(id) {
                *old = key;
                redefined.push(at);
                continue;
            }
            if same_row_value(c, id, row, *old, key) {
                continue;
            }
            *old = key;
            let (text, free_number) = value_parts(c, id);
            self.rows_formatted += 1;
            changed |= set_value(row, text, free_number);
            if matches!(row.kind, Kind::List | Kind::Function | Kind::FunctionNVar) {
                let formula = formula(c, id);
                if row.formula != formula {
                    row.formula = formula;
                    changed = true;
                }
            }
        }
        // Rows of objects given another definition in place.
        if let Some(&first) = redefined.first() {
            let from = self.rows[first].id.index();
            let grown = self.log.grown_groups();
            let sources = sources(c, &self.log, &grown, from);
            for at in redefined {
                let id = self.rows[at].id;
                let row = make_row(c, id, sources[id.index() - from]);
                self.rows_formatted += 1;
                if self.rows[at] != row {
                    self.rows[at] = row;
                    changed = true;
                }
            }
        }
        // Rows of new objects.
        let from = self.rows.last().map_or(0, |row| row.id.index() + 1);
        if from < c.len() {
            // A rigid polygon removes the objects made together with a
            // point that it takes over.
            let mut stays = self.rows.iter().map(|row| c.exists(row.id));
            self.row_values.retain(|_| stays.next().unwrap_or(true));
            self.rows.retain(|row| c.exists(row.id));
            let grown = self.log.grown_groups();
            let sources = sources(c, &self.log, &grown, from);
            for (id, src) in c.ids().skip(from).zip(sources) {
                if has_no_row(c, id) {
                    continue;
                }
                self.rows.push(make_row(c, id, src));
                self.row_values.push(row_key(c, id));
                self.rows_formatted += 1;
            }
            changed = true;
        }
        if changed {
            self.rows_built += 1;
        }
        self.rows_at = Some(now);
        self.order_rows(replaced);
    }

    /// The rows the algebra view shows, in its order.
    pub fn shown_rows(&self) -> impl Iterator<Item = &Row> {
        let all = match self.row_order {
            None => self.rows.as_slice(),
            Some(_) => &[],
        };
        all.iter().chain(
            self.row_order
                .iter()
                .flatten()
                .filter_map(|&at| self.rows.get(at as usize)),
        )
    }

    /// The group of `row` in an Algebra view that is not sorted by the
    /// construction order (`AlgebraViewD`: a child of the root): its key and
    /// its heading.
    pub fn row_group(&self, row: &Row) -> Option<AlgebraGroup> {
        self.algebra_group(Opt::AlgebraSort.code(&self.options), row.id)
    }

    fn algebra_group(&self, mode: usize, id: Id) -> Option<AlgebraGroup> {
        let c = &self.construction;
        Some(match mode {
            3 => return None,
            0 if self.is_auxiliary_row(id) => AlgebraGroup::Dependency(2),
            0 => AlgebraGroup::Dependency(usize::from(!is_free(c, id))),
            1 => AlgebraGroup::Type(algebra_type(c, id)),
            _ => AlgebraGroup::Layer(c.drawing_style(id).layer),
        })
    }

    /// The dependency tree always contains its free and dependent headings.
    pub fn dependency_group_count(&self) -> usize {
        if Opt::AlgebraSort.code(&self.options) == 0 {
            2 + usize::from(Opt::Auxiliary.is_on(&self.options))
        } else {
            0
        }
    }

    /// The groups of the Algebra view that are collapsed, by their place
    /// (`<collapsed val="0,2"/>`, `AlgebraViewD.updateCollapsedNodesIndices`).
    pub fn collapsed_groups(&self) -> Vec<usize> {
        self.options
            .get(Section::Algebra, "collapsed", None, "val")
            .map(|v| v.split(',').filter_map(|g| g.trim().parse().ok()).collect())
            .unwrap_or_default()
    }

    /// Collapses or expands the group at `index`; not an undo step.
    pub fn toggle_group(&mut self, index: usize) {
        let mut groups = self.collapsed_groups();
        match groups.iter().position(|&g| g == index) {
            Some(at) => {
                groups.remove(at);
            }
            None => {
                groups.push(index);
                groups.sort_unstable();
            }
        }
        let value = (!groups.is_empty()).then(|| {
            groups
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",")
        });
        let mut options = self.options().clone();
        options.set(Section::Algebra, "collapsed", None, "val", value);
        self.take_options_at(options);
        self.version += 1;
    }

    fn is_auxiliary_row(&self, id: Id) -> bool {
        let c = &self.construction;
        c.appearance(id).auxiliary.unwrap_or_else(|| {
            self.file_object_styles
                .get(c.label(id))
                .and_then(|style| style.auxiliary)
                .unwrap_or(false)
        })
    }

    /// Orders the rows as the document asks (`AlgebraView.SortMode`) and
    /// leaves out its auxiliary objects. A change of values alone keeps the
    /// order.
    fn order_rows(&mut self, replaced: bool) {
        if replaced {
            self.view_ids = None;
        }
        let now = (self.rows.len(), self.styles_changed);
        if !replaced && self.row_order_at == Some(now) {
            return;
        }
        self.row_order_at = Some(now);
        let mode = Opt::AlgebraSort.code(&self.options);
        let with_auxiliary = Opt::Auxiliary.is_on(&self.options);
        let mut order: Vec<u32> = (0..self.rows.len() as u32)
            .filter(|&at| with_auxiliary || !self.is_auxiliary_row(self.rows[at as usize].id))
            .collect();
        if mode == 3 {
            if self.log.protocol.keeps_order() {
                let place = self.view_places();
                order.sort_unstable_by_key(|&at| place[self.rows[at as usize].id.index()]);
            }
            let as_made = order.len() == self.rows.len() && order.is_sorted();
            self.row_order = (!as_made).then_some(order);
            return;
        }
        let mut keys: Vec<_> = order
            .iter()
            .map(|&at| (self.algebra_group(mode, self.rows[at as usize].id), at))
            .collect();
        keys.sort_by(|a, b| {
            let label = |at: u32| self.rows[at as usize].label.as_str();
            a.0.cmp(&b.0)
                .then_with(|| compare_labels(label(a.1), label(b.1)))
        });
        order.clear();
        order.extend(keys.into_iter().map(|(_, at)| at));
        self.row_order = Some(order);
    }

    /// The place of every object, by its id, in an algebra view in
    /// construction order (`AlgebraTree.getInsertPosition`). An object that
    /// `Construction.replace` removed and added again is the last one at
    /// once. A move in the construction protocol is not seen before the view
    /// is made again: the reference's view keeps its nodes, and adds the
    /// later ones behind them.
    fn view_places(&self) -> Vec<usize> {
        let ids = self.ids_in_protocol_order();
        let mut place: Vec<usize> = vec![0; ids.len()];
        for (at, id) in ids.iter().enumerate() {
            place[id.index()] = at;
        }
        if let Some(seen) = &self.view_ids {
            place.iter_mut().for_each(|at| *at += seen.len());
            for (at, id) in seen.iter().enumerate() {
                if let Some(place) = place.get_mut(id.index()) {
                    *place = at;
                }
            }
        }
        place
    }

    /// After the construction was rebuilt or replaced: a row for every
    /// object, the row of the object with the same label before when it
    /// still fits (`still_fits`), with the new id, else one made anew. The
    /// rows are moved within their own storage: rows kept in their order
    /// cost no allocation (a row out of order is made anew; a rebuild keeps
    /// the order of the objects it keeps).
    fn carry_rows_over(&mut self) {
        let c = &self.construction;
        let rows = &mut self.rows;
        // Each object and its old row (by its label), if it still fits and
        // comes after the rows kept before it; `usize::MAX` for none.
        let mut kept: Vec<(Id, usize)> = c.ids().map(|id| (id, usize::MAX)).collect();
        for (j, row) in rows.iter().enumerate() {
            if let Some(id) = c.id(&row.label) {
                kept[id.index()].1 = j;
            }
        }
        let grown = self.log.grown_groups();
        let sources = sources(c, &self.log, &grown, 0);
        let mut last = None;
        let mut count = 0;
        for ((id, k), &src) in kept.iter_mut().zip(&sources) {
            let (id, j) = (*id, *k);
            if has_no_row(c, id) {
                *k = usize::MAX;
                continue;
            }
            count += 1;
            let fits = j != usize::MAX
                && last.is_none_or(|l| l < j)
                && still_fits(c, id, src, &rows[j], self.row_values[j], row_key(c, id));
            if fits {
                last = Some(j);
            } else {
                *k = usize::MAX;
            }
        }
        // The kept rows to the front, in order (each moves down or stays).
        let mut n = 0;
        for &(_, j) in kept.iter().filter(|(_, j)| *j != usize::MAX) {
            rows.swap(n, j);
            n += 1;
        }
        rows.truncate(n);
        // Then each to its object's place (up or staying), and new rows in
        // the gaps: the places after `i` are done, the kept rows not placed
        // yet are the first `n`.
        let visible = kept
            .iter()
            .zip(&sources)
            .filter(|&(&(id, _), _)| !has_no_row(c, id));
        room_for(rows, count);
        if let Some(&(first, _)) = kept.first() {
            rows.resize_with(count, || placeholder(first));
        }
        let mut i = count;
        for (&(id, j), &src) in visible.rev() {
            i -= 1;
            if j == usize::MAX {
                rows[i] = make_row(c, id, src);
                self.rows_formatted += 1;
            } else {
                n -= 1;
                rows.swap(i, n);
                rows[i].id = id;
            }
        }
        self.row_values.clear();
        room_for(&mut self.row_values, count);
        self.row_values
            .extend(self.rows.iter().map(|row| row_key(c, row.id)));
    }

    /// Every row made anew in the style of the algebra view, for the styles
    /// that [`Workbench::rows_reference`] does not know.
    #[cfg(test)]
    pub(crate) fn rows_anew(&self) -> Vec<Row> {
        let _format = describe::in_format(self.rows_format);
        let c = &self.construction;
        let grown = self.log.grown_groups();
        let sources = sources(c, &self.log, &grown, 0);
        self.object_ids()
            .map(|id| make_row(c, id, sources[id.index()]))
            .collect()
    }

    /// The rows made the way they were before they were cached: every row
    /// anew, searching the multi-object lines for each. The oracle of the
    /// row tests.
    #[cfg(test)]
    pub(crate) fn rows_reference(&self) -> Vec<Row> {
        let c = &self.construction;
        let grown = self.log.grown_groups();
        let mut rhs: HashMap<&str, &str> = self.log.definitions().collect();
        for group in &grown {
            rhs.extend(group.labels.iter().map(|label| (label.as_str(), group.rhs)));
        }
        let groups: Vec<&[String]> = grown
            .iter()
            .map(|group| group.labels.as_slice())
            .chain(self.log.multi_output())
            .collect();
        self.object_ids()
            .map(|id| {
                let value = c.value(id);
                let label = c.label(id).to_owned();
                let kind = c.kind(id);
                let free = is_free(c, id);
                let text = match (kind, value) {
                    (Kind::Angle, Value::Number(n)) => describe::degrees(n),
                    _ => describe::object_text(c, id),
                };
                let free_number = free_number(c, id);
                let definition = rhs
                    .get(label.as_str())
                    .map(|rhs| row_definition(c, id, rhs));
                let (head, second) = if free_number.is_some() {
                    (format!("{label} ="), None)
                } else if kind == Kind::Image {
                    (label.clone(), None)
                } else if matches!(kind, Kind::Function | Kind::FunctionNVar | Kind::PieChart) {
                    let head = match definition.as_deref() {
                        Some(rhs) => format!("{label} = {rhs}"),
                        None => label.clone(),
                    };
                    (head, None)
                } else if free {
                    (format!("{label} = {text}"), None)
                } else {
                    let polygon = groups
                        .iter()
                        .find(|g| g.contains(&label) && g[0] != label)
                        .map(|g| g[0].as_str())
                        .filter(|&p| c.id(p).is_some_and(|p| c.kind(p) == Kind::Polygon));
                    let side = match (c.def(id), polygon) {
                        (Def::Segment(p, q), Some(poly)) => {
                            Some(format!("Segment({}, {}, {poly})", c.label(p), c.label(q)))
                        }
                        _ => None,
                    };
                    match side.as_deref().or(definition.as_deref()) {
                        Some(rhs) => (format!("{label} = {rhs}"), Some(text)),
                        None => (label.clone(), Some(text)),
                    }
                };
                Row {
                    id,
                    label,
                    kind,
                    free,
                    head,
                    value: second,
                    formula: formula(c, id),
                    free_number,
                    angle: c.kind(id) == Kind::Angle,
                }
            })
            .collect()
    }
}
