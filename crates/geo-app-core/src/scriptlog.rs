//! The construction as the lines that built it.
//!
//! The kernel can neither delete an object nor print a definition, so the app
//! keeps the normalised script lines. Deleting, undo and redo rebuild a
//! `Construction` from them; a line whose inputs are gone fails to run and is
//! dropped, which deletes everything that depended on the removed object.
//!
//! As text the journal is a script: the definition lines, plus the moves and
//! the hidden objects as `SetCoords(A, x, y)`, `SetValue(n, v)` and
//! `SetVisibleInView(A, 1, false)` (the script commands of the same meaning
//! in GeoGebra scripts). These directives are read here, not by the kernel:
//! they change the state of objects the script already made. Their three
//! names are therefore reserved: a line that names an object or a function
//! `SetCoords`, `SetValue` or `SetVisibleInView`, or defines an object by
//! one of them, is refused (by the input bar too, where a typed directive
//! would otherwise become `f = SetCoords(...)`).
//!
//! A snapshot (`to_labelled_script`) also lists, after a definition, the
//! labels it made when they are not just the names before its `=` (the
//! sides of a polygon, the outputs of `Tangent`): `p = Polygon(A, B, C)
//! # labels: p, a_1, b, c`. The list is a comment, so the text stays a
//! plain script; `load_tolerant` checks it.
//!
//! One kind of entry is not the journal of any script line: the start
//! point a locus froze on a line, written where the entry of the locus was
//! when the locus was deleted (`Op::Freeze`). It keeps the start over
//! every later rebuild, and a script does not save it.
//!
//! The label that a later update gives to an output of a command goes into
//! the line of the command (see `late.rs`).
//!
//! A crossing revealed by a move is saved as a slot definition after that
//! move. Its exact label and its origin survive further moves and replay.
//! A simultaneous move is saved as one `$movePoints` directive.
//!
//! A deletion rebuild leaves the removal of interval roots to the next
//! update of their command and closes the operations it replayed with a
//! `$keptLabels()` line: every later replay of the journal frees no label
//! before it, so it reproduces the labels the deletion kept.
//! Undo, redo and native file reloads record a checkpoint for vertex helpers
//! affected by the edits since the previous checkpoint.

use crate::bound::Bound;
use geo_import::export::{Origin, Origins};
use geo_import::SpreadsheetTrace;
use geo_kernel::algo::measure::MeasureDef;
use geo_kernel::algo::vector::VectorDef;
pub(crate) use geo_kernel::bound::{rename_line, rename_words, renaming, NewName};
use geo_kernel::kernel::animation::LookRequest;
use geo_kernel::kernel::appearance::Appearance;
pub(crate) use geo_kernel::kernel::brace_twin;
use geo_kernel::kernel::control::{decode_text, encode_text, visibility_boolean};
use geo_kernel::kernel::output_labels::OutputLabelChanges;
use geo_kernel::kernel::text::TextPosition;
use geo_kernel::kernel::tools::{Tool, Tools};
use geo_kernel::kernel::{Construction, Def, EquationForm, Id, Kind, Value};
use geo_kernel::script::equation::{parse_style, Style as EquationStyle};
use geo_kernel::script::saved::{self, mark_inline_arguments, Property, INLINE_ARGUMENTS};
use geo_kernel::script::text::{parse_properties, Properties as TextProperties};
use geo_kernel::script::{
    boundary_slot_owner, find_top_level, first_slot_owner, free_label_for, growth_owner,
    restore_boundary_labels, split_comment, BoundaryOutputs, EQUATION_VALUE,
};
pub(crate) use late::last_names;
use late::{LineLabels, LoadedLabels, Written};
pub(crate) use protocol::Protocol;
pub(crate) use refit::Unfitted;
use shared::Chain;
pub use shared::Labels;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

pub(crate) mod clip;
mod folds;
pub(crate) mod late;
mod protocol;
mod refit;
pub(crate) mod rename;
mod reorder;
mod shared;
mod slider;
pub(crate) mod views;

/// The names of the directives, which no object may take.
pub const DIRECTIVES: [&str; 3] = ["SetCoords", "SetValue", "SetVisibleInView"];

/// Starts the list of labels after a definition in a snapshot.
const LABELS: &str = "# labels: ";
const MOVE_POINTS: &str = "$movePoints";
const ANGLE_STYLE: &str = "$angleStyle";
const COORD_STYLE: &str = "$coordStyle";
const SYMBOLIC: &str = "$symbolic";
const EQUATION_COEFFICIENTS: &str = "$equationCoefficients";
const IMAGE_CORNERS: &str = "$imageCorners";
const SHOW_OBJECT: &str = "$showObject";
/// Marks the end of the part of the journal that a deletion replayed
/// without freeing the labels of command outputs (see `Op::KeptLabels`).
const KEPT_LABELS: &str = "$keptLabels";
const RESET_INEQUALITY_HELPERS: &str = "$resetInequalityHelpers";
const REFRESH_INEQUALITY_HELPERS: &str = "$refreshInequalityHelpers";

/// Legacy directives can restart every helper even after an unrelated edit.
/// Their slot scheduling and evaluation share one allowance per text load.
struct ResetBudget(u64);

impl ResetBudget {
    fn new() -> Self {
        Self(1_000_000)
    }

    fn reset(&mut self, c: &mut Construction) -> Result<bool, String> {
        c.reset_inequality_vertex_helpers_with_budget(&mut self.0)
            .ok_or_else(|| "inequality helper resets exceed the replay work budget".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HelperReset {
    All,
    Changed,
}

impl HelperReset {
    fn follows_equivalent(self, previous: Option<&Op>) -> bool {
        matches!(previous, Some(Op::ResetInequalityHelpers(reset)) if *reset == Self::All || *reset == self)
    }

    fn apply(self, c: &mut Construction, budget: &mut ResetBudget) -> Result<bool, String> {
        match self {
            Self::Changed => Ok(c.refresh_inequality_vertex_helpers()),
            Self::All => budget.reset(c),
        }
    }
}

fn snapshot_labels(comment: &str) -> Option<&str> {
    if saved::inline_argument_positions(comment).is_some() || comment.starts_with(EQUATION_VALUE) {
        comment.split_once(LABELS).map(|(_, labels)| labels)
    } else {
        comment.strip_prefix(LABELS)
    }
}

/// One accepted line and the objects it created.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub labels: Vec<String>,
    /// Normalised: `name = definition`.
    pub line: String,
}

impl Entry {
    /// The definition after the first `:` or `=`, as typed. An equation
    /// line keeps its `:` (`a: 2x + 3y = 6`), so its definition is the
    /// whole equation. A saved value and a saved clip show their command.
    pub fn rhs(&self) -> &str {
        let body = split_comment(&self.line).0;
        let rhs = body
            .find([':', '='])
            .and_then(|i| body.get(i + 1..))
            .map_or("", str::trim);
        geo_kernel::script::saved_definition(rhs)
            .or_else(|| geo_kernel::script::saved_clip(rhs).map(|(call, _)| call))
            .or_else(|| geo_kernel::script::saved_path_clip(rhs))
            .unwrap_or(rhs)
    }

    fn numeric_angle_line(&self, c: &Construction) -> Option<String> {
        let (name, rhs) = self.line.split_once('=')?;
        let ("$saved", args) = geo_kernel::script::split_call(rhs.trim())? else {
            return None;
        };
        let [value, definition] = args.as_slice() else {
            return None;
        };
        let number = value.strip_suffix(" rad")?;
        // A saved undefined angle uses $saved(NaN rad, ?). It has
        // no expression and must retain the angle class for its readers.
        if !number.parse::<f64>().ok()?.is_finite() {
            return None;
        }
        c.input_box_number(definition)?;
        if geo_kernel::expr::is_angle_expression(c, definition) {
            return None;
        }
        Some(format!("{} = $saved({number}, {definition})", name.trim()))
    }

    fn replay(&self, c: &mut Construction) -> Result<Option<Id>, String> {
        let labels = BoundaryOutputs::is_command(self.rhs())
            .then(|| self.labels.iter().map(String::as_str).collect::<Vec<_>>());
        let explicit = geo_kernel::script::assignment_label(&self.line)
            .is_none_or(|name| self.labels.iter().any(|label| label == name));
        let run = |c: &mut Construction| exec_stored_definition(c, &self.line, labels.as_deref());
        c.with_unseen_names(true, |c| match explicit {
            true => c.with_explicit_labels(run),
            false => run(c),
        })
    }
}

pub(crate) struct GrownOutputs<'a> {
    pub labels: Vec<String>,
    pub rhs: &'a str,
}

/// A new value of a free object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    Point(f64, f64),
    Number(f64),
    Boolean(bool),
    AngleStyle(geo_kernel::kernel::angle::AngleStyle),
    CoordStyle(geo_kernel::algo::point::CoordMode),
    /// The symbolic mode of a number, a list, a text or an input box.
    Symbolic(bool),
    /// The constant coefficients of a line (the first three) or a conic
    /// given by an equation that reads no object, after Move Rotate turned
    /// it ([`Construction::equation_coefficient_values`]).
    Coefficients {
        values: [f64; 6],
        conic: bool,
    },
    /// The first, second and fourth corners of an image placed by
    /// coordinates, after Move Rotate turned it
    /// ([`Construction::set_image_corners`]).
    ImageCorners([[f64; 2]; 3]),
}

impl Setting {
    /// The coefficients of the line or conic `id`, as a setting.
    pub(crate) fn coefficients(c: &Construction, id: geo_kernel::Id) -> Option<Setting> {
        let found = c.equation_coefficient_values(id)?;
        let mut values = [0.0; 6];
        values.get_mut(..found.len())?.copy_from_slice(&found);
        Some(Setting::Coefficients {
            values,
            conic: found.len() == 6,
        })
    }
}

fn set_coefficients(
    c: &mut Construction,
    id: geo_kernel::Id,
    values: &[f64; 6],
    conic: bool,
) -> Result<usize, geo_kernel::Error> {
    c.set_equation_coefficients(id, &values[..if conic { 6 } else { 3 }])
}

type Position<L> = (L, f64, f64);

#[derive(Clone, Debug, PartialEq)]
enum Op {
    Define(Entry),
    Set {
        label: String,
        to: Setting,
        ordered: bool,
        replaced_angles: Box<[Id]>,
    },
    /// The start point a locus froze on a line without one, written where
    /// the entry of the locus was when the locus was deleted
    /// ([`Log::keep_frozen_start`]): a replay installs it before the
    /// operations that follow, exactly where the locus froze it, so every
    /// later rebuild reproduces the points bit for bit. GeoGebra keeps such
    /// a start for the rest of the session (it installed the point on the
    /// line itself); this entry is what carries it over the rebuilds. A
    /// script does not save it (see `write_script`).
    Freeze {
        label: String,
        x: f64,
        y: f64,
    },
    MovePoints(Vec<Position<String>>),
    /// The end of the operations a deletion replayed: the outputs that the
    /// live session kept labelled through them keep their labels in every
    /// replay of them, and lose them only at a later update of their
    /// command, as in the reference. A replay frees a label there only for
    /// a line that takes it.
    KeptLabels,
    ResetInequalityHelpers(HelperReset),
    TextProperties(Box<str>),
    SavedProperty(Box<Property>),
    EquationStyle {
        label: String,
        form: EquationForm,
    },
}

/// Rewrites `f: Line(A, B)` as `f = Line(A, B)` and removes a trailing `#`
/// comment. Blank input gives an empty string. A `:` counts only when it comes
/// before any `=`; an equation (`f: 2x + 3y = 6`, whose `=` is part of the
/// definition) keeps its `:`, which the script of the kernel reads.
pub fn normalize(input: &str) -> String {
    let (body, comment) = split_comment(input);
    normalize_saved_definition(body, comment)
}

fn normalize_saved_definition(body: &str, comment: Option<&str>) -> String {
    let mut line = normalize_definition(body);
    if let Some(positions) = comment.and_then(saved::inline_argument_positions) {
        use std::fmt::Write as _;
        let _ = write!(line, " {INLINE_ARGUMENTS}{positions}");
    } else if comment.is_some_and(|comment| comment.starts_with(EQUATION_VALUE)) {
        line.push(' ');
        line.push_str(EQUATION_VALUE);
    }
    line
}

fn normalize_definition(input: &str) -> String {
    let line = input.trim();
    if geo_kernel::spreadsheet::is_fill_line(line) {
        return line.to_owned();
    }
    let colon = find_top_level(line, ':');
    let eq = find_top_level(line, '=');
    match (colon, eq) {
        (Some(c), None)
            if geo_kernel::spreadsheet::Address::parse(line[..c].trim()).is_some()
                && geo_kernel::spreadsheet::Address::parse(line[c + 1..].trim()).is_some() =>
        {
            line.to_owned()
        }
        (Some(c), None) => format!("{} = {}", line[..c].trim(), line[c + 1..].trim()),
        (Some(c), Some(e)) if c + 1 == e => {
            format!("{} = {}", line[..c].trim(), line[e + 1..].trim())
        }
        (Some(c), Some(e)) if c < e => format!("{}: {}", line[..c].trim(), line[c + 1..].trim()),
        _ => line.to_owned(),
    }
}

/// A script line that sets the state of an object instead of defining one.
#[derive(Clone, Debug, PartialEq)]
enum Directive<'a> {
    Set(&'a str, Setting),
    MovePoints(Vec<Position<&'a str>>),
    Visible(&'a str, bool),
    Condition(&'a str, &'a str),
    TextProperties(TextProperties<'a>),
    SavedProperty(Property),
    EquationStyle(EquationStyle<'a>),
    KeptLabels,
    ResetInequalityHelpers(HelperReset),
    Breakpoint(&'a str),
    ProtocolOrder(Vec<&'a str>),
    Views(&'a str, u8),
}

/// The directive on a normalised line, if it is one (a definition always has
/// an `=`).
fn directive(line: &str) -> Option<Result<Directive<'_>, String>> {
    if let Some(property) = saved::parse(line) {
        return Some(property.map(Directive::SavedProperty));
    }
    if let Some(props) = parse_properties(line) {
        return Some(props.map(Directive::TextProperties));
    }
    if let Some(style) = parse_style(line) {
        return Some(style.map(Directive::EquationStyle));
    }
    if line.contains('=') {
        return None;
    }
    let (name, rest) = line.split_once('(')?;
    let name = name.trim();
    if !matches!(
        name,
        MOVE_POINTS
            | ANGLE_STYLE
            | COORD_STYLE
            | SYMBOLIC
            | EQUATION_COEFFICIENTS
            | IMAGE_CORNERS
            | SHOW_OBJECT
            | KEPT_LABELS
            | RESET_INEQUALITY_HELPERS
            | REFRESH_INEQUALITY_HELPERS
            | protocol::BREAKPOINT
            | protocol::ORDER
            | views::OBJECT_VIEWS
    ) && !DIRECTIVES.contains(&name)
    {
        return None;
    }
    let parse = || -> Option<Directive<'_>> {
        let args: Vec<&str> = rest.strip_suffix(')')?.split(',').map(str::trim).collect();
        let num = |s: &str| s.parse::<f64>().ok();
        match (name, args.as_slice()) {
            ("SetCoords", [l, x, y]) => Some(Directive::Set(l, Setting::Point(num(x)?, num(y)?))),
            (MOVE_POINTS, args) => {
                let (points, []) = args.as_chunks::<3>() else {
                    return None;
                };
                points
                    .iter()
                    .map(|&[label, x, y]| Some((label, num(x)?, num(y)?)))
                    .collect::<Option<Vec<_>>>()
                    .map(Directive::MovePoints)
            }
            ("SetValue", [l, v]) => Some(Directive::Set(
                l,
                match v.parse::<bool>() {
                    Ok(value) => Setting::Boolean(value),
                    Err(_) => Setting::Number(num(v)?),
                },
            )),
            (SHOW_OBJECT, [target, boolean]) => Some(Directive::Condition(target, boolean)),
            (KEPT_LABELS, [""]) => Some(Directive::KeptLabels),
            (RESET_INEQUALITY_HELPERS, [""]) => {
                Some(Directive::ResetInequalityHelpers(HelperReset::All))
            }
            (REFRESH_INEQUALITY_HELPERS, [""]) => {
                Some(Directive::ResetInequalityHelpers(HelperReset::Changed))
            }
            (ANGLE_STYLE, [l, style]) => Some(Directive::Set(
                l,
                Setting::AngleStyle(geo_kernel::kernel::angle::AngleStyle::from_xml(
                    style.parse().ok()?,
                )),
            )),
            (COORD_STYLE, [l, style]) => Some(Directive::Set(
                l,
                Setting::CoordStyle(geo_kernel::algo::point::CoordMode::from_xml_name(style)?),
            )),
            (SYMBOLIC, [l, on]) => Some(Directive::Set(l, Setting::Symbolic(on.parse().ok()?))),
            (EQUATION_COEFFICIENTS, [l, rest @ ..]) if matches!(rest.len(), 3 | 6) => {
                let mut values = [0.0; 6];
                for (slot, text) in values.iter_mut().zip(rest) {
                    *slot = num(text)?;
                }
                Some(Directive::Set(
                    l,
                    Setting::Coefficients {
                        values,
                        conic: rest.len() == 6,
                    },
                ))
            }
            (IMAGE_CORNERS, [l, rest @ ..]) if rest.len() == 6 => {
                let mut corners = [[0.0; 2]; 3];
                for (slot, text) in corners.iter_mut().flatten().zip(rest) {
                    *slot = num(text)?;
                }
                Some(Directive::Set(l, Setting::ImageCorners(corners)))
            }
            (protocol::BREAKPOINT, [label]) => Some(Directive::Breakpoint(label)),
            (views::OBJECT_VIEWS, [label, views]) => {
                Some(Directive::Views(label, views::read_views(views)?))
            }
            (protocol::ORDER, labels) => Some(Directive::ProtocolOrder(labels.to_vec())),
            ("SetVisibleInView", [l, "1", shown]) => {
                Some(Directive::Visible(l, shown.parse().ok()?))
            }
            _ => None,
        }
    };
    Some(parse().ok_or_else(|| format!("cannot read `{line}`")))
}

fn replay_text_properties<'a>(
    c: &mut Construction,
    line: &'a str,
    gone: &BTreeSet<String>,
    previous: Option<&Construction>,
) -> Result<Option<Cow<'a, str>>, String> {
    let mut properties = parse_properties(line).expect("a recorded text directive")?;
    if gone.contains(properties.label) && c.id(properties.label).is_none() {
        return Ok(None);
    }
    let anchor = match properties.overrides.position {
        Some(TextPosition::Point(label) | TextPosition::ScreenPoint(label)) => Some(label),
        _ => None,
    };
    let detached = anchor.filter(|&label| gone.contains(label) && c.id(label).is_none());
    if let Some(label) = detached {
        let saved = previous.and_then(|prior| prior.id(label).map(|id| prior.value(id)));
        properties.overrides.position = Some(match saved {
            Some(Value::Point { x, y })
                if matches!(
                    properties.overrides.position,
                    Some(TextPosition::ScreenPoint(_))
                ) =>
            {
                TextPosition::Screen {
                    x: f64::from(x as i32),
                    y: f64::from(y as i32),
                }
            }
            Some(Value::Point { x, y }) => TextPosition::World { x, y },
            _ => TextPosition::Origin,
        });
    }
    properties.apply(c)?;
    Ok(Some(if detached.is_some() {
        Cow::Owned(properties.to_string())
    } else {
        Cow::Borrowed(line)
    }))
}

fn replay_move_points(
    c: &mut Construction,
    points: &[Position<impl AsRef<str>>],
    gone: Option<&BTreeSet<String>>,
) -> Result<Vec<Position<Id>>, String> {
    let mut positions = Vec::with_capacity(points.len());
    for (label, x, y) in points {
        let label = label.as_ref();
        if let Some(id) = c.id(label) {
            positions.push((id, *x, *y));
        } else if !gone.is_some_and(|gone| gone.contains(label)) {
            return Err(format!("`{label}` is missing"));
        }
    }
    if !positions.is_empty() {
        c.move_points(&positions).map_err(|e| e.to_string())?;
    }
    Ok(positions)
}

/// A line that `Log::load_tolerant` left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Rejected {
    /// 1-based.
    pub line: usize,
    pub text: String,
    pub reason: String,
    /// It uses an object of a line rejected before it.
    pub dependent: bool,
}

/// The labels a definition line names before its `:` or `=`: `A`, `f` of
/// `f(x)`, or those of `{t_{1}, t_{2}}` (an empty slot names nothing, and
/// `"t"` is a name that an output waits for).
/// An equation line names its label before the `:` of `a: 2x + 3y = 6`.
/// The index of the last `$keptLabels()` line of `src`, before which a
/// replay frees no label of a command output (see `Op::KeptLabels`); 0 if
/// there is none.
fn kept_labels_end(src: &str) -> usize {
    src.lines()
        .enumerate()
        .filter(|(_, raw)| {
            split_comment(raw)
                .0
                .trim()
                .strip_prefix(KEPT_LABELS)
                .is_some_and(|rest| rest.trim() == "()")
        })
        .last()
        .map_or(0, |(i, _)| i)
}

fn defined_labels(line: &str) -> impl Iterator<Item = &str> {
    let lhs = line
        .find([':', '='])
        .and_then(|i| line.get(..i))
        .map_or("", str::trim);
    let lhs = match lhs.strip_prefix('{').and_then(|l| l.strip_suffix('}')) {
        Some(list) => list,
        // the variables of a function name no objects
        None => match lhs.strip_suffix(')').and_then(|lhs| lhs.split_once('(')) {
            Some((name, _)) => name.trim_end(),
            None => lhs,
        },
    };
    lhs.split(',')
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.contains('"'))
        .chain(late::unseen_label(line))
}

/// Refuses a definition that takes the name of a directive, as a label or
/// a function, or that calls one (a directive defines nothing).
pub fn check_names(line: &str) -> Result<(), String> {
    if let Some(name) = defined_labels(line).find(|l| DIRECTIVES.contains(l)) {
        return Err(format!(
            "`{name}` is the name of a file directive and cannot name an object"
        ));
    }
    let rhs = line.split_once('=').map_or("", |(_, r)| r);
    let call = rhs.split('(').next().unwrap_or("").trim();
    if rhs.contains('(') && DIRECTIVES.contains(&call) {
        return Err(format!(
            "`{call}` is a file directive: it sets an object of a saved file and defines nothing"
        ));
    }
    Ok(())
}

/// Whether the text is a script this application saved and nobody added
/// comments or a layout to, which another save would drop.
pub(crate) fn is_untouched_script(src: &str) -> bool {
    let mut lines = src.lines();
    lines.next().is_some_and(|l| l.starts_with(SNAPSHOT_HEADER))
        && lines.all(|line| {
            let (body, comment) = split_comment(line);
            !body.trim().is_empty()
                && comment.is_none_or(|comment| {
                    snapshot_labels(comment).is_some()
                        || comment.starts_with(EQUATION_VALUE)
                        || saved::inline_argument_positions(comment).is_some()
                })
        })
}

/// Whether a saved script has an object whose name only a file can give, so
/// that its document was opened from one: its lines are read as they were.
fn has_file_labels(src: &str) -> bool {
    src.trim_start().starts_with(SNAPSHOT_HEADER)
        && src.lines().any(|line| {
            let (body, comment) = split_comment(line);
            match comment.and_then(snapshot_labels) {
                Some(labels) => labels
                    .split(',')
                    .any(|label| geo_kernel::script::is_file_label(label.trim())),
                None => defined_labels(body).any(geo_kernel::script::is_file_label),
            }
        })
}

/// The identifiers of a script line.
pub(crate) fn tokens(line: &str) -> impl Iterator<Item = &str> {
    split_comment(line)
        .0
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '{' | '}' | '\'')))
        .filter(|t| !t.is_empty())
}

