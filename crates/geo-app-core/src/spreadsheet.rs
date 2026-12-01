//! Selection and editing for the spreadsheet view.

use crate::app::App;

use geo_kernel::spreadsheet::{self, Address, MAX_ROWS};

mod analysis;
mod blocks;
mod edit;
mod import;
mod modes;
mod table;
pub(crate) mod trace;
pub use analysis::{
    Analysis, AnalysisError, PairedSummary, SampleSummary, Summary, SAMPLE_STATISTIC_INDICES,
    STATISTICS,
};
pub(crate) use blocks::Shift;
pub use blocks::{
    copy_cells, fill_down_target, fill_target, BlockError, Clip, Insert, MAX_BLOCK_CELLS,
    MAX_IMPORT_CELLS,
};
pub use edit::{block_error, free_boolean, Move};
pub use geo_import::{CellAlign, CellFormat, SpreadsheetTrace};
pub use import::is_table_file;
pub use modes::{can_create, AutoFunction, CreateKind, CreateOptions, ModeError, MAX_MODE_CELLS};
pub use trace::{trace_mode, TraceMode, TraceOption, MAX_TRACE_LIMIT};

#[derive(Debug)]
pub struct Editor {
    pub selected: Address,
    pub selection: Selection,
    pub range_extension_armed: bool,
    pub draft: String,
    pub focus: bool,
    pub reveal: bool,
    pub error: Option<String>,
    /// The dialog of a mode that makes an object of the selection.
    pub create: Option<CreateDialog>,
    /// The cell that waits for the range of a function.
    pub auto_target: Option<AutoTarget>,
    /// The dialog of the traced objects.
    pub trace: Option<TraceDialog>,
    /// The far end of the selection is to be scrolled into view.
    pub reveal_end: bool,
    /// Whether the keys edit the text of the cell (F2) and not the grid.
    pub editing: bool,
    /// The cells the clipboard holds.
    pub clip: Option<Clip>,
    tab_return: Option<u16>,
    original: String,
}

