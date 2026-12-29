// Spreadsheet behavior follows GeoGebra's EUPL 1.2 GeoElementSpreadsheet,
// AlgoCellRange and CmdFillCells, CmdFillColumn and CmdFillRow.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! Cell coordinates and the scripting operations of the spreadsheet.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::algo::point::CoordMode;
use crate::kernel::animation::LookRequest;
use crate::{expr, script, Construction, Def, Id, Kind, Value};

mod copied;
#[cfg(test)]
mod equation_tests;
mod equations;
mod glued;
#[cfg(test)]
mod glued_tests;
mod terms;

pub use copied::{CopiedCells, Paste};
pub use equations::{copy_line, typed_line};
use equations::{definition_line, is_equation_formula};
pub(crate) use equations::{prepare_equation, retain_cell_equation};
pub use glued::move_formula;
use glued::split_cell_products;

pub const MAX_ROWS: u16 = 9_999;
pub const MAX_COLUMNS: u16 = 9_999;
pub(crate) const MAX_CELLS_PER_OPERATION: usize = 1_024;
pub const MAX_INPUT_BYTES: usize = 16_384;
const MAX_SOURCE_BYTES: usize = MAX_INPUT_BYTES;
pub(crate) const LIMIT: &str = "spreadsheet limit exceeded";

/// One-based spreadsheet coordinates.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Address {
    pub column: u16,
    pub row: u16,
}

impl Address {
    pub fn new(column: u16, row: u16) -> Option<Self> {
        (column > 0 && column <= MAX_COLUMNS && row > 0 && row <= MAX_ROWS)
            .then_some(Self { column, row })
    }

    pub fn parse(label: &str) -> Option<Self> {
        Reference::parse(label).map(|reference| reference.address)
    }

    pub fn column_name(mut column: u16) -> String {
        let mut letters = Vec::new();
        while column > 0 {
            column -= 1;
            letters.push(char::from(b'A' + (column % 26) as u8));
            column /= 26;
        }
        letters.into_iter().rev().collect()
    }

    pub fn label(self) -> String {
        format!("{}{}", Self::column_name(self.column), self.row)
    }

    pub(crate) fn from_numbers(column: f64, row: f64) -> Option<Self> {
        Self::new(column as u16, row as u16)
    }

    fn offset(self, columns: u16, rows: u16) -> Option<Self> {
        Self::new(
            self.column.checked_add(columns)?,
            self.row.checked_add(rows)?,
        )
    }
}

#[derive(Clone, Copy)]
struct Reference {
    address: Address,
    fixed_column: bool,
    fixed_row: bool,
}

impl Reference {
    fn parse(label: &str) -> Option<Self> {
        let fixed_column = label.starts_with('$');
        let label = label.strip_prefix('$').unwrap_or(label);
        let at = label.bytes().position(|b| !b.is_ascii_uppercase())?;
        let (column, row) = label.split_at(at);
        let fixed_row = row.starts_with('$');
        let row = row.strip_prefix('$').unwrap_or(row);
        if column.is_empty()
            || !row.starts_with(|ch| ('1'..='9').contains(&ch))
            || !row.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let column = column.bytes().try_fold(0u16, |total, letter| {
            total
                .checked_mul(26)?
                .checked_add(u16::from(letter - b'A') + 1)
        })?;
        Some(Self {
            address: Address::new(column, row.parse().ok()?)?,
            fixed_column,
            fixed_row,
        })
    }

    /// `RelativeCopy.updateCellNameWithOffset`: a part that leaves the sheet
    /// stays, and so does a column that would become the first one.
    fn copied(self, columns: i32, rows: i32) -> Self {
        let column = i32::from(self.address.column) + columns;
        let row = i32::from(self.address.row) + rows;
        let mut address = self.address;
        if !self.fixed_column && (2..=i32::from(MAX_COLUMNS)).contains(&column) {
            address.column = column as u16;
        }
        if !self.fixed_row && (1..=i32::from(MAX_ROWS)).contains(&row) {
            address.row = row as u16;
        }
        Self { address, ..self }
    }

    fn text(self) -> String {
        format!(
            "{}{}{}{}",
            if self.fixed_column { "$" } else { "" },
            Address::column_name(self.address.column),
            if self.fixed_row { "$" } else { "" },
            self.address.row,
        )
    }

