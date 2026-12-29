// The modes follow GeoGebra's EUPL 1.2 SpreadsheetToolProcessor,
// SpreadsheetModeProcessor and CreateObjectModel.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! The modes of the spreadsheet toolbar: an object made of the selected
//! cells, and the sum, mean, count, minimum or maximum of them.

use std::collections::BTreeSet;

use geo_kernel::spreadsheet::Address;
use geo_kernel::{Construction, Kind, Value};

use super::{Selection, SelectionKind};
use crate::labels::{next_label, next_numbered};
use crate::workbench::{SheetChange, SheetLine, Workbench};

/// The cells one object may be made of.
pub const MAX_MODE_CELLS: usize = 1_024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateKind {
    List,
    ListOfPoints,
    Matrix,
    TableText,
    PolyLine,
}

impl CreateKind {
    pub const ALL: [Self; 5] = [
        Self::List,
        Self::ListOfPoints,
        Self::Matrix,
        Self::TableText,
        Self::PolyLine,
    ];
}

/// The choices of the dialog, with its defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreateOptions {
    /// Copies of the values instead of an object that follows the cells.
    pub by_value: bool,
    /// The order of a list: column by column instead of row by row.
    pub by_column: bool,
    /// The second column or row gives the x coordinates.
    pub right_to_left: bool,
    pub transpose: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoFunction {
    Sum,
    Mean,
    Count,
    Max,
    Min,
}

impl AutoFunction {
    pub const ALL: [Self; 5] = [Self::Sum, Self::Mean, Self::Count, Self::Max, Self::Min];

