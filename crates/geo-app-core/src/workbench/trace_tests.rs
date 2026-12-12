//! Tracing to the sheet: the journal, undo and the limits.

use super::*;
use crate::properties::Field;
use crate::spreadsheet::TraceOption;
use geo_kernel::spreadsheet::Address;

fn cells(wb: &Workbench) -> Vec<String> {
    let mut cells: Vec<_> = wb
        .construction()
        .spreadsheet_cells()
        .map(|(at, _)| format!("{}={}", at.label(), wb.spreadsheet_display(at)))
        .collect();
    cells.sort();
    cells
}

fn slider() -> Workbench {
    let mut wb = Workbench::from_script("n = Slider(0, 100, 1)").unwrap();
    wb.add_trace("n", None).unwrap();
    wb
}

fn drag(wb: &mut Workbench, values: impl IntoIterator<Item = u32>) {
    wb.begin_gesture();
    for value in values {
        let n = wb.construction().id("n").unwrap();
        assert!(wb.set_number(n, f64::from(value)));
    }
    wb.end_gesture();
}

#[test]
fn a_traced_drag_is_one_step_and_one_journal_entry_per_row() {
    let mut wb = slider();
    let (steps, _) = wb.undo_depth();
    let (_, before) = (0, wb.log.len());
    drag(&mut wb, 1..=50);
    assert_eq!(wb.undo_depth().0, steps + 1);
    // 50 rows and the last position of the slider.
    assert_eq!(wb.log.len(), before + 51);
    assert_eq!(cells(&wb).len(), 51);
    assert!(wb.undo());
    assert_eq!(cells(&wb), ["A1=n"]);
    assert!(wb.redo());
    assert_eq!(cells(&wb).len(), 51);
    assert_eq!(wb.trace("n").unwrap().tracing_row, 50);
}

#[test]
fn a_row_limit_bounds_the_journal_of_a_drag() {
    let mut wb = slider();
    wb.set_trace_option("n", TraceOption::Rows(3)).unwrap();
    wb.set_trace_option("n", TraceOption::RowLimit(true))
        .unwrap();
    drag(&mut wb, 1..=3);
    let full = (wb.log.len(), wb.construction().len());
    drag(&mut wb, (4..=90).chain(1..=90));
    assert_eq!((wb.log.len(), wb.construction().len()), full);
    assert_eq!(cells(&wb), ["A1=n", "A2=88", "A3=89", "A4=90"]);
    let (c, _) = wb.replay(&wb.log).unwrap();
    assert_eq!(c.spreadsheet_cells().count(), 4);
    assert!(wb.set_trace_option("n", TraceOption::Rows(2000)).is_err());
}

#[test]
fn rows_of_frames_survive_replays_and_go_with_the_step_before_them() {
    let mut wb = Workbench::default();
    let xml = "<geogebra><kernel/><construction>\
         <element type=\"numeric\" label=\"n\"><value val=\"0\"/>\
         <slider min=\"0\" max=\"10\" width=\"200\" x=\"40\" y=\"40\" horizontal=\"true\"/>\
         <animation step=\"1\" speed=\"1\" type=\"0\" playing=\"true\"/></element>\
         </construction></geogebra>";
    wb.load_bytes(xml.as_bytes(), "trace.ggb").unwrap();
    wb.run_line("A = (1, 1)").unwrap();
    wb.add_trace("n", None).unwrap();
    wb.set_animation_running(true);
    for _ in 0..200 {
        wb.animate(30.0);
    }
    let traced = cells(&wb);
    assert!(traced.len() > 3, "{traced:?}");
    let (steps, _) = wb.undo_depth();
    let a = wb.construction().id("A").unwrap();
    // A deletion replays the journal.
    assert!(wb.delete(a));
    assert_eq!(cells(&wb), traced);
    assert_eq!(wb.undo_depth().0, steps + 1);
    assert!(wb.undo());
    assert_eq!(cells(&wb), ["A1=n"]);
}

#[test]
fn a_cancelled_drag_takes_its_rows_away() {
    let mut wb = slider();
    wb.begin_gesture();
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 5.0));
    assert_eq!(cells(&wb).len(), 2);
    wb.cancel_gesture();
    assert_eq!(cells(&wb), ["A1=n"]);
    assert_eq!(wb.trace("n").unwrap().tracing_row, 0);
}

