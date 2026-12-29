//! The recorded actions of the spreadsheet toolbar and the block edits of
//! the grid.

use std::collections::BTreeMap;

use geo_app_core::properties::Field;
use geo_app_core::spreadsheet::{
    copy_cells, AutoFunction, Clip, CreateKind, CreateOptions, Insert, Selection, TraceOption,
};
use geo_app_core::workbench::Workbench;
use geo_import::SpreadsheetTrace;
use geo_kernel::spreadsheet::Address;
use serde::Deserialize;

use crate::model::{SpreadsheetAction, SpreadsheetStep};

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SheetFields {
    pub mode: Option<String>,
    pub at: Option<String>,
    pub at_end: Option<String>,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub by_value: bool,
    #[serde(default)]
    pub by_column: bool,
    #[serde(default)]
    pub right_to_left: bool,
    #[serde(default)]
    pub transpose: bool,
    #[serde(default)]
    pub csv: bool,
    #[serde(default)]
    pub columns: bool,
    /// The traced or moved object.
    pub object: Option<String>,
    pub start_column: Option<u16>,
    pub start_row: Option<u16>,
    /// The value of a trace option: a flag or a number of rows.
    pub value: Option<serde_json::Value>,
    /// The positions of a drag or of the frames.
    pub samples: Option<Vec<Vec<f64>>>,
    /// The settings of each traced object.
    pub traces: Option<BTreeMap<String, TraceSnapshot>>,
    /// The text a copy or a cut put on the clipboard.
    pub clipboard: Option<String>,
    /// The labels of the objects that are not cells, in construction order.
    pub labels: Option<Vec<String>>,
    /// The definitions of the dependent objects.
    pub definitions: Option<BTreeMap<String, String>>,
    /// Which of the labelled objects the drawing shows.
    pub shown: Option<BTreeMap<String, bool>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraceSnapshot {
    column1: i32,
    column2: i32,
    row1: i32,
    row2: i32,
    tracing_row: i32,
    rows: i32,
    header: i32,
    column_reset: bool,
    row_limit: bool,
    show_label: bool,
    trace_list: bool,
    copy: bool,
    pause: bool,
}

impl From<&SpreadsheetTrace> for TraceSnapshot {
    fn from(t: &SpreadsheetTrace) -> Self {
        Self {
            column1: t.column1,
            column2: t.column2,
            row1: t.row1,
            row2: t.row2,
            tracing_row: t.tracing_row,
            rows: t.rows,
            header: t.header,
            column_reset: t.column_reset,
            row_limit: t.row_limit,
            show_label: t.show_label,
            trace_list: t.trace_list,
            copy: t.copy,
            pause: t.pause,
        }
    }
}

pub fn is_trace_action(action: SpreadsheetAction) -> bool {
    use SpreadsheetAction::*;
    matches!(
        action,
        Trace | TraceOption | TraceErase | TraceRemove | TracePause | TraceMove | TraceAnimate
    )
}

pub fn is_sheet_action(action: SpreadsheetAction) -> bool {
    use SpreadsheetAction::*;
    matches!(
        action,
        Create
            | Auto
            | AutoTarget
            | Delete
            | Cut
            | Copy
            | Paste
            | Import
            | Fill
            | InsertLeft
            | InsertRight
            | InsertAbove
            | InsertBelow
            | DeleteColumns
            | DeleteRows
            | Fix
            | ShowObject
            | ShowLabel
    )
}

impl SheetFields {
    pub fn recorded(&self) -> bool {
        self.labels.is_some() && self.definitions.is_some() && self.shown.is_some()
    }

    /// What was recorded, what the document has, for each difference.
    pub fn differences(&self, document: &Workbench) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        let c = document.construction();
        if let Some(labels) = &self.labels {
            let actual: Vec<&str> = c
                .ids()
                .map(|id| c.label(id))
                .filter(|label| !label.starts_with(['\0', '$']) && Address::parse(label).is_none())
                .collect();
            if actual != *labels {
                out.push((
                    "labels".into(),
                    format!("{labels:?}"),
                    format!("{actual:?}"),
                ));
            }
        }
        if let Some(expected) = &self.traces {
            let actual: BTreeMap<String, TraceSnapshot> = document
                .traces()
                .map(|(label, trace)| (label.to_owned(), trace.into()))
                .collect();
            if actual != *expected {
                out.push((
                    "traces".into(),
                    format!("{expected:?}"),
                    format!("{actual:?}"),
                ));
            }
        }
        let plain = |text: &str| -> String { text.chars().filter(|ch| *ch != ' ').collect() };
        for (label, expected) in self.definitions.iter().flatten() {
            let actual = match Address::parse(label) {
                Some(address) => c
                    .spreadsheet_input(address)
                    .map(|input| input.trim_start_matches('=').to_owned()),
                None => document.definition(label).map(str::to_owned),
            };
            let same = actual.as_deref().is_some_and(|actual| {
                let actual = plain(actual).replace("^2", "²");
                actual.eq_ignore_ascii_case(&plain(expected))
            });
            if !same {
                out.push((
                    format!("definition of {label}"),
                    expected.clone(),
                    format!("{actual:?}"),
                ));
            }
        }
        for (label, &expected) in self.shown.iter().flatten() {
            let Some(id) = c.id(label) else { continue };
            // Lists and numbers are not drawn.
            use geo_kernel::Kind::{Angle, List, Number};
            if !matches!(c.kind(id), List | Number | Angle) && document.is_visible(id) != expected {
                out.push((
                    format!("visibility of {label}"),
                    expected.to_string(),
                    (!expected).to_string(),
                ));
            }
        }
        out
    }
}

