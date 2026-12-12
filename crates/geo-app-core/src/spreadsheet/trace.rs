//! What an object writes into the sheet when it is traced.

use crate::workbench::Workbench;
use geo_import::SpreadsheetTrace;
use geo_kernel::algo::point::CoordMode;
use geo_kernel::kernel::{Construction, Id, Kind, Value};
use geo_kernel::spreadsheet::{Address, MAX_ROWS};

/// How an object can be traced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceMode {
    Values,
    Copy,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceOption {
    ColumnReset(bool),
    RowLimit(bool),
    ShowLabel(bool),
    TraceList(bool),
    Copy(bool),
    /// Counted from one.
    StartRow(u16),
    Rows(u16),
}

/// Rows a row limit can keep: the rows shift as one bounded operation.
pub const MAX_TRACE_LIMIT: u16 = 1024;
/// Values a trace list keeps.
pub const MAX_TRACE_LIST: usize = 1024;

pub fn trace_mode(wb: &Workbench, id: Id) -> Option<TraceMode> {
    let c = wb.construction();
    if Address::parse(c.label(id)).is_some() {
        return None;
    }
    match c.kind(id) {
        Kind::Point | Kind::Vector => Some(TraceMode::Both),
        // `GeoText.isSpreadsheetTraceable`: a text made of strings and a
        // number traces the number or a copy, any other one a copy
        Kind::Text if text_number(wb, id).is_some() => Some(TraceMode::Both),
        Kind::Text => Some(TraceMode::Copy),
        Kind::List => Some(members(wb, id).map_or(TraceMode::Copy, |members| {
            let copies = members
                .iter()
                .all(|&member| trace_mode(wb, member) == Some(TraceMode::Both));
            if copies {
                TraceMode::Both
            } else {
                TraceMode::Values
            }
        })),
        _ if number(c, id).is_some() => Some(TraceMode::Values),
        _ => None,
    }
}