    fn shifted(self, columns: i16, rows: i16) -> Option<String> {
        let column = if self.fixed_column { 0 } else { columns };
        let row = if self.fixed_row { 0 } else { rows };
        let target = Address::new(
            self.address.column.checked_add_signed(column)?,
            self.address.row.checked_add_signed(row)?,
        )?;
        Some(format!(
            "{}{}{}{}",
            if self.fixed_column { "$" } else { "" },
            Address::column_name(target.column),
            if self.fixed_row { "$" } else { "" },
            target.row,
        ))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Range {
    first: Address,
    last: Address,
}

impl Range {
    pub(crate) fn parse(first: &str, last: &str) -> Result<Self, String> {
        let (Some(first), Some(last)) = (Address::parse(first), Address::parse(last)) else {
            return Err("expected two spreadsheet addresses".into());
        };
        let range = Self {
            first: Address {
                column: first.column.min(last.column),
                row: first.row.min(last.row),
            },
            last: Address {
                column: first.column.max(last.column),
                row: first.row.max(last.row),
            },
        };
        if range.width() * range.height() > MAX_CELLS_PER_OPERATION {
            return Err(LIMIT.into());
        }
        Ok(range)
    }

    pub(crate) fn cell_count(self) -> usize {
        self.width() * self.height()
    }

    fn width(self) -> usize {
        usize::from(self.last.column - self.first.column) + 1
    }

    fn height(self) -> usize {
        usize::from(self.last.row - self.first.row) + 1
    }

    pub(crate) fn column_major(self) -> impl Iterator<Item = Address> {
        (self.first.column..=self.last.column).flat_map(move |column| {
            (self.first.row..=self.last.row).map(move |row| Address { column, row })
        })
    }

    fn row_major(self) -> impl Iterator<Item = Address> {
        (self.first.row..=self.last.row).flat_map(move |row| {
            (self.first.column..=self.last.column).map(move |column| Address { column, row })
        })
    }
}

/// The unit used to display angles in the spreadsheet.
#[derive(Clone, Copy)]
pub enum AngleUnit {
    Degrees,
    Radians,
    DegreesMinutesSeconds,
}

impl Construction {
    pub fn spreadsheet_cells(&self) -> impl Iterator<Item = (Address, Id)> + '_ {
        self.spreadsheet_slots()
            .filter(|&(_, id)| self.is_shown_cell(id))
    }

    pub fn spreadsheet_cell(&self, address: Address) -> Option<Id> {
        self.spreadsheet_slot(address)
            .filter(|&id| self.is_shown_cell(id))
    }

    pub fn spreadsheet_display(&self, address: Address) -> String {
        self.spreadsheet_display_with_angle_unit(address, false)
    }

    pub fn spreadsheet_display_with_angle_unit(&self, address: Address, radians: bool) -> String {
        let unit = if radians {
            AngleUnit::Radians
        } else {
            AngleUnit::Degrees
        };
        self.spreadsheet_display_in(address, unit)
    }

    pub fn spreadsheet_display_in(&self, address: Address, unit: AngleUnit) -> String {
        self.spreadsheet_cell(address)
            .map_or_else(String::new, |id| self.spreadsheet_value(id, unit))
    }

    fn spreadsheet_value(&self, id: Id, unit: AngleUnit) -> String {
        if let Some(list) = self.elements(id) {
            let mut budget = MAX_SOURCE_BYTES;
            return list_source(self, list, &mut budget, Format::Display(unit))
                .unwrap_or_else(|_| "?".into());
        }
        if let Some(text) = self.text(id) {
            return text.into();
        }
        let value = self.value(id);
        if matches!(value, Value::Point { .. } | Value::Vector { .. }) {
            if let Some(text) = self.coordinate_value(id) {
                return text;
            }
        }
        match value {
            // `GeoPoint.toValueString` prints what the coordinates are.
            Value::Undefined
                if self.kind(id) == Kind::Point
                    && !matches!(
                        self.coordinate_mode(id),
                        Some(CoordMode::Complex | CoordMode::Polar)
                    ) =>
            {
                "(?, ?)".into()
            }
            Value::Number(value) if self.kind(id) == Kind::Angle => {
                angle_text(self, value, unit, false)
            }
            Value::Segment { x1, y1, x2, y2 } => {
                self.format_display_number(crate::algo::measure::segment_length(x1, y1, x2, y2))
            }
            Value::PolyLine { length } | Value::Arc { length } => {
                self.format_display_number(length)
            }
            Value::Polygon { area } | Value::Sector { area } => self.format_display_number(area),
            value => scalar_source(self, value, true)
                .ok()
                .filter(|_| !matches!(self.kind(id), Kind::Function | Kind::FunctionNVar))
                .or_else(|| self.object_text(id))
                .unwrap_or_else(|| "?".into()),
        }
    }

    /// Apply one grid edit as the desktop cell editor does
    /// (`RelativeCopy.prepareAddingValueToTableNoStoringUndoInfo` with
    /// `equalsRequired` off): the input, without a leading equals sign, is
    /// evaluated, and becomes a text when it cannot be. The equation of a
    /// line or a conic is evaluated as one (`edited_equation`).
    pub fn edit_spreadsheet_cell(&mut self, address: Address, input: &str) -> Result<(), String> {
        Address::new(address.column, address.row).ok_or("invalid spreadsheet address")?;
        if input.len() > MAX_SOURCE_BYTES {
            return Err(LIMIT.into());
        }
        let label = address.label();
        let typed = input.trim();
        if typed.is_empty() {
            return self.clear_spreadsheet_cell(&label);
        }
        let body = typed_body(typed);
        if script::split_call(body).is_some_and(|(name, _)| name == "$cell" || is_fill(name)) {
            return Err("a cell formula must return a value".into());
        }
        let existing = self.id(&label);
        let before = self.len();
        let unread = match self.edited_equation(existing, &label, body) {
            Some(result) => result.map(|()| false)?,
            None => match existing {
                None => self.new_cell(&label, body)?,
                Some(id) => self.retyped_cell(id, &label, body, typed).map(|()| false)?,
            },
        };
        let id = self.id(&label).ok_or("the edit did not create a cell")?;
        self.remember_cell_input(id, input);
        if existing.is_none() {
            self.request_cell_looks(before, unread);
        }
        Ok(())
    }

    /// The look of the objects that an edit of an empty cell made: they are
    /// auxiliary, and a text is hidden (`RelativeCopy.setVisibilityFlags`).
    /// The text that is left of an `unread` input is only hidden. What a new
    /// definition does with the look of a used cell is for the application.
    fn request_cell_looks(&mut self, before: usize, unread: bool) {
        let made: Vec<Id> = self
            .ids_from(before)
            .filter(|&id| !self.label(id).starts_with('\0') && !self.is_blank_cell(id))
            .collect();
        for id in made {
            if !unread {
                self.request_look(id, LookRequest::Auxiliary);
            }
            if self.kind(id) == Kind::Text {
                self.request_hidden(id);
            }
        }
    }

    /// Whether the text `id` is what an edit left of the input `typed`, which
    /// could not be evaluated: `abc def`, and not `"abc def"`.
    pub fn is_unread_input(&self, id: Id, typed: &str) -> bool {
        let typed = typed.trim();
        let quoted = typed_body(typed).starts_with('"');
        self.is_independent_text(id)
            && self.text(id).is_some_and(|text| {
                (text == typed || text == typed_body(typed)) && !quoted
                    || text == failed_text(&format!("\"{typed}\""))
            })
    }

    /// `RelativeCopy.prepareNewValue`. Returns whether the input could not be
    /// evaluated and became a text.
    fn new_cell(&mut self, label: &str, body: &str) -> Result<bool, String> {
        if body == label || reads_name(body, label) {
            return Err(CIRCULAR.into());
        }
        // A bare name of an undefined line or ray leaves text. In
        // particular a tangent that gets its label later must not take
        // over that cell (spreadsheet-textname).
        if self.id(body).is_some_and(|id| {
            matches!(self.kind(id), Kind::Line | Kind::Ray) && !self.value(id).is_defined()
        }) {
            return script::exec(self, &format!("{label} = {}", quoted(body))).map(|_| true);
        }
        match script::exec(self, &format!("{label} = {body}")) {
            Ok(_) => Ok(false),
            Err(error) if is_refusal(&error) => Err(error),
            Err(_) => {
                let text = failed_text(body);
                script::exec(self, &format!("{label} = {}", quoted(&text))).map(|_| true)
            }
        }
    }

    /// `RelativeCopy.updateOldValue`: the cell is defined again; an input
    /// that cannot be read keeps the cell, or makes it a text.
    fn retyped_cell(&mut self, id: Id, label: &str, body: &str, typed: &str) -> Result<(), String> {
        let hidden =
            self.is_hidden_cell(id) || (self.is_named_blank_cell(id) && !self.is_shown_cell(id));
        let kind = self.kind(id);
        let free = self.def(id).is_free();
        let line = self.type_preserving_line(id, body);
        let result = script::exec(self, &line.unwrap_or_else(|| format!("{label} = {body}")));
        let error = match result {
            Ok(_) => {
                // A value set in place keeps the empty-cell flag
                // (`GeoElement.isEmptySpreadsheetCell`).
                let kept = hidden && self.kind(id) == kind && !reads_objects(self, body);
                self.set_hidden_cell(id, kept);
                return Ok(());
            }
            Err(error) => error,
        };
        if is_refusal(&error) {
            return Err(error);
        }
        let circular = reads_name(body, label);
        if circular || is_cycle(&error) {
            // `a = a + 1`, or `A1 = B1` with `B1 = A1 + 1`: a free number
            // takes the new value (recorded in `spreadsheet-pastekind`).
            if free && kind == Kind::Number && (circular || !self.is_blank_cell(id)) {
                if let Some(value) = self.numeric_value(body) {
                    return script::exec(self, &format!("{label} = {}", literal(value)))
                        .map(|_| ());
                }
            }
            return Err(if circular { CIRCULAR.into() } else { error });
        }
        if kind == Kind::Text {
            return script::exec(self, &format!("{label} = {}", quoted(typed))).map(|_| ());
        }
        // A `Cell` lookup reads the cell by its address only, and an empty
        // cell of a range is no object yet.
        let new = self.is_blank_cell(id) && !self.is_named_blank_cell(id);
        if !new
            && self
                .children(id)
                .any(|child| !self.is_flexible_cell_dependency(child, id))
        {
            return Err(error);
        }
        let text = if typed.contains('"') {
            failed_text(&format!("\"{typed}\""))
        } else {
            typed.to_owned()
        };
        script::exec(self, &format!("{label} = {}", quoted(&text))).map(|_| ())
    }

    /// The line that gives the cell `id` the number `body` as an object of the
    /// class it has: a point stays a point, and a function or an inequality
    /// becomes a function of x (`AlgebraProcessor.updateTypePreservingFlags`,
    /// `Function.initFunction`). A number that reads objects is no point.
    pub fn type_preserving_line(&self, id: Id, body: &str) -> Option<String> {
        let label = self.label(id);
        match self.kind(id) {
            Kind::Point => {
                let x = self.numeric_value(body)?;
                Some(if reads_objects(self, body) {
                    format!("{label} = (?, ?)")
                } else {
                    format!("{label} = ({}, 0)", literal(x))
                })
            }
            kind if kind == Kind::Function || self.is_plane_inequality(id) => {
                self.numeric_value(body)?;
                Some(format!("{label}(x) = {body}"))
            }
            _ => None,
        }
    }

    /// What defines the object `id` as the cell edit `input` did, under a
    /// name that is no cell address.
    pub fn typed_definition(&self, id: Id, input: &str) -> String {
        let body = typed_body(input);
        if let Some(text) = self.text(id).filter(|_| self.is_independent_text(id)) {
            return quoted(text);
        }
        // A point stays a point (`retyped_cell`). The number was the value
        // that the input had then, and it can name another object now.
        match (self.def(id), self.value(id)) {
            (Def::FreePoint { .. }, Value::Point { x, y })
                if self.numeric_value(body).is_some() =>
            {
                format!("({}, {})", literal(x), literal(y))
            }
            _ => body.to_owned(),
        }
    }

    /// Input shown when the user selects a cell to edit.
    pub fn spreadsheet_input(&self, address: Address) -> Option<Cow<'_, str>> {
        let id = self.spreadsheet_cell(address)?;
        if let Some(input) = self.spreadsheet_editor_input(id) {
            return Some(self.with_function_operands(input));
        }
        if self.is_independent_text(id) {
            return self.text(id).map(Cow::Borrowed);
        }
        if let Some(input) = self.equation_input(id) {
            return Some(Cow::Owned(input));
        }
        let source = self.construction_source(id);
        if let Some(source) = source.filter(|source| expr::plain_number(source).is_none()) {
            return Some(Cow::Owned(format!("={}", without_argument_marks(source))));
        }
        Some(
            source
                .map(Cow::Borrowed)
                .unwrap_or_else(|| Cow::Owned(self.spreadsheet_value(id, AngleUnit::Degrees))),
        )
    }
}