/// The definition of a multi-output entry whose labels must be written
/// explicitly during a rename.
fn named_output<'a>(line: &'a str, labels: &[String], name: &NewName) -> Option<&'a str> {
    if labels.len() < 2 || line.trim_start().starts_with('{') {
        return None;
    }
    let lhs = line
        .find([':', '='])
        .map(|at| (line[..at].trim(), line[at + 1..].trim()))
        .filter(|(lhs, _)| {
            geo_kernel::script::assignment_label(&format!("{lhs} = 1")).is_some_and(|l| l == *lhs)
        });
    let rhs = lhs.map_or(line.trim(), |(_, rhs)| rhs);
    // Polygon side labels are chosen when the polygon is created.
    // Keep them even if a vertex was renamed or a default name became free.
    if geo_kernel::script::split_call(split_comment(rhs).0.trim()).is_some_and(|(command, _)| {
        matches!(command, "Polygon" | "$regularPolygon" | "RigidPolygon")
    }) {
        return Some(rhs);
    }
    let own = |label: &str| lhs.is_some_and(|(lhs, _)| lhs == label);
    let implicit = |label: &String| name(label).is_some() && !own(label);
    labels.iter().any(implicit).then_some(rhs)
}

/// Attributes of window-set file tags that name another object.
pub(crate) const NAMED_FILE_TAGS: &[(&str, &str)] = &[
    (crate::style::DYNAMIC_CAPTION, "val"),
    ("startPoint", "exp"),
    ("incrementY", "val"),
];

/// Rename inputs in both the edited attributes and the original XML.
fn rename_point_references(style: &mut geo_kernel::kernel::appearance::Appearance, new: &NewName) {
    let rename = |key: &str, value: &mut String| match key {
        "exp" => *value = rename_words(value, new),
        "label" => {
            if let Some(name) = new(value) {
                *value = name.to_owned();
            }
        }
        _ => {}
    };
    if let Some(edit) = style.file_tags.get_mut("startPoint") {
        for (key, value) in edit {
            rename(key, value);
        }
    }
    if let Some(edit) = style.file_tags.get_mut("incrementY") {
        for (key, value) in edit {
            if key == "val" {
                *value = rename_words(value, new);
            }
        }
    }
    if let Some(saved) = &mut style.saved_tags {
        for tag in &mut saved.tags {
            match tag.name.as_str() {
                "startPoint" => {
                    for [key, value] in &mut tag.attributes {
                        rename(key, value);
                    }
                }
                "incrementY" => {
                    for [key, value] in &mut tag.attributes {
                        if key == "val" {
                            *value = rename_words(value, new);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// The saved property with the new names of objects. `text`: its object is a
/// text.
fn property_renamed(property: &Property, new: &NewName, text: bool) -> Result<Property, String> {
    let name = |label: &str| new(label).unwrap_or(label).to_owned();
    Ok(match property {
        Property::DrawingStyle { label, style } => Property::DrawingStyle {
            label: name(label),
            style: *style,
        },
        Property::Appearance { label, style } => Property::Appearance {
            label: name(label),
            style: {
                let mut style = style.clone();
                for channel in style.dynamic.channels.iter_mut().flatten() {
                    *channel = rename_words(channel, new);
                }
                // the reference holds the caption text, the start point and
                // the animation step as objects, so they follow a rename
                // Point references include both the XML and edits of the window.
                for (tag, key) in NAMED_FILE_TAGS
                    .iter()
                    .filter(|(tag, _)| !matches!(*tag, "startPoint" | "incrementY"))
                {
                    let attributes = style.file_tags.get_mut(*tag).into_iter().flatten();
                    for (_, value) in attributes.filter(|(name, _)| name == key) {
                        *value = rename_words(value, new);
                    }
                }
                if let Some(detached) = style.detached_slider.as_mut() {
                    for source in detached.sources_mut() {
                        *source = rename_words(source, new);
                    }
                }
                if let Some(saved) = style.saved_animation.as_mut() {
                    for source in [&mut saved.step, &mut saved.speed].into_iter().flatten() {
                        *source = rename_words(source, new);
                    }
                }
                rename_point_references(&mut style, new);
                style
            },
        },
        Property::EquationForm { label, form } => Property::EquationForm {
            label: name(label),
            form: form.clone(),
        },
        Property::TextRounding { label, rounding } => Property::TextRounding {
            label: name(label),
            rounding: *rounding,
        },
        Property::ClosestCircleAngle { label, angle } => Property::ClosestCircleAngle {
            label: name(label),
            angle: *angle,
        },
        Property::EquationType { label, kind } => Property::EquationType {
            label: name(label),
            kind: *kind,
        },
        Property::ListType { label, kind } => Property::ListType {
            label: name(label),
            kind: *kind,
        },
        Property::CommonTangents { label, lines } => Property::CommonTangents {
            label: name(label),
            lines: lines.clone(),
        },
        Property::FirstTangent { label, line } => Property::FirstTangent {
            label: name(label),
            line: *line,
        },
        Property::ArbitraryConstant { label, detached } => Property::ArbitraryConstant {
            label: name(label),
            detached: *detached,
        },
        Property::ReadFrequencyTable { label } => {
            Property::ReadFrequencyTable { label: name(label) }
        }
        Property::ReadSliderDefinition { label } => {
            Property::ReadSliderDefinition { label: name(label) }
        }
        Property::RetainedSliderDefinition { label, source } => {
            Property::RetainedSliderDefinition {
                label: name(label),
                source: source.clone(),
            }
        }
        Property::RetainedSliderValue { label, value } => Property::RetainedSliderValue {
            label: name(label),
            value: *value,
        },
        Property::UndefinedValue { label } => Property::UndefinedValue { label: name(label) },
        Property::OutlyingIntersections { label, allowed } => Property::OutlyingIntersections {
            label: name(label),
            allowed: *allowed,
        },
        Property::PathPoint { label, x, y } => Property::PathPoint {
            label: name(label),
            x: *x,
            y: *y,
        },
        Property::RegularVertex { label, x, y } => Property::RegularVertex {
            label: name(label),
            x: *x,
            y: *y,
        },
        Property::TurtleCoords { label, x, y } => Property::TurtleCoords {
            label: name(label),
            x: *x,
            y: *y,
        },
        Property::CellInput { label, input } => Property::CellInput {
            label: name(label),
            input: geo_kernel::spreadsheet::renamed_input(input, new, text),
        },
        Property::Auxiliary { labels } => Property::Auxiliary {
            labels: labels.iter().map(|label| name(label)).collect(),
        },
        Property::SliderBounds { label, bounds } => Property::SliderBounds {
            label: name(label),
            bounds: bounds
                .each_ref()
                .map(|bound| bound.as_deref().map(|bound| rename_words(bound, new))),
        },
        Property::SliderLabel {
            label,
            presentation,
        } => Property::SliderLabel {
            label: name(label),
            presentation: presentation.clone(),
        },
        Property::DetachedAngleStep { label } => Property::DetachedAngleStep { label: name(label) },
        Property::SliderIncrement { label, step } => Property::SliderIncrement {
            label: name(label),
            step: *step,
        },
        Property::RetainedSliderStep { label, step } => Property::RetainedSliderStep {
            label: name(label),
            step: rename_words(step, new),
        },
        Property::SliderStepText { label, step } => Property::SliderStepText {
            label: name(label),
            step: rename_words(step, new),
        },
        Property::SliderOptions { label, options } => Property::SliderOptions {
            label: name(label),
            options: options.each_ref().map(|value| rename_words(value, new)),
        },
        Property::SliderStyle { label, style } => {
            let mut style = style.clone();
            if let Some(step) = &mut style.step_expression {
                *step = rename_words(step, new).into();
            }
            Property::SliderStyle {
                label: name(label),
                style,
            }
        }
        Property::InputBoxStyle { label, style } => Property::InputBoxStyle {
            label: name(label),
            style: *style,
        },
        Property::InputBoxDraft { label, input } => Property::InputBoxDraft {
            label: name(label),
            input: input.clone(),
        },
        Property::InputBoxLink { label, linked } => Property::InputBoxLink {
            label: name(label),
            linked: name(linked),
        },
        Property::CheckboxStyle { label, style } => Property::CheckboxStyle {
            label: name(label),
            style: *style,
        },
        Property::ObjectScripts { label, scripts } => Property::ObjectScripts {
            label: name(label),
            scripts: scripts.clone(),
        },
        Property::SliderAnimation {
            label,
            step,
            speed,
            mode,
            running,
            speed_source,
            step_source,
        } => {
            let renamed =
                |source: &Option<String>| source.as_deref().map(|source| rename_words(source, new));
            Property::SliderAnimation {
                label: name(label),
                step: *step,
                speed: *speed,
                mode: *mode,
                running: *running,
                speed_source: renamed(speed_source),
                step_source: renamed(step_source),
            }
        }
        Property::SliderRandom { label, random } => Property::SliderRandom {
            label: name(label),
            random: *random,
        },
        Property::RandomValues { label, values } => Property::RandomValues {
            label: name(label),
            values: values.clone(),
        },
        // The lines before it give the point the new name too.
        Property::FreedListPoint { label } => Property::FreedListPoint { label: name(label) },
        Property::Update { below, drawn } => Property::Update {
            below: below.as_deref().map(name),
            drawn: drawn
                .iter()
                .map(|(label, values)| (name(label), values.clone()))
                .collect(),
        },
        Property::FunctionValue {
            label,
            variable,
            body,
        } => Property::FunctionValue {
            label: name(label),
            variable: variable.clone(),
            body: rename_words(body, &|word| new(word).filter(|_| word != variable)),
        },
        other => other.clone(),
    })
}

/// The new label of an object in the journal.
struct NewLabel<'a> {
    to: &'a str,
    /// The lines before this one stay.
    start: usize,
    /// A text that a formula with the old label left in a cell (`=t`) stays too.
    keep_texts: bool,
}

/// Whether `token` is a removed object, as `Construction::resolve_label`
/// reads a name.
fn names_removed(token: &str, gone: &BTreeSet<String>) -> bool {
    gone.contains(token) || brace_twin(token).is_some_and(|twin| gone.contains(&twin))
}

fn uses_removed_object(entry: &Entry, gone: &BTreeSet<String>) -> bool {
    let named = |token: &str| names_removed(token, gone);
    Bound::new(&entry.line).free_tokens().any(named)
        || geo_kernel::script::image::corner_sources(entry.rhs())
            .any(|source| tokens(&source).any(named))
}

/// Whether `entry` names an object of `gone` that it read `before` the
/// deletion. The kernel would read the name otherwise `now`: `s12` as `s1 2`,
/// `e` as Euler's number, `t` as a variable, `A1` as an empty cell. A line
/// typed before the object did not read it.
fn reads_removed_object(
    entry: &Entry,
    gone: &BTreeSet<String>,
    before: Option<&Construction>,
    now: &Construction,
) -> bool {
    let Some(before) = before.filter(|_| !gone.is_empty()) else {
        return false;
    };
    // a number typed over a removed slider would make an object now
    let set = geo_kernel::script::assignment_label(&entry.line);
    if entry.labels.is_empty() && set.is_some_and(|label| names_removed(label, gone)) {
        return true;
    }
    let made = entry.labels.iter().filter_map(|label| before.id(label));
    let read: BTreeSet<Id> = made.flat_map(|id| late::inputs(before, id)).collect();
    let missing = |id| {
        now.id(before.label(id))
            .is_none_or(|id| now.is_blank_cell(id))
    };
    // A command typed again can give an output its label back at the end: a
    // cell shows the name as a text until then.
    let left_out = |id| {
        let owner = |id| before.output_owner(id).unwrap_or(id);
        entry.rhs().starts_with("$cell(")
            && before
                .ids()
                .any(|other| owner(other) == owner(id) && !missing(other))
    };
    // A cell outside a range would come back as an empty cell
    // (`lookupLabel` with `autoCreate`); a range leaves it out.
    let lone_cell = |token: &str| {
        geo_kernel::spreadsheet::Address::parse(token).is_some()
            && entry.rhs().match_indices(token).any(|(at, _)| {
                // a number before the cell and a power after it: `2A1`, `A1²`
                let before = entry.rhs()[..at].trim_end_matches(|ch: char| ch.is_ascii_digit());
                let before = before.chars().next_back();
                let after = entry.rhs()[at + token.len()..].chars().next();
                let word =
                    |ch: char| ch.is_alphabetic() || ch.is_ascii_digit() || "_$:".contains(ch);
                !before.is_some_and(word) && !after.is_some_and(word)
            })
    };
    let named = |word: &str| {
        let id = before.resolve_label(word).filter(|id| read.contains(id))?;
        let label = before.label(id);
        let cell = geo_kernel::spreadsheet::Address::parse(label).is_some();
        let lost = gone.contains(label) && missing(id) && !left_out(id);
        (lost && (!cell || lone_cell(word))).then_some("")
    };
    rename_line(&entry.line, &named, false) != entry.line
}

/// An identity to use until the active definition's later inputs exist.
fn replacement_seed(c: &Construction, id: Id) -> Option<String> {
    use crate::describe::exact;

    let label = c.label(id);
    let coordinates = match c.value(id) {
        Value::Point { x, y } | Value::Vector { x, y } => (exact(x), exact(y)),
        _ => ("0".into(), "0".into()),
    };
    let (x, y) = coordinates;
    let rhs = match c.kind(id) {
        Kind::Point => format!("$point({x}, {y})"),
        Kind::Vector => format!("$vector({x}, {y})"),
        Kind::Number => match c.value(id) {
            Value::Number(n) if n.is_finite() => exact(n),
            _ => "0".into(),
        },
        Kind::Angle => "$saved(0 rad, 0)".into(),
        Kind::Boolean => matches!(c.value(id), Value::Bool(true)).to_string(),
        Kind::Text => "\"\"".into(),
        Kind::List => "{}".into(),
        Kind::Function => return Some(format!("{label}(x) = x")),
        Kind::FunctionNVar => return Some(format!("{label}(x, y) = x + y")),
        _ => return None,
    };
    Some(format!("{label} = {rhs}"))
}

/// Internal dependencies have a kernel id but no user-visible label.
pub(crate) fn object_ids(c: &Construction) -> impl Iterator<Item = Id> + '_ {
    outputs(c, 0).filter(|&id| !c.is_blank_cell(id))
}

fn outputs(c: &Construction, from: usize) -> impl Iterator<Item = Id> + '_ {
    c.ids_from(from).filter(|&id| !is_internal(c, id))
}

fn definition_outputs<'a>(
    c: &'a Construction,
    from: usize,
    first: Option<Id>,
    line: &str,
) -> impl Iterator<Item = Id> + 'a {
    let target = first
        .filter(|&id| id.index() < from)
        .and_then(|_| geo_kernel::script::assignment_target(c, line));
    first
        .filter(|&id| target == Some(id) && !is_internal(c, id))
        .into_iter()
        // a cell only read by the line may be there already in a replay
        .chain(outputs(c, from).filter(|&id| !c.is_blank_cell(id)))
}

/// Whether a replayed line made the labels of its entry and, beside them,
/// arbitrary constants of its own: a line given anew makes its own constant
/// (`ArbitraryConstantRegistry`), which `record_definition` puts in an entry
/// of its own.
fn made_with_constants(c: &Construction, before: usize, made: &[&str], labels: &[String]) -> bool {
    let fresh = |label: &str| {
        c.id(label)
            .is_some_and(|id| id.index() >= before && c.is_arbitrary_constant(id))
    };
    made.iter()
        .copied()
        .filter(|label| !fresh(label))
        .eq(labels.iter().map(String::as_str))
}

/// Adds the tool a line of a saved script has.
fn load_tool(c: &mut Construction, line: &str) -> Option<Result<(), String>> {
    let tool = Tool::parse(line.trim())?;
    Some(tool.and_then(|tool| c.add_tool(Arc::new(tool))))
}

pub(crate) fn is_internal(c: &Construction, id: Id) -> bool {
    is_internal_label(c.label(id))
}

pub(crate) fn is_internal_label(label: &str) -> bool {
    label.starts_with('\0')
}

/// Lower the inline radius of a compasses circle to existing kernel
/// definitions. Both additions belong to the circle's single journal entry.
pub(crate) fn exec_definition(c: &mut Construction, line: &str) -> Result<Option<Id>, String> {
    exec_stored_definition(c, line, None)
}

fn exec_stored_definition(
    c: &mut Construction,
    line: &str,
    labels: Option<&[&str]>,
) -> Result<Option<Id>, String> {
    let before = c.len();
    if geo_kernel::spreadsheet::is_fill_line(line) {
        geo_kernel::spreadsheet::take_fill_writes();
    }
    let first = labels
        .and_then(|labels| restore_boundary_labels(c, line, labels))
        .unwrap_or_else(|| construct(c, line))?;
    let source = split_comment(line).0.trim();
    let owner = definition_outputs(c, before, first, line).next();
    // Fill semantics belong to the journal. Save the resulting cells and
    // any labelled list result through their individual definitions.
    if let Some(owner) = owner.filter(|_| !geo_kernel::spreadsheet::is_fill_line(source)) {
        c.retain_file_definition(owner, source);
    }
    Ok(first)
}

fn construct(c: &mut Construction, line: &str) -> Result<Option<Id>, String> {
    if line.contains('\0') {
        return Err("an object definition contains a null character".into());
    }
    let Some((label, rhs)) = line.split_once('=') else {
        return geo_kernel::script::exec_in_journal(c, line);
    };
    let inline_radius = || {
        let args = rhs.trim().strip_prefix("Circle(")?.strip_suffix(')')?;
        let (center, radius) = args.split_once(',')?;
        let (cmd, operands) = radius.trim().split_once('(')?;
        matches!(cmd, "Radius" | "Segment").then_some((
            center.trim(),
            cmd,
            operands.strip_suffix(')')?,
        ))
    };
    let Some((center, cmd, operands)) = inline_radius() else {
        return geo_kernel::script::exec_in_journal(c, line);
    };
    let object = |name: &str| {
        c.id(name.trim())
            .ok_or_else(|| format!("unknown object `{}`", name.trim()))
    };
    let def = if cmd == "Radius" {
        Def::Measure(MeasureDef::Radius(object(operands)?))
    } else {
        let (a, b) = operands
            .split_once(',')
            .ok_or("segment radius needs two points")?;
        // A distance is the segment's numeric value. The helper therefore
        // has no drawable geometry, including in Show/Hide mode.
        Def::Distance(object(a)?, object(b)?)
    };
    let label = label.trim();
    let helper = format!("\0radius:{label}");
    let checkpoint = c.checkpoint();
    c.add(&helper, def).map_err(|e| e.to_string())?;
    let result =
        geo_kernel::script::exec_in_journal(c, &format!("{label} = Circle({center}, {helper})"));
    if result.is_err() {
        c.rollback(checkpoint).map_err(|e| e.to_string())?;
    }
    result
}

/// The journal of a construction, plus which objects are hidden.
///
/// Copies share their storage (see `shared.rs`): a clone, as an undo step
/// takes, costs a pointer and the steps after it take memory for what
/// they change only.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Log {
    ops: Chain<Op>,
    /// Labels hidden in the drawing (part of the state that undo restores).
    pub hidden: Labels,
    pub(crate) views: views::Members,
    conditions: Arc<BTreeMap<String, VisibilityCondition>>,
    pub(crate) protocol: protocol::Protocol,
    /// Labels removed by `remove` since the last rebuild: lines that use them
    /// are dropped by the rebuild on purpose.
    removed: BTreeSet<String>,
    /// The objects traced to the sheet.
    pub(crate) traces: Arc<BTreeMap<String, SpreadsheetTrace>>,
    /// The custom tools the lines may run; undo does not change them.
    pub(crate) tools: Tools,
    /// The lines come from a file, whose objects may have the label `z`
    /// (`Construction::set_file_labels`).
    file_labels: FileLabels,
    pub(crate) origins: FileOrigins,
    /// The labels that came too late for the lines (see `late.rs`).
    pub(crate) line_labels: LineLabels,
}

/// How the lines were read, not part of the document: two logs that differ
/// only in it are equal.
#[derive(Clone, Copy, Debug, Default)]
struct FileLabels {
    file: bool,
    /// The lines of the file end with a `RestoreEmptyOutputLabels` entry,
    /// and until then an output without a name takes a default one.
    slots: bool,
}

impl FileLabels {
    fn apply(self, c: &mut Construction) {
        c.set_file_labels(self.file);
        c.replay_file_lines();
        if !self.slots {
            c.end_file_slots();
        }
    }
}

/// What became of the objects of the file a partial import read; empty for
/// every other document. Like `FileLabels` no part of the document.
#[derive(Clone, Debug, Default)]
pub(crate) struct FileOrigins(Arc<Origins>);

impl PartialEq for FileOrigins {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::ops::Deref for FileOrigins {
    type Target = Origins;

    fn deref(&self) -> &Origins {
        &self.0
    }
}

impl<'a> FromIterator<&'a str> for FileOrigins {
    /// The objects just read, each with its label.
    fn from_iter<T: IntoIterator<Item = &'a str>>(labels: T) -> Self {
        let kept = |label: &str| (label.to_owned(), Origin::Kept(label.to_owned()));
        Self(Arc::new(labels.into_iter().map(kept).collect()))
    }
}

impl PartialEq for FileLabels {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Clone, Debug, PartialEq)]
struct VisibilityCondition {
    source: String,
    boolean: String,
}

pub(crate) const SNAPSHOT_HEADER: &str = "# geokernel snapshot ";

impl Log {
    pub(crate) fn forget_tool_conditions(
        &mut self,
        labels: impl IntoIterator<Item = impl AsRef<str>>,
    ) {
        for label in labels {
            if self.conditions.contains_key(label.as_ref()) {
                Arc::make_mut(&mut self.conditions).remove(label.as_ref());
            }
        }
    }

    pub(crate) fn condition(&self, label: &str) -> Option<&str> {
        self.conditions
            .get(label)
            .map(|condition| condition.boolean.as_str())
    }

    pub(crate) fn is_visible(&self, c: &Construction, id: Id) -> bool {
        let label = c.label(id);
        !is_internal_label(label)
            && c.tool_condition(id).unwrap_or_else(|| {
                self.condition(label)
                    .and_then(|boolean| c.id(boolean))
                    .map_or_else(
                        || !self.hidden.contains(label),
                        |boolean| c.value(boolean) == Value::Bool(true),
                    )
            })
    }

    pub(crate) fn condition_source(&self, label: &str) -> Option<&str> {
        self.conditions
            .get(label)
            .map(|condition| condition.source.as_str())
    }

    /// Each object with a visibility condition and the boolean it reads.
    pub(crate) fn condition_booleans(&self) -> impl Iterator<Item = (&str, &str)> {
        self.conditions
            .iter()
            .map(|(label, condition)| (label.as_str(), condition.boolean.as_str()))
    }

    pub(crate) fn set_condition(
        &mut self,
        c: &mut Construction,
        target: &str,
        source: &str,
    ) -> Result<(), String> {
        self.add_condition(c, target, source)?;
        if let Some(id) = c.id(target) {
            // A saved literal can be the last value copied by the tool.
            let copied = match c.tool_condition(id) {
                Some(true) => source.trim() == "true",
                Some(false) => source.trim() == "false",
                None => false,
            };
            if !copied {
                c.edit_tool_condition(id);
            }
        }
        Ok(())
    }

    fn add_condition(
        &mut self,
        c: &mut Construction,
        target: &str,
        source: &str,
    ) -> Result<(), String> {
        if c.id(target).is_none() {
            return Err(format!("`{target}` is missing"));
        }
        if self.conditions.contains_key(target) {
            return Err(format!("`{target}` already has a visibility condition"));
        }
        let id = visibility_boolean(c, target, source)?;
        Arc::make_mut(&mut self.conditions).insert(
            target.to_owned(),
            VisibilityCondition {
                source: source.to_owned(),
                boolean: c.label(id).to_owned(),
            },
        );
        Ok(())
    }
    pub(crate) fn edit_condition(
        &mut self,
        c: &mut Construction,
        target: &str,
        source: &str,
    ) -> Result<(), String> {
        if source.is_empty() {
            Arc::make_mut(&mut self.conditions).remove(target);
            if let Some(id) = c.id(target) {
                c.edit_tool_condition(id);
            }
            return Ok(());
        }
        let before = Arc::make_mut(&mut self.conditions).remove(target);
        let result = self.add_condition(c, target, source).and_then(|()| {
            let start = self.condition(target).and_then(|label| c.id(label));
            let target = c.id(target).ok_or("missing condition target")?;
            let mut pending: Vec<_> = start.into_iter().collect();
            let mut seen = BTreeSet::new();
            let mut work_left = 8192;
            while let Some(id) = pending.pop() {
                if id == target {
                    return Err("circular visibility condition".into());
                }
                if seen.insert(id) {
                    for parent in c.inputs(id) {
                        if work_left == 0 {
                            return Err("visibility condition exceeds the dependency budget".into());
                        }
                        work_left -= 1;
                        pending.push(parent);
                    }
                }
            }
            Ok(())
        });
        if result.is_err() {
            Arc::make_mut(&mut self.conditions).remove(target);
            if let Some(before) = before {
                Arc::make_mut(&mut self.conditions).insert(target.to_owned(), before);
            }
        } else if let Some(id) = c.id(target) {
            c.edit_tool_condition(id);
        }
        result
    }

