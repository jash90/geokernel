//! The look of the objects in cells where the recordings
//! `spreadsheet-drawn*` do not reach: the menu of the sheet, the lines of a
//! journal, and files from before cells were drawn.

use super::*;
use crate::spreadsheet::Selection;
use geo_kernel::spreadsheet::Address;

fn at(cell: &str) -> Address {
    Address::parse(cell).unwrap()
}

fn edited(edits: &[(&str, &str)]) -> Workbench {
    let mut wb = Workbench::default();
    for (cell, input) in edits {
        wb.edit_spreadsheet_cell(at(cell), input).unwrap();
    }
    wb
}

/// The flags of a cell: shown, with a label, auxiliary, locked.
fn flags(wb: &Workbench, cell: &str) -> [bool; 4] {
    let c = wb.construction();
    let id = c.id(cell).unwrap_or_else(|| panic!("no {cell}"));
    [
        wb.show_flag(id),
        c.drawing_style(id).show_label,
        wb.auxiliary_object(id),
        wb.is_fixed(id),
    ]
}

fn drawn(wb: &Workbench, cell: &str) -> bool {
    wb.is_euclidian_visible(wb.construction().id(cell).unwrap())
}

#[test]
fn the_menu_of_the_sheet_shows_and_hides_each_object_from_its_own_state() {
    let mut wb = edited(&[("A1", "(1,2)"), ("A2", "abc"), ("A3", "4")]);
    let all = Selection::cells(at("A1"), at("A3"));
    assert_eq!(wb.cell_menu_flags(all), [Some(true), Some(true)]);
    // A number has no drawing to show and an empty cell has no object.
    let one = |cell| Selection::cells(at(cell), at(cell));
    assert_eq!(wb.cell_menu_flags(one("A3"))[0], None);
    assert_eq!(wb.cell_menu_flags(one("B1")), [None; 2]);
    let (depth, _) = wb.undo_depth();
    wb.toggle_cell_objects(all);
    assert_eq!(wb.undo_depth().0, depth + 1);
    let shown = |wb: &Workbench| ["A1", "A2", "A3"].map(|cell| drawn(wb, cell));
    assert_eq!(shown(&wb), [false, true, true]);
    assert!(wb.undo());
    assert_eq!(shown(&wb), [true, false, false]);
    wb.toggle_cell_labels(all);
    assert_eq!(flags(&wb, "A1")[..2], [true, false]);
}

/// Cells were hidden before, with no word of being auxiliary.
#[test]
fn a_file_keeps_the_flags_of_its_cells() {
    let xml = r#"<geogebra format="5.0"><construction>
        <expression label="A1" exp="(1, 2)" type="point"/>
        <element type="point" label="A1"><show object="false" label="true"/><coords x="1" y="2" z="1"/></element>
        </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "sheet").unwrap();
    assert_eq!(flags(&wb, "A1"), [false, true, false, false]);
    let bytes = wb.export_ggb(None).unwrap();
    wb.load_bytes(&bytes, "sheet").unwrap();
    assert_eq!(flags(&wb, "A1"), [false, true, false, false]);
    // A new definition keeps them, a new cell is drawn.
    wb.edit_spreadsheet_cell(at("A1"), "(3,4)").unwrap();
    wb.edit_spreadsheet_cell(at("A2"), "(3,4)").unwrap();
    assert_eq!(flags(&wb, "A1"), [false, true, false, false]);
    assert_eq!(flags(&wb, "A2"), [true, true, true, false]);
}

#[test]
fn a_journal_keeps_the_flags_of_its_cells() {
    let journal = "# geokernel snapshot 1\nA1 = $cell(\"(1,2)\")\nA2 = $cell(\"abc\")\n\
                   A3 = $cell(\"\\\"abc\\\"\")\nSetVisibleInView(A1, 1, false)\n\
                   SetVisibleInView(A2, 1, false)\n";
    let mut wb = Workbench::default();
    assert!(wb.restore_text(journal).unwrap().is_empty());
    let kept = |wb: &Workbench| ["A1", "A2", "A3"].map(|cell| flags(wb, cell));
    let before = [
        [false, true, false, false],
        [false, false, false, false],
        [true, false, false, false],
    ];
    assert_eq!(kept(&wb), before);
    // A later step does not take up what the lines of the journal asked for.
    wb.edit_spreadsheet_cell(at("B1"), "(3,4)").unwrap();
    assert_eq!(kept(&wb), before);
    let text = wb.snapshot_text();
    assert_eq!(text.matches("$auxiliary(").count(), 1, "{text}");
    let mut again = Workbench::default();
    assert!(again.restore_text(&text).unwrap().is_empty());
    assert_eq!(kept(&again), before);
    assert_eq!(flags(&again, "B1"), [true, true, true, false]);
}