impl Construction {
    /// A formula in which an operand that names a function shows its
    /// variables, as the definition of the reference prints it once the
    /// cell it reads became a function (`A1(t) + 1`).
    fn with_function_operands<'a>(&self, input: &'a str) -> Cow<'a, str> {
        if !input.starts_with('=') {
            return Cow::Borrowed(input);
        }
        let Ok(tokens) = expr::lex::tokens(input) else {
            return Cow::Borrowed(input);
        };
        let mut out = String::new();
        let mut end = 0;
        for token in &tokens {
            let expr::lex::Tok::Name { text, call: false } = &token.tok else {
                continue;
            };
            let Some(id) = self
                .id(text)
                .filter(|&id| matches!(self.kind(id), Kind::Function | Kind::FunctionNVar))
            else {
                continue;
            };
            let Some(variables) = expr::function_object_entry(self, id).map(|e| e.variable(self))
            else {
                continue;
            };
            let at = token.end;
            out.push_str(&input[end..at]);
            out.push_str(&format!("({variables})"));
            end = at;
        }
        if end == 0 {
            return Cow::Borrowed(input);
        }
        out.push_str(&input[end..]);
        Cow::Owned(out)
    }

    /// A literal that has the present value of a cell, exactly, or with the
    /// digits the sheet shows. `None` for kinds that have no literal.
    pub fn spreadsheet_literal(&self, address: Address, rounded: bool) -> Option<String> {
        self.object_literal(self.spreadsheet_cell(address)?, rounded)
    }

    /// The same for any object.
    pub fn object_literal(&self, id: Id, rounded: bool) -> Option<String> {
        let mut budget = MAX_SOURCE_BYTES;
        if let Some(list) = self.elements(id) {
            let format = if rounded {
                Format::Display(AngleUnit::Degrees)
            } else {
                Format::Source
            };
            return list_source(self, list, &mut budget, format).ok();
        }
        if let Some(text) = self.text(id) {
            return Some(quoted(text));
        }
        match self.value(id) {
            Value::Number(n) if self.kind(id) == Kind::Angle && n.is_finite() => {
                let degrees = n.to_degrees();
                Some(format!(
                    "{}°",
                    if rounded {
                        self.format_display_number(degrees)
                    } else {
                        literal_number(degrees)
                    }
                ))
            }
            value => scalar_source(self, value, rounded).ok(),
        }
    }
}

impl Construction {
    /// What a copy of the object a number of columns and rows away is
    /// defined by: the value of a free object, or the definition with its
    /// cell references moved (`RelativeCopy.doCopyNoStoringUndoInfo0`).
    pub fn relative_source(&self, id: Id, columns: i32, rows: i32) -> Option<String> {
        let (source, copied) = self.copy_source(id)?;
        if copied == Copied::Value {
            return Some(source);
        }
        moved_source(&source, columns, rows).ok()
    }

    /// The same before its references move.
    fn copy_source(&self, id: Id) -> Option<(String, Copied)> {
        if self.is_equation_copy(id) {
            return Some((self.equation_copy_source(id)?, Copied::Equation));
        }
        let free = self.def(id).is_free() || self.is_independent_text(id);
        if let Some(source) = self.construction_source(id).filter(|_| !free) {
            return Some((split_cell_products(self, source), Copied::Formula));
        }
        if let Some(formula) = self.function_line_formula(id) {
            return Some((split_cell_products(self, formula), Copied::Formula));
        }
        let source = self.object_literal(id, false)?;
        let source = if self.kind(id) == Kind::Vector {
            format!("Vector({source})")
        } else {
            source
        };
        Some((source, Copied::Value))
    }

    /// `x^3` of a function that the line `A1(x) = x^3` made, as a file does.
    fn function_line_formula(&self, id: Id) -> Option<&str> {
        let line = script::split_comment(self.file_definition(id)?).0;
        let (head, formula) = line.split_at(script::find_equals(line)?);
        let (label, variable) = script::split_call(head.trim())?;
        (self.kind(id) == Kind::Function && label == self.label(id) && variable == ["x"])
            .then(|| formula[1..].trim())
    }
}

/// What the source of a copy is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Copied {
    Value,
    Formula,
    Equation,
}

/// `source` with the cell references moved. The ends of a range stay: the
/// reference reads a range by its addresses.
pub fn move_references(
    source: &str,
    to: impl Fn(Address) -> Option<Address>,
) -> Result<String, String> {
    let tokens = expr::lex::tokens(source)?;
    let mut moved = String::new();
    let mut at = 0;
    for (i, token) in tokens.iter().enumerate() {
        let expr::lex::Tok::Name { text, .. } = &token.tok else {
            continue;
        };
        let Some(reference) = Reference::parse(text) else {
            continue;
        };
        let colon = |j: Option<usize>| {
            j.and_then(|j| tokens.get(j))
                .is_some_and(|t| matches!(t.tok, expr::lex::Tok::Colon))
        };
        let other = |j: Option<usize>| {
            j.and_then(|j| tokens.get(j)).is_some_and(|t| {
                matches!(&t.tok, expr::lex::Tok::Name { text, .. } if Reference::parse(text).is_some())
            })
        };
        if (colon(Some(i + 1)) && other(Some(i + 2)))
            || (colon(i.checked_sub(1)) && other(i.checked_sub(2)))
        {
            continue;
        }
        if let Some(address) = to(reference.address) {
            moved.push_str(&source[at..token.start]);
            moved.push_str(
                &Reference {
                    address,
                    ..reference
                }
                .text(),
            );
            at = token.end;
        }
    }
    moved.push_str(&source[at..]);
    Ok(moved)
}

/// `RelativeCopy.updateCellReferences`.
fn moved_source(source: &str, columns: i32, rows: i32) -> Result<String, String> {
    map_references(source, |reference| {
        Some(reference.copied(columns, rows).text())
    })
}

fn map_references(
    source: &str,
    to: impl Fn(Reference) -> Option<String>,
) -> Result<String, String> {
    let mut mapped = String::new();
    let mut at = 0;
    for token in expr::lex::tokens(source)? {
        let expr::lex::Tok::Name { text, .. } = &token.tok else {
            continue;
        };
        if let Some(replacement) = Reference::parse(text).and_then(&to) {
            mapped.push_str(&source[at..token.start]);
            mapped.push_str(&replacement);
            at = token.end;
        }
    }
    mapped.push_str(&source[at..]);
    Ok(mapped)
}

/// The equals sign of the input of a cell and the formula behind it. Any
/// input but a text is a formula of the desktop editor (`equalsRequired`
/// off). `None` for a text.
pub fn input_formula(input: &str, text: bool) -> Option<(&str, &str)> {
    match input.strip_prefix('=') {
        Some(formula) => Some(("=", formula)),
        None => (!text).then_some(("", input)),
    }
}

/// The input of a cell without its equals sign.
fn typed_body(input: &str) -> &str {
    let typed = input.trim();
    typed.strip_prefix('=').unwrap_or(typed).trim()
}

/// A definition without the marks around the arguments that a file has as
/// expressions (`Segment($arg((0, 0)), A)`).
fn without_argument_marks(source: &str) -> Cow<'_, str> {
    const MARK: &str = "$arg(";
    if !source.contains(MARK) {
        return Cow::Borrowed(source);
    }
    let mut out = String::with_capacity(source.len());
    // Whether each open bracket belongs to a mark.
    let mut open = Vec::new();
    let mut quoted = false;
    let mut rest = source;
    while let Some(ch) = rest.chars().next() {
        if !quoted && rest.starts_with(MARK) {
            open.push(true);
            rest = &rest[MARK.len()..];
            continue;
        }
        let marked = match ch {
            '"' => {
                quoted = !quoted;
                false
            }
            '(' if !quoted => {
                open.push(false);
                false
            }
            ')' if !quoted => open.pop() == Some(true),
            _ => false,
        };
        if !marked {
            out.push(ch);
        }
        rest = &rest[ch.len_utf8()..];
    }
    Cow::Owned(out)
}

/// The input of a cell after the rename of objects. A `text` without an
/// equals sign does not follow it.
pub fn renamed_input(input: &str, name: &crate::bound::NewName, text: bool) -> String {
    match input_formula(input, text) {
        Some(_) => crate::bound::rename_words(input, name),
        None => input.to_owned(),
    }
}

/// The text between the quotes of a stored cell edit, if `source` is one.
pub fn stored_input(source: &str) -> Option<String> {
    let encoded = source.trim().strip_prefix("$cell(")?.strip_suffix(')')?;
    let tokens = expr::lex::tokens(encoded).ok()?;
    match &tokens[..] {
        [expr::lex::Token {
            tok: expr::lex::Tok::Text(input),
            ..
        }] => Some(input.to_string()),
        _ => None,
    }
}