    pub(crate) fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.ops.items().into_iter().filter_map(|op| match op {
            Op::Define(e) => Some(e),
            _ => None,
        })
    }

    /// A discarded speed can keep a root in use until the document
    /// is read again. Replay must therefore see the original edit too.
    pub(crate) fn record_speed_replacement(&mut self, property: Property) {
        self.ops.push(Op::SavedProperty(Box::new(property)));
    }

    pub(crate) fn record_saved_property(&mut self, property: Property) {
        let replace = match (&property, self.ops.last()) {
            (Property::CommonTangents { label, .. }, Some(Op::SavedProperty(previous))) => {
                matches!(previous.as_ref(), Property::CommonTangents { label: old, .. } if old == label)
            }
            (Property::Appearance { label, .. }, Some(Op::SavedProperty(previous))) => {
                matches!(previous.as_ref(), Property::Appearance { label: old, .. } if old == label)
            }
            (Property::SliderStyle { label, .. }, Some(Op::SavedProperty(previous))) => {
                matches!(previous.as_ref(), Property::SliderStyle { label: old, .. } if old == label)
            }
            (Property::CheckboxStyle { label, .. }, Some(Op::SavedProperty(previous))) => {
                matches!(previous.as_ref(), Property::CheckboxStyle { label: old, .. } if old == label)
            }
            (Property::TurtleCoords { label, .. }, Some(Op::SavedProperty(previous))) => {
                matches!(previous.as_ref(), Property::TurtleCoords { label: old, .. } if old == label)
            }
            _ => false,
        };
        let op = Op::SavedProperty(Box::new(property));
        if replace {
            self.ops.replace_last(op);
        } else {
            self.ops.push(op);
        }
    }

    /// Logs the numbers of each random command at the root of an object
    /// that differ from the ones logged since its definition, so that undo
    /// and a saved file keep them (`SetRandomValue`).
    pub(crate) fn record_random_values(&mut self, c: &Construction) {
        for (id, values) in c.random_roots() {
            let label = c.label(id);
            if label.is_empty() || is_internal_label(label) || values.is_empty() {
                continue;
            }
            let logged = self.ops.items_rev().find_map(|op| match op {
                Op::SavedProperty(p) => match p.as_ref() {
                    Property::RandomValues { label: l, values } if l == label => Some(Some(values)),
                    Property::Update { drawn, .. } => drawn
                        .iter()
                        .find(|(l, _)| l == label)
                        .map(|(_, values)| Some(values)),
                    _ => None,
                },
                Op::Define(e) if e.labels.iter().any(|l| l == label) => Some(None),
                _ => None,
            });
            let same = logged.flatten().is_some_and(|old| {
                old.len() == values.len()
                    && old
                        .iter()
                        .zip(&values)
                        .all(|(a, b)| a.to_bits() == b.to_bits())
            });
            if !same {
                let label = label.to_owned();
                self.record_saved_property(Property::RandomValues { label, values });
            }
        }
    }

    /// Logs where the points on loci are if another place was logged last. A
    /// window that samples the locus anew, or a change of an object it depends
    /// on, moves them along it; a state of the reference holds their
    /// coordinates.
    pub(crate) fn record_locus_points(&mut self, c: &Construction) {
        use geo_kernel::algo::path::PathDef;
        if !c.has_loci() {
            return;
        }
        for id in c.ids() {
            let on_locus = matches!(c.def(id), geo_kernel::Def::Path(PathDef::On { path })
                if c.kind(path) == geo_kernel::Kind::Locus);
            let (true, Some((x, y))) = (on_locus, c.point(id)) else {
                continue;
            };
            let label = c.label(id);
            if label.is_empty() || is_internal_label(label) {
                continue;
            }
            let logged = self.ops.items_rev().find_map(|op| match op {
                Op::Set {
                    label: l,
                    to: Setting::Point(x, y),
                    ..
                } if l == label => Some(Some((*x, *y))),
                Op::MovePoints(points) => {
                    let point = points.iter().find(|(l, ..)| l == label);
                    point.map(|&(_, x, y)| Some((x, y)))
                }
                Op::Define(e) if e.labels.iter().any(|l| l == label) => Some(None),
                _ => None,
            });
            let near = |(a, b): (f64, f64)| (a - x).hypot(b - y) < geo_kernel::tol::MIN_PRECISION;
            if !logged.flatten().is_some_and(near) {
                // not in the place of the one before: the change that moved
                // the point can be logged after this
                self.ops.push(Op::Set {
                    label: label.to_owned(),
                    to: Setting::Point(x, y),
                    ordered: false,
                    replaced_angles: Box::default(),
                });
            }
        }
    }

    pub(crate) fn saved_slider_bounds(&self) -> BTreeMap<&str, [Option<&str>; 2]> {
        let mut saved = BTreeMap::new();
        for op in self.ops.items() {
            match op {
                Op::SavedProperty(property) => {
                    if let Property::SliderBounds { label, bounds } = property.as_ref() {
                        saved.insert(label.as_str(), bounds.each_ref().map(|b| b.as_deref()));
                    }
                }
                Op::Define(entry) => {
                    if let [label] = entry.labels.as_slice() {
                        if saved.contains_key(label.as_str())
                            && matches!(
                                geo_kernel::script::split_call(entry.rhs()),
                                Some(("Slider", _))
                            )
                        {
                            saved.remove(label.as_str());
                        }
                    }
                }
                _ => {}
            }
        }
        saved
    }

    /// The accepted lines, newest first, without collecting them.
    pub(crate) fn entries_rev(&self) -> impl Iterator<Item = &Entry> {
        self.ops.items_rev().filter_map(|op| match op {
            Op::Define(e) => Some(e),
            _ => None,
        })
    }

    pub(crate) fn selected_polygon_outputs(
        &self,
        c: &Construction,
        selected: &BTreeSet<Id>,
        work_left: &mut usize,
    ) -> Option<BTreeSet<Id>> {
        let mut polygons: BTreeSet<_> = selected
            .iter()
            .copied()
            .filter(|&id| c.kind(id) == Kind::Polygon)
            .collect();
        let mut outputs = BTreeSet::new();
        if polygons.is_empty() {
            return Some(outputs);
        }
        for op in self.ops.items_rev() {
            *work_left = work_left.checked_sub(1)?;
            let Op::Define(entry) = op else { continue };
            let Some(polygon) = entry.labels.first().and_then(|label| c.id(label)) else {
                continue;
            };
            if !polygons.remove(&polygon) {
                continue;
            }
            *work_left = work_left.checked_sub(entry.labels.len() - 1)?;
            outputs.extend(
                entry.labels[1..]
                    .iter()
                    .filter_map(|label| c.id(label))
                    .filter(|id| selected.contains(id)),
            );
            if polygons.is_empty() {
                break;
            }
        }
        Some(outputs)
    }

    pub(crate) fn record_new_definition(
        &mut self,
        c: &mut Construction,
        from: usize,
        first: Option<Id>,
        line: &str,
    ) {
        // A Polygon through the same vertices updates in place. Keep the
        // original definition entry, which records ownership of its sides.
        if first.is_some_and(|id| {
            id.index() < from
                && matches!(
                    c.def(id),
                    geo_kernel::Def::Polygon(geo_kernel::algo::polygon::PolygonDef::Polygon(_))
                )
        }) {
            return;
        }
        if self.record_legacy_fill(c, first, line) {
            return;
        }
        for index in from..c.len() {
            let id = c.ids().nth(index).expect("new object");
            let Some(slot) = c.slider_default_slot(id) else {
                continue;
            };
            let mut style = c.slider_style(id).clone();
            if style.position.is_some() {
                continue;
            }
            // Only overrides can hide an earlier slider. Count them once
            // here, when placing a new control, and journal the position.
            let hidden = self
                .hidden
                .iter()
                .filter(|label| !self.conditions.contains_key(label.as_str()))
                .chain(self.conditions.keys())
                .filter_map(|label| c.id(label))
                .filter(|&other| {
                    c.slider_default_slot(other).is_some_and(|old| old < slot)
                        && !self.is_visible(c, other)
                })
                .count();
            style.position = Some(Construction::default_slider_position(
                style.absolute,
                slot.saturating_sub(hidden),
            ));
            c.set_slider_style(id, style);
        }
        self.record_definition(c, from, first, line);
    }

    /// Appends the line of one destination of a fill: the definition of
    /// `labels`, or a slider value when they are empty.
    pub(crate) fn push_definition(&mut self, labels: Vec<String>, line: String) {
        self.ops.push(Op::Define(Entry { labels, line }));
    }

    pub(crate) fn record_fill_writes(&mut self, writes: Vec<geo_kernel::spreadsheet::FillWrite>) {
        for write in writes {
            self.push_definition(write.outputs, write.line);
        }
    }

    /// Old snapshots put all destinations and the optional list in one entry.
    fn record_legacy_fill(&mut self, c: &Construction, first: Option<Id>, line: &str) -> bool {
        if !geo_kernel::spreadsheet::is_fill_line(line) {
            return false;
        }
        self.record_fill_writes(geo_kernel::spreadsheet::take_fill_writes());
        if let Some(id) = first {
            if let Some(source) = c.construction_source(id) {
                let label = c.label(id);
                self.push_definition(vec![label.to_owned()], format!("{label} = {source}"));
            }
        }
        true
    }

    /// Records new objects, a slider assignment or a protocol step.
    pub fn record(&mut self, c: &Construction, from: usize, line: &str) {
        self.record_definition(c, from, None, line);
    }

    /// The two translated endpoints survive deleting their segment and
    /// either endpoint can outlive the other. Replay them as three steps
    /// so a deletion removes exactly the entries that read the lost label.
    fn record_translated_segment(
        &mut self,
        c: &Construction,
        from: usize,
        labels: &[String],
        line: &str,
    ) -> Option<()> {
        let [a, b, segment] = labels else { return None };
        let line = split_comment(line).0;
        let rhs = line.split_once('=').map_or(line, |(_, rhs)| rhs).trim();
        let images = geo_kernel::script::translated_segment_sources(c, from, c.id(segment)?, rhs)?;
        if c.label(images[0].0) != a || c.label(images[1].0) != b {
            return None;
        }
        for (id, source) in images {
            let label = c.label(id);
            self.push_definition(vec![label.to_owned()], format!("{label} = {source}"));
        }
        Some(())
    }

    pub(crate) fn record_definition(
        &mut self,
        c: &Construction,
        from: usize,
        first: Option<Id>,
        line: &str,
    ) {
        let mut labels: Vec<String> = definition_outputs(c, from, first, line)
            .map(|id| c.label(id).to_owned())
            .collect();
        if !self.origins.is_empty() {
            let new = c.ids().skip(from).map(|id| c.label(id).to_owned());
            self.note_taken(&new.collect::<Vec<_>>());
        }
        if self
            .record_translated_segment(c, from, &labels, line)
            .is_some()
        {
            return;
        }
        // The arbitrary constant a command made is a free number of its own
        // entry: deleting the command keeps it, and a replay of the line
        // takes it again (`getUnclaimedArbitraryConstants`).
        for id in outputs(c, from).filter(|&id| c.is_arbitrary_constant(id)) {
            let label = c.label(id).to_owned();
            if labels.len() < 2 || !labels.contains(&label) {
                continue;
            }
            let Value::Number(v) = c.value(id) else {
                continue;
            };
            labels.retain(|other| *other != label);
            self.ops.push(Op::Define(Entry {
                labels: vec![label.clone()],
                line: format!("{label} = {v}"),
            }));
            self.record_saved_property(Property::ArbitraryConstant {
                label,
                detached: false,
            });
        }
        if !labels.is_empty()
            || geo_kernel::script::is_construction_step_command(line)
            || geo_kernel::spreadsheet::is_fill_line(line)
            || geo_kernel::script::is_slider_assignment(c, line)
            || boundary_slot_owner(line).is_some()
        {
            // A bare name can have failed to produce a value even if
            // the object exists (an undefined ray, for example). Replaying
            // its edit after a redefinition must keep the original text.
            if let [label] = labels.as_slice() {
                if let Some(input) = line
                    .split_once('=')
                    .and_then(|(_, rhs)| geo_kernel::spreadsheet::stored_input(rhs))
                {
                    let typed = input.trim();
                    let body = typed.strip_prefix('=').unwrap_or(typed).trim();
                    if let Some(id) = c.id(label).filter(|&id| {
                        c.is_independent_text(id)
                            && c.text(id) == Some(body)
                            && c.id(body).is_some()
                    }) {
                        let definition = c.typed_definition(id, &input);
                        self.push_definition(
                            vec![label.clone()],
                            format!("{label} = {definition}"),
                        );
                        self.record_saved_property(Property::CellInput {
                            label: label.clone(),
                            input,
                        });
                        return;
                    }
                }
            }
            self.ops.push(Op::Define(Entry {
                labels,
                line: mark_inline_arguments(line.to_owned()),
            }));
            for id in definition_outputs(c, from, first, line).filter(|id| id.index() >= from) {
                if c.has_slider_bounds(id) {
                    let mut style = c.slider_style(id).clone();
                    style.position = Some(c.slider_position(id, &style));
                    self.record_saved_property(Property::SliderStyle {
                        label: c.label(id).to_owned(),
                        style,
                    });
                }
            }
        }
    }

    /// Records the cells a trace wrote: lines without inputs. `written`
    /// had such a line before and keeps its place; the set of a drag in
    /// progress stays last, so that the next one still replaces it.
    pub(crate) fn record_cells(
        &mut self,
        c: &mut Construction,
        mut written: Vec<(String, String)>,
        added: Vec<(String, String)>,
    ) {
        let cells: Vec<String> = added.iter().map(|(label, _)| label.clone()).collect();
        let held = match self.ops.last() {
            Some(Op::Set { label, .. })
                if !written.iter().chain(&added).any(|(cell, _)| cell == label) =>
            {
                self.ops.pop()
            }
            _ => None,
        };
        if !written.is_empty() {
            self.ops.update_tail(|op| {
                let mut keep = true;
                match op {
                    Op::Define(entry) => {
                        let at = written
                            .iter()
                            .position(|(cell, _)| entry.labels.iter().any(|label| label == cell));
                        if let (Some(at), [_]) = (at, entry.labels.as_slice()) {
                            entry.line = written.swap_remove(at).1;
                        } else if at.is_some() {
                            // A fill keeps its line: its cell is defined again below.
                            return (true, false);
                        }
                    }
                    Op::Set { label, .. } => keep = !written.iter().any(|(cell, _)| cell == label),
                    _ => {}
                }
                (keep, !written.is_empty())
            });
        }
        let flags = match self.ops.last() {
            Some(Op::SavedProperty(last))
                if !added.is_empty() && matches!(**last, Property::Auxiliary { .. }) =>
            {
                self.ops.pop()
            }
            _ => None,
        };
        for (label, line) in written.into_iter().chain(added) {
            self.ops.push(Op::Define(Entry {
                labels: vec![label],
                line,
            }));
        }
        if let Some(flags) = flags {
            self.ops.push(flags);
        }
        self.make_auxiliary(c, cells);
        if let Some(set) = held {
            self.ops.push(set);
        }
    }

    /// The arbitrary constant `label` is no longer taken by the next
    /// command of its replay.
    pub(crate) fn release_arbitrary_constant(&mut self, label: &str) {
        self.ops.retain(|op| {
            !matches!(op, Op::SavedProperty(p)
                if matches!(p.as_ref(), Property::ArbitraryConstant { label: l, .. } if l == label))
        });
    }

    /// Records a new value of a free object.
    pub fn record_set(&mut self, label: &str, to: Setting) {
        self.push_set(label, to, false);
    }

    /// Records a set whose update has not run yet, so that nobody knows
    /// whether it needs the one before it. [`Self::merge_last_set`] follows
    /// when it does not.
    pub(crate) fn record_set_apart(&mut self, label: &str, to: Setting) {
        self.ops.push(Op::Set {
            label: label.to_owned(),
            to,
            ordered: true,
            replaced_angles: Box::default(),
        });
    }

    /// Makes the set of `label` that ends the journal an ordinary one.
    pub(crate) fn merge_last_set(&mut self, label: &str) {
        match self.ops.last() {
            Some(Op::Set {
                label: last, to, ..
            }) if last == label => {
                let to = *to;
                self.ops.pop();
                self.push_set(label, to, false);
            }
            _ => {}
        }
    }

    /// Records a style that no later set of the object replaces.
    pub fn record_style(&mut self, label: &str, to: Setting) {
        self.push_set(label, to, true);
    }

    /// Recording the undo point logs the new draws before the caller
    /// logs the move. Replay must move the input first: e.g. a draw
    /// between 4000 and 4999 cannot yet be restored in 5000..5999.
    pub(crate) fn before_new_draws(&mut self, start: usize, record: impl FnOnce(&mut Self)) {
        let mut draws = Vec::new();
        let new = |op: &Op| match op {
            Op::SavedProperty(p) => matches!(p.as_ref(), Property::RandomValues { .. }),
            // the place of a point on a locus
            Op::Set { to, .. } => matches!(to, Setting::Point(..)),
            _ => false,
        };
        while self.ops.len() > start && self.ops.last().is_some_and(new) {
            draws.push(self.ops.pop().expect("a saved draw"));
        }
        record(self);
        for draw in draws.into_iter().rev() {
            self.ops.push(draw);
        }
    }

    pub(crate) fn record_update(&mut self, c: &Construction, label: &str, to: Setting) {
        self.push_set_with_angles(
            label,
            to,
            c.last_update_requires_replay(),
            c.replaced_closest_angles(),
        );
    }

    /// Returns the outputs that got a label: a file has no name for an
    /// output without one, which then takes a default name once it shows.
    pub(crate) fn reset_snapshot_records(
        &mut self,
        c: &mut Construction,
    ) -> Result<Vec<Id>, String> {
        if c.restore_empty_output_labels() {
            *self = self.with_forgotten_names();
            if !matches!(self.ops.last(), Some(Op::SavedProperty(p)) if **p == Property::RestoreEmptyOutputLabels)
            {
                self.record_saved_property(Property::RestoreEmptyOutputLabels);
            }
        }
        let published = self.settle_output_labels(c).published;
        if c.reset_path_projections()
            && !matches!(self.ops.last(), Some(Op::SavedProperty(p)) if **p == Property::ResetPathProjections)
        {
            self.record_saved_property(Property::ResetPathProjections);
        }
        if c.reset_graph_guards()
            && !matches!(self.ops.last(), Some(Op::SavedProperty(p)) if **p == Property::ResetGraphGuards)
        {
            self.record_saved_property(Property::ResetGraphGuards);
        }
        if c.reset_circle_records() {
            self.ops
                .push(Op::SavedProperty(Box::new(Property::ResetCircleRecords)));
        }
        if c.reset_arc_records()
            && !matches!(self.ops.last(), Some(Op::SavedProperty(p)) if **p == Property::ResetArcRecords)
        {
            self.ops
                .push(Op::SavedProperty(Box::new(Property::ResetArcRecords)));
        }
        for (id, kind) in c.unsaved_equation_types() {
            if c.restore_equation_type(id, kind) {
                self.record_saved_property(Property::EquationType {
                    label: c.label(id).to_owned(),
                    kind,
                });
            }
        }
        // A no-op needs neither a replay marker nor a debit against
        // the budget for saved reset instructions.
        if (c.function_calls_out_of_order() || !c.rebound_command_readers()?.is_empty())
            && c.reset_command_variables()?
        {
            self.record_saved_property(Property::ResetCommandVariables);
        }
        if c.reset_transpose_flags() {
            self.ops
                .push(Op::SavedProperty(Box::new(Property::ResetTransposeFlags)));
        }
        // An undo refresh is optional after replay. Only change the outputs
        // if the resulting journal can replay the extra reset within its budget.
        if !matches!(self.ops.last(), Some(Op::SavedProperty(p)) if **p == Property::ResetTransformOutputs)
            && c.apply_saved_transform_reset() == Ok(true)
        {
            self.ops
                .push(Op::SavedProperty(Box::new(Property::ResetTransformOutputs)));
        }
        if c.reset_cas_symbols() {
            self.ops.retain(|op| !matches!(op, Op::SavedProperty(p) if matches!(**p, Property::CasSymbol { .. })));
        }
        let functions: Vec<_> = object_ids(c)
            .filter(|&id| c.kind(id) == Kind::Function)
            .collect();
        for id in functions {
            for key in c.nan_cas_keys(id) {
                if let Some(state) = c.remember_nan_cas(id, &key) {
                    self.record_saved_property(Property::NanCasResult {
                        label: c.label(id).to_owned(),
                        key,
                        state,
                    });
                }
            }
        }
        self.reset_distribution_caches(c);
        self.reset_text_boxes(c);
        Ok(published)
    }

    /// The reference draws every text anew when it reloads a construction.
    pub(crate) fn reset_text_boxes(&mut self, c: &mut Construction) {
        if c.reset_text_boxes() {
            self.ops
                .push(Op::SavedProperty(Box::new(Property::ResetTextBoxes)));
        }
    }

    /// The reference rebuilds its algorithms from the XML when it reloads a
    /// construction, so its distribution commands keep no distribution.
    pub(crate) fn reset_distribution_caches(&mut self, c: &mut Construction) {
        if c.reset_distribution_caches() {
            self.ops.push(Op::SavedProperty(Box::new(
                Property::ResetDistributionCaches,
            )));
        }
    }

    fn push_set(&mut self, label: &str, to: Setting, ordered: bool) {
        self.push_set_with_angles(label, to, ordered, &[]);
    }

    fn push_set_with_angles(&mut self, label: &str, to: Setting, ordered: bool, angles: &[Id]) {
        let previous = self.ops.last();
        let coalesces = Self::sets_coalesce(previous, label, ordered, angles);
        // An equivalent angle write can have no live change while still
        // carrying the history that the replaced operation introduced.
        let ordered =
            ordered || coalesces && matches!(previous, Some(Op::Set { ordered: true, .. }));
        let set = Op::Set {
            label: label.to_owned(),
            to,
            ordered,
            replaced_angles: angles.into(),
        };
        if coalesces {
            self.ops.replace_last(set);
        } else {
            self.ops.push(set);
        }
    }

    fn sets_coalesce(previous: Option<&Op>, label: &str, ordered: bool, angles: &[Id]) -> bool {
        let Some(Op::Set {
            label: old_label,
            ordered: old_ordered,
            replaced_angles: old_angles,
            ..
        }) = previous
        else {
            return false;
        };
        // An angle write can replace a previous write to the same records
        // when neither edit needs earlier angles or other retained state.
        old_label == label
            && (!ordered && !old_ordered && old_angles.is_empty()
                || !angles.is_empty() && old_angles.as_ref() == angles)
    }

    fn replay_angles<'a>(c: &'a Construction, ordered: bool, angles: &[Id]) -> &'a [Id] {
        if ordered && angles.is_empty() {
            // A released output or another explicit checkpoint may use
            // the state made by this exact edit.
            &[]
        } else {
            c.replaced_closest_angles()
        }
    }

    /// A save or an undo checkpoint starts each vertex algorithm fresh.
    pub(crate) fn reset_inequality_helpers(&mut self, c: &mut Construction) {
        if c.refresh_inequality_vertex_helpers() {
            self.ops
                .push(Op::ResetInequalityHelpers(HelperReset::Changed));
        }
    }

    fn replay_inequality_reset(
        &mut self,
        c: &mut Construction,
        reset: HelperReset,
        budget: &mut ResetBudget,
    ) -> Result<(), String> {
        if !reset.follows_equivalent(self.ops.last()) && reset.apply(c, budget)? {
            self.ops.push(Op::ResetInequalityHelpers(reset));
        }
        Ok(())
    }

    pub(crate) fn record_move_points(&mut self, c: &Construction, points: &[Position<Id>]) {
        if !points.is_empty() {
            let points = points
                .iter()
                .map(|&(id, x, y)| (c.label(id).to_owned(), x, y))
                .collect();
            self.ops.push(Op::MovePoints(points));
        }
    }

    pub(crate) fn record_text_properties(&mut self, props: TextProperties<'_>) {
        let op = Op::TextProperties(props.to_string().into());
        // Coalesce successive changes to the same text properties, as
        // during a drag. A different property still needs its own edit.
        let replaces = match self.ops.last() {
            Some(Op::TextProperties(previous)) => parse_properties(previous)
                .and_then(Result::ok)
                .is_some_and(|old| {
                    old.label == props.label
                        && old.overrides.position.is_some() == props.overrides.position.is_some()
                        && old.overrides.offset.is_some() == props.overrides.offset.is_some()
                        && old.overrides.latex.is_some() == props.overrides.latex.is_some()
                        && old.overrides.font.is_some() == props.overrides.font.is_some()
                }),
            _ => false,
        };
        if replaces {
            self.ops.replace_last(op);
        } else {
            self.ops.push(op);
        }
    }

    pub(crate) fn boundary_outputs(&self, c: &Construction) -> BoundaryOutputs {
        let entries: Vec<_> = self
            .entries_rev()
            .filter(|e| {
                BoundaryOutputs::is_command(e.rhs()) || boundary_slot_owner(e.rhs()).is_some()
            })
            .collect();
        // A first output whose label was freed and given again is named by
        // the line that gave it.
        let renamed: BTreeMap<&str, &str> = entries
            .iter()
            .filter_map(|e| Some((first_slot_owner(e.rhs())?, e.labels.first()?.as_str())))
            .collect();
        let mut groups = BoundaryOutputs::default();
        for e in entries.into_iter().rev() {
            let Some(mut label) = e.labels.first().map(String::as_str) else {
                continue;
            };
            if BoundaryOutputs::is_command(e.rhs()) {
                for _ in 0..renamed.len() {
                    match renamed.get(label) {
                        Some(next) => label = next,
                        None => break,
                    }
                }
            }
            if let Some(first) = growth_owner(c, label) {
                groups.record(c, &e.line, first, e.labels.len());
            }
        }
        groups.place_hidden(c);
        groups
    }

    pub(crate) fn grow_boundary_outputs(
        &mut self,
        c: &mut Construction,
        groups: &mut BoundaryOutputs,
        changed: impl Iterator<Item = Id> + Clone,
    ) -> (bool, OutputLabelChanges) {
        self.grow_with(c, groups, changed, Log::settle_with)
    }

    fn grow_with(
        &mut self,
        c: &mut Construction,
        groups: &mut BoundaryOutputs,
        changed: impl Iterator<Item = Id> + Clone,
        settle: impl FnOnce(
            &mut Log,
            &mut Construction,
            &dyn Fn(&mut Log, &Construction),
        ) -> OutputLabelChanges,
    ) -> (bool, OutputLabelChanges) {
        let mut births = Vec::new();
        let released = groups.grow_after(c, changed, |_, id, line| {
            births.push((id, line.to_owned()));
        });
        let changes = settle(self, c, &|log, c| {
            for (id, line) in &births {
                log.record_definition(c, c.len(), Some(*id), line);
            }
        });
        self.note_returned(&births.iter().map(|&(id, _)| c.label(id)).collect());
        if released {
            // A later set must not replace the one that freed the labels.
            self.keep_last_set();
        }
        (
            released || changes.relabelled || !births.is_empty(),
            changes,
        )
    }

    pub(crate) fn grow_after_step(
        &mut self,
        c: &mut Construction,
        groups: &mut BoundaryOutputs,
    ) -> bool {
        let mut recorded = false;
        let released = groups.grow_after_step(c, |c, id, line| {
            recorded = true;
            self.record_definition(c, c.len(), Some(id), line);
        });
        released || recorded
    }

    pub(crate) fn grow_after_sampling_view(
        &mut self,
        c: &mut Construction,
        groups: &mut BoundaryOutputs,
    ) -> bool {
        let mut recorded = false;
        let released = groups.grow_after_view(c, |c, id, line| {
            recorded = true;
            self.record_definition(c, c.len(), Some(id), line);
        });
        released || recorded
    }

    fn keep_last_set(&mut self) {
        let Some(Op::Set {
            label,
            to,
            ordered,
            replaced_angles,
        }) = self.ops.last()
        else {
            return;
        };
        if !ordered || !replaced_angles.is_empty() {
            let set = Op::Set {
                label: label.clone(),
                to: *to,
                ordered: true,
                replaced_angles: Box::default(),
            };
            self.ops.replace_last(set);
        }
    }

    pub(crate) fn grown_groups(&self) -> Vec<GrownOutputs<'_>> {
        let mut births: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut groups = Vec::new();
        for e in self.entries_rev() {
            if let Some(owner) = boundary_slot_owner(e.rhs()) {
                // The slots born under the label a first output takes again
                // belong to the label it had.
                let later = first_slot_owner(e.rhs())
                    .and(e.labels.first())
                    .and_then(|label| births.remove(label.as_str()))
                    .unwrap_or_default();
                let born = births.entry(owner).or_default();
                born.extend(later);
                born.extend(e.labels.iter().rev().cloned());
            } else if let Some(born) = e
                .labels
                .first()
                .and_then(|label| births.remove(label.as_str()))
            {
                let mut labels = e.labels.clone();
                labels.extend(born.into_iter().rev());
                groups.push(GrownOutputs {
                    labels,
                    rhs: e.rhs(),
                });
            }
        }
        groups
    }

    /// Every label with the definition of the line that created it.
    pub fn definitions(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries()
            .flat_map(|e| e.labels.iter().map(move |l| (l.as_str(), e.rhs())))
    }

    /// The definition text of the entry that created `label`.
    pub fn rhs_of(&self, label: &str) -> Option<&str> {
        let label = self.line_labels.written(label)?;
        let definition = |name| {
            self.entries_rev()
                .find(|entry| entry.labels.iter().any(|label| label == name))
                .map(Entry::rhs)
        };
        let rhs = definition(label)?;
        match boundary_slot_owner(rhs) {
            Some(owner) => definition(owner),
            None => Some(rhs),
        }
    }

    /// The head of the function that `label` names, as its line defines
    /// it (`f(t)`, `g(a, b)`), so a new body keeps the variables.
    pub fn function_head(&self, label: &str) -> Option<&str> {
        let label = self.line_labels.written(label)?;
        let entry = self
            .entries_rev()
            .find(|entry| entry.labels.iter().any(|l| l == label))?;
        let body = split_comment(&entry.line).0;
        let head = body.get(..body.find([':', '='])?)?.trim();
        let (name, _) = head.strip_suffix(')')?.split_once('(')?;
        (name.trim_end() == label).then_some(head)
    }

    /// The left side of the line that created `label`, up to and with its
    /// first `:` or `=`. A line that makes other objects too is no head for
    /// a new definition of this one.
    pub fn head_of(&self, label: &str) -> Option<String> {
        if self.line_labels.contains(label) {
            return Some(format!("{label} ="));
        }
        let entry = self
            .entries_rev()
            .find(|entry| entry.labels.iter().any(|l| l == label))?;
        let body = split_comment(&entry.line).0;
        let end = body.find([':', '='])?;
        let own = |name: &str| name == label || brace_twin(label).as_deref() == Some(name);
        let mut names = defined_labels(body);
        let list = body.trim_start().starts_with('{');
        if list || !names.next().is_some_and(own) || names.next().is_some() {
            return Some(format!("{label} ="));
        }
        body.get(..=end).map(|head| head.trim().to_owned())
    }

    /// The label lists of the lines that created several objects.
    pub fn multi_output(&self) -> impl Iterator<Item = &[String]> {
        self.entries()
            .filter(|e| e.labels.len() > 1)
            .map(|e| e.labels.as_slice())
    }

    /// The other objects created by the same line as `label`.
    #[cfg(test)]
    pub fn siblings(&self, label: &str) -> Vec<String> {
        self.multi_output()
            .find(|ls| ls.iter().any(|l| l == label))
            .map(|ls| ls.iter().filter(|l| *l != label).cloned().collect())
            .unwrap_or_default()
    }

    /// Removes the line that created `label` (and with it every object the
    /// line created) and the moves of those objects. Returns whether there
    /// was such a line. Lines that use a removed object go on the next
    /// rebuild, which also drops the start points those lines froze.
    pub fn remove(&mut self, label: &str, c: &Construction) -> bool {
        if self.line_labels.contains(label) {
            return false;
        }
        if self.frees_list_point(label, c, &BTreeSet::new()) {
            self.origins = self.origins_without(&BTreeSet::from([label.to_owned()]));
            self.ops
                .push(Op::SavedProperty(Box::new(Property::FreedListPoint {
                    label: label.to_owned(),
                })));
            return true;
        }
        let Some(entry) = self
            .entries_rev()
            .find(|e| e.labels.iter().any(|l| l == label))
        else {
            return false;
        };
        let appended_list_point = boundary_slot_owner(entry.rhs()).is_some()
            && c.id(label).is_some_and(|id| {
                matches!(
                    c.def(id),
                    Def::Point(geo_kernel::algo::point::PointDef::Coordinates { .. })
                )
            });
        let grown = (!appended_list_point
            && (BoundaryOutputs::is_command(entry.rhs())
                || boundary_slot_owner(entry.rhs()).is_some()))
        .then(|| {
            self.grown_groups()
                .into_iter()
                .find(|group| group.labels.iter().any(|member| member == label))
        })
        .flatten();
        let mut labels: BTreeSet<_> = grown
            .map_or_else(|| entry.labels.clone(), |group| group.labels)
            .into_iter()
            .collect();
        if self.line_labels.come_back(c, &labels) {
            return false;
        }
        let mut defined = BTreeSet::new();
        let repeated: BTreeSet<_> = self
            .entries()
            .flat_map(|entry| entry.labels.iter().map(String::as_str))
            .filter(|&label| !defined.insert(label))
            .collect();
        if !repeated.is_empty() || geo_kernel::spreadsheet::Address::parse(label).is_some() {
            // Follow the current graph before replay sees a superseded rule
            // or recreates a removed cell as a blank formula input.
            let mut pending: Vec<_> = labels.iter().filter_map(|label| c.id(label)).collect();
            let mut visited = BTreeSet::new();
            let mut remaining = 1_000_000usize;
            while let Some(id) = pending.pop() {
                if !visited.insert(id) {
                    continue;
                }
                labels.insert(c.label(id).to_owned());
                for child in c.direct_dependents(id) {
                    let Some(next) = remaining.checked_sub(1) else {
                        return false;
                    };
                    remaining = next;
                    match c.outlives(child, id, &mut remaining) {
                        Ok(false) => pending.push(child),
                        Ok(true) => {}
                        Err(_) => return false,
                    }
                }
            }
            if let Some(compacted) = self.compact_removed_inputs(c, &labels, &repeated) {
                self.ops = compacted;
            }
        }
        self.keep_deleted_constants(&labels, c);
        self.keep_cascade_cas(&labels, c);
        self.drop_labels(&labels);
        self.note_removed(labels);
        true
    }

    /// Whether deleting `label` only frees it (`AlgoPointsFromList.remove`):
    /// the first output of `Point(list)` that no object reads, while a later
    /// output of the command stays (not one of `also`, deleted with it).
    pub(crate) fn frees_list_point(
        &self,
        label: &str,
        c: &Construction,
        also: &BTreeSet<String>,
    ) -> bool {
        let Some(id) = c.id(label) else {
            return false;
        };
        if !matches!(
            c.def(id),
            Def::Point(geo_kernel::algo::point::PointDef::Coordinates { slot: 0, .. })
        ) || c.direct_dependents(id).next().is_some()
        {
            return false;
        }
        self.grown_groups().iter().any(|group| {
            group.labels.first().is_some_and(|first| first == label)
                && group.labels[1..]
                    .iter()
                    .any(|other| c.id(other).is_some() && !also.contains(other))
        })
    }

    /// Deleting the arbitrary constant of a solution that stays keeps the
    /// constant's last value in the solution: the reference's
    /// `AlgoDependentArbitraryConstant` only listens to the number, which
    /// stays inside the solution's expression. The `$arbitraryConstant` of
    /// the number becomes that value, for the solution's line to take.
    pub(crate) fn keep_deleted_constants(&mut self, labels: &BTreeSet<String>, c: &Construction) {
        use geo_kernel::algo::calculus::CalculusDef;

        // A second Integral(f) can keep the first one's CAS answer even
        // after that command is gone. The number keeps its original place
        // in the construction. On XML load it is a separate free number.
        let mut detached = BTreeSet::new();
        for label in labels {
            let Some(id) = c.id(label) else { continue };
            if matches!(
                c.def(id),
                Def::Calculus(CalculusDef::IndefiniteIntegral { .. })
            ) {
                if let Some(k) = c.arbitrary_constant_of(id) {
                    if c.arbitrary_constant_creator(k) == Some(id) && !labels.contains(c.label(k)) {
                        detached.insert(c.label(k));
                    }
                }
            }
            let Some(owner) = c.arbitrary_constant_owner(id) else {
                continue;
            };
            let Value::Number(value) = c.value(id) else {
                continue;
            };
            let stays = |p: Id| p == id || !labels.contains(c.label(p));
            if labels.contains(c.label(owner)) || !c.inputs(owner).all(stays) {
                continue;
            }
            let at = self.ops.items().iter().position(|op| {
                matches!(op, Op::SavedProperty(p)
                    if matches!(p.as_ref(), Property::ArbitraryConstant { label: l, .. } if l == label))
            });
            if let Some(at) = at {
                self.ops.insert(
                    at,
                    Op::SavedProperty(Box::new(Property::DeletedArbitraryConstant { value })),
                );
            }
        }
        if !detached.is_empty() {
            self.ops.update_tail(|op| {
                if let Op::SavedProperty(p) = op {
                    if let Property::ArbitraryConstant {
                        label,
                        detached: flag,
                    } = p.as_mut()
                    {
                        if detached.remove(label.as_str()) {
                            *flag = true;
                        }
                    }
                }
                (true, !detached.is_empty())
            });
        }
    }

    /// The journal without the values of deleted arbitrary constants: what
    /// a file or an undo step of the reference holds.
    pub(crate) fn without_deleted_constants(mut self) -> Self {
        self.ops.retain(|op| {
            !matches!(op, Op::SavedProperty(p)
                if matches!(p.as_ref(), Property::DeletedArbitraryConstant { .. }
                    | Property::ArbitraryConstant { detached: true, .. }))
        });
        self
    }

    /// GeoElement.set initially copies an independent number into an
    /// angle. The XML reader builds the object from its expression before
    /// reading the angle element, so a plain number loses the angle class.
    pub(crate) fn read_angle_definitions(mut self, c: &Construction) -> Self {
        // Find actual changes before touching the persistent journal.
        // A genuine angle near the start must not copy all later edits.
        if !self
            .ops
            .items_rev()
            .any(|op| matches!(op,Op::Define(entry) if entry.line.contains(" rad, ")))
        {
            return self;
        }
        // Only the final definition is in the XML. Changing an earlier
        // class can turn a later redefinition into a value assignment,
        // which would no longer replay the outputs recorded at that step.
        let mut later = BTreeSet::new();
        let changed: Vec<_> = self
            .ops
            .items_rev()
            .enumerate()
            .filter_map(|(index, op)| {
                let Op::Define(entry) = op else { return None };
                let label = geo_kernel::script::assignment_label(&entry.line)?;
                if !later.insert(label) || !entry.line.contains(" rad, ") {
                    return None;
                }
                entry.numeric_angle_line(c).map(|line| (index, line))
            })
            .collect();
        if !changed.is_empty() {
            let mut changed = changed.into_iter().peekable();
            let mut index = 0;
            self.ops.update_tail(|op| {
                if let Some((_, line)) = changed.next_if(|(at, _)| *at == index) {
                    if let Op::Define(entry) = op {
                        entry.line = line;
                    }
                }
                index += 1;
                (true, changed.peek().is_some())
            });
        }
        self
    }

    pub(crate) fn drop_labels(&mut self, labels: &BTreeSet<String>) {
        self.ops.retain(|op| match op {
            Op::Define(e) => !e.labels.iter().any(|label| labels.contains(label)),
            Op::Set { label, .. } | Op::EquationStyle { label, .. } => !labels.contains(label),
            Op::SavedProperty(property) => {
                !property.label().is_some_and(|label| labels.contains(label))
            }
            Op::Freeze { .. }
            | Op::MovePoints(_)
            | Op::TextProperties(_)
            | Op::KeptLabels
            | Op::ResetInequalityHelpers(_) => true,
        });
    }

    /// Whether the entry makes one of these objects auxiliary. Where lines
    /// move, it can stand before and after them.
    fn flags_any(property: &Property, of: impl Fn(&str) -> bool) -> bool {
        matches!(property, Property::Auxiliary { labels } if labels.iter().any(|label| of(label)))
    }

    /// Replace superseded lines whose inputs will be deleted. Install the
    /// active line at the first broken entry when its inputs exist there.
    /// Otherwise keep the original position with a seed and replay the
    /// active assignment where its inputs were originally available.
    fn compact_removed_inputs(
        &self,
        c: &Construction,
        gone: &BTreeSet<String>,
        repeated: &BTreeSet<&str>,
    ) -> Option<Chain<Op>> {
        let ops = self.ops.items();
        let mut active = BTreeMap::new();
        let mut broken = BTreeMap::new();
        for (at, op) in ops.iter().enumerate() {
            if let Op::Define(entry) = op {
                if let [label] = entry.labels.as_slice() {
                    if repeated.contains(label.as_str()) && !gone.contains(label) {
                        active.insert(label.as_str(), (at, entry));
                        if uses_removed_object(entry, gone) && slider::arguments(entry).is_none() {
                            broken.entry(label.as_str()).or_insert(at);
                        }
                    }
                }
            }
        }
        broken.retain(|label, first| *first < active[label].0);
        let start = broken.values().copied().min()?;
        let mut kept = self.ops.prefix(start);
        let mut born: BTreeSet<&str> = ops[..start]
            .iter()
            .filter_map(|op| match op {
                Op::Define(entry) => Some(entry.labels.iter().map(String::as_str)),
                _ => None,
            })
            .flatten()
            .filter(|label| !gone.contains(*label))
            .collect();
        let mut moved = BTreeSet::new();
        let superseded = |label: &str, at| {
            broken
                .get(label)
                .is_some_and(|&first| first <= at && at < active[label].0)
        };
        for (at, &op) in ops.iter().enumerate().skip(start) {
            let next = match op {
                Op::Define(entry) => {
                    if let [label] = entry.labels.as_slice() {
                        let label = label.as_str();
                        if broken.get(label) == Some(&at) {
                            let current = active[label].1;
                            let ready = Bound::new(&current.line).free_tokens().all(|token| {
                                token == label
                                    || born.contains(token)
                                    || c.id(token).is_none_or(|id| id.index() >= c.len())
                            });
                            if ready {
                                kept.push(Op::Define(current.clone()));
                                moved.insert(label);
                            } else if !born.contains(label) {
                                let line = c.id(label).and_then(|id| replacement_seed(c, id))?;
                                kept.push(Op::Define(Entry {
                                    labels: entry.labels.clone(),
                                    line,
                                }));
                            }
                            born.insert(label);
                            continue;
                        }
                        if superseded(label, at) || moved.contains(label) {
                            continue;
                        }
                    }
                    if !entry.labels.iter().any(|label| gone.contains(label)) {
                        born.extend(entry.labels.iter().map(String::as_str));
                    }
                    op.clone()
                }
                Op::Set { label, to, .. }
                    if superseded(label, at)
                        && !matches!(
                            to,
                            Setting::AngleStyle(_) | Setting::CoordStyle(_) | Setting::Symbolic(_)
                        ) =>
                {
                    continue
                }
                Op::MovePoints(points) => Op::MovePoints(
                    points
                        .iter()
                        .filter(|(label, _, _)| !superseded(label, at))
                        .cloned()
                        .collect(),
                ),
                _ => op.clone(),
            };
            kept.push(next);
        }
        Some(kept)
    }

    /// Writes the start point a deleted locus froze on `line` into the
    /// journal at `at`, where the entry of the locus was. A replay installs
    /// it before the operations that follow — exactly where the locus
    /// froze it, so moves recorded before it replay from the live foot of
    /// the line and moves after it from the frozen start — and every later
    /// rebuild (further deletions, the undo and redo of them) reproduces
    /// the points bit for bit. GeoGebra keeps such a start when the locus
    /// that installed it is deleted, because it lives on the line; this
    /// entry is what makes it survive the rebuilds.
    pub(crate) fn keep_frozen_start(&mut self, at: usize, line: &str, x: f64, y: f64) {
        self.ops.insert(
            at,
            Op::Freeze {
                label: line.to_owned(),
                x,
                y,
            },
        );
    }

    /// The journal with the object `from` named `to` (a rename): every
    /// operation that names it, every definition line that defines or
    /// reads it, the hidden labels, the visibility conditions, the
    /// construction protocol and the labels removed by a deletion. A line
    /// keeps its quoted strings as they are; an encoded field that would have
    /// to change is refused.
    /// `c` tells the texts among the cells, whose input stays.
    pub(crate) fn renamed(&self, c: &Construction, from: &str, to: &str) -> Result<Log, String> {
        let label = NewLabel {
            to,
            start: 0,
            keep_texts: false,
        };
        let mut next = self.renamed_all(c, &HashMap::from([(from, label)]))?;
        // A live rename does not rewrite the symbolic cache. The old
        // key is retained and misses until its name matches on load.
        if let Some(id) = c.id(from) {
            for source in c.direct_dependents(id) {
                next.keep_nan_cas(c, source);
                if c.kind(id).is_number() && c.has_symbolic_calls(source) {
                    next.record_saved_property(Property::CasSymbol {
                        label: c.label(source).to_owned(),
                        parameter: to.to_owned(),
                        previous: from.to_owned(),
                    });
                }
            }
        }
        Ok(next)
    }

    /// A removed bound or order can take a calculus reader with it.
    /// Keep a surviving function's cached requests once per source.
    fn keep_cascade_cas(&mut self, labels: &BTreeSet<String>, c: &Construction) {
        let mut pending = labels
            .iter()
            .filter_map(|label| c.id(label))
            .collect::<Vec<_>>();
        let mut seen = BTreeSet::new();
        let mut sources = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if seen.insert(id) {
                pending.extend(c.direct_dependents(id));
                if let Some(source) = c.nan_cas_source(id) {
                    sources.insert(source);
                }
                sources.extend(c.step_derivative_sources(id));
            }
        }
        for &id in sources.difference(&seen) {
            self.keep_nan_cas(c, id);
        }
    }

    fn keep_nan_cas(&mut self, c: &Construction, source: Id) {
        for key in c.nan_cas_keys(source) {
            self.record_saved_property(Property::NanCasResult {
                label: c.label(source).to_owned(),
                state: c.nan_cas_state(source, &key),
                key,
            });
        }
    }

    /// The same for all objects that get a new label at once, by the old ones.
    fn renamed_all(
        &self,
        c: &Construction,
        labels: &HashMap<&str, NewLabel>,
    ) -> Result<Log, String> {
        // A definition can read the alternate spelling when it has no
        // object of its own.
        let mut twins: HashMap<String, &NewLabel> = labels
            .iter()
            .filter_map(|(from, label)| Some((brace_twin(from)?, label)))
            .collect();
        if !twins.is_empty() {
            for label in self.entries().flat_map(|entry| &entry.labels) {
                twins.remove(label);
            }
        }
        let find = |name: &str| labels.get(name).or_else(|| twins.get(name).copied());
        let lines = self.ops.items();
        let start = labels.values().map(|label| label.start).min();
        let start = start.map_or(lines.len(), |start| start.min(lines.len()));
        // The object says only what the last line with its label made.
        let mut last = HashMap::new();
        for (at, op) in lines.iter().enumerate().skip(start) {
            if let Op::Define(entry) = op {
                last.extend(entry.labels.iter().map(|label| (label.as_str(), at)));
            }
        }
        let text = |label: Option<&str>, at: usize| {
            let label = label.filter(|label| last.get(label).is_none_or(|&last| last <= at));
            let id = label.and_then(|label| c.id(label));
            id.is_some_and(|id| c.is_independent_text(id))
        };
        let keep_texts = labels.values().any(|label| label.keep_texts);
        let mut ops = self.ops.prefix(start);
        for (at, &op) in lines.iter().enumerate().skip(start) {
            let kept = keep_texts
                && match op {
                    Op::Define(entry) => {
                        geo_kernel::spreadsheet::stored_input(entry.rhs()).is_some()
                            && text(entry.labels.first().map(String::as_str), at)
                    }
                    Op::SavedProperty(property) => {
                        matches!(**property, Property::CellInput { .. })
                            && text(property.label(), at)
                    }
                    _ => false,
                };
            let new = |name: &str| {
                let label = find(name)?;
                (label.start <= at && !(kept && label.keep_texts)).then_some(label.to)
            };
            let name = |label: &str| new(label).unwrap_or(label).to_owned();
            ops.push(match op {
                Op::Define(entry) => {
                    if let Some(to) = Bound::new(&entry.line).captures(&new) {
                        return Err(format!("`{to}` is a variable in `{}`", entry.line));
                    }
                    let labels: Vec<String> = entry.labels.iter().map(|l| name(l)).collect();
                    // The label of a command that is not listed is in quotes.
                    let seen = late::seen_line(&entry.line);
                    let source = seen.as_deref().unwrap_or(&entry.line);
                    let line = match named_output(source, &entry.labels, &new) {
                        // Keep the labels of outputs the line names implicitly.
                        Some(rhs) => {
                            format!("{{{}}} = {}", labels.join(", "), rename_words(rhs, &new))
                        }
                        None => {
                            let text = text(entry.labels.first().map(String::as_str), at);
                            rename_line(source, &new, text)
                        }
                    };
                    let unseen = seen.and_then(|_| late::unseen_line(&line));
                    let line = unseen.unwrap_or(line);
                    Op::Define(Entry { labels, line })
                }
                Op::Set {
                    label,
                    to: setting,
                    ordered,
                    replaced_angles,
                } => Op::Set {
                    label: name(label),
                    to: *setting,
                    ordered: *ordered,
                    replaced_angles: replaced_angles.clone(),
                },
                Op::Freeze { label, x, y } => Op::Freeze {
                    label: name(label),
                    x: *x,
                    y: *y,
                },
                Op::MovePoints(points) => Op::MovePoints(
                    points
                        .iter()
                        .map(|(label, x, y)| (name(label), *x, *y))
                        .collect(),
                ),
                Op::TextProperties(line) => Op::TextProperties(rename_words(line, &new).into()),
                Op::SavedProperty(property) => {
                    let text = text(property.label(), at);
                    Op::SavedProperty(Box::new(property_renamed(property, &new, text)?))
                }
                Op::EquationStyle { label, form } => Op::EquationStyle {
                    label: name(label),
                    form: form.clone(),
                },
                Op::KeptLabels => Op::KeptLabels,
                Op::ResetInequalityHelpers(reset) => Op::ResetInequalityHelpers(*reset),
            });
        }
        let new = |name: &str| find(name).map(|label| label.to);
        let name = |label: &str| new(label).unwrap_or(label).to_owned();
        let mut hidden = Labels::default();
        for label in self.hidden.iter() {
            hidden.insert(name(label));
        }
        let mut conditions = BTreeMap::new();
        for (target, condition) in self.conditions.iter() {
            conditions.insert(
                name(target),
                VisibilityCondition {
                    source: rename_words(&condition.source, &new),
                    boolean: name(&condition.boolean),
                },
            );
        }
        // The new label was free: an output of the file that had it has no
        // label now.
        let taken: HashSet<&str> = labels.values().map(|label| label.to).collect();
        let origins = self.origins_with(|label| match labels.get(label) {
            Some(label) => Origin::Kept(label.to.to_owned()),
            None if taken.contains(label) => Origin::Freed(label.to_owned()),
            None => Origin::Kept(label.to_owned()),
        });
        Ok(Log {
            ops,
            hidden,
            origins,
            views: self.views.renamed(name),
            conditions: Arc::new(conditions),
            protocol: self.protocol.relabelled(name),
            removed: self.removed.iter().map(|l| name(l)).collect(),
            tools: self.tools.clone(),
            file_labels: self.file_labels,
            line_labels: self.line_labels.clone(),
            traces: Arc::new(
                self.traces
                    .iter()
                    .map(|(label, trace)| (name(label), trace.clone()))
                    .collect(),
            ),
        })
    }

    /// An object took one of `labels`, which an output of the file gave up
    /// while it is undefined (`AlgoRoots` frees the labels of lost roots).
    fn note_taken(&mut self, labels: &[String]) {
        // A file and a copy can both have very many objects.
        let labels: HashSet<&str> = labels.iter().map(String::as_str).collect();
        let freed = |origin: &Origin| match origin {
            Origin::Kept(label) => labels.contains(label.as_str()),
            _ => false,
        };
        if self.origins.values().any(freed) {
            self.origins = self.origins_with(|label| {
                if labels.contains(label) {
                    Origin::Freed(label.to_owned())
                } else {
                    Origin::Kept(label.to_owned())
                }
            });
        }
    }

    /// Whether a label of the file is lost, or another object has it.
    pub(crate) fn lost_file_label(&self, c: &Construction) -> bool {
        self.origins.values().any(|origin| match origin {
            Origin::Freed(_) => true,
            origin => origin.label().is_some_and(|label| c.id(label).is_none()),
        })
    }

    /// Outputs of the file got `labels` back.
    fn note_returned(&mut self, labels: &BTreeSet<&str>) {
        let back = |origin: &Origin| match origin {
            Origin::Freed(label) if labels.contains(label.as_str()) => Origin::Kept(label.clone()),
            _ => origin.clone(),
        };
        if self.origins.values().any(|origin| back(origin) != *origin) {
            let origins = self.origins.iter();
            self.origins = FileOrigins(Arc::new(
                origins.map(|(l, o)| (l.clone(), back(o))).collect(),
            ));
        }
    }

    fn note_removed(&mut self, labels: impl IntoIterator<Item = String>) {
        let labels: BTreeSet<String> = labels.into_iter().collect();
        self.origins = self.origins_without(&labels);
        self.removed.extend(labels);
    }

    pub(crate) fn origins_without(&self, gone: &BTreeSet<String>) -> FileOrigins {
        self.origins_with(|label| {
            if gone.contains(label) {
                Origin::Gone
            } else {
                Origin::Kept(label.to_owned())
            }
        })
    }

    /// The objects of the file after an edit that gives the object with the
    /// label the argument names the returned one.
    fn origins_with(&self, change: impl Fn(&str) -> Origin) -> FileOrigins {
        if self.origins.is_empty() {
            return self.origins.clone();
        }
        let next = |origin: &Origin| match (origin, origin.label().map(&change)) {
            (Origin::Freed(_), _) => origin.clone(),
            // The readers of a replaced object follow the one they read now.
            (Origin::Replaced(_), Some(Origin::Kept(label))) => Origin::Replaced(label),
            (_, Some(next)) => next,
            (_, None) => Origin::Gone,
        };
        let origins = self.origins.iter();
        FileOrigins(Arc::new(
            origins.map(|(l, o)| (l.clone(), next(o))).collect(),
        ))
    }

    /// The journal with `from` merged into `into` (`Construction.replace`
    /// with a labelled new object): the entry of `from` goes, the lines
    /// after it read `into`, and the entries of `into` and of what it reads
    /// that came later move before that place (`prepareReplace`). `None`
    /// when no single one-object entry defines `from`.
    pub(crate) fn merged(
        &self,
        from: &str,
        into: &str,
        ancestors: &BTreeSet<String>,
    ) -> Option<Log> {
        if self.line_labels.contains(from) || self.line_labels.contains(into) {
            return None;
        }
        let ops = self.ops.items();
        let defines = |op: &Op, label: &str| matches!(op, Op::Define(e) if e.labels.iter().any(|l| l == label));
        let mut made = (0..ops.len()).filter(|&i| defines(ops[i], from));
        let at = made.next()?;
        if made.next().is_some() || !matches!(ops[at], Op::Define(e) if e.labels.len() == 1) {
            return None;
        }
        let moved = |op: &Op| matches!(op, Op::Define(e) if e.labels.iter().any(|l| l == into || ancestors.contains(l)));
        let strip = |op: &Op, rename: bool| -> Option<Op> {
            Some(match op {
                Op::Set { label, .. }
                | Op::Freeze { label, .. }
                | Op::EquationStyle { label, .. }
                    if label == from =>
                {
                    return None;
                }
                Op::MovePoints(points) => {
                    Op::MovePoints(points.iter().filter(|(l, ..)| l != from).cloned().collect())
                }
                Op::Define(e) if rename => Op::Define(Entry {
                    labels: e.labels.clone(),
                    line: rename_line(&e.line, &renaming(from, into), false),
                }),
                Op::TextProperties(line) if rename => {
                    Op::TextProperties(rename_words(line, &renaming(from, into)).into())
                }
                other => (*other).clone(),
            })
        };
        let mut chain = Chain::default();
        let before = ops[..at].iter().map(|op| strip(op, false));
        let lifted = ops[at + 1..]
            .iter()
            .filter(|op| moved(op))
            .map(|op| strip(op, false));
        let after = ops[at + 1..]
            .iter()
            .filter(|op| !moved(op))
            .map(|op| strip(op, true));
        for op in before.chain(lifted).chain(after).flatten() {
            chain.push(op);
        }
        let mut log = self.clone();
        log.ops = chain;
        log.hidden.remove(from);
        log.origins = self.origins_with(|label| {
            if label == from {
                Origin::Replaced(into.to_owned())
            } else {
                Origin::Kept(label.to_owned())
            }
        });
        Some(log)
    }

    /// The journal position of the active definition of `label`, with every
    /// label that entry made: the position a rebuild has to place at what
    /// that entry froze, before the operations that follow it.
    pub(crate) fn define_entry(&self, label: &str) -> Option<(usize, &[String])> {
        if self.line_labels.contains(label) {
            return None;
        }
        let ops = self.ops.items();
        let at = ops
            .iter()
            .rposition(|op| matches!(op, Op::Define(e) if e.labels.iter().any(|l| l == label)))?;
        match &ops[at] {
            Op::Define(e) => Some((at, &e.labels[..])),
            _ => None,
        }
    }

    /// Undo reloads the resolved function headings and the current data
    /// cells of DataFunction as list literals.
    pub(crate) fn with_saved_functions(&self, c: &Construction) -> Option<Log> {
        use geo_kernel::algo::calculus::CalculusDef;
        let mut remaining = 8_192;
        let mut lines = std::collections::BTreeMap::new();
        for entry in self.entries() {
            let [label] = entry.labels.as_slice() else {
                continue;
            };
            let Some(id) = c.id(label) else { continue };
            if c.kind(id) == Kind::Function && matches!(c.def(id), Def::Expr(_)) {
                let body = split_comment(&entry.line).0;
                if let Some((head, rhs)) = body.split_once('=') {
                    if let Some(resolved) = geo_kernel::expr::saved_function_replay(
                        c,
                        id,
                        head.trim().trim_end_matches(':').trim_end(),
                        rhs.trim(),
                    ) {
                        lines.insert(label.clone(), resolved);
                    }
                }
                continue;
            }
            if !matches!(c.def(id), Def::Calculus(CalculusDef::Data { .. })) {
                continue;
            }
            if !c.inputs(id).any(|input| !is_internal(c, input)) {
                continue;
            }
            let mut cells = 0;
            for input in c.inputs(id) {
                cells += c.elements(input).map_or(0, |list| list.len());
                if cells > remaining || cells > 2_048 {
                    break;
                }
            }
            if cells > remaining || cells > 2_048 {
                continue;
            }
            let Some(points) = c.data_function_points(id) else {
                continue;
            };
            remaining -= cells;
            let [keys, values] = points.map(|cells| {
                cells
                    .into_iter()
                    .map(|value| {
                        if value.is_nan() {
                            "?".to_owned()
                        } else if value == f64::INFINITY {
                            "∞".to_owned()
                        } else if value == f64::NEG_INFINITY {
                            "-∞".to_owned()
                        } else {
                            value.to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            });
            lines.insert(
                label.clone(),
                format!("{label} = DataFunction({{{keys}}}, {{{values}}})"),
            );
        }
        (!lines.is_empty())
            .then(|| self.repositioned(lines))
            .flatten()
    }

    /// Pinning changes only single-output definitions in place. The caller
    /// replays once and verifies the outputs, instead of rebuilding a prefix
    /// for each stroke (which would also charge every hidden matrix again).
    pub(crate) fn repositioned(
        &self,
        mut lines: std::collections::BTreeMap<String, String>,
    ) -> Option<Log> {
        let mut next = self.clone();
        next.ops = self.ops.prefix(0);
        let ops = self.ops.items();
        let mut replacements = std::collections::BTreeMap::new();
        // Like define_entry, take the last definition of each label.
        for (index, &op) in ops.iter().enumerate().rev() {
            if let Op::Define(entry) = op {
                for label in &entry.labels {
                    if let Some(line) = lines.remove(label) {
                        if entry.labels.len() != 1 {
                            return None;
                        }
                        replacements.insert(
                            index,
                            Op::Define(Entry {
                                labels: entry.labels.clone(),
                                line: mark_inline_arguments(line),
                            }),
                        );
                    }
                }
            }
            if lines.is_empty() {
                break;
            }
        }
        for (index, op) in ops.into_iter().enumerate() {
            next.ops
                .push(replacements.remove(&index).unwrap_or_else(|| op.clone()));
        }
        lines.is_empty().then_some(next)
    }

    /// The journal with `line`, a new definition of `label`, in the place of
    /// the entry that made it, as `Construction.replace` builds the whole
    /// construction again with the new definition. The other objects of that
    /// entry go, with the lines that read them; the moves of the object that
    /// followed the entry go with the old definition. `None` when no single
    /// entry defines `label`, or `line` cannot run in its place (it reads an
    /// object made after it) or does not make `label` there.
    pub(crate) fn replaced(&self, label: &str, line: &str) -> Option<Log> {
        // At that place the other spelling of the name makes another object.
        let own = brace_twin(label).and_then(|twin| line.strip_prefix(&*twin));
        let line = &own.map_or_else(|| line.to_owned(), |rest| format!("{label}{rest}"));
        // At that place such a name can be another object.
        if self.line_labels.contains(label) || self.line_labels.named_in(line) {
            return None;
        }
        let ops = self.ops.items();
        let defines = |op: &Op| matches!(op, Op::Define(e) if e.labels.iter().any(|l| l == label));
        // A cell keeps the place where it was made: its first entry, or the
        // line that made it empty by reading it, also in a range; later edits
        // of it go.
        let address = geo_kernel::spreadsheet::Address::parse(label);
        let address = address.filter(|address| address.label() == label);
        let cell = address.is_some();
        let reads = |line: &str| {
            names_word(line, label) || address.is_some_and(|cell| names_range_of(line, cell))
        };
        let made = ops.iter().position(|op| defines(op));
        let at = match made {
            Some(at) => at,
            None if cell => ops
                .iter()
                .position(|op| matches!(op, Op::Define(e) if reads(&e.line)))?,
            None => return None,
        };
        // The later lines that define the object alone go with its old
        // definition (`Construction.replace` reads each object once, and
        // what the new line reads has to be there already), and so does the
        // value of an equation. Another entry with more outputs keeps the
        // object from moving.
        let edit = |op: &Op| matches!(op, Op::Define(e) if e.labels.len() == 1);
        if ops[at + 1..].iter().any(|op| defines(op) && !edit(op)) {
            return None;
        }
        let empty = Entry {
            labels: Vec::new(),
            line: String::new(),
        };
        let old = match (made, &ops[at]) {
            (Some(_), Op::Define(old)) => old,
            (None, _) => &empty,
            _ => return None,
        };
        // The labels `line` makes where the entry was.
        let mut probe = self.clone();
        probe.ops = self.ops.prefix(at);
        probe.removed.clear();
        let (mut c, _) = probe.rebuild().ok()?;
        let before = c.len();
        // The line of a command that waits has all names in quotes.
        let first = c.with_unseen_names(true, |c| exec_definition(c, line));
        let first = first.ok()?;
        let labels: Vec<String> = definition_outputs(&c, before, first, line)
            .map(|id| c.label(id).to_owned())
            .collect();
        if !labels.iter().any(|l| l == label) {
            return None;
        }
        let new_vector = self.gives_start(label, at) && {
            // The definitions can be compared: both read the objects before.
            let (mut before, _) = probe.rebuild().ok()?;
            let made = exec_definition(&mut before, &old.line).ok();
            let was = made.and(before.id(label)).map(|id| before.def(id));
            let free = |def: Def| matches!(def, Def::Vector(VectorDef::Free { .. }));
            let now = c.id(label).map(|id| c.def(id));
            was != now && !(was.is_some_and(free) && now.is_some_and(free))
        };
        // The form of an equation goes with the last equation.
        let formless = c
            .id(label)
            .is_some_and(|id| c.set_equation_form(id, EquationForm::User).is_err());
        let gone: Vec<String> = old
            .labels
            .iter()
            .filter(|l| !labels.contains(l))
            .cloned()
            .collect();
        let mut next = self.clone();
        next.ops = self.ops.prefix(at);
        next.ops.push(Op::Define(Entry {
            labels,
            line: mark_inline_arguments(line.to_owned()),
        }));
        let rest = if made.is_some() { at + 1 } else { at };
        for &op in &ops[rest..] {
            match op {
                op if edit(op) && defines(op) => {}
                Op::Set { label: moved, .. } if moved == label => {}
                Op::EquationStyle { label: owner, .. } if formless && owner == label => {}
                Op::SavedProperty(property)
                    if formless
                        && matches!(property.as_ref(),
                            Property::EquationForm { label: owner, .. } if owner == label) => {}
                Op::SavedProperty(property)
                    if reorder::goes_with_definition(property)
                        && property.label() == Some(label) => {}
                // A new vector has the start point of its command only
                // (`Construction.copyStyleForRedefine`).
                Op::SavedProperty(property)
                    if new_vector
                        && matches!(property.as_ref(),
                            Property::Appearance { label: owner, .. } if owner == label) =>
                {
                    let mut property = property.clone();
                    if let Property::Appearance { style, .. } = &mut *property {
                        geo_kernel::kernel::vector_starts::without_start_point(style);
                    }
                    next.ops.push(Op::SavedProperty(property));
                }
                Op::SavedProperty(property) if matches!(**property, Property::Update { .. }) => {
                    let mut property = property.clone();
                    if let Property::Update { drawn, .. } = &mut *property {
                        drawn.retain(|(owner, _)| owner != label);
                    }
                    next.ops.push(Op::SavedProperty(property));
                }
                Op::MovePoints(points) => {
                    let points: Vec<_> = points.iter().filter(|p| p.0 != label).cloned().collect();
                    if !points.is_empty() {
                        next.ops.push(Op::MovePoints(points));
                    }
                }
                op => next.ops.push(op.clone()),
            }
        }
        next.note_removed(gone);
        Some(next)
    }

    /// Whether an entry after `at` gives the vector `label` a start point.
    fn gives_start(&self, label: &str, at: usize) -> bool {
        self.ops.items()[at + 1..].iter().any(|op| {
            matches!(op, Op::SavedProperty(property) if matches!(property.as_ref(),
                Property::Appearance { label: owner, style } if owner == label
                    && geo_kernel::kernel::vector_starts::has_start_point(style)))
        })
    }

    /// The journal with the points that the command of `label` got after its
    /// line named by that line, and without their slot lines: what
    /// `Construction.replace` of the reference takes away as one algorithm.
    /// `labels` are those of its points now. `None` when `label` is no point
    /// of a command that removes its points.
    pub(crate) fn gathered(&self, label: &str, labels: Vec<String>) -> Option<Log> {
        let ops = self.ops.items();
        let (mut name, mut end) = (label, ops.len());
        let at = loop {
            let defines =
                |op: &&Op| matches!(op, Op::Define(e) if e.labels.iter().any(|l| l == name));
            let at = ops[..end].iter().rposition(defines)?;
            let Op::Define(entry) = ops[at] else {
                return None;
            };
            match boundary_slot_owner(entry.rhs()) {
                Some(owner) => (name, end) = (owner, at),
                None if BoundaryOutputs::is_command(entry.rhs()) => break at,
                None => return None,
            }
        };
        let (slots, _) = self.slot_lines(at);
        let mut next = self.clone();
        next.ops = self.ops.prefix(at);
        for (index, &op) in ops.iter().enumerate().skip(at) {
            match op {
                Op::Define(entry) if index == at => next.ops.push(Op::Define(Entry {
                    labels: labels.clone(),
                    line: entry.line.clone(),
                })),
                _ if slots.contains(&index) => {}
                _ => next.ops.push(op.clone()),
            }
        }
        Some(next)
    }

    /// The slot lines of the points that the command at `at` got after its
    /// line, and all names its points had.
    fn slot_lines(&self, at: usize) -> (BTreeSet<usize>, BTreeSet<String>) {
        let mut lines = BTreeSet::new();
        let mut names = BTreeSet::new();
        for (index, op) in self.ops.items().into_iter().enumerate().skip(at) {
            let Op::Define(entry) = op else { continue };
            let slot = entry
                .line
                .split_once('=')
                .map_or(&*entry.line, |(_, rhs)| rhs);
            let owner = boundary_slot_owner(slot.trim());
            if index == at || owner.is_some_and(|owner| names.contains(owner)) {
                names.extend(entry.labels.iter().cloned());
                lines.extend((index != at).then_some(index));
            }
        }
        (lines, names)
    }

    /// The lines of a file end here: a replay of them removes no point
    /// ([`Op::KeptLabels`]), as the read did not before its end.
    pub(crate) fn keep_file_labels(&mut self, groups: &BoundaryOutputs, c: &Construction) {
        if groups.frees_labels(c) {
            self.ops.push(Op::KeptLabels);
        }
    }

    /// Takes the command away whose first point is `first`, and none of whose
    /// points has a label: a read does not make it.
    pub(crate) fn forget_command(&mut self, c: &Construction, first: Id) {
        let ops = self.ops.items();
        let owned = |label: &String| growth_owner(c, label) == Some(first);
        let Some(at) = ops.iter().rposition(|op| {
            matches!(op, Op::Define(e)
                if BoundaryOutputs::is_command(e.rhs()) && e.labels.iter().any(owned))
        }) else {
            return;
        };
        let (mut lines, names) = self.slot_lines(at);
        lines.insert(at);
        let mut index = 0;
        self.ops.retain(|_| {
            index += 1;
            !lines.contains(&(index - 1))
        });
        self.note_removed(names);
    }

    /// Moves a command and its readers past the definitions of new inputs.
    /// The reordered journal is still probed and replayed before installation.
    pub(crate) fn replaced_after_inputs(
        &self,
        label: &str,
        line: &str,
        inputs: &[&str],
    ) -> Option<Log> {
        if self.line_labels.contains(label) {
            return None;
        }
        let ops = self.ops.items();
        let at = ops.iter().position(
            |op| matches!(op, Op::Define(entry) if entry.labels.iter().any(|name| name == label)),
        )?;
        let last = ops.iter().rposition(|op| {
            matches!(op, Op::Define(entry) if entry.labels.iter().any(|name| inputs.contains(&name.as_str())))
        })?;
        if last <= at {
            return None;
        }
        let mut names = BTreeSet::new();
        let mut moved = Vec::new();
        let mut next = self.clone();
        next.ops = self.ops.prefix(at);
        for (index, &op) in ops.iter().enumerate().take(last + 1).skip(at) {
            let reads_moved = |text| names.iter().any(|name: &&str| names_word(text, name));
            let move_op = match op {
                Op::Define(entry) => index == at || reads_moved(&entry.line),
                Op::Set { label, .. }
                | Op::Freeze { label, .. }
                | Op::EquationStyle { label, .. } => names.contains(label.as_str()),
                Op::MovePoints(points) => points
                    .iter()
                    .any(|(label, ..)| names.contains(label.as_str())),
                Op::SavedProperty(property)
                    if Self::flags_any(property, |label| names.contains(label)) =>
                {
                    next.ops.push(op.clone());
                    true
                }
                Op::SavedProperty(property) => {
                    property.label().is_some_and(|label| names.contains(label))
                }
                Op::TextProperties(text) => reads_moved(text),
                Op::KeptLabels | Op::ResetInequalityHelpers(_) => return None,
            };
            if move_op {
                if let Op::Define(entry) = op {
                    if entry
                        .labels
                        .iter()
                        .any(|name| inputs.contains(&name.as_str()))
                    {
                        return None;
                    }
                    names.extend(entry.labels.iter().map(String::as_str));
                }
                moved.push(op);
            } else {
                next.ops.push(op.clone());
            }
        }
        for op in moved.into_iter().chain(ops[last + 1..].iter().copied()) {
            next.ops.push(op.clone());
        }
        next.replaced(label, line)
    }

    /// The journal after the reference refused a number or a boolean for the
    /// root point `label` and restored the construction it had put in
    /// another order (`Workbench::root_detached_by_refusal`): `label` is a
    /// free point without a value, and the line of its command follows it
    /// without that name. `first` is the default name of the first point of
    /// a line that named `label` alone.
    ///
    /// Desktop 112919f, measured: the command stays behind the point, and
    /// `a0="A" a1="" a2="C"` is saved as `a0="A" a1="" a2=""`. The command
    /// keeps a point for each slot (`AlgoRootsPolynomial.setLabels` makes at
    /// least as many points as labels, `AlgoElement.getCmdOutputXML` writes
    /// every output), so the line is the one a file has for it and is read
    /// as such: its last slots are vacant points. A first slot that the
    /// file left empty has a named point afterwards, without a value.
    ///
    /// The free point is written as the reader of a file writes one
    /// (`$point(0, 0)` and `Property::UndefinedValue`): `$point(?, ?)` is a
    /// coordinate expression and no independent point.
    ///
    /// `None` outside what was measured: the journal is not that of a file,
    /// `label` is not the last name of the one line of its command, another
    /// named point follows an empty slot, or a point of the command has a
    /// line of its own.
    pub(crate) fn with_root_detached(&self, label: &str, first: &str) -> Option<Log> {
        if !self.file_labels.file || self.line_labels.contains(label) {
            return None;
        }
        let ops = self.ops.items();
        let defines = |op: &Op| matches!(op, Op::Define(e) if e.labels.iter().any(|l| l == label));
        let at = ops.iter().position(|op| defines(op))?;
        let Op::Define(old) = ops[at] else {
            return None;
        };
        let (head, call) = old.line.split_once('=')?;
        let listed = head.trim().strip_prefix('{')?.strip_suffix('}')?;
        let mut slots: Vec<&str> = listed.split(',').map(str::trim).collect();
        let last = slots.iter().rposition(|slot| !slot.is_empty())?;
        if slots[last] != label {
            return None;
        }
        slots[last] = "";
        let named = slots.iter().take_while(|slot| !slot.is_empty()).count();
        if slots[named..].iter().any(|slot| !slot.is_empty()) {
            return None;
        }
        if named == 0 {
            slots[0] = first;
        }
        let grown = |op: &Op| match op {
            Op::Define(e) => boundary_slot_owner(e.rhs())
                .is_some_and(|owner| old.labels.iter().any(|l| l == owner)),
            _ => false,
        };
        if ops[at + 1..].iter().any(|op| defines(op) || grown(op)) {
            return None;
        }
        let mut labels: Vec<String> = old
            .labels
            .iter()
            .filter(|l| l.as_str() != label)
            .cloned()
            .collect();
        if named == 0 {
            labels.insert(0, first.to_owned());
        }
        let mut next = self.clone();
        next.ops = self.ops.prefix(at);
        next.ops.push(Op::Define(Entry {
            labels: vec![label.to_owned()],
            line: format!("{label} = $point(0, 0)"),
        }));
        next.ops
            .push(Op::SavedProperty(Box::new(Property::UndefinedValue {
                label: label.to_owned(),
            })));
        next.ops.push(Op::Define(Entry {
            labels,
            line: format!("{{{}}} ={call}", slots.join(", ")),
        }));
        for &op in &ops[at + 1..] {
            next.ops.push(op.clone());
        }
        Some(next)
    }

    /// The journal after the reference refused a number or a boolean for the
    /// root point `label`, which has its root, and restored the construction
    /// it had put in another order (`Workbench::root_copied_by_refusal`): a
    /// free point `copy` at `(x, y)` stands right before the line of the
    /// command, and nothing else changes.
    ///
    /// Desktop 112919f, measured: the command keeps `label` among its
    /// outputs and every reader of `label` reads the output. The restored
    /// XML has a free element of `label` before the command, which
    /// `GeoElement.setLabel` renames when the command names its point, so
    /// the entry is written under the name it ends with.
    ///
    /// `None` outside what was measured: the journal is not that of a file,
    /// the line that makes `label` is no list of slots or is not its only
    /// line, `copy` is a name of the journal already, or a coordinate is not
    /// finite.
    pub(crate) fn with_root_copied(&self, label: &str, copy: &str, x: f64, y: f64) -> Option<Log> {
        if !self.file_labels.file
            || self.line_labels.contains(label)
            || self.line_labels.contains(copy)
            || !x.is_finite()
            || !y.is_finite()
        {
            return None;
        }
        let ops = self.ops.items();
        let defines =
            |op: &Op, name: &str| matches!(op, Op::Define(e) if e.labels.iter().any(|l| l == name));
        if ops.iter().any(|op| defines(op, copy)) {
            return None;
        }
        let at = ops.iter().position(|op| defines(op, label))?;
        let Op::Define(old) = ops[at] else {
            return None;
        };
        let (head, _) = old.line.split_once('=')?;
        head.trim().strip_prefix('{')?.strip_suffix('}')?;
        if ops[at + 1..].iter().any(|op| defines(op, label)) {
            return None;
        }
        let mut next = self.clone();
        next.ops = self.ops.prefix(at);
        // A free point with a value, as a typed one is written
        // (`Workbench::unread_root_redefinition`).
        next.ops.push(Op::Define(Entry {
            labels: vec![copy.to_owned()],
            line: format!("{copy} = $point({x}, {y})"),
        }));
        for &op in &ops[at..] {
            next.ops.push(op.clone());
        }
        Some(next)
    }

    /// Replays the journal on a fresh construction. Every line must create
    /// the labels it created before; a line that fails is dropped only when
    /// it uses an object that was removed (or dropped itself), otherwise the
    /// whole rebuild fails and the caller keeps its previous state. The
    /// start points a deleted locus froze (`Op::Freeze`) are installed
    /// where their entries are, before the operations that follow them.
    /// The caller releases the outputs that the construction still holds.
    pub fn rebuild(&self) -> Result<(Construction, Log), String> {
        self.rebuild_with_text_anchors(None)
    }

    /// When a placed text loses its anchor, keep the last location.
    pub(crate) fn rebuild_with_text_anchors(
        &self,
        previous: Option<&Construction>,
    ) -> Result<(Construction, Log), String> {
        let (mut c, mut kept) = self.replayed(previous)?;
        kept.settle_replayed_labels(&mut c);
        kept.prune_image_assets(&mut c);
        Ok((c, kept))
    }

    /// [`Self::rebuild_with_text_anchors`] before the lines take the labels
    /// that outputs got in the replay.
    fn replayed(&self, previous: Option<&Construction>) -> Result<(Construction, Log), String> {
        let replayed = self.replayed_with(previous, false, None, &mut 0);
        if replayed.is_ok() || previous.is_none() || self.removed.is_empty() {
            return replayed;
        }
        // An earlier end of a slider can have let a line make more outputs
        // than the last one does (the vertices of a polygon).
        self.replayed_with(previous, true, None, &mut 0)
            .or(replayed)
    }

    /// [`Self::replayed`]; `open` is for [`slider::outliving`], and `at` ends
    /// at the operation that failed.
    fn replayed_with(
        &self,
        previous: Option<&Construction>,
        open: bool,
        folds: Option<&folds::Read<'_>>,
        at: &mut usize,
    ) -> Result<(Construction, Log), String> {
        // A live rebuild starts with the application's random stream, just
        // as a reload from the construction XML does.
        let mut c = previous.map_or_else(Construction::new, Construction::empty_with_same_random);
        c.set_tools(self.tools.clone());
        c.hold_outputs();
        self.file_labels.apply(&mut c);
        let mut kept = Log {
            tools: self.tools.clone(),
            file_labels: self.file_labels,
            ..Log::default()
        };
        let mut gone = self.removed.clone();
        // The journal gives every label a slot takes; the freed labels
        // follow the edits again. A deletion leaves freeing to the next
        // live update, as the reference frees an output only when its
        // command updates: the replay frees a label only for a line that
        // takes it, which the live session freed first.
        let deleting = !gone.is_empty();
        let defer_until = if deleting {
            usize::MAX
        } else {
            self.ops
                .items()
                .iter()
                .rposition(|op| matches!(op, Op::KeptLabels))
                .unwrap_or(0)
        };
        let mut groups = BoundaryOutputs::default();
        // While nothing is dropped or merged, `kept` is the first `same`
        // ops of the journal and shares their storage (see `shared.rs`).
        let ops = self.ops.items();
        let mut same = Some(0);
        let diverge = |kept: &mut Log, same: &mut Option<usize>| {
            if let Some(n) = same.take() {
                kept.ops = self.ops.prefix(n);
            }
        };
        for (i, op) in ops.iter().enumerate() {
            *at = i;
            let deferring = i < defer_until;
            groups.set_deferred(deferring);
            let outliving = slider::outliving(op, &gone, previous, open);
            if outliving.is_some() {
                diverge(&mut kept, &mut same);
            }
            let op = outliving.as_ref().unwrap_or(op);
            match op {
                Op::KeptLabels => match &mut same {
                    Some(n) => *n = i + 1,
                    None => kept.ops.push(Op::KeptLabels),
                },
                Op::ResetInequalityHelpers(reset) => {
                    // Normalize accepted legacy markers too, since a deletion
                    // may change the work their original full reset would do.
                    if *reset == HelperReset::All {
                        diverge(&mut kept, &mut same);
                    }
                    if !c.refresh_inequality_vertex_helpers() {
                        diverge(&mut kept, &mut same);
                        continue;
                    }
                    match &mut same {
                        Some(n) => *n = i + 1,
                        None => kept
                            .ops
                            .push(Op::ResetInequalityHelpers(HelperReset::Changed)),
                    }
                }
                Op::Define(e) => {
                    if deferring {
                        for label in &e.labels {
                            free_label_for(&mut c, label);
                        }
                    }
                    if let Some((label, value)) = previous
                        .filter(|_| deleting)
                        .and_then(|before| slider::polygon_count(e, &c, before, &gone))
                    {
                        let id = c.id(label).expect("a replayed slider");
                        c.set_number(id, value)
                            .map_err(|e| format!("`{label}`: {e}"))?;
                        groups.release_after(&mut c, std::iter::once(id));
                        diverge(&mut kept, &mut same);
                        kept.record_style(label, Setting::Number(value));
                    }
                    let rebound = folds.and_then(|read| read.reader(&c, e));
                    if rebound.is_some() {
                        diverge(&mut kept, &mut same);
                    }
                    let e = rebound.as_ref().unwrap_or(e);
                    let before = c.len();
                    let checkpoint = c.checkpoint();
                    let mut replayed = e.replay(&mut c);
                    // A line that read a removed object now reads its name
                    // otherwise (`b = t + 1` as a function of `t`): it goes
                    // with the object, as its dependent does in the reference.
                    let mut stated = None;
                    if replayed.is_ok()
                        && c.len() > before
                        && reads_removed_object(e, &gone, previous, &c)
                    {
                        if c.rollback(checkpoint).is_ok() {
                            replayed = Err("reads a removed object".into());
                        }
                    } else if let Ok(first) = &mut replayed {
                        let again = late::replay_labels(&mut c, e, checkpoint, before, *first)?;
                        if let Some((entry, id)) = again {
                            *first = id;
                            stated = Some(entry);
                        }
                    }
                    if stated.is_some() {
                        diverge(&mut kept, &mut same);
                    }
                    let typed = e;
                    let e = stated.as_ref().unwrap_or(e);
                    match replayed {
                        Ok(first) => {
                            let made: Vec<&str> = definition_outputs(&c, before, first, &e.line)
                                .map(|id| c.label(id))
                                .collect();
                            if made != e.labels {
                                if !made_with_constants(&c, before, &made, &e.labels) {
                                    return Err(format!(
                                        "`{}` created {made:?} instead of {:?}",
                                        e.line, e.labels
                                    ));
                                }
                                diverge(&mut kept, &mut same);
                            }
                            if let Some(id) = first {
                                groups.record(&c, &e.line, id, c.len() - before);
                                if id.index() < before {
                                    groups.release_after(&mut c, std::iter::once(id));
                                }
                            }
                            if geo_kernel::spreadsheet::is_fill_line(&e.line) {
                                diverge(&mut kept, &mut same);
                                kept.record_legacy_fill(&c, first, &e.line);
                                continue;
                            }
                            // What `record` would make of it is `e` itself.
                            match &mut same {
                                Some(n) => *n = i + 1,
                                None => kept.record_definition(&c, before, first, &e.line),
                            }
                            if stated.is_some() {
                                kept.keep_cell_input(&mut c, typed)?;
                            }
                        }
                        Err(err) => {
                            let lost = outliving.is_some() || uses_removed_object(e, &gone);
                            if c.len() != before || !lost {
                                return Err(format!("`{}`: {err}", e.line));
                            }
                            gone.extend(
                                e.labels
                                    .iter()
                                    .filter(|label| c.id(label).is_none())
                                    .cloned(),
                            );
                            diverge(&mut kept, &mut same);
                        }
                    }
                }
                Op::Set {
                    label,
                    to,
                    ordered,
                    replaced_angles,
                } => {
                    let Some(id) = c.id(label) else {
                        if gone.contains(label) {
                            diverge(&mut kept, &mut same);
                            continue;
                        }
                        return Err(format!("`{label}` is missing"));
                    };
                    let result = match *to {
                        Setting::Point(x, y) => c.move_point(id, x, y),
                        Setting::Number(v) => c.set_number(id, v),
                        Setting::Boolean(v) => c.set_boolean(id, v),
                        Setting::AngleStyle(style) => c.set_angle_style(id, style),
                        Setting::CoordStyle(mode) => c.set_coordinate_style(id, mode),
                        Setting::Symbolic(on) => c.set_symbolic_mode(id, on),
                        Setting::Coefficients { ref values, conic } => {
                            set_coefficients(&mut c, id, values, conic)
                        }
                        Setting::ImageCorners(corners) => c.set_image_corners(id, corners),
                    };
                    result.map_err(|e| format!("`{label}`: {e}"))?;
                    groups.release_after(&mut c, std::iter::once(id));
                    // A set right after a set of the same object is merged
                    // into it by `record_set` (after a `remove` they can
                    // meet): the journal and `kept` part there.
                    let keep_order = *ordered || c.last_update_requires_replay();
                    let angles = Self::replay_angles(&c, *ordered, replaced_angles);
                    let merges =
                        i > 0 && Self::sets_coalesce(Some(ops[i - 1]), label, keep_order, angles);
                    match same {
                        Some(n)
                            if n == i
                                && !merges
                                && keep_order == *ordered
                                && angles == replaced_angles.as_ref() =>
                        {
                            same = Some(i + 1)
                        }
                        _ => {
                            diverge(&mut kept, &mut same);
                            kept.push_set_with_angles(label, *to, keep_order, angles);
                        }
                    }
                }
                Op::MovePoints(points) => {
                    let positions = replay_move_points(&mut c, points, Some(&gone))?;
                    groups.release_after(&mut c, positions.iter().map(|&(id, _, _)| id));
                    match &mut same {
                        Some(n) if positions.len() == points.len() => *n = i + 1,
                        _ => {
                            diverge(&mut kept, &mut same);
                            kept.record_move_points(&c, &positions);
                        }
                    }
                }
                Op::TextProperties(line) => {
                    let replayed = replay_text_properties(&mut c, line, &gone, previous)?;
                    if matches!(replayed, Some(Cow::Borrowed(_))) {
                        if let Some(n) = &mut same {
                            *n = i + 1;
                            continue;
                        }
                    }
                    diverge(&mut kept, &mut same);
                    if let Some(line) = replayed {
                        kept.ops.push(Op::TextProperties(line.into()));
                    }
                }
                Op::SavedProperty(property) if **property == Property::ResetTransformOutputs => {
                    property.apply(&mut c)?;
                    match &mut same {
                        Some(n) => *n = i + 1,
                        None => kept.ops.push((*op).clone()),
                    }
                }
                Op::SavedProperty(property)
                    if Self::flags_any(property, |label| c.id(label).is_none()) =>
                {
                    // Not all of the objects are left.
                    diverge(&mut kept, &mut same);
                    if let Property::Auxiliary { labels } = property.as_ref() {
                        kept.make_auxiliary(&mut c, labels.clone());
                    }
                }
                Op::SavedProperty(property) => {
                    if property.label().is_none_or(|label| !gone.contains(label))
                        && property.apply(&mut c).is_ok()
                    {
                        match &mut same {
                            Some(n) => *n = i + 1,
                            None => kept.ops.push((*op).clone()),
                        }
                    } else {
                        diverge(&mut kept, &mut same);
                        if property.label().is_none_or(|label| !gone.contains(label)) {
                            if let Some(property) = property.as_ref().clone().restore(&mut c).0 {
                                kept.ops.push(Op::SavedProperty(Box::new(property)));
                            }
                        }
                    }
                }
                Op::EquationStyle { label, form } => {
                    if gone.contains(label) && c.id(label).is_none() {
                        diverge(&mut kept, &mut same);
                        continue;
                    }
                    EquationStyle {
                        label,
                        form: form.clone(),
                    }
                    .apply(&mut c)?;
                    match &mut same {
                        Some(n) => *n = i + 1,
                        None => kept.ops.push((*op).clone()),
                    }
                }
                Op::Freeze { label, x, y } => {
                    if c.set_frozen_line_start(label, *x, *y) {
                        // What `keep_frozen_start` wrote is the entry itself.
                        match &mut same {
                            Some(n) => *n = i + 1,
                            None => kept.ops.push(Op::Freeze {
                                label: label.clone(),
                                x: *x,
                                y: *y,
                            }),
                        }
                    } else if c.id(label).is_some() || gone.contains(label) {
                        // The line was deleted, with everything that used
                        // it, or no longer takes a frozen start: the entry
                        // goes with it.
                        diverge(&mut kept, &mut same);
                    } else {
                        return Err(format!("`{label}` is missing"));
                    }
                }
            }
        }
        if let Some(n) = same {
            kept.ops = self.ops.prefix(n);
        }
        if let Some(previous) = previous.filter(|_| deleting) {
            kept.keep_sliders(&mut c, &gone, previous)?;
        }
        // An object that went with a removed one.
        gone.retain(|label| c.id(label).is_none());
        kept.origins = self.origins_without(&gone);
        if deleting && groups.frees_labels(&c) && !matches!(kept.ops.last(), Some(Op::KeptLabels)) {
            kept.ops.push(Op::KeptLabels);
        }
        kept.hidden = self.hidden.clone();
        kept.views = self.views.clone();
        kept.traces = self.traces.clone();
        // A replay keeps the look of the journal, whatever the commands it
        // runs asked for.
        c.take_look_requests();
        kept.protocol = self.protocol.clone();
        kept.protocol.arrange(&mut c);
        self.replay_conditions(&mut c, &mut kept);
        Ok((c, kept))
    }

    /// Gives the objects the look that the commands of the line just run
    /// asked for (`SlowPlot` hides its source graph, a cell is auxiliary);
    /// hidden helpers have no row.
    pub(crate) fn apply_look_requests(&mut self, c: &mut Construction) {
        let mut auxiliary = Vec::new();
        for (id, look) in c.take_look_requests() {
            let label = c.label(id).to_owned();
            if label.starts_with('\0') || c.id(&label) != Some(id) {
                continue;
            }
            match look {
                LookRequest::Hide => {
                    self.hidden.insert(label);
                }
                LookRequest::Auxiliary => auxiliary.push(label),
                LookRequest::New => self.forget_look(c, id),
            }
        }
        self.make_auxiliary(c, auxiliary);
    }

    /// `setAuxiliaryObject(true)` of these objects. One entry holds the names
    /// of all that are made auxiliary one after another.
    pub(crate) fn make_auxiliary(&mut self, c: &mut Construction, mut labels: Vec<String>) {
        let plain = |c: &Construction, label: &str| {
            c.id(label)
                .is_some_and(|id| c.appearance(id).auxiliary != Some(true))
        };
        labels.retain(|label| plain(c, label));
        if labels.is_empty() {
            return;
        }
        let property = Property::Auxiliary { labels };
        // The names are of objects.
        let _ = property.apply(c);
        self.record_auxiliary(property);
    }

    fn record_auxiliary(&mut self, property: Property) {
        let Property::Auxiliary { mut labels } = property else {
            return;
        };
        if let Some(Op::SavedProperty(last)) = self.ops.last() {
            if let Property::Auxiliary { labels: last } = last.as_ref() {
                labels.retain(|label| !last.contains(label));
                labels.splice(0..0, last.iter().cloned());
                self.ops.pop();
            }
        }
        self.ops
            .push(Op::SavedProperty(Box::new(Property::Auxiliary { labels })));
    }

    /// Takes the look of the deleted object whose place `id` has: it is
    /// shown as a new object of its kind is.
    pub(crate) fn forget_look(&mut self, c: &mut Construction, id: Id) {
        let label = c.label(id).to_owned();
        self.hidden.remove(&label);
        self.hide_undrawn(c, id);
        let style = Box::<Appearance>::default();
        if *c.appearance(id) != *style {
            let property = Property::Appearance {
                label: label.clone(),
                style,
            };
            if property.apply(c).is_ok() {
                self.record_saved_property(property);
            }
        }
        let style = c.default_drawing_style(id);
        if style != c.drawing_style(id) {
            c.set_drawing_style(id, style);
            self.record_saved_property(Property::DrawingStyle { label, style });
        }
    }

    /// A new number, angle or truth value without a slider or a checkbox is
    /// hidden, and so is a list of its own values.
    pub(crate) fn hide_undrawn(&mut self, c: &Construction, id: Id) {
        if c.is_undrawn_scalar_formula(id)
            || c.def(id).free_scalar().is_some() && !c.has_slider_track(id)
            || c.kind(id) == Kind::Boolean && c.control(id).is_none()
            || c.is_independent_list(id)
        {
            self.hidden.insert(c.label(id).to_owned());
        }
    }

    pub(crate) fn hide_new_booleans(&mut self, c: &Construction, from: usize) {
        for id in c.ids().skip(from).filter(|&id| {
            c.kind(id) == Kind::Boolean && c.control(id).is_none() && !is_internal(c, id)
        }) {
            self.hidden.insert(c.label(id).to_owned());
        }
    }

    /// A copy that shares no storage with `self`: what every clone was
    /// before the journal shared its storage. For the tests that compare
    /// the two.
    #[cfg(test)]
    pub(crate) fn deep_copy(&self) -> Log {
        let mut ops = Chain::default();
        for op in self.ops.items() {
            ops.push(op.clone());
        }
        let mut hidden = Labels::default();
        for l in &self.hidden {
            hidden.insert(l.clone());
        }
        Log {
            ops,
            hidden,
            views: self.views.clone(),
            conditions: self.conditions.clone(),
            protocol: self.protocol.clone(),
            removed: self.removed.clone(),
            traces: self.traces.clone(),
            tools: self.tools.clone(),
            file_labels: self.file_labels,
            origins: self.origins.clone(),
            line_labels: self.line_labels.clone(),
        }
    }

    /// `rebuild` as it was before the journal shared its storage: every
    /// kept line recorded anew. The oracle of the tests of `rebuild`.
    #[cfg(test)]
    pub(crate) fn rebuild_reference(
        &self,
        previous: &Construction,
    ) -> Result<(Construction, Log), String> {
        let mut c = previous.empty_with_same_random();
        c.set_tools(self.tools.clone());
        c.hold_outputs();
        self.file_labels.apply(&mut c);
        let mut kept = Log {
            tools: self.tools.clone(),
            file_labels: self.file_labels,
            ..Log::default()
        };
        let mut gone = self.removed.clone();
        // The journal gives every label a slot takes; the freed labels
        // follow the edits again. A deletion leaves freeing to the next
        // live update, as the reference frees an output only when its
        // command updates: the replay frees a label only for a line that
        // takes it, which the live session freed first.
        let deleting = !gone.is_empty();
        let defer_until = if deleting {
            usize::MAX
        } else {
            self.ops
                .items()
                .iter()
                .rposition(|op| matches!(op, Op::KeptLabels))
                .unwrap_or(0)
        };
        let mut groups = BoundaryOutputs::default();
        for (i, op) in self.ops.items().into_iter().enumerate() {
            let deferring = i < defer_until;
            groups.set_deferred(deferring);
            let outliving = slider::outliving(op, &gone, Some(previous), false);
            let op = outliving.as_ref().unwrap_or(op);
            match op {
                Op::KeptLabels => kept.ops.push(Op::KeptLabels),
                Op::ResetInequalityHelpers(_) => kept.reset_inequality_helpers(&mut c),
                Op::Define(e) => {
                    if deferring {
                        for label in &e.labels {
                            free_label_for(&mut c, label);
                        }
                    }
                    if let Some((label, value)) = slider::polygon_count(e, &c, previous, &gone) {
                        let id = c.id(label).expect("a replayed slider");
                        c.set_number(id, value)
                            .map_err(|e| format!("`{label}`: {e}"))?;
                        groups.release_after(&mut c, std::iter::once(id));
                        kept.record_style(label, Setting::Number(value));
                    }
                    let before = c.len();
                    let checkpoint = c.checkpoint();
                    let mut replayed = e.replay(&mut c);
                    // A line that read a removed object now reads its name
                    // otherwise (`b = t + 1` as a function of `t`): it goes
                    // with the object, as its dependent does in the reference.
                    let mut stated = None;
                    if replayed.is_ok()
                        && c.len() > before
                        && reads_removed_object(e, &gone, Some(previous), &c)
                    {
                        if c.rollback(checkpoint).is_ok() {
                            replayed = Err("reads a removed object".into());
                        }
                    } else if let Ok(first) = &mut replayed {
                        let again = late::replay_labels(&mut c, e, checkpoint, before, *first)?;
                        if let Some((entry, id)) = again {
                            *first = id;
                            stated = Some(entry);
                        }
                    }
                    let typed = e;
                    let e = stated.as_ref().unwrap_or(e);
                    match replayed {
                        Ok(first) => {
                            let made: Vec<&str> = definition_outputs(&c, before, first, &e.line)
                                .map(|id| c.label(id))
                                .collect();
                            if made != e.labels
                                && !made_with_constants(&c, before, &made, &e.labels)
                            {
                                return Err(format!(
                                    "`{}` created {made:?} instead of {:?}",
                                    e.line, e.labels
                                ));
                            }
                            if let Some(id) = first {
                                groups.record(&c, &e.line, id, c.len() - before);
                                if id.index() < before {
                                    groups.release_after(&mut c, std::iter::once(id));
                                }
                            }
                            kept.record_definition(&c, before, first, &e.line);
                            if stated.is_some() {
                                kept.keep_cell_input(&mut c, typed)?;
                            }
                        }
                        Err(err) => {
                            let lost = outliving.is_some() || uses_removed_object(e, &gone);
                            if c.len() != before || !lost {
                                return Err(format!("`{}`: {err}", e.line));
                            }
                            gone.extend(
                                e.labels
                                    .iter()
                                    .filter(|label| c.id(label).is_none())
                                    .cloned(),
                            );
                        }
                    }
                }
                Op::Set {
                    label,
                    to,
                    ordered,
                    replaced_angles,
                } => {
                    let Some(id) = c.id(label) else {
                        if gone.contains(label) {
                            continue;
                        }
                        return Err(format!("`{label}` is missing"));
                    };
                    let result = match *to {
                        Setting::Point(x, y) => c.move_point(id, x, y),
                        Setting::Number(v) => c.set_number(id, v),
                        Setting::Boolean(v) => c.set_boolean(id, v),
                        Setting::AngleStyle(style) => c.set_angle_style(id, style),
                        Setting::CoordStyle(mode) => c.set_coordinate_style(id, mode),
                        Setting::Symbolic(on) => c.set_symbolic_mode(id, on),
                        Setting::Coefficients { ref values, conic } => {
                            set_coefficients(&mut c, id, values, conic)
                        }
                        Setting::ImageCorners(corners) => c.set_image_corners(id, corners),
                    };
                    result.map_err(|e| format!("`{label}`: {e}"))?;
                    groups.release_after(&mut c, std::iter::once(id));
                    let angles = Self::replay_angles(&c, *ordered, replaced_angles);
                    kept.push_set_with_angles(
                        label,
                        *to,
                        *ordered || c.last_update_requires_replay(),
                        angles,
                    );
                }
                Op::MovePoints(points) => {
                    let positions = replay_move_points(&mut c, points, Some(&gone))?;
                    groups.release_after(&mut c, positions.iter().map(|&(id, _, _)| id));
                    kept.record_move_points(&c, &positions);
                }
                Op::TextProperties(line) => {
                    if let Some(line) = replay_text_properties(&mut c, line, &gone, Some(previous))?
                    {
                        kept.ops.push(Op::TextProperties(line.into()));
                    }
                }
                Op::SavedProperty(property) if **property == Property::ResetTransformOutputs => {
                    property.apply(&mut c)?;
                    kept.ops.push(op.clone());
                }
                Op::SavedProperty(property) => {
                    if property.label().is_none_or(|label| !gone.contains(label)) {
                        if let Some(property) = property.as_ref().clone().restore(&mut c).0 {
                            kept.ops.push(Op::SavedProperty(Box::new(property)));
                        }
                    }
                }
                Op::EquationStyle { label, form } => {
                    if !gone.contains(label) || c.id(label).is_some() {
                        EquationStyle {
                            label,
                            form: form.clone(),
                        }
                        .apply(&mut c)?;
                        kept.ops.push(op.clone());
                    }
                }
                Op::Freeze { label, x, y } => {
                    if c.set_frozen_line_start(label, *x, *y) {
                        kept.ops.push(Op::Freeze {
                            label: label.clone(),
                            x: *x,
                            y: *y,
                        });
                    } else if c.id(label).is_none() && !gone.contains(label) {
                        return Err(format!("`{label}` is missing"));
                    }
                }
            }
        }
        if deleting {
            kept.keep_sliders(&mut c, &gone, previous)?;
        }
        if deleting && groups.frees_labels(&c) && !matches!(kept.ops.last(), Some(Op::KeptLabels)) {
            kept.ops.push(Op::KeptLabels);
        }
        kept.hidden = self.hidden.clone();
        kept.views = self.views.clone();
        kept.protocol = self.protocol.clone();
        kept.protocol.arrange(&mut c);
        kept.traces = self.traces.clone();
        self.replay_conditions(&mut c, &mut kept);
        kept.settle_replayed_labels(&mut c);
        kept.prune_image_assets(&mut c);
        Ok((c, kept))
    }

    /// The number of entries (definitions and moves).
    pub(crate) fn len(&self) -> usize {
        self.ops.len()
    }

    /// `self` with its last definition line broken, so that replaying it
    /// fails inside `rebuild`: the line names a command that does not
    /// exist, or (`wrong_label`) makes another object than it did. The
    /// lines before it stay shared. For the tests of the replay's errors.
    #[cfg(test)]
    pub(crate) fn broken(&self, wrong_label: bool) -> Log {
        let items = self.ops.items();
        let Some(last) = items.iter().rposition(|op| matches!(op, Op::Define(_))) else {
            return self.clone();
        };
        let mut ops = self.ops.prefix(last);
        for (i, op) in items[last..].iter().enumerate() {
            let mut op = (*op).clone();
            if let (0, Op::Define(e)) = (i, &mut op) {
                e.line = if wrong_label {
                    "zzWrong = (0, 0)".to_owned()
                } else {
                    format!("{} = NoSuchCommand(1)", e.labels[0])
                };
            }
            ops.push(op);
        }
        Log {
            ops,
            hidden: self.hidden.clone(),
            views: self.views.clone(),
            conditions: self.conditions.clone(),
            protocol: self.protocol.clone(),
            removed: self.removed.clone(),
            traces: self.traces.clone(),
            tools: self.tools.clone(),
            file_labels: self.file_labels,
            origins: self.origins.clone(),
            line_labels: self.line_labels.clone(),
        }
    }

    /// The storage `logs` take together, in journal entries.
    #[cfg(test)]
    pub(crate) fn distinct_entries<'a>(logs: impl IntoIterator<Item = &'a Log>) -> usize {
        Chain::distinct_nodes(logs.into_iter().map(|l| &l.ops))
    }

    fn prune_image_assets(&mut self, c: &mut Construction) {
        let before = c.image_asset_count();
        c.prune_image_assets();
        if c.image_asset_count() != before {
            self.ops.retain(|op| match op {
                Op::SavedProperty(property) => match property.as_ref() {
                    Property::ImageAsset { name, .. } => c.has_image_asset(name),
                    _ => true,
                },
                _ => true,
            });
        }
    }

    fn record_asset(&mut self, asset: Option<Property>) {
        if let Some(asset) = asset {
            self.ops.push(Op::SavedProperty(Box::new(asset)));
        }
    }

    /// The journal with the tools of `tools`: undo does not bring back the
    /// tools of a state, and a call names its tool as it is called now.
    pub(crate) fn with_tools(mut self, tools: &Tools) -> Log {
        if Arc::ptr_eq(&self.tools, tools) {
            return self;
        }
        let old = std::mem::replace(&mut self.tools, tools.clone());
        // one map by uid, applied in one pass, so that renames do not chain
        let renames: Vec<(String, String)> = old
            .iter()
            .filter_map(|tool| {
                let new = tools.iter().find(|new| new.uid == tool.uid)?;
                (new.command != tool.command).then(|| (tool.command.clone(), new.command.clone()))
            })
            .collect();
        if !renames.is_empty() {
            self.rename_calls(&renames);
        }
        self
    }

    fn rename_calls(&mut self, renames: &[(String, String)]) {
        let mut ops = Chain::default();
        for op in self.ops.items() {
            let mut op = op.clone();
            if let Op::Define(entry) = &mut op {
                if let Some(line) =
                    geo_kernel::script::tools::with_calls_renamed_all(&entry.line, renames)
                {
                    entry.line = line;
                }
            }
            ops.push(op);
        }
        self.ops = ops;
    }

    /// The journal as a script that `load` reads back into the same
    /// construction and an equal log: every definition line and every move
    /// in their order, then the hidden objects. Numbers are written with
    /// Rust's shortest exact form, so they read back bit for bit.
    ///
    /// It walks the whole journal: call it to save, not on every change.
    pub fn to_script(&self) -> String {
        self.write_script(false)
    }

    /// `to_script`, with the labels each definition made where they are not
    /// the names before its `=` (see the module docs), for `load_tolerant`
    /// to check.
    pub fn to_labelled_script(&self) -> String {
        self.write_script(true)
    }

    fn write_script(&self, labels: bool) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let stated: BTreeSet<&str> = if labels {
            self.entries()
                .flat_map(|entry| entry.labels.iter().map(String::as_str))
                .collect()
        } else {
            BTreeSet::new()
        };
        for tool in self.tools.iter() {
            let _ = writeln!(out, "{tool}");
        }
        for op in self.ops.items() {
            // Writing to a `String` cannot fail.
            let _ = match op {
                Op::Define(e)
                    if labels
                        && (!defined_labels(&e.line).eq(e.labels.iter().map(String::as_str))
                            || e.labels.iter().any(|label| {
                                brace_twin(label).is_some_and(|twin| stated.contains(twin.as_str()))
                            })) =>
                {
                    writeln!(out, "{} {LABELS}{}", e.line, e.labels.join(", "))
                }
                Op::Define(e) => writeln!(out, "{}", e.line),
                Op::Set {
                    label,
                    to: Setting::Point(x, y),
                    ..
                } => writeln!(out, "SetCoords({label}, {x}, {y})"),
                Op::Set {
                    label,
                    to: Setting::Number(v),
                    ..
                } => writeln!(out, "SetValue({label}, {v})"),
                // A file does not save the start a locus froze (GeoGebra
                // does not either): after a reload the line has no start
                // until the next locus computation installs a fresh one,
                // on the line as it is then.
                Op::Freeze { .. } => Ok(()),
                Op::Set {
                    label,
                    to: Setting::Boolean(v),
                    ..
                } => writeln!(out, "SetValue({label}, {v})"),
                Op::Set {
                    label,
                    to: Setting::AngleStyle(style),
                    ..
                } => writeln!(out, "{ANGLE_STYLE}({label}, {})", style.xml_code()),
                Op::Set {
                    label,
                    to: Setting::CoordStyle(mode),
                    ..
                } => writeln!(out, "{COORD_STYLE}({label}, {})", mode.xml_name()),
                Op::Set {
                    label,
                    to: Setting::Symbolic(on),
                    ..
                } => writeln!(out, "{SYMBOLIC}({label}, {on})"),
                Op::Set {
                    label,
                    to: Setting::Coefficients { values, conic },
                    ..
                } => {
                    let _ = write!(out, "{EQUATION_COEFFICIENTS}({label}");
                    for v in &values[..if *conic { 6 } else { 3 }] {
                        let _ = write!(out, ", {v}");
                    }
                    writeln!(out, ")")
                }
                Op::Set {
                    label,
                    to: Setting::ImageCorners(corners),
                    ..
                } => {
                    let _ = write!(out, "{IMAGE_CORNERS}({label}");
                    for v in corners.iter().flatten() {
                        let _ = write!(out, ", {v}");
                    }
                    writeln!(out, ")")
                }
                Op::MovePoints(points) => {
                    let _ = write!(out, "{MOVE_POINTS}(");
                    for (i, (label, x, y)) in points.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        let _ = write!(out, "{label}, {x}, {y}");
                    }
                    writeln!(out, ")")
                }
                Op::KeptLabels => writeln!(out, "{KEPT_LABELS}()"),
                Op::ResetInequalityHelpers(HelperReset::All) => {
                    writeln!(out, "{RESET_INEQUALITY_HELPERS}()")
                }
                Op::ResetInequalityHelpers(HelperReset::Changed) => {
                    writeln!(out, "{REFRESH_INEQUALITY_HELPERS}()")
                }
                Op::TextProperties(line) => writeln!(out, "{line}"),
                // only the session keeps the value of a deleted constant
                Op::SavedProperty(property)
                    if matches!(property.as_ref(), Property::DeletedArbitraryConstant { .. }) =>
                {
                    Ok(())
                }
                Op::SavedProperty(property) => writeln!(out, "{property}"),
                Op::EquationStyle { label, form } => {
                    writeln!(
                        out,
                        "{}",
                        EquationStyle {
                            label,
                            form: form.clone()
                        }
                    )
                }
            };
        }
        for label in &self.hidden {
            let _ = writeln!(out, "SetVisibleInView({label}, 1, false)");
        }
        self.write_views(&mut out);
        for (target, condition) in self.conditions.iter() {
            let _ = writeln!(
                out,
                "{SHOW_OBJECT}({target}, {})",
                encode_text(&condition.source)
            );
        }
        self.protocol.write(&mut out);
        out
    }

    fn replay_conditions(&self, c: &mut Construction, kept: &mut Log) {
        for (target, condition) in self.conditions.iter() {
            // A deleted object can be a target or be read by a condition.
            let _ = kept.set_condition(c, target, &condition.source);
        }
    }

    /// The two placement directives an atomic tool recipe may issue.
    pub(crate) fn apply_tool_placement(
        &mut self,
        c: &mut Construction,
        line: &str,
    ) -> Option<Result<(), String>> {
        if !line.starts_with("SetCoords(")
            && !line.starts_with("SetVisibleInView(")
            && !line.starts_with(COORD_STYLE)
        {
            return None;
        }
        directive(line).map(|directive| {
            self.apply(c, directive?, &mut ResetBudget::new())
                .map(|_| ())
        })
    }

    /// Applies a directive line to `c` and records it.
    fn apply(
        &mut self,
        c: &mut Construction,
        d: Directive,
        reset_budget: &mut ResetBudget,
    ) -> Result<Vec<Id>, String> {
        let (id, label, to) = match d {
            Directive::Set(label, to) => {
                let id = c.id(label).ok_or_else(|| format!("`{label}` is missing"))?;
                (id, label, to)
            }
            Directive::MovePoints(points) => {
                let points = replay_move_points(c, &points, None)?;
                self.record_move_points(c, &points);
                return Ok(points.into_iter().map(|(id, _, _)| id).collect());
            }
            Directive::Visible(label, shown) => {
                if c.id(label).is_none() {
                    return Err(format!("`{label}` is missing"));
                }
                if shown {
                    self.hidden.remove(label);
                } else {
                    self.hidden.insert(label.to_owned());
                }
                return Ok(Vec::new());
            }
            Directive::Views(label, views) => {
                if c.id(label).is_none() {
                    return Err(format!("`{label}` is missing"));
                }
                self.views.set(label, views);
                return Ok(Vec::new());
            }
            Directive::Breakpoint(label) => {
                if c.id(label).is_none() {
                    return Err(format!("`{label}` is missing"));
                }
                self.protocol.breakpoints.insert(label.to_owned());
                return Ok(Vec::new());
            }
            Directive::ProtocolOrder(labels) => {
                self.protocol.read_order(c, &labels);
                return Ok(Vec::new());
            }
            Directive::Condition(target, condition) => {
                self.set_condition(c, target, &decode_text(condition)?)?;
                return Ok(Vec::new());
            }
            Directive::SavedProperty(property) => {
                property.apply(c)?;
                // A pair keeps its current order itself. For common tangents
                // the saved lines can differ from the lines after the read.
                if !matches!(property, Property::FirstTangent { .. }) {
                    self.record_saved_property(property);
                }
                return Ok(Vec::new());
            }
            Directive::TextProperties(props) => {
                props.apply(c)?;
                self.ops.push(Op::TextProperties(props.to_string().into()));
                return Ok(Vec::new());
            }
            Directive::ResetInequalityHelpers(reset) => {
                self.replay_inequality_reset(c, reset, reset_budget)?;
                return Ok(Vec::new());
            }
            Directive::KeptLabels => {
                self.ops.push(Op::KeptLabels);
                return Ok(Vec::new());
            }
            Directive::EquationStyle(style) => {
                let label = style.label.to_owned();
                let form = style.form.clone();
                style.apply(c)?;
                self.ops.push(Op::EquationStyle { label, form });
                return Ok(Vec::new());
            }
        };
        let result = match to {
            Setting::Point(x, y) => c.move_point(id, x, y).map(Some),
            Setting::Number(v) => c.set_number_if_changed(id, v),
            Setting::Boolean(v) => c.set_boolean(id, v).map(Some),
            Setting::AngleStyle(style) => c.set_angle_style(id, style).map(Some),
            Setting::CoordStyle(mode) => c.set_coordinate_style(id, mode).map(Some),
            Setting::Symbolic(on) => c.set_symbolic_mode(id, on).map(Some),
            Setting::Coefficients { ref values, conic } => {
                set_coefficients(c, id, values, conic).map(Some)
            }
            Setting::ImageCorners(corners) => c.set_image_corners(id, corners).map(Some),
        };
        if result.map_err(|e| format!("`{label}`: {e}"))?.is_none() {
            return Ok(Vec::new());
        }
        if matches!(
            to,
            Setting::AngleStyle(_) | Setting::CoordStyle(_) | Setting::Symbolic(_)
        ) {
            self.push_set(label, to, true);
        } else {
            self.record_update(c, label, to);
        }
        Ok(vec![id])
    }

    /// Builds a log and construction from a script, keeping every line that
    /// loads, in one pass. For texts the app wrote itself (an autosave): a
    /// kernel of another version may refuse some line, and the rest must not
    /// be lost. Left out, and returned instead of failing the whole text:
    ///
    /// - a line the kernel refuses (whatever it made of it is removed again);
    /// - with `checked` (a snapshot with its header), a definition that makes
    ///   other labels than the list after it, or the names before its `=`
    ///   when it has no list: a later reference would otherwise reach the
    ///   wrong object;
    /// - a line that uses or names a label of a line left out before it
    ///   (`dependent`): such a label stays reserved to the end, so neither a
    ///   later definition nor a directive can take it over;
    /// - a directive for a missing object.
    ///
    /// An exhausted reset budget aborts the restore. Later lines can use
    /// the reset outputs, so leaving out just the reset is unsafe.
    pub fn load_tolerant(
        src: &str,
        checked: bool,
    ) -> Result<(Construction, Log, Vec<Rejected>), String> {
        let mut written = Written::All;
        loop {
            let mut late = LoadedLabels::new(written);
            let (c, log, rejected) = Self::load_tolerant_with(src, checked, &mut late)?;
            match late.checked(log, &c) {
                Ok(log) => return Ok((c, log, rejected)),
                Err(fewer) => written = fewer,
            }
        }
    }

    fn load_tolerant_with(
        src: &str,
        checked: bool,
        late: &mut LoadedLabels,
    ) -> Result<(Construction, Log, Vec<Rejected>), String> {
        let mut c = Construction::new();
        c.hold_outputs();
        let mut log = Log::default();
        if has_file_labels(src) {
            log.file_labels.file = true;
            log.file_labels.apply(&mut c);
        }
        let mut groups = BoundaryOutputs::for_script(src);
        let mut reset_budget = ResetBudget::new();
        let grow = !checked;
        let mut rejected = Vec::new();
        let mut gone: BTreeSet<String> = BTreeSet::new();
        let defer_until = kept_labels_end(src);
        for (i, raw) in src.lines().enumerate() {
            groups.set_deferred(i < defer_until);
            if let Some(tool) = load_tool(&mut c, raw) {
                if let Err(reason) = tool {
                    rejected.push(Rejected {
                        line: i + 1,
                        text: "$tool(…)".into(),
                        reason,
                        dependent: false,
                    });
                }
                continue;
            }
            if let Some(asset) = saved::load_image_asset(&mut c, raw) {
                match asset {
                    Ok(asset) => log.record_asset(asset),
                    Err(reason) => rejected.push(Rejected {
                        line: i + 1,
                        text: "$imageAsset(…)".into(),
                        reason,
                        dependent: false,
                    }),
                }
                continue;
            }
            let (body, comment) = split_comment(raw);
            let listed = comment.and_then(snapshot_labels);
            let line = normalize_saved_definition(body, comment);
            if line.is_empty() {
                continue;
            }
            let parsed = directive(&line);
            let is_directive = parsed.is_some();
            let named: Vec<&str> = match listed {
                Some(list) => list
                    .split(',')
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect(),
                None if is_directive
                    || geo_kernel::script::is_construction_step_command(&line)
                    || geo_kernel::spreadsheet::is_fill_line(&line)
                    || geo_kernel::script::is_slider_assignment(&c, &line) =>
                {
                    Vec::new()
                }
                None => defined_labels(&line).collect(),
            };
            let property_label = match &parsed {
                Some(Ok(Directive::SavedProperty(property))) => property.label(),
                _ => None,
            };
            // A name that an output waits for is not read.
            let unnamed = late::unnamed_line(&line);
            let taken = tokens(unnamed.as_ref().unwrap_or(&line))
                .chain(named.iter().copied())
                .chain(property_label)
                .find(|t| gone.contains(*t))
                .map(str::to_owned)
                .filter(|_| {
                    !matches!(
                        parsed,
                        Some(Ok(Directive::ProtocolOrder(_)
                            | Directive::SavedProperty(Property::Auxiliary { .. })))
                    )
                });
            let result = if let Some(label) = &taken {
                Err(format!("`{label}` was left out before"))
            } else {
                match parsed {
                    Some(Ok(Directive::ResetInequalityHelpers(reset))) => {
                        log.replay_inequality_reset(&mut c, reset, &mut reset_budget)
                            .map_err(|e| format!("line {}: {e}", i + 1))?;
                        Ok(())
                    }
                    Some(Ok(d @ Directive::SavedProperty(Property::ResetTransformOutputs))) => {
                        log.apply(&mut c, d, &mut reset_budget)
                            .map_err(|e| format!("line {}: {e}", i + 1))?;
                        Ok(())
                    }
                    Some(d) => d.and_then(|d| {
                        let changed = log.apply(&mut c, d, &mut reset_budget)?;
                        if grow && !changed.is_empty() {
                            let changed = changed.into_iter();
                            log.grow_with(&mut c, &mut groups, changed, |log, c, born| {
                                late.settle_with(log, c, born)
                            });
                        } else if !changed.is_empty() {
                            groups.release_after(&mut c, changed.into_iter());
                        }
                        Ok(())
                    }),
                    None => check_names(&line).and_then(|()| {
                        if i < defer_until {
                            for label in &named {
                                free_label_for(&mut c, label);
                            }
                        }
                        let expected = (checked || listed.is_some()).then_some(named.as_slice());
                        let before = c.len();
                        let step_before = c.step();
                        let slider = geo_kernel::script::slider_assignment_target(&c, &line);
                        let first = log.define_checked(&mut c, &line, expected)?;
                        late.recorded(&mut log, &mut c, before);
                        if !checked && !line.contains("$saved(") {
                            log.hide_new_booleans(&c, before);
                        }
                        if let Some(id) = first {
                            groups.record(&c, &line, id, c.len() - before);
                        }
                        if grow && c.step() != step_before {
                            log.grow_after_step(&mut c, &mut groups);
                        }
                        match slider {
                            Some(id) if grow => {
                                let changed = std::iter::once(id);
                                log.grow_with(&mut c, &mut groups, changed, |log, c, born| {
                                    late.settle_with(log, c, born)
                                });
                            }
                            Some(id) => {
                                groups.release_after(&mut c, std::iter::once(id));
                            }
                            None => {}
                        }
                        Ok(())
                    }),
                }
            };
            if let Err(reason) = result {
                let dependent = taken.is_some();
                gone.extend(named.iter().map(|l| (*l).to_owned()));
                rejected.push(Rejected {
                    line: i + 1,
                    text: line.clone(),
                    reason,
                    dependent,
                });
            }
        }
        late.finish(&mut log, &mut c);
        if checked {
            log.reset_inequality_helpers(&mut c);
        }
        log.prune_image_assets(&mut c);
        log.tools = c.tools().clone();
        // The lines say how the objects look.
        c.take_look_requests();
        Ok((c, log, rejected))
    }

    /// Runs a definition line and records it. When `expected` is given the
    /// line must make exactly those labels. On any failure what the line
    /// made is removed again.
    fn define_checked(
        &mut self,
        c: &mut Construction,
        line: &str,
        expected: Option<&[&str]>,
    ) -> Result<Option<Id>, String> {
        // Older snapshots could have annotated a bare read with its label.
        if let Some(id) = c.id(split_comment(line).0.trim()) {
            return Ok(Some(id));
        }
        // Validate the expected label before changing an existing definition.
        if let Some(expected) = expected {
            if geo_kernel::script::is_slider_assignment(c, line) {
                if !expected.is_empty() {
                    return Err("a slider assignment creates no objects".into());
                }
            } else if let Some(id) =
                geo_kernel::script::assignment_label(line).and_then(|label| c.id(label))
            {
                let label = c.label(id);
                if expected != [label] {
                    return Err(format!(
                        "it would redefine {label:?} instead of creating {expected:?}"
                    ));
                }
            }
        }
        let at = c.checkpoint();
        let before = c.len();
        // The checkpoint was taken just above and nothing rolls the
        // construction back in between, so the kernel cannot refuse it; if it
        // ever did, the line is still reported as left out, with the reason.
        let undo = |c: &mut Construction, reason: String| match c.rollback(at) {
            Ok(()) => reason,
            Err(e) => format!("{reason}; {e}"),
        };
        let result = if expected.is_some() {
            c.with_explicit_labels(|c| exec_stored_definition(c, line, expected))
        } else {
            exec_stored_definition(c, line, None)
        };
        let first = match result {
            Ok(first) => first,
            Err(reason) => return Err(undo(c, reason)),
        };
        if let Some(expected) = expected {
            if !definition_outputs(c, before, first, line)
                .map(|id| c.label(id))
                .eq(expected.iter().copied())
            {
                let made: Vec<&str> = definition_outputs(c, before, first, line)
                    .map(|id| c.label(id))
                    .collect();
                // a line given anew makes its own arbitrary constant
                let labels: Vec<String> = expected.iter().map(|l| (*l).to_owned()).collect();
                if !made_with_constants(c, before, &made, &labels) {
                    let reason = format!("it made {made:?} instead of {expected:?}");
                    return Err(undo(c, reason));
                }
            }
        }
        self.record_new_definition(c, before, first, line);
        Ok(first)
    }

    /// Builds a log and construction from a whole script. The error carries
    /// the 1-based line number like `script::load`. The caller releases the
    /// outputs that the construction still holds.
    pub fn load(src: &str) -> Result<(Construction, Log), String> {
        Self::load_with_assets(Construction::new(), src, &[], false)
    }

    /// `file`: the lines come from a saved file (see [`Log::file_labels`]).
    /// `c` is empty.
    pub(crate) fn load_with_assets(
        c: Construction,
        src: &str,
        assets: &[Property],
        file: bool,
    ) -> Result<(Construction, Log), String> {
        let mut written = Written::All;
        loop {
            let mut late = LoadedLabels::new(written);
            let empty = c.empty_with_same_random();
            let (c, log) = Self::load_with(empty, src, assets, file, &mut late)?;
            match late.checked(log, &c) {
                Ok(log) => return Ok((c, log)),
                Err(fewer) => written = fewer,
            }
        }
    }

    fn load_with(
        mut c: Construction,
        src: &str,
        assets: &[Property],
        file: bool,
        late: &mut LoadedLabels,
    ) -> Result<(Construction, Log), String> {
        c.hold_outputs();
        c.set_file_labels(file);
        // A labelled snapshot spells out all hidden objects. A typed
        // script, in contrast, starts an undrawn formula hidden.
        let snapshot = src.trim_start().starts_with(SNAPSHOT_HEADER);
        let mut log = Log {
            file_labels: FileLabels { file, slots: false },
            ..Log::default()
        };
        if !file && has_file_labels(src) {
            log.file_labels.file = true;
            log.file_labels.apply(&mut c);
        }
        for asset in assets {
            asset.apply(&mut c)?;
            if !matches!(asset, Property::Tool(_)) {
                log.record_asset(Some(asset.clone()));
            }
        }
        let mut groups = BoundaryOutputs::for_script(src);
        let mut reset_budget = ResetBudget::new();
        // Growth during replay stops before the slots that the script
        // records itself (`BoundaryOutputs::for_script`).
        let grow = true;
        let defer_until = kept_labels_end(src);
        for (i, raw) in src.lines().enumerate() {
            // A file is read to its end before a point goes: the last lines
            // can read it (`BoundaryOutputs::end_read`).
            groups.set_deferred(file || i < defer_until);
            let at = |e: String| format!("line {}: {e}", i + 1);
            if let Some(tool) = load_tool(&mut c, raw) {
                tool.map_err(at)?;
                continue;
            }
            if let Some(asset) = saved::load_image_asset(&mut c, raw) {
                log.record_asset(asset.map_err(at)?);
                continue;
            }
            let (body, comment) = split_comment(raw);
            let line = normalize_saved_definition(body, comment);
            if line.is_empty() {
                continue;
            }
            if let Some(d) = directive(&line) {
                let changed = log
                    .apply(&mut c, d.map_err(at)?, &mut reset_budget)
                    .map_err(at)?;
                if grow && !changed.is_empty() {
                    let changed = changed.into_iter();
                    log.grow_with(&mut c, &mut groups, changed, |log, c, born| {
                        late.settle_with(log, c, born)
                    });
                }
                continue;
            }
            check_names(&line).map_err(at)?;
            let line = geo_kernel::script::frozen_freehand_line(&c, &line).unwrap_or(line);
            let before = c.len();
            let step_before = c.step();
            let labels = comment
                .and_then(snapshot_labels)
                .map(|labels| labels.split(',').map(str::trim).collect::<Vec<_>>());
            let slider = geo_kernel::script::slider_assignment_target(&c, &line);
            if i < defer_until {
                let named: Vec<&str> = match &labels {
                    Some(labels) => labels.clone(),
                    None => defined_labels(&line).collect(),
                };
                for label in named {
                    free_label_for(&mut c, label);
                }
            }
            if file {
                c.yield_default_labels(match &labels {
                    Some(labels) => labels.clone(),
                    None => defined_labels(&line).collect(),
                });
                // The object that takes the name has no line yet.
                late.settle(&mut log, &mut c);
            }
            let explicit = file
                || labels.as_ref().is_some_and(|labels| {
                    geo_kernel::script::assignment_label(&line)
                        .is_none_or(|name| labels.contains(&name))
                });
            let first = if explicit {
                c.with_explicit_labels(|c| exec_stored_definition(c, &line, labels.as_deref()))
            } else {
                exec_stored_definition(&mut c, &line, labels.as_deref())
            }
            .map_err(at)?;
            let line = if file {
                with_all_points(&c, first, line)
            } else {
                line
            };
            log.record_new_definition(&mut c, before, first, &line);
            late.recorded(&mut log, &mut c, before);
            if snapshot {
                // It says itself how the objects look.
                c.take_look_requests();
            } else {
                log.apply_look_requests(&mut c);
            }
            if !file && !line.contains("$saved(") {
                log.hide_new_booleans(&c, before);
                for id in c.ids_from(before).filter(|&id| {
                    !snapshot
                        && (c.is_undrawn_scalar_formula(id) || c.is_independent_list(id))
                        && !is_internal(&c, id)
                }) {
                    log.hidden.insert(c.label(id).to_owned());
                }
            }
            if let Some(id) = first.filter(|_| grow) {
                groups.record(&c, &line, id, c.len() - before);
            }
            if grow && c.step() != step_before {
                log.grow_after_step(&mut c, &mut groups);
            }
            if let Some(id) = slider.filter(|_| grow) {
                let changed = std::iter::once(id);
                log.grow_with(&mut c, &mut groups, changed, |log, c, born| {
                    late.settle_with(log, c, born)
                });
            }
        }
        late.finish(&mut log, &mut c);
        // What the file says of an output without a name: a snapshot does not
        // tell where the lines come from.
        if file && (c.unlabelled_outputs().next().is_some() || late.leaves_slots()) {
            log.record_saved_property(Property::RestoreEmptyOutputLabels);
            log.file_labels.slots = true;
        }
        if file && c.settle_conic_intersections() {
            log.record_saved_property(Property::SettleConicIntersections);
        }
        c.end_file_slots();
        log.prune_image_assets(&mut c);
        log.tools = c.tools().clone();
        Ok((c, log))
    }
}