/// The terms of a sum at its top level: `"v " + n + "cm"`.
fn sum_terms(source: &str) -> Vec<&str> {
    let mut terms = Vec::new();
    let (mut depth, mut quoted, mut start) = (0i32, false, 0);
    for (at, ch) in source.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '(' | '[' | '{' if !quoted => depth += 1,
            ')' | ']' | '}' if !quoted => depth -= 1,
            '+' if !quoted && depth == 0 => {
                terms.push(source[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    terms.push(source[start..].trim());
    terms
}

/// A dependent text of strings and numbers: the first number of it, which
/// a value trace takes, and the heading with ` ... ` in its place
/// (`AlgoDependentText.setSpreadsheetTraceableText`).
pub(crate) fn text_number(wb: &Workbench, id: Id) -> Option<(String, String)> {
    let c = wb.construction();
    if c.def(id).is_free() {
        return None;
    }
    let source = wb.definition(c.label(id))?;
    let terms = sum_terms(source);
    if terms.len() < 2 || !terms.iter().any(|term| term.starts_with('"')) {
        return None;
    }
    let numeric = |term: &str| match c.id(term) {
        Some(found) => number(c, found).is_some(),
        // a number or a command of numbers: `x(A)`, `Length(s)`
        None => !term.starts_with('"') && !term.is_empty(),
    };
    let at = terms.iter().position(|term| numeric(term))?;
    let heading: Vec<String> = terms
        .iter()
        .enumerate()
        .map(|(index, term)| {
            if index == at {
                "\" ... \"".to_owned()
            } else {
                (*term).to_owned()
            }
        })
        .collect();
    Some((terms[at].to_owned(), heading.join(" + ")))
}

/// The objects of `{A, n}`. Each of them has columns of its own.
pub(crate) fn members(wb: &Workbench, id: Id) -> Option<Vec<Id>> {
    let c = wb.construction();
    let source = wb.definition(c.label(id))?;
    let names = source.trim().strip_prefix('{')?.strip_suffix('}')?;
    let members: Option<Vec<Id>> = names.split(',').map(|name| c.id(name.trim())).collect();
    members.filter(|members| {
        members
            .iter()
            .all(|&m| !matches!(c.kind(m), Kind::List | Kind::Text) && trace_mode(wb, m).is_some())
    })
}

/// The number an object stands for (`NumberValue`). NaN when undefined.
fn number(c: &Construction, id: Id) -> Option<f64> {
    match c.value(id) {
        Value::Number(n) => Some(n),
        Value::Bool(on) => Some(f64::from(u8::from(on))),
        Value::Segment { x1, y1, x2, y2 } => {
            Some(geo_kernel::algo::measure::segment_length(x1, y1, x2, y2))
        }
        Value::PolyLine { length } | Value::Arc { length } => Some(length),
        Value::Polygon { area } | Value::Sector { area } => Some(area),
        _ => matches!(
            c.kind(id),
            Kind::Number | Kind::Angle | Kind::Segment | Kind::Polygon | Kind::PolyLine
        )
        .then_some(f64::NAN),
    }
}

/// The numbers of one row; `true` marks an angle.
pub(crate) fn values(wb: &Workbench, id: Id, out: &mut Vec<(f64, bool)>) {
    let c = wb.construction();
    match c.kind(id) {
        Kind::Point | Kind::Vector => {
            let (x, y) = match c.value(id) {
                Value::Point { x, y } | Value::Vector { x, y } => (x, y),
                Value::HomogeneousPoint { x, y, z } => (x / z, y / z),
                _ => (f64::NAN, f64::NAN),
            };
            out.push((x, false));
            out.push((y, c.kind(id) == Kind::Point && is_polar(c, id)));
        }
        Kind::List => {
            for member in members(wb, id).unwrap_or_default() {
                values(wb, member, out);
            }
        }
        kind => out.push((number(c, id).unwrap_or(f64::NAN), kind == Kind::Angle)),
    }
}

fn is_polar(c: &Construction, id: Id) -> bool {
    c.coordinate_mode(id) == Some(CoordMode::Polar)
}

/// The formulas of the column headings.
pub(crate) fn headings(wb: &Workbench, id: Id, copy: bool, out: &mut Vec<String>) {
    let c = wb.construction();
    let label = c.label(id);
    match c.kind(id) {
        _ if copy => out.push(format!("Name({label})")),
        Kind::Point | Kind::Vector => {
            out.push(format!("\"x(\" + Name({label}) + \")\""));
            out.push(format!("\"y(\" + Name({label}) + \")\""));
        }
        Kind::List => {
            for member in members(wb, id).unwrap_or_default() {
                headings(wb, member, false, out);
            }
        }
        Kind::Text => match text_number(wb, id) {
            Some((_, heading)) => out.push(heading),
            None => out.push(format!("Name({label})")),
        },
        _ => out.push(format!("Name({label})")),
    }
}

/// The right-hand side of the line of a cell that holds the number.
pub(crate) fn number_source(value: f64, angle: bool) -> String {
    match value {
        v if v.is_nan() => "?".into(),
        v if v.is_infinite() => if v > 0.0 { "∞" } else { "-∞" }.into(),
        v if angle => format!("{}°", v.to_degrees()),
        v => v.to_string(),
    }
}

/// The lines of a cell that holds a copy of the object.
pub(crate) fn copy_source(c: &Construction, id: Id) -> Option<String> {
    let source = c.object_literal(id, false)?;
    Some(if c.kind(id) == Kind::Vector {
        format!("Vector({source})")
    } else {
        source
    })
}

pub(crate) fn address(column: i32, row: i32) -> Option<Address> {
    Address::new(
        u16::try_from(column + 1).ok()?,
        u16::try_from(row + 1).ok()?,
    )
}

/// The fixed part of `SpreadsheetTraceManager.addSpreadsheetTraceGeo`.
pub(crate) fn place(trace: &mut SpreadsheetTrace, next_column: i32, width: i32) {
    if trace.column1 == -1 {
        trace.column1 = next_column;
    }
    trace.column2 = trace.column1 + if trace.copy { 0 } else { width - 1 };
    if trace.row1 == -1 {
        trace.row1 = 0;
    }
    trace.header = i32::from(trace.show_label) + i32::from(trace.trace_list);
    trace.row2 = if trace.row_limit {
        trace.row1 + trace.rows - 1 + trace.header
    } else {
        i32::from(MAX_ROWS)
    };
    trace.tracing_row = trace.row1;
}