/// Builds one scripting operation for a single-cell drag fill.
pub fn drag_line(c: &Construction, from: Address, to: Address) -> Result<Option<String>, String> {
    let Some(id) = c.spreadsheet_cell(from).filter(|_| from != to) else {
        return Ok(None);
    };
    let (first, last) = if from.row < to.row {
        (
            Address {
                row: from.row + 1,
                ..from
            },
            Address {
                row: to.row,
                ..from
            },
        )
    } else if from.row > to.row {
        (
            Address {
                row: to.row,
                ..from
            },
            Address {
                row: from.row - 1,
                ..from
            },
        )
    } else if from.column < to.column {
        (
            Address {
                column: from.column + 1,
                ..from
            },
            to,
        )
    } else {
        (
            to,
            Address {
                column: from.column - 1,
                ..from
            },
        )
    };
    Range::parse(&first.label(), &last.label())?;
    let source = if c.is_equation_copy(id) {
        // The drag copies the equation of a conic or a line; `plan_fill`
        // reads it as one.
        c.equation_copy_source(id)
            .ok_or_else(|| c.no_equation_source(id))?
    } else if let Some(source) = c
        .construction_source(id)
        .or_else(|| c.function_line_formula(id))
    {
        split_cell_products(c, source)
    } else if let Some(text) = c.text(id) {
        quoted(text)
    } else {
        scalar_source(c, c.value(id), false)?
    };
    let columns = first.column as i16 - from.column as i16;
    let rows = first.row as i16 - from.row as i16;
    let range = format!("{}:{}", first.label(), last.label());
    let start = shift(&source, columns, rows);
    // A drag to the left or up moves no reference into the first column or
    // above the first row (`Reference::copied`). The formula of the first
    // cell then does not give the others, so the line keeps the source.
    if columns < 0 || rows < 0 {
        let moved = moved_source(&source, i32::from(columns), i32::from(rows))?;
        if start.as_ref() != Ok(&moved) {
            let from = from.label();
            return Ok(Some(format!("$spreadsheetDrag({range}, {source}, {from})")));
        }
    }
    Ok(Some(format!("$spreadsheetDrag({range}, {})", start?)))
}

pub fn edit_line(address: Address, input: &str) -> String {
    format!("{} = $cell({})", address.label(), quoted(input))
}

/// A cell input that gives the cell `text` as a text, whatever it says.
pub fn text_input(text: &str) -> String {
    quoted(text)
}

pub(crate) fn stored_edit(
    c: &mut Construction,
    name: &str,
    source: &str,
) -> Option<Result<Option<Id>, String>> {
    let encoded = source.strip_prefix("$cell(")?.strip_suffix(')')?;
    let mut edit = || -> Result<Option<Id>, String> {
        let address = Address::parse(name)
            .filter(|a| a.label() == name)
            .ok_or("invalid cell address")?;
        if encoded.len() > 6 * MAX_INPUT_BYTES + 2 {
            return Err(LIMIT.into());
        }
        let tokens = expr::lex::tokens(encoded)?;
        let [expr::lex::Token {
            tok: expr::lex::Tok::Text(input),
            ..
        }] = &tokens[..]
        else {
            return Err("a saved cell edit needs a text input".into());
        };
        c.edit_spreadsheet_cell(address, input)?;
        Ok(c.id(name))
    };
    Some(edit())
}

pub fn is_fill_line(line: &str) -> bool {
    script::split_call(line).is_some_and(|(command, _)| is_fill(command))
        || line.split_once('=').is_some_and(|(_, source)| {
            script::split_call(source.trim()).is_some_and(|(command, _)| is_fill(command))
        })
}

pub(crate) fn is_fill(name: &str) -> bool {
    matches!(
        name,
        "FillRow" | "FillColumn" | "FillCells" | "$spreadsheetDrag"
    )
}

/// How a destination takes its formula.
#[derive(Clone, Copy)]
enum Write {
    /// `FillRow`, `FillColumn` and a drag give an existing slider the value
    /// of an independent number: `GeoElementSpreadsheet.setSpreadsheetCell`
    /// and `RelativeCopy.updateOldValue` end in `processReplace`, which
    /// sets the value of an independent number of the same type.
    SliderValue(f64),
    /// The destination is defined in place.
    Definition,
}

/// One destination of a fill, as a line of its own: the definition of the
/// cell, or the value given to a slider (`GeoElementSpreadsheet
/// .setSpreadsheetCell`, which the saved file keeps cell by cell).
#[derive(Debug, Clone, PartialEq)]
pub struct FillWrite {
    pub label: String,
    pub line: String,
    /// Labels created by this command, in output order.
    pub outputs: Vec<String>,
    /// The line sets the value of a slider and defines nothing.
    pub slider: bool,
    pub look: FillLook,
}

/// Which look a fill gives a cell, beside that it is auxiliary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum FillLook {
    /// That of a new object. A used cell keeps its show flag, its caption
    /// and its layer (`GeoElementSpreadsheet.setSpreadsheetCell` with a
    /// copy of an element, or with a number).
    #[default]
    New,
    /// That of the named object with its show flag
    /// (`RelativeCopy.doCopyNoStoringUndoInfo0`, `setAllVisualProperties`).
    Copy(String),
    /// `FillCells` writes the elements of a list over a range themselves:
    /// the look of the named object without its show flag, or the look the
    /// list gave its unnamed element (`setVisualStyle`).
    Element(Option<String>),
}

/// The looks of the cells of a fill.
#[derive(Default)]
enum FillLooks {
    #[default]
    New,
    Copies(String),
    /// Those of the elements, in the order of the plan.
    Elements(Vec<Option<String>>),
}

impl FillLooks {
    fn of(&self, index: usize) -> FillLook {
        match self {
            Self::New => FillLook::New,
            Self::Copies(label) => FillLook::Copy(label.clone()),
            Self::Elements(labels) => FillLook::Element(labels[index].clone()),
        }
    }
}

/// Existing labels removed by a fill, followed by its planned writes.
pub type FillPreview = (Vec<String>, Vec<FillWrite>);