/// Whether `line` holds a range with the cell (`A1:B3`), also inside a text.
fn names_range_of(line: &str, cell: geo_kernel::spreadsheet::Address) -> bool {
    use geo_kernel::spreadsheet::Address;
    let part = |ch: char| ch.is_ascii_alphanumeric() || ch == '$';
    let corner = |text: &str| Address::parse(&text.replace('$', ""));
    line.match_indices(':').any(|(at, _)| {
        let (before, after) = (line[..at].trim_end(), line[at + 1..].trim_start());
        let first = corner(&before[before.trim_end_matches(part).len()..]);
        let last = corner(&after[..after.len() - after.trim_start_matches(part).len()]);
        first.zip(last).is_some_and(|(a, b)| {
            (a.column.min(b.column)..=a.column.max(b.column)).contains(&cell.column)
                && (a.row.min(b.row)..=a.row.max(b.row)).contains(&cell.row)
        })
    })
}

/// The line of a file for the root command that made `first`, with the names
/// that its points without one got: a replay can find other roots.
fn with_all_points(c: &Construction, first: Option<Id>, line: String) -> String {
    let slots = first.and_then(|id| geo_kernel::script::slot_outputs(c, id));
    let Some((slots, (_, rhs))) = slots.zip(line.split_once('=')) else {
        return line;
    };
    let got_name = |id: &Option<Id>| id.is_some_and(|id| c.is_labelled_saved_slot(id));
    if !BoundaryOutputs::is_command(rhs) || !slots.iter().any(got_name) {
        return line;
    }
    let names = slots.iter().map(|id| {
        let label = id.map_or("", |id| c.label(id));
        if label.starts_with('\0') {
            ""
        } else {
            label
        }
    });
    format!("{{{}}} ={rhs}", names.collect::<Vec<_>>().join(", "))
}