/// The labelling of the recordings: `LabelSettings` starts with labels for
/// new points alone, and only the preferences of the desktop window change
/// that.
pub fn label_points_only(document: &mut Workbench) {
    let labeling = geo_app_core::options::Opt::Labeling;
    let set = document.set_option(labeling, "3");
    set.expect("a labelling style");
}

/// What was recorded, what the document has, for each flag that differs, and
/// for the order of the cells.
pub fn flag_differences(
    document: &Workbench,
    step: &SpreadsheetStep,
) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let c = document.construction();
    for (label, expected) in step.flags.iter().flatten() {
        let actual = c.id(label).map_or_else(
            || "no object".to_owned(),
            |id| {
                let set = [
                    (document.show_flag(id), "show"),
                    (document.is_euclidian_visible(id), "drawn"),
                    (c.drawing_style(id).show_label, "label"),
                    (document.auxiliary_object(id), "auxiliary"),
                    (document.is_fixed(id), "locked"),
                ];
                let set = set.into_iter().filter_map(|(on, flag)| on.then_some(flag));
                set.collect::<Vec<_>>().join(" ")
            },
        );
        if actual != *expected {
            out.push((format!("flags of {label}"), expected.clone(), actual));
        }
    }
    if let Some(expected) = &step.order {
        let cells = document.object_ids().map(|id| c.label(id));
        let actual: Vec<&str> = cells
            .filter(|label| Address::parse(label).is_some())
            .collect();
        if actual != *expected {
            out.push((
                "the order of the cells".into(),
                format!("{expected:?}"),
                format!("{actual:?}"),
            ));
        }
    }
    out
}

/// What one replay keeps between its actions.
#[derive(Default)]
pub struct Sheet {
    clip: Option<Clip>,
    /// The text on the clipboard.
    text: String,
}

impl Sheet {
    pub fn apply(
        &mut self,
        document: &mut Workbench,
        step: &SpreadsheetStep,
    ) -> Result<(), String> {
        if is_trace_action(step.action) {
            return trace(document, step);
        }
        let parse = |label: Option<&str>| label.and_then(Address::parse);
        let first = (step.action == SpreadsheetAction::Import).then_some("A1");
        let cell = parse(step.cell.as_deref().or(first)).ok_or("no cell")?;
        let selection = Selection::cells(cell, parse(step.target.as_deref()).unwrap_or(cell));
        let fields = &step.sheet;
        let mode = fields.mode.as_deref().unwrap_or_default();
        match step.action {
            SpreadsheetAction::Create => {
                let kind = match mode {
                    "list" => CreateKind::List,
                    "matrix" => CreateKind::Matrix,
                    "list_of_points" => CreateKind::ListOfPoints,
                    "table_text" => CreateKind::TableText,
                    "polyline" => CreateKind::PolyLine,
                    _ => return Err(format!("unknown mode {mode}")),
                };
                let options = CreateOptions {
                    by_value: fields.by_value,
                    by_column: fields.by_column,
                    right_to_left: fields.right_to_left,
                    transpose: fields.transpose,
                };
                document
                    .create_from_cells(selection, kind, options, "")
                    .map_err(failure)
            }
            SpreadsheetAction::Auto => document
                .auto_function(selection, function(mode)?, fields.shift)
                .map(|_| ())
                .map_err(failure),
            SpreadsheetAction::AutoTarget => {
                let at = parse(fields.at.as_deref()).ok_or("no target")?;
                document
                    .auto_function_into(at, selection, function(mode)?)
                    .map_err(failure)
            }
            SpreadsheetAction::Fix => document
                .edit_property(&[cell.label()], Field::Fixed, "true", None)
                .map_err(|error| format!("{error:?}")),
            SpreadsheetAction::Delete => {
                let (first, last) = selection.bounds();
                document.delete_cells(first, last, fields.columns)
            }
            SpreadsheetAction::Copy | SpreadsheetAction::Cut => {
                let clip = copy_cells(document, selection)
                    .map_err(failure)?
                    .ok_or("nothing to copy")?;
                if fields.clipboard.as_ref() != Some(&clip.text) {
                    return Err(format!("copied {:?}", clip.text));
                }
                self.text = clip.text.clone();
                if step.action == SpreadsheetAction::Copy {
                    self.clip = Some(clip);
                    return Ok(());
                }
                self.clip = Some(clip.into_cut());
                document.delete_selected_cells(selection).map_err(failure)
            }
            SpreadsheetAction::Paste => {
                if let Some(input) = &step.input {
                    self.text = input.clone();
                }
                document
                    .paste_cells(self.clip.as_ref(), &self.text, selection)
                    .map_err(failure)
            }
            SpreadsheetAction::Import => document
                .import_table(step.input.as_deref().unwrap_or_default())
                .map_err(failure),
            SpreadsheetAction::Fill => {
                let first = parse(fields.at.as_deref()).ok_or("no target")?;
                let last = parse(fields.at_end.as_deref()).ok_or("no target")?;
                document
                    .fill_cells(selection, (first, last))
                    .map_err(failure)
            }
            SpreadsheetAction::InsertLeft => insert(document, selection, Insert::Left),
            SpreadsheetAction::InsertRight => insert(document, selection, Insert::Right),
            SpreadsheetAction::InsertAbove => insert(document, selection, Insert::Above),
            SpreadsheetAction::InsertBelow => insert(document, selection, Insert::Below),
            SpreadsheetAction::ShowObject => {
                document.toggle_cell_objects(selection);
                Ok(())
            }
            SpreadsheetAction::ShowLabel => {
                document.toggle_cell_labels(selection);
                Ok(())
            }
            SpreadsheetAction::DeleteColumns => document.delete_columns(selection).map_err(failure),
            SpreadsheetAction::DeleteRows => document.delete_rows(selection).map_err(failure),
            action => Err(format!("{action:?} is not replayed")),
        }
    }
}