thread_local! {
    static FILL_WRITES: std::cell::RefCell<Vec<FillWrite>> = const { std::cell::RefCell::new(Vec::new()) };
    static FILL_STORES_UNDO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The destinations the fills since the last call wrote, in the order of
/// writing.
pub fn take_fill_writes() -> Vec<FillWrite> {
    FILL_WRITES.with(|w| std::mem::take(&mut *w.borrow_mut()))
}

/// Whether the last fill stored undo info itself. `CmdFillRow`,
/// `CmdFillColumn` and `CmdFillCells` do so after they wrote the elements
/// of a list, also when nothing else of the line does.
pub fn last_fill_stores_undo() -> bool {
    FILL_STORES_UNDO.get()
}

/// The cells of `line`, a fill command, that `FillCells` removes with
/// their dependents before it writes (`CmdFillCells.removePossibleGeo` for
/// a range, `arg[0].remove()` for the first cell of a list), and the
/// destinations of the fill as lines in plan order. `None` for other lines.
pub fn fill_preview(c: &mut Construction, line: &str) -> Option<Result<FillPreview, String>> {
    let (command, args) = script::split_call(line.trim())?;
    if !is_fill(command) {
        return None;
    }
    let args = match FillArguments::new(command, &args) {
        Ok(args) => args,
        Err(error) => return Some(Err(error)),
    };
    let target = args.target;
    let mut visited = BTreeSet::new();
    let mut equation = false;
    let mut looks = FillLooks::default();
    let checkpoint = c.checkpoint();
    let plan = plan_fill(c, &args, &mut visited, &mut equation, &mut looks);
    c.discard_since(checkpoint);
    Some(plan.map(|plan| {
        let removed = if command != "FillCells" {
            Vec::new()
        } else if let Some(first) = Address::parse(target.trim()) {
            vec![first.label()]
        } else {
            plan.iter().map(|(address, _)| address.label()).collect()
        };
        let removed = removed
            .into_iter()
            .filter(|label| c.id(label).is_some())
            .collect();
        let writes = plan
            .iter()
            .enumerate()
            .map(|(index, (address, formula))| {
                let label = address.label();
                let look = looks.of(index);
                let slider = matches!(command, "FillRow" | "FillColumn" | "$spreadsheetDrag")
                    .then(|| script::slider_assignment_value(c, &label, formula))
                    .flatten()
                    .filter(|&(id, _)| matches!(c.def(id), Def::Number(_)));
                match slider {
                    Some((_, value)) => FillWrite {
                        line: format!("{label} = {}", literal(value)),
                        outputs: Vec::new(),
                        label,
                        slider: true,
                        look,
                    },
                    None => FillWrite {
                        line: definition_line(&label, formula, equation),
                        outputs: vec![label.clone()],
                        label,
                        slider: false,
                        look,
                    },
                }
            })
            .collect();
        (removed, writes)
    }))
}

pub(crate) fn fill(
    c: &mut Construction,
    command: &str,
    args: &[&str],
    output: Option<&str>,
) -> Result<Option<Id>, String> {
    let args = FillArguments::new(command, args)?;
    if args.source.len() > MAX_SOURCE_BYTES || args.target.len() > MAX_SOURCE_BYTES {
        return Err(LIMIT.into());
    }
    let mut visited = BTreeSet::new();
    let mut equation = false;
    let mut looks = FillLooks::default();
    let checkpoint = c.checkpoint();
    let plan = plan_fill(c, &args, &mut visited, &mut equation, &mut looks);
    c.discard_since(checkpoint);
    let plan = plan?;
    visit_cells(&mut visited, plan.iter().map(|&(address, _)| address))?;
    if c.tool_depth() > 0
        && plan
            .iter()
            .any(|(address, _)| c.id(&address.label()).is_some_and(|id| c.outside_tool(id)))
    {
        return Err("a fill cannot change a custom tool input".into());
    }
    if let Some(label) = output {
        if c.id(label).is_some() || Address::parse(label).is_some() {
            return Err("a fill result needs a fresh non-cell label".into());
        }
    }
    // GeoGebra's fill commands return their list argument without a label.
    // The kernel keeps that return value under the label it was given, as
    // the independent list of the values the fill wrote: nothing of the
    // fill then reads a cell after the fill changed its kind.
    let result = output
        .filter(|_| matches!(command, "FillRow" | "FillColumn"))
        .map(|label| (label, fill_result_source(&plan)));
    let writes: Vec<Write> = plan
        .iter()
        .map(|(address, formula)| {
            matches!(command, "FillRow" | "FillColumn" | "$spreadsheetDrag")
                .then(|| {
                    let (id, value) =
                        script::slider_assignment_value(c, &address.label(), formula)?;
                    matches!(c.def(id), Def::Number(_)).then_some(Write::SliderValue(value))
                })
                .flatten()
                .unwrap_or(Write::Definition)
        })
        .collect();
    let checkpoint = c.checkpoint();
    let staged = (|| {
        let staged = c.checkpoint();
        let mut inputs = BTreeSet::new();
        let order = stage_fill(c, &plan, &writes, equation, &mut visited, &mut inputs);
        c.discard_since(staged);
        let order = order?;

        // Keep the addresses discovered during staging. A changing coordinate
        // must not start a fresh reservation pass halfway through the writes.
        for (destination, _) in &plan {
            inputs.remove(destination);
        }
        // Reserve the formulas before changing any destination. Retained
        // display definitions made during the commit cannot take this space.
        let bytes = plan.iter().map(|(_, formula)| formula.len()).sum();
        c.reserve_definition_sources(bytes)?;
        if let Err(error) = reserve_cells(c, inputs, None) {
            c.release_definition_sources(bytes);
            return Err(error);
        }
        if let Some((_, list)) = &result {
            // The list of the written formulas has to define, in the same
            // budget, before any destination changes.
            let probe = c.checkpoint();
            let temp = format!("\0spreadsheet{}", c.len());
            let defined = define_fill_result(c, &temp, list);
            c.discard_since(probe);
            if let Err(error) = defined {
                c.release_definition_sources(bytes);
                return Err(error);
            }
        }
        Ok::<_, String>((order, bytes))
    })();
    let (order, mut reserved) = match staged {
        Ok(staged) => staged,
        Err(error) => {
            c.discard_since(checkpoint);
            return Err(error);
        }
    };
    for index in order {
        let (address, formula) = &plan[index];
        let label = address.label();
        let line = match writes[index] {
            Write::SliderValue(value) => format!("{label} = {}", literal(value)),
            Write::Definition => definition_line(&label, formula, equation),
        };
        let slider = matches!(writes[index], Write::SliderValue(_));
        let kept = c
            .id(&label)
            .is_some_and(|id| !c.is_blank_cell(id) || c.is_named_blank_cell(id));
        let before = c.len();
        reserved -= formula.len();
        c.release_definition_sources(formula.len());
        let written = match writes[index] {
            Write::SliderValue(value) => {
                let slider = c.id(&label).expect("staged slider");
                c.assign_slider_number(slider, value)
                    .map(|_| None)
                    .map_err(|error| error.to_string())
            }
            // The conic of an equation is defined as its line defines it,
            // so that the journal replays what the fill made.
            Write::Definition if equation => script::define_cell_equation(c, &label, formula),
            Write::Definition => script::define_prepared_cell(c, &label, formula),
        };
        if written.is_err() {
            c.release_definition_sources(reserved);
        }
        let mut outputs = Vec::new();
        if let Some(id) = written? {
            if id.index() < before {
                outputs.push(c.label(id).to_owned());
            }
            outputs.extend(
                c.ids_from(before)
                    .filter(|&output| {
                        !c.label(output).starts_with('\0') && !c.is_blank_cell(output)
                    })
                    .map(|output| c.label(output).to_owned()),
            );
            for output in &outputs {
                let output = c.id(output).expect("the output of a fill");
                if output != id || !kept {
                    c.request_look(output, LookRequest::New);
                }
                c.request_look(output, LookRequest::Auxiliary);
            }
            if command == "$spreadsheetDrag" && !kept && c.kind(id) == Kind::Text {
                c.request_hidden(id);
            }
        }
        FILL_WRITES.with(|w| {
            w.borrow_mut().push(FillWrite {
                label,
                line,
                outputs,
                slider,
                look: looks.of(index),
            });
        });
    }
    match result {
        Some((label, list)) => define_fill_result(c, label, &list).map(Some),
        None => Ok(None),
    }
}

/// The list of the formulas a fill wrote: what `FillRow` and `FillColumn`
/// return, as `GeoElement[] ret = {list}`.
fn fill_result_source(plan: &[(Address, String)]) -> String {
    let mut list = String::from("{");
    for (_, formula) in plan {
        if list.len() > 1 {
            list.push_str(", ");
        }
        list.push_str(formula);
    }
    list.push('}');
    list
}

fn define_fill_result(c: &mut Construction, label: &str, list: &str) -> Result<Id, String> {
    c.reserve_definition_sources(list.len())?;
    let result = script::define_after_label(c, label, list)
        .and_then(|id| id.ok_or_else(|| "a fill result must be a list".into()));
    c.release_definition_sources(list.len());
    let id = result?;
    // The journal saves a fill through the definitions of what it made.
    c.remember_construction_source(id, list);
    Ok(id)
}

/// Stage the new dependencies together so a multi-cell cycle is refused
/// before changing any of the destinations. Parent cells are committed first.
fn stage_fill(
    c: &mut Construction,
    plan: &[(Address, String)],
    writes: &[Write],
    equation: bool,
    visited: &mut BTreeSet<Address>,
    inputs: &mut BTreeSet<Address>,
) -> Result<Vec<usize>, String> {
    let mut targets = BTreeMap::new();
    let mut slots = Vec::with_capacity(plan.len());
    for (address, _) in plan {
        let label = address.label();
        let existing = c.id(&label);
        if existing.is_none() {
            c.add_blank_cell(&label)?;
        }
        slots.push((c.id(&label).expect("registered cell"), existing.is_some()));
    }
    let start = c.len();
    let mut budget = MAX_CELLS_PER_OPERATION * 4;
    for (index, ((address, formula), &(slot, existing))) in plan.iter().zip(&slots).enumerate() {
        let label = address.label();
        if let Write::SliderValue(_) = writes[index] {
            // The slider keeps its definition and only its value changes.
            targets.insert(slot, (slot, index));
            continue;
        }
        prepare_cells(c, formula, Some(&label), visited, inputs)?;
        let temp = format!("\0spreadsheet{}", c.len());
        let before = c.len();
        let id = if equation {
            script::define_equation(c, &temp, formula)?
                .ok_or("the copy of an equation must return a curve")?
        } else {
            script::define_after_label(c, &temp, formula)?
                .ok_or("a fill formula must return a value")?
        };
        if existing {
            c.check_spreadsheet_replacement(slot, id)?;
            if c.ids_from(before).any(|id| !c.label(id).starts_with('\0')) {
                return Err(format!(
                    "object `{label}` already exists: a replacement must have one visible output"
                ));
            }
        }
        if c.len() - start > MAX_CELLS_PER_OPERATION * 4 {
            return Err(LIMIT.into());
        }
        let reads = c.reads(id);
        charge(&mut budget, reads.len())?;
        visit_cells(
            visited,
            reads
                .iter()
                .filter_map(|&parent| Address::parse(c.label(parent))),
        )?;
        targets.insert(slot, (id, index));
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Visit {
        Open,
        Closed,
    }
    let mut state = BTreeMap::new();
    let mut next = Vec::with_capacity(slots.len());
    for (slot, _) in slots {
        let mut pending = vec![(slot, false)];
        while let Some((id, visited)) = pending.pop() {
            charge(&mut budget, 1)?;
            if visited {
                state.insert(id, Visit::Closed);
                if let Some(&(_, index)) = targets.get(&id) {
                    next.push(index);
                }
            } else {
                match state.get(&id) {
                    Some(Visit::Closed) => continue,
                    Some(Visit::Open) => {
                        return Err("a fill would introduce a dependency cycle".into())
                    }
                    None => {}
                }
                state.insert(id, Visit::Open);
                pending.push((id, true));
                let definition = targets.get(&id).map_or(id, |&(definition, _)| definition);
                let parents = c.reads(definition);
                if parents.len() + pending.len() > budget {
                    return Err(LIMIT.into());
                }
                pending.extend(parents.into_iter().rev().map(|parent| (parent, false)));
            }
        }
    }
    Ok(next)
}

/// The arguments of a fill command.
struct FillArguments<'a> {
    command: &'a str,
    target: &'a str,
    source: &'a str,
    /// The dragged cell, whose own formula `source` is then. Without it the
    /// formula belongs to the first cell of the target (`drag_line`).
    dragged: Option<Address>,
}

impl<'a> FillArguments<'a> {
    fn new(command: &'a str, args: &[&'a str]) -> Result<Self, String> {
        let (target, source, dragged) = match *args {
            [target, source] => (target, source, None),
            [target, source, from] if command == "$spreadsheetDrag" => {
                let from = Address::parse(from).ok_or("expected the dragged cell")?;
                (target, source, Some(from))
            }
            _ => return Err(format!("{command} takes two arguments")),
        };
        Ok(Self {
            command,
            target,
            source,
            dragged,
        })
    }
}