/// `AlgebraView` shows auxiliary objects only when it is asked to, in a group
/// of their own.
#[test]
fn the_algebra_view_lists_cells_with_the_auxiliary_objects() {
    use crate::options::Opt;
    let mut wb = edited(&[("A1", "(1,2)"), ("A2", "4")]);
    wb.run_line("P = A1 + (1, 1)").unwrap();
    wb.set_option(Opt::AlgebraSort, "0").unwrap();
    let rows = |wb: &mut Workbench| {
        wb.refresh_rows();
        let group = |row| match wb.row_group(row) {
            Some(AlgebraGroup::Dependency(n)) => n,
            _ => usize::MAX,
        };
        let rows = wb.shown_rows();
        rows.map(|row| (row.label.clone(), group(row)))
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&mut wb), [("P".to_owned(), 1)]);
    wb.set_option(Opt::Auxiliary, "true").unwrap();
    let all = [("P", 1), ("A1", 2), ("A2", 2)];
    assert_eq!(rows(&mut wb), all.map(|(label, n)| (label.to_owned(), n)));
}

/// The colour goes along with the label flag to an object of another kind.
#[test]
fn a_line_over_a_point_takes_its_colour() {
    let mut wb = edited(&[("A1", "(1,2)")]);
    let color = |wb: &Workbench| {
        let id = wb.construction().id("A1").unwrap();
        wb.palette().static_color(id)
    };
    let point = color(&wb);
    wb.edit_spreadsheet_cell(at("A1"), "y=x").unwrap();
    assert_eq!(color(&wb), point);
    assert!(flags(&wb, "A1")[1]);
    // The text of an input that cannot be read is a new object.
    wb.edit_spreadsheet_cell(at("A1"), "abc d").unwrap();
    assert_ne!(color(&wb), point);
    assert_eq!(flags(&wb, "A1"), [false, false, true, false]);
}

/// `FillCells` writes the elements of a list themselves over a range, which
/// have the colour of the list, and copies of them from a cell on.
#[test]
fn the_elements_of_a_list_keep_its_colour_over_a_range() {
    let color = |line: &str| {
        let mut wb = Workbench::default();
        wb.run_line(line).unwrap();
        let id = wb.construction().id("A1").unwrap();
        let color = wb.palette().static_color(id);
        [color.r, color.g, color.b]
    };
    assert_eq!(color("FillCells(A1:A2, {(1, 2), (3, 4)})"), [0, 100, 0]);
    let point = color("A1 = (1, 2)");
    assert_eq!(color("FillCells(A1, {(1, 2), (3, 4)})"), point);
    assert_eq!(color("FillRow(1, {(1, 2), (3, 4)})"), point);
}

/// A cell in a range that a formula reads is no object before it is typed.
#[test]
fn a_new_cell_of_a_range_is_drawn_whatever_kind_it_has() {
    for (input, shown) in [("5", false), ("(1,2)", true), ("\"abc\"", false)] {
        let mut wb = edited(&[("C1", "=Length($B$1:B3)")]);
        wb.edit_spreadsheet_cell(at("B2"), input).unwrap();
        assert_eq!(flags(&wb, "B2")[0], shown, "{input}");
        assert!(flags(&wb, "B2")[2], "{input}");
        assert_eq!(wb.spreadsheet_display(at("C1")), "1", "{input}");
    }
}

#[test]
fn a_typed_list_starts_hidden() {
    let mut wb = Workbench::default();
    wb.run_line("L = {(1, 2), (3, 4)}").unwrap();
    wb.run_line("n = 1").unwrap();
    wb.run_line("M = {(n, 2), (3, 4)}").unwrap();
    assert!(!drawn(&wb, "L"));
    assert!(drawn(&wb, "M"));
}