#[derive(Clone, Debug, Default)]
pub struct TraceDialog {
    pub selected: Option<String>,
    pub start_row: String,
    pub rows: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CreateDialog {
    pub kind: CreateKind,
    pub options: CreateOptions,
    pub name: String,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoTarget {
    pub function: AutoFunction,
    pub target: Address,
}

impl App {
    pub fn select_spreadsheet_cell(&mut self, selected: Address) {
        self.clear_spreadsheet_analysis_error();
        let input = self
            .wb
            .construction()
            .spreadsheet_input(selected)
            .map_or_else(String::new, std::borrow::Cow::into_owned);
        let clip = self.spreadsheet_editor.take().and_then(|old| old.clip);
        self.spreadsheet_editor = Some(Editor {
            selected,
            selection: Selection::cells(selected, selected),
            range_extension_armed: false,
            draft: input.clone(),
            original: input,
            focus: true,
            reveal: true,
            error: None,
            create: None,
            auto_target: None,
            trace: None,
            reveal_end: false,
            editing: false,
            clip,
            tab_return: None,
        });
    }

    /// Selects a block of cells, or whole columns or rows, and edits the
    /// first of them.
    pub fn select_spreadsheet_range(&mut self, selection: Selection) {
        let armed = self
            .spreadsheet_editor
            .as_ref()
            .and_then(|editor| editor.auto_target);
        if !self.commit_spreadsheet_input() {
            return;
        }
        self.select_spreadsheet_cell(selection.anchor);
        if let Some(editor) = &mut self.spreadsheet_editor {
            editor.selection = selection;
            editor.auto_target = armed;
            editor.reveal = false;
        }
    }

    /// The selection the modes of the toolbar work on.
    pub fn spreadsheet_selection(&self) -> Option<Selection> {
        self.spreadsheet_editor
            .as_ref()
            .map(|editor| editor.selection)
    }

    /// Opens the dialog of a mode that makes an object of the selection.
    pub fn open_spreadsheet_create(&mut self, kind: CreateKind) {
        self.cancel_spreadsheet_range_extension();
        if !self.commit_spreadsheet_input() {
            return;
        }
        let Some(editor) = &mut self.spreadsheet_editor else {
            return;
        };
        editor.auto_target = None;
        let options = CreateOptions::default();
        match modes::new_label(self.wb.construction(), editor.selection, kind, options) {
            Ok(name) => {
                editor.create = Some(CreateDialog {
                    kind,
                    options,
                    name,
                    error: None,
                });
            }
            Err(error) => editor.error = Some(mode_error(&error)),
        }
    }

    /// Confirms the dialog. It stays open if the object cannot be made.
    pub fn confirm_spreadsheet_create(&mut self) {
        let Some(editor) = &mut self.spreadsheet_editor else {
            return;
        };
        let Some(dialog) = &mut editor.create else {
            return;
        };
        let name = dialog.name.trim().to_owned();
        match self
            .wb
            .create_from_cells(editor.selection, dialog.kind, dialog.options, &name)
        {
            Ok(()) => editor.create = None,
            Err(error) => dialog.error = Some(mode_error(&error)),
        }
    }

    /// A function mode of the toolbar. With one cell selected, that cell
    /// waits for the range the user selects next.
    pub fn run_spreadsheet_function(&mut self, function: AutoFunction, shift: bool) {
        self.cancel_spreadsheet_range_extension();
        if !self.commit_spreadsheet_input() {
            return;
        }
        let Some(selection) = self.spreadsheet_selection() else {
            return;
        };
        let (first, last) = selection.bounds();
        if selection.kind == SelectionKind::Cells && first == last {
            let protected = modes::is_protected(&self.wb, first);
            if let Some(editor) = &mut self.spreadsheet_editor {
                editor.auto_target = (!protected).then_some(AutoTarget {
                    function,
                    target: first,
                });
            }
            return;
        }
        match self.wb.auto_function(selection, function, shift) {
            Ok(Some((first, last))) => {
                self.select_spreadsheet_range(Selection::cells(first, last));
            }
            Ok(None) => {}
            Err(error) => self.spreadsheet_error(mode_error(&error)),
        }
    }

    /// Ends the selection of the range a waiting cell takes.
    pub fn finish_spreadsheet_function(&mut self) {
        let Some(editor) = &mut self.spreadsheet_editor else {
            return;
        };
        let Some(AutoTarget { function, target }) = editor.auto_target.take() else {
            return;
        };
        let selection = editor.selection;
        match self.wb.auto_function_into(target, selection, function) {
            Ok(()) => self.select_spreadsheet_cell(target),
            Err(error) => self.spreadsheet_error(mode_error(&error)),
        }
    }

    fn spreadsheet_error(&mut self, error: String) {
        if let Some(editor) = &mut self.spreadsheet_editor {
            editor.error = Some(error);
        }
    }

    pub fn extend_spreadsheet_selection(&mut self, end: Address) {
        self.cancel_spreadsheet_range_extension();
        if self.commit_spreadsheet_input() {
            if let Some(editor) = &mut self.spreadsheet_editor {
                editor.selection.end = end;
                self.clear_spreadsheet_analysis_error();
            }
        }
    }

    fn clear_spreadsheet_analysis_error(&mut self) {
        if self.spreadsheet_analysis.is_err() {
            self.spreadsheet_analysis = Ok(None);
        }
    }

    pub fn launch_spreadsheet_analysis(&mut self) {
        self.launch_analysis(Analysis::new);
    }

    pub fn launch_paired_spreadsheet_analysis(&mut self) {
        self.launch_analysis(Analysis::new_paired);
    }

    pub fn launch_multiple_spreadsheet_analysis(&mut self) {
        self.launch_analysis(Analysis::new_multiple);
    }

    fn launch_analysis(&mut self, new: fn(Selection) -> Result<Analysis, AnalysisError>) {
        self.cancel_spreadsheet_range_extension();
        if !self.commit_spreadsheet_input() {
            return;
        }
        if let Some(editor) = &self.spreadsheet_editor {
            self.spreadsheet_analysis = new(editor.selection).and_then(|mut analysis| {
                analysis.refresh_active(self.wb.construction())?;
                Ok(Some(analysis))
            });
        }
    }

    pub fn sync_spreadsheet_document(&mut self) {
        if self.spreadsheet_document_generation != self.wb.document_generation {
            self.spreadsheet_document_generation = self.wb.document_generation;
            self.spreadsheet_editor = None;
            self.spreadsheet_analysis = Ok(None);
        }
    }

    pub fn submit_spreadsheet_input(&mut self) {
        self.cancel_spreadsheet_range_extension();
        let Some(editor) = self.spreadsheet_editor.as_ref() else {
            return;
        };
        let next = Address {
            row: editor.selected.row.saturating_add(1).min(MAX_ROWS),
            column: editor.tab_return.unwrap_or(editor.selected.column),
        };
        if self.commit_spreadsheet_input() {
            self.select_spreadsheet_cell(next);
        }
    }

    pub fn commit_spreadsheet_input(&mut self) -> bool {
        let Some(editor) = self.spreadsheet_editor.as_mut() else {
            return true;
        };
        if editor.draft == editor.original {
            return true;
        }
        if editor.draft.len() > spreadsheet::MAX_INPUT_BYTES {
            editor.error = Some("Wpis jest za długi.".into());
            return false;
        }
        let fill = editor
            .draft
            .strip_prefix('=')
            .map(str::trim)
            .filter(|line| spreadsheet::is_fill_line(line));
        let result = if let Some(command) = fill {
            self.wb.run_line(command)
        } else {
            self.wb
                .edit_spreadsheet_cell(editor.selected, &editor.draft)
        };
        match result {
            Ok(()) => {
                if fill.is_some() {
                    editor.draft = self
                        .wb
                        .construction()
                        .spreadsheet_input(editor.selected)
                        .map_or_else(String::new, std::borrow::Cow::into_owned);
                }
                editor.original.clone_from(&editor.draft);
                editor.error = None;
                true
            }
            Err(_) => {
                editor.error = Some("Sprawdź wpis i spróbuj ponownie.".into());
                false
            }
        }
    }

    pub(crate) fn reload_spreadsheet_selection(&mut self) {
        if let Some(editor) = &self.spreadsheet_editor {
            let selection = editor.selection;
            self.select_spreadsheet_cell(editor.selected);
            self.spreadsheet_editor.as_mut().unwrap().selection = selection;
        }
    }

    /// Whether keys go to the text of the cell: it was changed, or opened
    /// with F2.
    pub fn spreadsheet_text_active(&self) -> bool {
        self.spreadsheet_editor
            .as_ref()
            .is_some_and(|editor| editor.editing || editor.draft != editor.original)
    }

    pub fn cancel_spreadsheet_range_extension(&mut self) {
        if let Some(editor) = &mut self.spreadsheet_editor {
            editor.range_extension_armed = false;
        }
    }

    /// Forgets the cell that waits for the range of a function.
    pub fn cancel_spreadsheet_function(&mut self) {
        if let Some(editor) = &mut self.spreadsheet_editor {
            editor.auto_target = None;
        }
    }

    pub fn cancel_spreadsheet_edit(&mut self) {
        self.cancel_spreadsheet_range_extension();
        if let Some(editor) = self.spreadsheet_editor.as_mut() {
            editor.draft.clone_from(&editor.original);
            editor.error = None;
            editor.focus = false;
            editor.editing = false;
            editor.create = None;
            editor.auto_target = None;
        }
    }
}

fn mode_error(error: &ModeError) -> String {
    match error {
        ModeError::Range => "Zaznaczony zakres nie pasuje do tego narzędzia.".into(),
        ModeError::TooLarge => {
            format!("Zakres jest za duży (najwyżej {MAX_MODE_CELLS} komórek).")
        }
        ModeError::EmptyCell(address) => format!("Komórka {} jest pusta.", address.label()),
        ModeError::Value(address) => {
            format!("Nie można skopiować wartości komórki {}.", address.label())
        }
        ModeError::Label => "Ta nazwa jest zajęta lub niedozwolona.".into(),
        ModeError::Line(_) => "Nie udało się utworzyć obiektu.".into(),
    }
}

/// The anchor and far edge of a grid selection. The formula bar continues
/// to address its own active cell when the selection is extended.
#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub anchor: Address,
    pub end: Address,
    pub kind: SelectionKind,
}

/// What the ends of a selection span: a block of cells, or whole columns or
/// rows picked by their headers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionKind {
    #[default]
    Cells,
    Columns,
    Rows,
    All,
}