fn plan_fill(
    c: &mut Construction,
    args: &FillArguments,
    visited: &mut BTreeSet<Address>,
    equation: &mut bool,
    looks: &mut FillLooks,
) -> Result<Vec<(Address, String)>, String> {
    FILL_STORES_UNDO.set(false);
    let &FillArguments {
        command,
        target,
        source,
        dragged,
    } = args;
    if command == "$spreadsheetDrag" {
        let (first, last) = target.split_once(':').ok_or("expected a drag range")?;
        // The drag of a conic carries its equation (`drag_line`). No other
        // formula has an equals sign of its own.
        *equation = is_equation_formula(source);
        let range = Range::parse(first, last)?;
        return match dragged {
            Some(from) => filled(range, |address| {
                moved_source(
                    source,
                    i32::from(address.column) - i32::from(from.column),
                    i32::from(address.row) - i32::from(from.row),
                )
            }),
            None => shifted_fill(range, source),
        };
    }
    let range = if command == "FillCells" && Address::parse(target).is_none() {
        let target = c
            .id(target)
            .filter(|&id| c.kind(id) == Kind::List)
            .and_then(|id| c.construction_source(id))
            .unwrap_or(target);
        let bounds = target.split_once(':').or_else(|| {
            let ("CellRange", args) = script::split_call(target)? else {
                return None;
            };
            match args.as_slice() {
                [first, last] | [first, last, _] => Some((*first, *last)),
                _ => None,
            }
        });
        bounds
            .map(|(a, b)| Range::parse(a.trim(), b.trim()))
            .transpose()?
    } else {
        None
    };
    let temp = format!("\0spreadsheet{}", c.len());
    // The locus and other directly named objects are already in the graph.
    let value = match c.id(source) {
        Some(id) => {
            visit_cells(visited, Address::parse(source))?;
            id
        }
        None => {
            let destination = range.map(|range| range.first.label());
            prepare_cells(
                c,
                source,
                destination.as_deref(),
                visited,
                &mut BTreeSet::new(),
            )?;
            match script::define_after_label(c, &temp, source) {
                Ok(Some(id)) => id,
                other => {
                    // `CmdFillCells.resArgs` evaluates an equation typed as
                    // the argument into an unlabelled line or conic, and
                    // `RelativeCopy.doCopyNoStoringUndoInfo0` copies its
                    // definition, the equation, with the offset from the
                    // first cell of the range: `FillCells(A2:A3, x^2 + y^2
                    // = B1)` makes `x² + y² = B1` and `x² + y² = B2`. Only
                    // a source that is no expression is read this way, so
                    // every other argument keeps its result and its error.
                    if let Some(range) = range.filter(|_| is_equation_formula(source)) {
                        let made = script::define_equation(c, &format!("{temp}equation"), source);
                        if matches!(made, Ok(Some(_))) {
                            *equation = true;
                            let source = split_cell_products(c, source.trim());
                            return shifted_fill(range, &source);
                        }
                    }
                    other?.ok_or("a fill source must return a value")?
                }
            }
        }
    };
    let elements = c.elements(value).map(|list| list.len());
    FILL_STORES_UNDO.set(elements.is_some_and(|len| len > 0 || command == "FillCells"));
    let mut budget = MAX_SOURCE_BYTES * 4;
    let mut plan = Vec::new();
    if command != "FillCells" {
        let index = match c.id(target).map(|id| c.value(id)) {
            Some(Value::Number(n)) => n,
            Some(_) => return Err("expected a row or column number".into()),
            None => {
                let id = expr::define(c, &format!("{temp}index"), target, false)?;
                match c.value(id) {
                    Value::Number(n) => n,
                    _ => return Err("expected a row or column number".into()),
                }
            }
        };
        let start = if command == "FillRow" {
            Address::from_numbers(1.0, index)
        } else {
            Address::from_numbers(index, 1.0)
        }
        .ok_or("invalid spreadsheet row or column")?;
        let list = c.elements(value).ok_or("expected a list to fill")?;
        if list.len() > MAX_CELLS_PER_OPERATION {
            return Err(LIMIT.into());
        }
        for (index, item) in list.iter().enumerate() {
            let offset = index as u16;
            let (columns, rows) = if command == "FillRow" {
                (offset, 0)
            } else {
                (0, offset)
            };
            let address = start.offset(columns, rows).ok_or(LIMIT)?;
            plan.push((
                address,
                element_source(c, item, &mut budget, Format::Source)?,
            ));
        }
        return Ok(plan);
    }

    if let Some(range) = range {
        if c.kind(value) == Kind::Locus {
            if range.width() != 2 {
                return Err("a locus fill needs two columns".into());
            }
            let points = c
                .locus(value)
                .filter(|points| points.defined)
                .ok_or("expected a defined locus")?;
            for (row, point) in points.points.iter().take(range.height() - 1).enumerate() {
                let row = range.first.row + row as u16;
                let column = range.first.column;
                plan.extend([
                    (Address { row, column }, literal_number(point.x)),
                    (
                        Address {
                            row,
                            column: column + 1,
                        },
                        literal_number(point.y),
                    ),
                ]);
            }
        } else if let Some(list) = c.elements(value) {
            if list.is_empty() {
                return Err("cannot fill a range with an empty list".into());
            }
            let columns = matrix_columns(list, &mut budget)?;
            let source = expr::literal_list_source(c, value).unwrap_or(source);
            let literals = script::split_list_literal(source);
            let rows = columns.and_then(|_| {
                literals.as_ref().map(|items| {
                    items
                        .iter()
                        .map(|item| script::split_list_literal(item))
                        .collect::<Vec<_>>()
                })
            });
            let mut elements = Vec::with_capacity(range.cell_count());
            for (index, address) in range.row_major().enumerate() {
                let (items, offset, sources) = if columns.is_some() {
                    let row = usize::from(address.row - range.first.row) % list.len();
                    let Some(expr::Element::List(items)) = list.get(row) else {
                        unreachable!("matrix rows checked")
                    };
                    let offset = usize::from(address.column - range.first.column) % items.len();
                    let sources = rows
                        .as_ref()
                        .and_then(|rows| rows.get(row))
                        .and_then(Option::as_deref);
                    (items, offset, sources)
                } else {
                    (list, index % list.len(), literals.as_deref())
                };
                let literal = sources.and_then(|sources| sources.get(offset)).copied();
                let named = items
                    .object(offset)
                    .map(|id| c.label(id))
                    .filter(|label| !label.starts_with('\0'));
                elements.push(named.map(str::to_owned));
                let formula = literal.or(named);
                let formula = if let Some(formula) = formula {
                    charge(&mut budget, formula.len())?;
                    formula.to_owned()
                } else {
                    element_source(
                        c,
                        items.get(offset).expect("fill element"),
                        &mut budget,
                        Format::Source,
                    )?
                };
                plan.push((address, formula));
            }
            *looks = FillLooks::Elements(elements);
        } else if let (Kind::Polygon, Value::Polygon { area }) = (c.kind(value), c.value(value)) {
            // A copy of a polygon is the number of its area
            // (`spreadsheet-inputfillpolygon`).
            if c.id(source).is_some() {
                *looks = FillLooks::Copies(c.label(value).to_owned());
            }
            for address in range.row_major() {
                plan.push((address, literal_number(area)));
            }
        } else if c.id(source).is_some() && c.is_equation_copy(value) {
            // `CmdFillCells` copies any object that is no list or locus with
            // `RelativeCopy.doCopyNoStoringUndoInfo0`: the definition, here
            // the equation, with its references moved by the offset from the
            // first cell of the range. The recorded `FillCells(A2:A3, A1)`
            // of `A1: x² + y² = B1` makes `x² + y² = B1` and `x² + y² = B2`,
            // and that of the line `A1: y = B1 x` makes `y = B1 x` and
            // `y = B2 x`.
            let formula = c
                .equation_copy_source(value)
                .ok_or_else(|| c.no_equation_source(value))?;
            *equation = true;
            *looks = FillLooks::Copies(c.label(value).to_owned());
            return shifted_fill(range, &formula);
        } else {
            let formula = if c.id(source).is_some() {
                *looks = FillLooks::Copies(c.label(value).to_owned());
                // A named input is copied from its definition. An unlabelled
                // expression is shifted from the first destination.
                match c.construction_source(value) {
                    Some(source) => source.to_owned(),
                    None => match c.text(value) {
                        Some(text) => quoted(text),
                        None => scalar_source(c, c.value(value), false)?,
                    },
                }
            } else {
                source.to_owned()
            };
            return shifted_fill(range, &split_cell_products(c, &formula));
        }
    } else {
        let start = Address::parse(target).ok_or("expected a cell or range to fill")?;
        let list = c.elements(value).ok_or("expected a list to fill a cell")?;
        if let Some(columns) = matrix_columns(list, &mut budget)? {
            if list.len().saturating_mul(columns) > MAX_CELLS_PER_OPERATION {
                return Err(LIMIT.into());
            }
            for (row, item) in list.iter().enumerate() {
                let expr::Element::List(items) = item else {
                    unreachable!("matrix rows checked")
                };
                for (column, item) in items.iter().enumerate() {
                    let address = start.offset(column as u16, row as u16).ok_or(LIMIT)?;
                    plan.push((
                        address,
                        element_source(c, item, &mut budget, Format::Source)?,
                    ));
                }
            }
        } else {
            if list.len() > MAX_CELLS_PER_OPERATION {
                return Err(LIMIT.into());
            }
            for (column, item) in list.iter().enumerate() {
                let address = start.offset(column as u16, 0).ok_or(LIMIT)?;
                plan.push((
                    address,
                    element_source(c, item, &mut budget, Format::Source)?,
                ));
            }
            // `CmdFillCells` starts with the last element of such a list.
            plan.reverse();
        }
    }
    Ok(plan)
}