fn failure(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}

fn insert(document: &mut Workbench, selection: Selection, at: Insert) -> Result<(), String> {
    document
        .insert_cells(selection, at)
        .map_err(|error| format!("{error:?}"))
}

fn trace(document: &mut Workbench, step: &SpreadsheetStep) -> Result<(), String> {
    let fields = &step.sheet;
    let label = fields.object.as_deref().unwrap_or_default();
    let flag = || {
        fields
            .value
            .as_ref()
            .and_then(serde_json::Value::as_bool)
            .ok_or("no flag")
    };
    let rows = || {
        let value = fields.value.as_ref().and_then(serde_json::Value::as_u64);
        value
            .and_then(|rows| u16::try_from(rows).ok())
            .ok_or("no number of rows")
    };
    match step.action {
        SpreadsheetAction::Trace => {
            let at = fields
                .start_column
                .zip(fields.start_row)
                .and_then(|(column, row)| Address::new(column, row));
            document.add_trace(label, at)
        }
        SpreadsheetAction::TraceOption => {
            let option = match fields.mode.as_deref().unwrap_or_default() {
                "column_reset" => TraceOption::ColumnReset(flag()?),
                "row_limit" => TraceOption::RowLimit(flag()?),
                "show_label" => TraceOption::ShowLabel(flag()?),
                "trace_list" => TraceOption::TraceList(flag()?),
                "copy" => TraceOption::Copy(flag()?),
                "start_row" => TraceOption::StartRow(rows()?),
                "rows" => TraceOption::Rows(rows()?),
                mode => return Err(format!("unknown trace option {mode}")),
            };
            document.set_trace_option(label, option)
        }
        SpreadsheetAction::TraceErase => document.erase_trace(label),
        SpreadsheetAction::TraceRemove => document.remove_trace(label),
        SpreadsheetAction::TracePause => document.pause_traces(flag()?),
        SpreadsheetAction::TraceMove => {
            document.begin_gesture();
            move_object(document, fields)?;
            document.end_gesture();
            Ok(())
        }
        _ => {
            // The frames of a slider that plays.
            let id = document.construction().id(label).ok_or("no object")?;
            let samples = fields.samples.as_deref().unwrap_or_default();
            for sample in samples {
                document
                    .trace_test_frame(id, sample[0])
                    .then_some(())
                    .ok_or("the frame changes nothing")?;
            }
            Ok(())
        }
    }
}

fn move_object(document: &mut Workbench, fields: &SheetFields) -> Result<(), String> {
    let label = fields.object.as_deref().ok_or("no object")?;
    for sample in fields.samples.as_deref().unwrap_or_default() {
        let id = document.construction().id(label).ok_or("no object")?;
        let moved = match sample[..] {
            [value] => document.set_number(id, value),
            [x, y] => document.move_point(id, x, y),
            _ => false,
        };
        if !moved {
            return Err(format!("`{label}` did not move"));
        }
    }
    Ok(())
}

fn function(mode: &str) -> Result<AutoFunction, String> {
    Ok(match mode {
        "sum" => AutoFunction::Sum,
        "mean" => AutoFunction::Mean,
        "count" => AutoFunction::Count,
        "min" => AutoFunction::Min,
        "max" => AutoFunction::Max,
        _ => return Err(format!("unknown mode {mode}")),
    })
}