#[test]
fn a_deleted_object_is_no_longer_traced_until_undo() {
    let mut wb = slider();
    let n = wb.construction().id("n").unwrap();
    assert!(wb.delete(n));
    assert!(wb.trace("n").is_none());
    assert!(wb.undo());
    assert!(wb.trace("n").is_some());
}

#[test]
fn a_text_of_a_number_traces_the_number_and_functions_are_not_traced() {
    // `GeoText.isSpreadsheetTraceable`: a text of strings and a number
    // traces the number under the heading with ` ... ` in its place; one
    // without a number traces copies
    let mut wb = Workbench::from_script(
        "n = Slider(0, 9, 1)\nt = \"v \" + n\nu = Text(n)\nf(x) = x\nb = true\nA = (n, 1)\nw = \"x: \" + x(A)",
    )
    .unwrap();
    assert!(wb.add_trace("f", None).is_err());
    wb.add_trace("t", None).unwrap();
    wb.add_trace("b", None).unwrap();
    drag(&mut wb, 4..=5);
    assert_eq!(cells(&wb), ["A1=v  ... ", "A2=4", "A3=5", "B1=b"]);
    wb.add_trace("w", None).unwrap();
    drag(&mut wb, 6..=6);
    assert!(cells(&wb).contains(&"C2=6".to_owned()), "{:?}", cells(&wb));
    assert_eq!(
        crate::spreadsheet::trace::trace_mode(&wb, wb.construction().id("u").unwrap()),
        Some(crate::spreadsheet::trace::TraceMode::Copy)
    );
}

#[test]
fn a_renamed_object_stays_traced() {
    let mut wb = slider();
    wb.set_scripts_allowed(true);
    wb.run_command("Rename(n, \"count\")").unwrap();
    assert!(wb.trace("n").is_none());
    let id = wb.construction().id("count").unwrap();
    assert!(wb.set_number(id, 5.0));
    assert!(cells(&wb).contains(&"A2=5".to_owned()));
    assert!(wb.undo() && wb.undo());
    assert!(wb.trace("n").is_some());
}

#[test]
fn a_script_step_after_traced_frames_takes_the_rows_with_it() {
    let mut wb = Workbench::default();
    wb.load_script("n = Slider(0, 100, 1)\na = 1\nB = (0, 0)")
        .unwrap();
    wb.set_scripts_allowed(true);
    wb.attach_script("B", "click", "SetValue(a, a + 1)")
        .unwrap();
    wb.add_trace("n", None).unwrap();
    let n = wb.construction().id("n").unwrap();
    assert!(wb.trace_test_frame(n, 3.0));
    assert_eq!(cells(&wb).len(), 2);
    let value = |wb: &Workbench| {
        let c = wb.construction();
        c.value(c.id("a").unwrap())
    };
    assert!(wb.click("B", None).unwrap());
    assert!(wb.run_line("C = (2, 2)").is_ok());
    assert!(wb.undo());
    assert_eq!(value(&wb), Value::Number(2.0));
    assert!(wb.undo());
    assert_eq!(value(&wb), Value::Number(1.0));
    assert_eq!(cells(&wb), ["A1=n"]);
}

#[test]
fn a_script_that_changes_a_traced_object_writes_rows_in_its_step() {
    let mut wb = Workbench::default();
    wb.load_script("n = Slider(0, 100, 1)\nB = (0, 0)").unwrap();
    wb.set_scripts_allowed(true);
    wb.attach_script("B", "click", "SetValue(n, 7)\nSetValue(n, 8)")
        .unwrap();
    wb.add_trace("n", None).unwrap();
    let (steps, _) = wb.undo_depth();
    assert!(wb.click("B", None).unwrap());
    assert_eq!(cells(&wb), ["A1=n", "A2=7", "A3=8"]);
    assert_eq!(wb.undo_depth().0, steps + 1);
    assert!(wb.undo());
    assert_eq!(cells(&wb), ["A1=n"]);
}