fn matrix_columns(list: expr::List<'_>, budget: &mut usize) -> Result<Option<usize>, String> {
    let Some(expr::Element::List(row)) = list.get(0) else {
        return Ok(None);
    };
    if row.is_empty() {
        return Ok(None);
    }
    charge(budget, list.len())?;
    let columns = row.len();
    Ok(list
        .iter()
        .all(|item| matches!(item, expr::Element::List(row) if row.len() == columns))
        .then_some(columns))
}

pub(crate) fn charge(budget: &mut usize, amount: usize) -> Result<(), String> {
    *budget = budget.checked_sub(amount).ok_or(LIMIT)?;
    Ok(())
}

fn shifted_fill(range: Range, formula: &str) -> Result<Vec<(Address, String)>, String> {
    filled(range, |address| {
        shift(
            formula,
            address.column as i16 - range.first.column as i16,
            address.row as i16 - range.first.row as i16,
        )
    })
}

fn filled(
    range: Range,
    formula: impl Fn(Address) -> Result<String, String>,
) -> Result<Vec<(Address, String)>, String> {
    let mut plan = Vec::with_capacity(range.cell_count());
    let mut budget = MAX_SOURCE_BYTES * 4;
    for address in range.row_major() {
        let formula = formula(address)?;
        charge(&mut budget, formula.len())?;
        plan.push((address, formula));
    }
    Ok(plan)
}

#[derive(Clone, Copy)]
enum Format {
    Source,
    Display(AngleUnit),
}

fn angle_text(c: &Construction, value: f64, unit: AngleUnit, in_list: bool) -> String {
    let number = |n| c.format_display_number(n);
    match unit {
        AngleUnit::Degrees => format!("{}°", number(value.to_degrees())),
        AngleUnit::Radians if in_list => format!("{} rad", number(value)),
        AngleUnit::Radians => number(value),
        AngleUnit::DegreesMinutesSeconds if value.is_finite() => {
            crate::kernel::angle::degrees_minutes_seconds(value, number)
        }
        AngleUnit::DegreesMinutesSeconds => number(value),
    }
}

fn list_source(
    c: &Construction,
    list: expr::List<'_>,
    budget: &mut usize,
    format: Format,
) -> Result<String, String> {
    charge(budget, 2 + 2 * list.len())?;
    let mut output = String::from("{");
    for item in list.iter() {
        if output.len() > 1 {
            output.push_str(", ");
        }
        output.push_str(&element_source(c, item, budget, format)?);
    }
    output.push('}');
    Ok(output)
}

fn element_source(
    c: &Construction,
    item: expr::Element<'_>,
    budget: &mut usize,
    format: Format,
) -> Result<String, String> {
    match item {
        expr::Element::List(list) => list_source(c, list, budget, format),
        expr::Element::Text(text) => {
            charge(budget, text.len().saturating_mul(2) + 2)?;
            Ok(quoted(text))
        }
        expr::Element::Value(kind, value) => {
            let source = match value {
                Value::Number(n) if kind == Kind::Angle && n.is_finite() => match format {
                    Format::Display(unit) => angle_text(c, n, unit, true),
                    Format::Source => format!("{}°", literal_number(n.to_degrees())),
                },
                _ => scalar_source(c, value, !matches!(format, Format::Source))?,
            };
            charge(budget, source.len())?;
            Ok(source)
        }
    }
}

/// The source of a number, exactly.
pub fn literal(number: f64) -> String {
    literal_number(number)
}

fn literal_number(number: f64) -> String {
    if number.is_nan() {
        "?".into()
    } else if number.is_infinite() {
        if number.is_sign_negative() {
            "-Infinity"
        } else {
            "Infinity"
        }
        .into()
    } else {
        number.to_string()
    }
}

fn scalar_source(c: &Construction, value: Value, display: bool) -> Result<String, String> {
    let number = |n| {
        if display {
            c.format_display_number(n)
        } else {
            literal_number(n)
        }
    };
    Ok(match value {
        Value::Number(n) => number(n),
        Value::Bool(value) => value.to_string(),
        Value::Point { x, y } | Value::Vector { x, y } => format!("({}, {})", number(x), number(y)),
        Value::Undefined => "?".into(),
        _ => return Err("unsupported spreadsheet cell value".into()),
    })
}

const CIRCULAR: &str = "circular definition";

/// Whether a cell input names `label` (also as `$A$1`).
fn reads_name(body: &str, label: &str) -> bool {
    expr::lex::tokens(body).is_ok_and(|tokens| {
        tokens.iter().any(|token| {
            matches!(&token.tok, expr::lex::Tok::Name { text, call: false }
                if text.replace('$', "") == label)
        })
    })
}

/// Whether a definition names a cell outside a range (`A1:B2` does not
/// make the cells of the range).
pub fn names_cell(source: &str, label: &str) -> bool {
    use expr::lex::Tok;
    let Ok(tokens) = expr::lex::tokens(source) else {
        return false;
    };
    let ranged = |at: Option<&expr::lex::Token>| {
        at.is_some_and(|token| matches!(token.tok, Tok::Colon | Tok::Range))
    };
    // The calls the tokens are in; `CellRange` reads its cells by name.
    let mut calls: Vec<bool> = Vec::new();
    let mut call = false;
    for (at, token) in tokens.iter().enumerate() {
        match &token.tok {
            Tok::Name { text, call: true } => call = text == "CellRange",
            Tok::LParen => calls.push(std::mem::take(&mut call)),
            Tok::RParen => {
                calls.pop();
            }
            Tok::Name { text, call: false }
                if text.replace('$', "") == label
                    && !calls.last().copied().unwrap_or(false)
                    && !ranged(at.checked_sub(1).and_then(|before| tokens.get(before)))
                    && !ranged(tokens.get(at + 1)) =>
            {
                return true;
            }
            _ => call = false,
        }
    }
    false
}