impl Selection {
    pub fn cells(anchor: Address, end: Address) -> Self {
        Self {
            anchor,
            end,
            kind: SelectionKind::Cells,
        }
    }

    pub fn bounds(self) -> (Address, Address) {
        (
            Address {
                column: self.anchor.column.min(self.end.column),
                row: self.anchor.row.min(self.end.row),
            },
            Address {
                column: self.anchor.column.max(self.end.column),
                row: self.anchor.row.max(self.end.row),
            },
        )
    }

    pub fn contains(self, address: Address) -> bool {
        let (first, last) = self.bounds();
        let columns = (first.column..=last.column).contains(&address.column);
        let rows = (first.row..=last.row).contains(&address.row);
        match self.kind {
            SelectionKind::Cells => columns && rows,
            SelectionKind::Columns => columns,
            SelectionKind::Rows => rows,
            SelectionKind::All => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::Workbench;

    #[test]
    fn fill_command_refreshes_the_editor_when_extending_selection() {
        let mut app = App::new(Workbench::from_script("A1 = 1").unwrap(), None);
        let a1 = Address::parse("A1").unwrap();
        let a2 = Address::parse("A2").unwrap();
        app.select_spreadsheet_cell(a1);
        app.spreadsheet_editor.as_mut().unwrap().draft = "=FillCells(A1:A2, 4)".into();
        app.extend_spreadsheet_selection(a2);
        let editor = app.spreadsheet_editor.as_ref().unwrap();
        let stored = app.wb.construction().spreadsheet_input(a1).unwrap();
        assert_eq!(app.wb.spreadsheet_display(a1), "4");
        assert_eq!(editor.draft, stored);
        assert_eq!(editor.original, stored);
        assert_eq!(editor.selected, a1);
        assert_eq!(editor.selection.bounds(), (a1, a2));
        assert!(editor.focus);
    }

    #[test]
    fn analysis_preserves_its_range_and_discards_stale_results() {
        let mut app = App::new(
            Workbench::from_script(
                "A1 = 1
A2 = 3",
            )
            .unwrap(),
            None,
        );
        let a1 = Address::parse("A1").unwrap();
        let a2 = Address::parse("A2").unwrap();
        let b2 = Address::parse("B2").unwrap();

        app.select_spreadsheet_cell(a1);
        app.spreadsheet_editor.as_mut().unwrap().draft = "2".into();
        app.extend_spreadsheet_selection(a2);
        assert_eq!(app.wb.spreadsheet_display(a1), "2");
        assert_eq!(app.spreadsheet_editor.as_ref().unwrap().selected, a1);
        let depth = app.wb.undo_depth();
        app.launch_spreadsheet_analysis();
        assert_eq!(app.wb.undo_depth(), depth);

        app.select_spreadsheet_cell(b2);
        let analysis = app.spreadsheet_analysis.as_mut().unwrap().as_mut().unwrap();
        assert_eq!(analysis.endpoints(), (a1, a2));
        assert_eq!(analysis.summary().unwrap().values, [2.0, 3.0]);
        app.wb.edit_spreadsheet_cell(a1, "2.000001").unwrap();
        assert_eq!(app.wb.spreadsheet_display(a1), "2");
        assert_eq!(
            analysis.refresh(app.wb.construction()).unwrap().values,
            [2.000001, 3.0]
        );
        app.wb.edit_spreadsheet_cell(a1, "").unwrap();
        assert_eq!(
            analysis.refresh(app.wb.construction()).unwrap_err(),
            AnalysisError::Cells
        );
        assert!(analysis.summary().is_none());
        assert!(app.wb.undo());
        assert!(analysis.refresh(app.wb.construction()).is_ok());

        app.select_spreadsheet_cell(a1);
        app.extend_spreadsheet_selection(b2);
        app.launch_spreadsheet_analysis();
        assert!(matches!(
            app.spreadsheet_analysis,
            Err(AnalysisError::Range)
        ));
        app.extend_spreadsheet_selection(Address::parse("A257").unwrap());
        assert!(matches!(app.spreadsheet_analysis, Ok(None)));
        app.launch_spreadsheet_analysis();
        assert!(matches!(
            app.spreadsheet_analysis,
            Err(AnalysisError::Range)
        ));
        app.select_spreadsheet_cell(a1);
        assert!(matches!(app.spreadsheet_analysis, Ok(None)));
        app.launch_spreadsheet_analysis();
        let relaunched = app.spreadsheet_analysis.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(relaunched.endpoints(), (a1, a1));

        app.spreadsheet_editor.as_mut().unwrap().draft =
            "x".repeat(spreadsheet::MAX_INPUT_BYTES + 1);
        app.launch_spreadsheet_analysis();
        let retained = app.spreadsheet_analysis.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(retained.endpoints(), (a1, a1));
        assert!(app.spreadsheet_editor.as_ref().unwrap().error.is_some());

        app.wb.load_script("A1 = 5").unwrap();
        app.sync_spreadsheet_document();
        assert!(matches!(app.spreadsheet_analysis, Ok(None)));
        assert!(app.spreadsheet_editor.is_none());
    }
}