/// Whether `line` names `word` as a whole word, also inside a text (the
/// input of a cell edit), as `$A$1` and in either spelling of an index.
fn names_word(line: &str, word: &str) -> bool {
    let short = |text: &str| text.replace('$', "").replace("_{", "_");
    let word = short(word);
    short(line)
        .split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .any(|part| part == word.trim_end_matches('}'))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_bare_read_does_not_replace_the_definition_when_loading() {
        let (_, original) = Log::load("A = (1, 2)").unwrap();
        let (c, log) = Log::load("A = (1, 2)\nA").unwrap();
        assert_eq!(c.value(c.id("A").unwrap()), Value::Point { x: 1.0, y: 2.0 });
        assert_eq!(log.to_labelled_script(), original.to_labelled_script());
        assert_eq!(log.rhs_of("A"), Some("(1, 2)"));
    }

    #[test]
    fn journal_position_tracks_the_active_assignment() {
        let (c, mut log) = Log::load("a = 1\nb = a + 1\nn = 4\na = 2 n").unwrap();
        let (at, labels) = log.define_entry("a").unwrap();
        assert!(at > log.define_entry("n").unwrap().0);
        assert_eq!(labels, ["a"]);
        assert!(log.remove("a", &c));
        let (c, _) = log.rebuild().unwrap();
        assert!(c.id("a").is_none());
        assert!(c.id("b").is_none());
        assert_eq!(c.value(c.id("n").unwrap()), Value::Number(4.0));
    }

    use super::*;
    use geo_kernel::kernel::Value;

    #[test]
    fn normalize_accepts_both_forms() {
        assert_eq!(normalize("f = Line(A, B)"), "f = Line(A, B)");
        assert_eq!(normalize("f: Line(A, B)"), "f = Line(A, B)");
        assert_eq!(normalize("  f :Line(A,B)  # note"), "f = Line(A,B)");
        assert_eq!(normalize("# only a comment"), "");
        assert_eq!(normalize("   "), "");
        assert_eq!(normalize("A = (1, 2)"), "A = (1, 2)");
        // an equation keeps its `:`, which tells the kernel it is one
        assert_eq!(normalize("a: 2x + 3y = 6"), "a: 2x + 3y = 6");
        assert_eq!(normalize(" a : y = 2x + 1 # line"), "a: y = 2x + 1");
    }

    #[test]
    fn an_equation_line_defines_its_label_and_keeps_its_equation() {
        let (c, log) = Log::load("m = 2\nb = 1\na: y = m x + b\n").unwrap();
        let a = c.id("a").unwrap();
        assert_eq!(c.kind(a), geo_kernel::Kind::Line);
        assert_eq!(log.rhs_of("a"), Some("y = m x + b"));
        let replayed = log.rebuild().unwrap();
        assert_eq!(replayed.0.value(replayed.0.id("a").unwrap()), c.value(a));
        assert_eq!(defined_labels("a: 2x + 3y = 6").collect::<Vec<_>>(), ["a"]);
    }

    fn sample() -> (Construction, Log) {
        Log::load("A = (0, 0)\nB = (2, 0)\n# c\nf: Line(A, B)\nM = Midpoint(A, B)\nC = (0, 3)\n")
            .unwrap()
    }

    #[test]
    fn load_records_normalised_entries() {
        let (c, log) = sample();
        assert_eq!(c.len(), 5);
        assert_eq!(log.entries().count(), 5);
        assert_eq!(log.entries().nth(2).unwrap().line, "f = Line(A, B)");
        assert_eq!(log.rhs_of("f"), Some("Line(A, B)"));
        assert_eq!(log.rhs_of("A"), Some("(0, 0)"));
        assert_eq!(log.rhs_of("nope"), None);
    }

    #[test]
    fn saved_transform_resets_share_a_replay_budget() {
        use std::fmt::Write as _;

        let mut script = String::from("A = (1, 2)\nL = {{A}}\nM = Dilate(L, 2)\n");
        for i in 1..=1000 {
            writeln!(script, "n_{{{i}}} = {i}").unwrap();
        }
        script.push_str("$resetTransformOutputs()\n");
        assert!(Log::load(&script).is_ok());
        assert!(geo_kernel::script::load(&script).is_ok());

        script.push_str(&"$resetTransformOutputs()\n".repeat(1000));
        let expected = "line 2001: transform output resets exceed the replay work budget";
        assert_eq!(Log::load(&script).err().as_deref(), Some(expected));
        assert_eq!(
            Log::load_tolerant(&script, false).err().as_deref(),
            Some(expected)
        );
        assert_eq!(
            geo_kernel::script::load(&script).err().unwrap().to_string(),
            expected
        );
    }

    #[test]
    fn load_reports_the_line_number() {
        let err = Log::load("A = (0, 0)\n\nB = Line(A, Q)\n").err().unwrap();
        assert!(err.starts_with("line 3:"), "{err}");
    }

    #[test]
    fn removing_an_entry_cascades_through_dependents_on_rebuild() {
        let (c, mut log) = sample();
        assert!(log.remove("A", &c));
        let (c, kept) = log.rebuild().unwrap();
        let labels: Vec<&str> = c.ids().map(|id| c.label(id)).collect();
        assert_eq!(labels, ["B", "C"]);
        assert_eq!(kept.entries().count(), 2);
        assert!(!log.remove("zzz", &c));
    }

    #[test]
    fn a_line_that_fails_for_another_reason_fails_the_rebuild() {
        let (_, mut log) = sample();
        log.ops.push(Op::Define(Entry {
            labels: vec!["Z".into()],
            line: "Z = Line(A, Nope)".into(),
        }));
        let err = log.rebuild().err().unwrap();
        assert!(err.contains("Nope"), "{err}");
    }

    #[test]
    fn moves_are_replayed_in_order_and_consecutive_ones_collapse() {
        let (_, mut log) = sample();
        log.record_set("A", Setting::Point(1.0, 1.0));
        log.record_set("A", Setting::Point(2.0, 2.0));
        assert_eq!(log.ops.len(), 6);
        let (c, _) = log.rebuild().unwrap();
        let a = c.id("A").unwrap();
        assert_eq!(c.value(a), Value::Point { x: 2.0, y: 2.0 });
    }

    #[test]
    fn rebuild_of_an_unchanged_log_is_identical() {
        let (c1, log) = sample();
        let (c2, log2) = log.rebuild().unwrap();
        assert_eq!(log, log2);
        assert_eq!(c1.len(), c2.len());
    }

    #[test]
    fn the_script_of_a_log_reads_back_to_the_same_state() {
        let (mut c, mut log) = sample();
        let a = c.id("A").unwrap();
        c.move_point(a, 0.1 + 0.2, 1e-7).unwrap();
        log.record_set("A", Setting::Point(0.1 + 0.2, 1e-7));
        log.hidden.insert("M".into());
        let text = log.to_script();
        assert!(
            text.contains("SetCoords(A, 0.30000000000000004, 0.0000001)\n"),
            "{text}"
        );
        assert!(text.ends_with("SetVisibleInView(M, 1, false)\n"), "{text}");
        let (c2, log2) = Log::load(&text).unwrap();
        assert_eq!(log2, log);
        let values = |c: &Construction| c.ids().map(|id| c.value(id)).collect::<Vec<_>>();
        assert_eq!(values(&c2), values(&c));
    }

    #[test]
    fn directives_are_checked() {
        for (src, err) in [
            ("SetCoords(A, 1)\n", "line 1: cannot read `SetCoords(A, 1)`"),
            ("SetCoords(A, 1, 2)\n", "line 1: `A` is missing"),
            (
                "A = (0, 0)\nSetVisibleInView(A, 2, false)\n",
                "line 2: cannot read",
            ),
            (
                "A = (0, 0)\nB = (1, 1)\nM = Midpoint(A, B)\nSetCoords(M, 1, 2)\n",
                "line 4: `M`",
            ),
            ("n = 2\nSetValue(n, x)\n", "line 2: cannot read"),
        ] {
            let e = Log::load(src).err().unwrap();
            assert!(e.starts_with(err), "{src:?}: {e}");
        }
        let (_, log) =
            Log::load("A = (0, 0)\nSetVisibleInView(A, 1, false)\nSetVisibleInView(A, 1, true)\n")
                .unwrap();
        assert!(log.hidden.is_empty());
    }

    #[test]
    fn a_tolerant_load_keeps_what_loads_and_reports_the_rest() {
        let src = "A = (0, 0)\nQ = Nope(A)\nR = Midpoint(Q, A)\nSetCoords(Q, 1, 2)\n\
                   SetCoords(A, 3, 4)\n{T, U} = Nope(A)\nW = Segment(T, A)\nB = (1, 1)\n";
        let (c, log, rejected) = Log::load_tolerant(src, false).unwrap();
        let labels: Vec<&str> = c.ids().map(|id| c.label(id)).collect();
        assert_eq!(labels, ["A", "B"]);
        assert_eq!(c.value(c.id("A").unwrap()), Value::Point { x: 3.0, y: 4.0 });
        let lines: Vec<(usize, bool)> = rejected.iter().map(|r| (r.line, r.dependent)).collect();
        assert_eq!(
            lines,
            [(2, false), (3, true), (4, true), (6, false), (7, true)]
        );
        assert!(rejected[0].reason.contains("Nope"), "{:?}", rejected[0]);
        // What was kept is what a strict load of the kept lines gives.
        let (_, strict) = Log::load(&log.to_script()).unwrap();
        assert_eq!(strict, log);
        // A text without errors gives the same as a strict load.
        let (_, all, none) = Log::load_tolerant("A = (0, 0)\nB = (1, 1)\n", true).unwrap();
        assert!(none.is_empty());
        assert_eq!(all, Log::load("A = (0, 0)\nB = (1, 1)\n").unwrap().1);
    }

    #[test]
    fn the_defined_labels_of_each_form() {
        fn labels(l: &str) -> Vec<&str> {
            defined_labels(l).collect()
        }
        assert_eq!(labels("A = (1, 2)"), ["A"]);
        assert_eq!(labels("{t_{1}, t_{2}} = Tangent(P, k)"), ["t_{1}", "t_{2}"]);
        assert_eq!(labels("{, B} = Intersect(f, g)"), ["B"]);
        assert_eq!(labels("f(x) = x^2"), ["f"]);
        assert_eq!(labels("SetCoords(A, 1, 2)"), Vec::<&str>::new());
    }

    #[test]
    fn siblings_of_a_single_output_line_are_empty() {
        let (_, log) = sample();
        assert!(log.siblings("A").is_empty());
    }
}