/// Whether a cell input names an object, so that its value depends on it.
fn reads_objects(c: &Construction, body: &str) -> bool {
    expr::lex::tokens(body).map_or(true, |tokens| {
        tokens.iter().any(|token| {
            matches!(&token.tok, expr::lex::Tok::Name { text, call: false }
                if c.id(&text.replace('$', "")).is_some())
        })
    })
}

/// A refusal the edit must not turn into a text: a bound, or a definition
/// the kernel cannot install in the place of the cell.
fn is_refusal(error: &str) -> bool {
    error == LIMIT
        || error.contains("cannot be replaced in place")
        || error.contains("cannot be installed in place")
        || error.contains("requires the original")
        || error.contains("a tool made other objects with it")
        || error.contains("a replacement must have one visible output")
}

fn is_cycle(error: &str) -> bool {
    error.ends_with("cannot read itself") || error.ends_with("dependency cycle")
}

/// The text a cell keeps of an input that cannot be evaluated
/// (`prepareNewValue`): a leading quote goes with the last two characters.
fn failed_text(body: &str) -> String {
    if body.starts_with('"') {
        let chars: Vec<char> = body.chars().collect();
        if chars.len() < 3 {
            return String::new();
        }
        return chars[1..chars.len() - 2].iter().collect();
    }
    body.to_owned()
}

fn quoted(text: &str) -> String {
    format!(
        "\"{}\"",
        text.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\u{a}")
            .replace('\r', "\\u{d}")
    )
}

fn shift_reference(label: &str, columns: i16, rows: i16) -> Result<Option<String>, String> {
    Reference::parse(label)
        .map(|reference| reference.shifted(columns, rows).ok_or_else(|| LIMIT.into()))
        .transpose()
}

/// Make the cells read by an expression addressable before building its tree.
pub(crate) fn prepare(
    c: &mut Construction,
    source: &str,
    target: Option<&str>,
) -> Result<(), String> {
    prepare_cells(
        c,
        source,
        target,
        &mut BTreeSet::new(),
        &mut BTreeSet::new(),
    )
}

fn prepare_cells(
    c: &mut Construction,
    source: &str,
    target: Option<&str>,
    visited: &mut BTreeSet<Address>,
    inputs: &mut BTreeSet<Address>,
) -> Result<(), String> {
    use expr::lex::{tokens, Tok, Token};
    if !needs_preparation(target.unwrap_or_default(), source) {
        return Ok(());
    }
    if source.len() > MAX_SOURCE_BYTES {
        return Err(LIMIT.into());
    }
    let Ok(tokens) = tokens(source) else {
        return Ok(());
    };
    let parameters: BTreeSet<_> = target
        .and_then(script::split_call)
        .map(|(_, parameters)| parameters.into_iter().collect())
        .unwrap_or_default();
    let name = |token: &Token| match &token.tok {
        // A function parameter can have the spelling of a cell (`f(A1)`).
        Tok::Name { text, call: false } if !parameters.contains(text.as_str()) => {
            Address::parse(text)
        }
        _ => None,
    };
    let mut addresses = BTreeSet::new();
    let mut coordinate_work = MAX_SOURCE_BYTES;
    let mut remaining = MAX_CELLS_PER_OPERATION;
    let add_range =
        |addresses: &mut BTreeSet<_>, remaining: &mut usize, first, last| -> Result<(), String> {
            let range = Range::parse(first, last)?;
            charge(remaining, range.width() * range.height())?;
            addresses.extend(range.column_major());
            Ok(())
        };
    for (i, token) in tokens.iter().enumerate() {
        if let Tok::Name { text, call: false } = &token.tok {
            addresses.extend(name(token));
            if let Some(
                [Token {
                    tok: Tok::Colon, ..
                }, Token {
                    tok:
                        Tok::Name {
                            text: end,
                            call: false,
                        },
                    ..
                }],
            ) = tokens.get(i + 1..i + 3)
            {
                if name(token).is_some() {
                    add_range(&mut addresses, &mut remaining, text, end)?;
                }
            }
        }
        if let Tok::Name { text, call: true } = &token.tok {
            match text.as_str() {
                "Row" | "Column" | "ColumnName" => {
                    addresses.extend(tokens.get(i + 2).and_then(name));
                }
                "CellRange" => {
                    if let Some(
                        [Token {
                            tok: Tok::Name { text: a, .. },
                            ..
                        }, Token {
                            tok: Tok::Comma, ..
                        }, Token {
                            tok: Tok::Name { text: b, .. },
                            ..
                        }],
                    ) = tokens.get(i + 2..i + 5)
                    {
                        add_range(&mut addresses, &mut remaining, a, b)?;
                    }
                }
                "Cell" => {
                    let mut depth = 0;
                    for end in tokens.iter().skip(i + 1) {
                        charge(&mut coordinate_work, 1)?;
                        match end.tok {
                            Tok::LParen => depth += 1,
                            Tok::RParen => {
                                depth -= 1;
                                if depth == 0 {
                                    let call = &source[token.start..end.end];
                                    if let Some((_, args)) = script::split_call(call) {
                                        if let [column, row] = args.as_slice() {
                                            if let (Some(column), Some(row)) = (
                                                coordinate_value(c, column, &mut coordinate_work)?,
                                                coordinate_value(c, row, &mut coordinate_work)?,
                                            ) {
                                                addresses
                                                    .extend(Address::from_numbers(column, row));
                                            }
                                        }
                                    }
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => (),
            }
        }
        if addresses.len() > MAX_CELLS_PER_OPERATION {
            return Err(LIMIT.into());
        }
    }
    visit_cells(visited, addresses.iter().copied())?;
    inputs.extend(addresses.iter().copied());
    reserve_cells(c, addresses, target)
}

fn visit_cells(
    visited: &mut BTreeSet<Address>,
    cells: impl IntoIterator<Item = Address>,
) -> Result<(), String> {
    for address in cells {
        visited.insert(address);
        if visited.len() > MAX_CELLS_PER_OPERATION {
            return Err(LIMIT.into());
        }
    }
    Ok(())
}

fn reserve_cells(
    c: &mut Construction,
    cells: impl IntoIterator<Item = Address>,
    target: Option<&str>,
) -> Result<(), String> {
    for address in cells {
        let label = address.label();
        if target == Some(label.as_str()) {
            // A range may include its result cell. The parser will reject
            // that dependency when it cannot find the cell during definition.
            continue;
        }
        if c.id(&label).is_none() {
            c.add_blank_cell(&label)?;
        }
    }
    Ok(())
}

fn coordinate_value(
    c: &Construction,
    source: &str,
    budget: &mut usize,
) -> Result<Option<f64>, String> {
    charge(budget, source.len())?;
    expr::spreadsheet_coordinate(c, source, budget)
}

fn shift(source: &str, columns: i16, rows: i16) -> Result<String, String> {
    let mut shifted = String::new();
    let mut at = 0;
    for token in expr::lex::tokens(source)? {
        if let expr::lex::Tok::Name { text, call: false } = token.tok {
            if let Some(replacement) = shift_reference(&text, columns, rows)? {
                shifted.push_str(&source[at..token.start]);
                shifted.push_str(&replacement);
                at = token.end;
            }
        }
    }
    shifted.push_str(&source[at..]);
    Ok(shifted)
}

pub(crate) fn needs_preparation(target: &str, source: &str) -> bool {
    use expr::lex::{tokens, Tok, Token};

    if Address::parse(target).is_some() {
        return true;
    }
    // `Construction.lookupLabel` with `autoCreate`: a cell that an
    // expression reads becomes an empty cell when it does not exist.
    let reads_address = || {
        tokens(source).is_ok_and(|tokens| {
            tokens.iter().any(|token| {
                matches!(&token.tok, Tok::Name { text, call: false } if Address::parse(text).is_some())
            })
        })
    };
    if !source.contains([':', '$']) && !source.contains(|ch: char| ch.is_ascii_uppercase()) {
        return false;
    }
    if reads_address() {
        return true;
    }
    if !source.contains([':', '$'])
        && !["Cell(", "CellRange(", "Row(", "Column(", "ColumnName("]
            .iter()
            .any(|command| source.contains(command))
    {
        return false;
    }
    let Ok(tokens) = tokens(source) else {
        return false;
    };
    tokens.iter().any(|token| match &token.tok {
        Tok::Name { text, call: true } => matches!(
            text.as_str(),
            "Cell" | "CellRange" | "Row" | "Column" | "ColumnName"
        ),
        Tok::Name { text, call: false } => text.contains('$') && Address::parse(text).is_some(),
        _ => false,
    }) || tokens.windows(3).any(|window| {
        matches!(window, [Token { tok: Tok::Name { text: first, call: false }, .. },
            Token { tok: Tok::Colon, .. },
            Token { tok: Tok::Name { text: last, call: false }, .. }]
            if Address::parse(first).is_some() && Address::parse(last).is_some())
    })
}