    fn command(self) -> &'static str {
        match self {
            Self::Sum => "Sum",
            Self::Mean => "Mean",
            Self::Count => "Length",
            Self::Max => "Max",
            Self::Min => "Min",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModeError {
    /// The mode does not take a selection of this shape.
    Range,
    /// More cells than `MAX_MODE_CELLS`.
    TooLarge,
    /// An empty cell in a matrix or a table.
    EmptyCell(Address),
    /// A copy of a value that has no literal.
    Value(Address),
    /// A name that is taken or is no label.
    Label,
    /// The kernel refused a line.
    Line(String),
}

/// The cells of `selection` that the sheet uses: a selection of whole rows
/// or columns ends at the last used cell.
pub(super) fn bounds(c: &Construction, selection: Selection) -> Option<(Address, Address)> {
    let used = (selection.kind != SelectionKind::Cells)
        .then(|| used(c))
        .flatten();
    range_bounds(selection, used)
}

fn range_bounds(selection: Selection, used: Option<Address>) -> Option<(Address, Address)> {
    let (mut first, mut last) = selection.bounds();
    match selection.kind {
        SelectionKind::Cells => {}
        SelectionKind::Columns => {
            first.row = 1;
            last.row = used?.row;
        }
        SelectionKind::Rows => {
            first.column = 1;
            last.column = used?.column;
        }
        SelectionKind::All => {
            first = Address { column: 1, row: 1 };
            last = used?;
        }
    }
    Some((first, last))
}

/// The last used column and row.
pub(super) fn used(c: &Construction) -> Option<Address> {
    c.spreadsheet_cells()
        .map(|(address, _)| address)
        .reduce(|a, b| Address {
            column: a.column.max(b.column),
            row: a.row.max(b.row),
        })
}

/// The addresses of a block, row by row or column by column.
pub(super) fn cells(first: Address, last: Address, by_column: bool) -> Vec<Address> {
    let columns = first.column..=last.column;
    let rows = first.row..=last.row;
    if by_column {
        columns
            .flat_map(|column| rows.clone().map(move |row| Address { column, row }))
            .collect()
    } else {
        rows.flat_map(|row| columns.clone().map(move |column| Address { column, row }))
            .collect()
    }
}

pub(super) fn size((first, last): (Address, Address)) -> (usize, usize) {
    (
        usize::from(last.column - first.column) + 1,
        usize::from(last.row - first.row) + 1,
    )
}

pub(super) fn block(
    c: &Construction,
    selection: Selection,
) -> Result<(Address, Address), ModeError> {
    let block = bounds(c, selection).ok_or(ModeError::Range)?;
    let (width, height) = size(block);
    if width * height > MAX_MODE_CELLS {
        return Err(ModeError::TooLarge);
    }
    Ok(block)
}

/// Whether the toolbar offers the mode for this selection.
pub fn can_create(c: &Construction, selection: Selection, kind: CreateKind) -> bool {
    can_create_from_ranges(c, &[selection], kind)
}

pub fn can_create_from_ranges(c: &Construction, ranges: &[Selection], kind: CreateKind) -> bool {
    match kind {
        CreateKind::List => list_cells(c, ranges, false).is_ok_and(|cells| !cells.is_empty()),
        CreateKind::ListOfPoints | CreateKind::PolyLine => point_pairs(c, ranges).is_ok(),
        CreateKind::Matrix | CreateKind::TableText => one_block(c, ranges).is_ok_and(|block| {
            cells(block.0, block.1, false)
                .into_iter()
                .all(|address| c.spreadsheet_cell(address).is_some())
        }),
    }
}

fn one_block(c: &Construction, ranges: &[Selection]) -> Result<(Address, Address), ModeError> {
    let [selection] = ranges else {
        return Err(ModeError::Range);
    };
    block(c, *selection)
}

/// SpreadsheetToolProcessor.createList walks the newest range first and
/// skips cells already visited in an overlapping range.
fn list_cells(
    c: &Construction,
    ranges: &[Selection],
    by_column: bool,
) -> Result<Vec<(Address, geo_kernel::Id)>, ModeError> {
    let mut remaining = MAX_MODE_CELLS;
    let mut visited = BTreeSet::new();
    let mut result = Vec::new();
    let used = ranges
        .iter()
        .any(|range| range.kind != SelectionKind::Cells)
        .then(|| used(c))
        .flatten();
    for &range in ranges {
        let (first, last) = range_bounds(range, used).ok_or(ModeError::Range)?;
        let (width, height) = size((first, last));
        remaining = remaining
            .checked_sub(width * height)
            .ok_or(ModeError::TooLarge)?;
        for address in cells(first, last, by_column) {
            if let Some(id) = c
                .spreadsheet_cell(address)
                .filter(|_| visited.insert(address))
            {
                result.push((address, id));
            }
        }
    }
    Ok(result)
}

/// The lines that make the object, its label last.
fn create_lines(
    c: &Construction,
    ranges: &[Selection],
    kind: CreateKind,
    options: CreateOptions,
) -> Result<Vec<String>, ModeError> {
    let taken = |label: &str| c.id(label).is_some();
    Ok(match kind {
        CreateKind::List => {
            let mut items = Vec::new();
            let mut lists = 0;
            for (address, id) in list_cells(c, ranges, options.by_column)? {
                lists += usize::from(c.kind(id) == Kind::List);
                items.push(if options.by_value {
                    c.spreadsheet_literal(address, false)
                        .ok_or(ModeError::Value(address))?
                } else {
                    address.label()
                });
            }
            let label = if lists != 0 && one_block(c, ranges).is_ok_and(|block| is_matrix(c, block))
            {
                next_numbered("m", taken)
            } else {
                next_label(Kind::List, taken)
            };
            vec![format!("{label} = {{{}}}", items.join(", "))]
        }
        CreateKind::Matrix => vec![format!(
            "{} = {}",
            next_numbered("m", taken),
            matrix_source(c, one_block(c, ranges)?, options)?
        )],
        CreateKind::TableText => {
            let block = one_block(c, ranges)?;
            let (width, height) = size(block);
            let columns = if options.transpose { height } else { width };
            vec![format!(
                "{} = TableText({}, \"|_{}\")",
                next_label(Kind::Text, taken),
                matrix_source(c, block, options)?,
                "l".repeat(columns)
            )]
        }
        CreateKind::ListOfPoints | CreateKind::PolyLine => {
            let (mut lines, labels) = point_lines(c, point_pairs(c, ranges)?, options)?;
            let points = labels.join(", ");
            lines.push(if kind == CreateKind::PolyLine {
                let label = next_label(Kind::PolyLine, taken);
                format!("{label} = PolyLine({{{points}}})")
            } else {
                format!("{} = {{{points}}}", next_label(Kind::List, taken))
            });
            lines
        }
    })
}

/// The label the new object gets unless the user changes it.
pub(super) fn new_label(
    c: &Construction,
    ranges: &[Selection],
    kind: CreateKind,
    options: CreateOptions,
) -> Result<String, ModeError> {
    let lines = create_lines(c, ranges, kind, options)?;
    let (label, _) = lines
        .last()
        .and_then(|line| line.split_once(" = "))
        .ok_or(ModeError::Range)?;
    Ok(label.to_owned())
}

/// Whether the cells are lists of one length.
fn is_matrix(c: &Construction, (first, last): (Address, Address)) -> bool {
    let mut width = None;
    cells(first, last, false)
        .into_iter()
        .filter_map(|address| c.spreadsheet_cell(address))
        .all(|id| {
            c.elements(id).is_some_and(|list| {
                !list.is_empty() && *width.get_or_insert(list.len()) == list.len()
            })
        })
}

fn matrix_source(
    c: &Construction,
    (first, last): (Address, Address),
    options: CreateOptions,
) -> Result<String, ModeError> {
    let item = |address: Address| {
        if c.spreadsheet_cell(address).is_none() {
            return Err(ModeError::EmptyCell(address));
        }
        if options.by_value {
            c.spreadsheet_literal(address, true)
                .ok_or(ModeError::Value(address))
        } else {
            Ok(address.label())
        }
    };
    let per_row = if options.transpose {
        usize::from(last.row - first.row) + 1
    } else {
        usize::from(last.column - first.column) + 1
    };
    let rows = cells(first, last, options.transpose)
        .chunks(per_row)
        .map(|row| {
            let items: Vec<_> = row.iter().copied().map(item).collect::<Result<_, _>>()?;
            Ok(format!("{{{}}}", items.join(", ")))
        })
        .collect::<Result<Vec<_>, ModeError>>()?;
    Ok(format!("{{{}}}", rows.join(", ")))
}

/// SpreadsheetToolProcessor.getPointListDimensions pairs values from two
/// columns over their common rows, or from the two rows of one block.
fn point_pairs(
    c: &Construction,
    ranges: &[Selection],
) -> Result<Vec<(Address, Address)>, ModeError> {
    let (first, last) = match ranges {
        [selection] => block(c, *selection)?,
        [a, b] => {
            let ((a_first, a_last), (b_first, b_last)) = (block(c, *a)?, block(c, *b)?);
            if a_first.column != a_last.column || b_first.column != b_last.column {
                return Err(ModeError::Range);
            }
            let left = a_first.column.min(b_first.column);
            let right = a_first.column.max(b_first.column);
            let top = a_first.row.max(b_first.row);
            let bottom = a_last.row.min(b_last.row);
            return Ok((top..=bottom)
                .map(|row| {
                    (
                        Address { column: left, row },
                        Address { column: right, row },
                    )
                })
                .collect());
        }
        _ => return Err(ModeError::Range),
    };
    let (width, height) = size((first, last));
    match (width, height) {
        (2, _) => Ok((first.row..=last.row)
            .map(|row| (Address { row, ..first }, Address { row, ..last }))
            .collect()),
        (_, 2) => Ok((first.column..=last.column)
            .map(|column| (Address { column, ..first }, Address { column, ..last }))
            .collect()),
        _ => Err(ModeError::Range),
    }
}

fn point_lines(
    c: &Construction,
    pairs: Vec<(Address, Address)>,
    options: CreateOptions,
) -> Result<(Vec<String>, Vec<String>), ModeError> {
    let numeric = |address| {
        c.spreadsheet_cell(address)
            .filter(|&id| matches!(c.kind(id), Kind::Number | Kind::Angle))
            .map(|id| (c.kind(id) == Kind::Angle, c.value(id)))
    };
    let mut lines = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut used = BTreeSet::new();
    for (x, y) in pairs {
        let (x, y) = if options.right_to_left {
            (y, x)
        } else {
            (x, y)
        };
        let (Some((x_angle, x_value)), Some((y_angle, y_value))) = (numeric(x), numeric(y)) else {
            continue;
        };
        let label = next_label(Kind::Point, |l| c.id(l).is_some() || used.contains(l));
        lines.push(if options.by_value {
            let literal = |address, value| match value {
                Value::Number(n) if n.is_finite() => Ok(n.to_string()),
                _ => Err(ModeError::Value(address)),
            };
            format!(
                "{label} = ({}, {})",
                literal(x, x_value)?,
                literal(y, y_value)?
            )
        } else {
            format!("{label} = ({}, {})", x.label(), y.label())
        });
        if x_angle || y_angle {
            lines.push(format!("$coordStyle({label}, polar)"));
        }
        used.insert(label.clone());
        labels.push(label);
    }
    Ok((lines, labels))
}

/// A change and the corners of the cells it writes.
type PlacedChange = (SheetChange, (Address, Address));

/// What a function mode does to the sheet: the change and the cells that
/// receive a result. `None` if the selection has no place for one.
pub(crate) fn auto_change(
    wb: &Workbench,
    selection: Selection,
    function: AutoFunction,
    shift: bool,
) -> Result<Option<PlacedChange>, ModeError> {
    if selection.kind != SelectionKind::Cells {
        return Ok(None);
    }
    let c = wb.construction();
    let (first, last) = block(c, selection)?;
    let (width, height) = size((first, last));
    let empty = |a: Address, b: Address| {
        cells(a, b, false)
            .iter()
            .all(|&address| c.spreadsheet_cell(address).is_none())
    };
    let rightwards = (height == 1 && width > 1) || (!(width == 1 && height > 1) && shift);
    // An empty last row or column of the selection takes the results itself.
    let target = if rightwards {
        let edge = Address {
            row: first.row,
            ..last
        };
        let column = last.column + u16::from(!empty(edge, last));
        Address {
            column,
            row: first.row,
        }
    } else {
        let edge = Address {
            column: first.column,
            ..last
        };
        let row = last.row + u16::from(!empty(edge, last));
        Address {
            column: first.column,
            row,
        }
    };
    if Address::new(target.column, target.row).is_none() {
        return Err(ModeError::Range);
    }
    let target_last = if rightwards {
        Address {
            row: last.row,
            ..target
        }
    } else {
        Address {
            column: last.column,
            ..target
        }
    };
    let mut change = SheetChange::default();
    let mut ok = true;
    for address in cells(target, target_last, false) {
        if c.spreadsheet_cell(address).is_some() {
            ok = !is_protected(wb, address);
            if ok {
                change.clear.push(address);
            }
        }
        if !ok {
            continue;
        }
        let (from, to) = if rightwards {
            (
                Address {
                    column: first.column,
                    ..address
                },
                (target.column > first.column).then(|| Address {
                    column: target.column - 1,
                    ..address
                }),
            )
        } else {
            (
                Address {
                    row: first.row,
                    ..address
                },
                (target.row > first.row).then(|| Address {
                    row: target.row - 1,
                    ..address
                }),
            )
        };
        change.lines.push(match to {
            Some(to) => function_line(c, function, address, from, to),
            // only the empty row itself is selected: nothing to count
            None => format!("{} = ?", address.label()).into(),
        });
    }
    Ok(Some((change, (target, target_last))))
}

fn function_line(
    c: &Construction,
    function: AutoFunction,
    target: Address,
    first: Address,
    last: Address,
) -> SheetLine {
    let label = target.label();
    if function == AutoFunction::Sum {
        // A sum of texts and numbers is refused: the target keeps the zero
        // it was made with.
        let mut texts = 0;
        let mut others = 0;
        for address in cells(first, last, false) {
            if let Some(id) = c.spreadsheet_cell(address) {
                if c.kind(id) == Kind::Text {
                    texts += 1;
                } else {
                    others += 1;
                }
            }
        }
        if texts != 0 && others != 0 {
            return format!("{label} = 0").into();
        }
    }
    SheetLine {
        line: format!(
            "{label} = {}({}:{})",
            function.command(),
            first.label(),
            last.label()
        ),
        fallback: Some(format!("{label} = ?")),
        optional: false,
    }
}

/// Whether the cell is protected against updates (`GeoElement.isProtected`).
/// Locked functions and equations still accept a new definition.
pub(crate) fn is_protected(wb: &Workbench, address: Address) -> bool {
    let c = wb.construction();
    c.spreadsheet_cell(address).is_some_and(|id| {
        wb.is_fixed(id)
            && !matches!(
                c.kind(id),
                Kind::Function | Kind::Line | Kind::Circle | Kind::Conic | Kind::ImplicitCurve
            )
    })
}

impl Workbench {
    /// Makes an object of the cells as one undo step. An empty `name` gives
    /// it the next free label.
    pub fn create_from_cells(
        &mut self,
        selection: Selection,
        kind: CreateKind,
        options: CreateOptions,
        name: &str,
    ) -> Result<(), ModeError> {
        self.create_from_ranges(&[selection], kind, options, name)
    }

    pub(crate) fn create_from_ranges(
        &mut self,
        ranges: &[Selection],
        kind: CreateKind,
        options: CreateOptions,
        name: &str,
    ) -> Result<(), ModeError> {
        let c = self.construction();
        let mut lines = create_lines(c, ranges, kind, options)?;
        if !name.is_empty() {
            let assignment = format!("{name} = ");
            let (_, points) = lines.split_last().ok_or(ModeError::Range)?;
            if c.id(name).is_some()
                || Address::parse(name).is_some()
                || points.iter().any(|line| line.starts_with(&assignment))
                || geo_kernel::script::assignment_label(&format!("{assignment}0")) != Some(name)
            {
                return Err(ModeError::Label);
            }
            if let Some(last) = lines.last_mut() {
                if let Some((_, definition)) = last.split_once(" = ") {
                    *last = format!("{name} = {definition}");
                }
            }
        }
        // `CreateObjectModel.addNewGeoToConstruction` shows what it made.
        self.change_sheet(&SheetChange {
            lines: lines.into_iter().map(SheetLine::from).collect(),
            shows: true,
            ..Default::default()
        })
        .map_err(ModeError::Line)
    }

    /// Writes the results beside the selection, as one undo step. Returns
    /// the cells that hold them.
    pub fn auto_function(
        &mut self,
        selection: Selection,
        function: AutoFunction,
        shift: bool,
    ) -> Result<Option<(Address, Address)>, ModeError> {
        let Some((change, target)) = auto_change(self, selection, function, shift)? else {
            return Ok(None);
        };
        self.change_sheet(&change).map_err(ModeError::Line)?;
        Ok(Some(target))
    }

    /// Writes the result of the cells of `selection` into `target`, as one
    /// undo step. A range that holds its own target makes it undefined.
    pub fn auto_function_into(
        &mut self,
        target: Address,
        selection: Selection,
        function: AutoFunction,
    ) -> Result<(), ModeError> {
        if is_protected(self, target) {
            return Err(ModeError::Range);
        }
        let (first, last) = block(self.construction(), selection)?;
        let inside = (first.column..=last.column).contains(&target.column)
            && (first.row..=last.row).contains(&target.row);
        let line = if inside {
            format!("{} = ?", target.label()).into()
        } else {
            function_line(self.construction(), function, target, first, last)
        };
        self.change_sheet(&SheetChange {
            clear: vec![target],
            lines: vec![line],
            ..Default::default()
        })
        .map_err(ModeError::Line)
    }
}