#[test]
fn rows_of_scripted_frames_join_the_step_of_their_scripts() {
    let mut wb = Workbench::default();
    let xml = "<geogebra><kernel/><construction>\
         <element type=\"numeric\" label=\"n\"><value val=\"0\"/>\
         <slider min=\"0\" max=\"10\" width=\"200\" x=\"40\" y=\"40\" horizontal=\"true\"/>\
         <animation step=\"1\" speed=\"1\" type=\"0\" playing=\"true\"/></element>\
         </construction></geogebra>";
    wb.load_bytes(xml.as_bytes(), "trace.ggb").unwrap();
    wb.run_line("a = 0").unwrap();
    wb.set_scripts_allowed(true);
    wb.attach_script("n", "update", "SetValue(a, a + 1)")
        .unwrap();
    wb.add_trace("n", None).unwrap();
    wb.set_animation_running(true);
    for _ in 0..200 {
        wb.animate(30.0);
    }
    let a = |wb: &Workbench| {
        let c = wb.construction();
        match c.value(c.id("a").unwrap()) {
            Value::Number(value) => value,
            other => panic!("{other:?}"),
        }
    };
    let (rows, count) = (cells(&wb), a(&wb));
    assert!(rows.len() > 3 && count > 2.0, "{rows:?} {count}");
    assert!(wb.run_line("C = (2, 2)").is_ok());
    assert!(wb.undo());
    assert_eq!((cells(&wb), a(&wb)), (rows, count));
    assert!(wb.undo());
    assert_eq!((cells(&wb), a(&wb)), (vec!["A1=n".to_owned()], 0.0));
}

#[test]
fn a_cell_that_moves_keeps_its_breakpoint() {
    use crate::spreadsheet::Insert;
    let mut wb = Workbench::from_script("A1 = 5\nB1 = A1 + 1").unwrap();
    let id = wb.construction().id("A1").unwrap();
    wb.toggle_breakpoint(id);
    let at = geo_kernel::spreadsheet::Address::parse("A1").unwrap();
    wb.insert_cells(crate::spreadsheet::Selection::cells(at, at), Insert::Above)
        .unwrap();
    assert!(wb.log.protocol.breakpoints.contains("A2"));
    assert!(!wb.log.protocol.breakpoints.contains("A1"));
}

#[test]
fn a_script_pauses_the_traces_as_one_step() {
    let mut wb = slider();
    wb.set_scripts_allowed(true);
    drag(&mut wb, 1..=2);
    let before = cells(&wb);
    let (steps, _) = wb.undo_depth();
    wb.run_command("StartRecord(false)").unwrap();
    assert_eq!(wb.undo_depth().0, steps + 1);
    assert!(wb.trace("n").unwrap().pause);
    assert_eq!(cells(&wb), before);
    drag(&mut wb, 5..=6);
    assert_eq!(cells(&wb), before);
    wb.run_command("StartRecord()").unwrap();
    assert!(!wb.trace("n").unwrap().pause);
    assert_eq!(cells(&wb).len(), before.len() + 1);
    assert!(wb.undo());
    assert!(wb.trace("n").unwrap().pause);
    assert_eq!(cells(&wb), before);
    assert!(wb.redo());
    assert_eq!(cells(&wb).len(), before.len() + 1);
    // Without a trace it is no step.
    wb.remove_trace("n").unwrap();
    let depth = wb.undo_depth();
    wb.run_command("StartRecord(true)").unwrap();
    assert_eq!(wb.undo_depth(), depth);
}

#[test]
fn a_traced_copy_takes_the_look_of_its_object() {
    // `setTraceCellAsGeoCopy`: `setAllVisualProperties`, no label, auxiliary
    let mut wb = Workbench::from_script("n = Slider(0, 9, 1)\nP = (n, 1)").unwrap();
    let p = wb.construction().id("P").unwrap();
    wb.edit_property(&["P".into()], Field::Color, "#FF0000", None)
        .unwrap();
    wb.edit_property(&["P".into()], Field::PointSize, "7", None)
        .unwrap();
    wb.add_trace("P", None).unwrap();
    wb.set_trace_option("P", TraceOption::Copy(true)).unwrap();
    drag(&mut wb, 2..=3);
    let c = wb.construction();
    let copy = c.spreadsheet_cell(Address::parse("A3").unwrap()).unwrap();
    assert_ne!(copy, p);
    assert_eq!(
        wb.property_value(copy, Field::Color).to_uppercase(),
        "#FF0000"
    );
    assert_eq!(wb.property_value(copy, Field::PointSize), "7");
    assert_eq!(wb.property_value(copy, Field::ShowLabel), "false");
    assert_eq!(wb.property_value(copy, Field::Auxiliary), "true");
}
