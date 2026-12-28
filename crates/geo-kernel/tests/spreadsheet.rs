use geo_kernel::spreadsheet::Address;
use geo_kernel::{script, Construction, Kind, Value};

fn assert_number(c: &Construction, label: &str, expected: f64) {
    let id = c.id(label).unwrap();
    assert!(
        c.value(id) == Value::Number(expected)
            || expected.is_nan() && c.value(id) == Value::Undefined,
        "{label}: expected {expected}, got {:?}",
        c.value(id)
    );
}

#[test]
fn cell_range_and_absolute_references() {
    let c = script::load("empty = CellRange(A1, A1)\nA1 = 2\nA2 = 3\nB1 = 5\nr = A1:B2\ns = CellRange(B2, A1)\nt = CellRange(C1, C2, \"numeric\")\nv = Sum($A$1:B2)").unwrap();
    assert_eq!(c.elements(c.id("empty").unwrap()).unwrap().len(), 1);
    assert_eq!(c.elements(c.id("r").unwrap()).unwrap().len(), 3);
    assert_eq!(c.elements(c.id("s").unwrap()).unwrap().len(), 3);
    assert_eq!(c.elements(c.id("t").unwrap()).unwrap().len(), 0);
    assert_number(&c, "v", 10.0);
}

#[test]
fn row_and_column() {
    let c = script::load("NTO9999 = 1\nNTP9999 = 1\nNTO10000 = 1\nr = Row(NTO9999)\ns = Row(NTP9999)\nt = Row(NTO10000)\nu = Row((1,1))\nv = Column(AA1)").unwrap();
    for label in ["s", "t", "u"] {
        assert_number(&c, label, f64::NAN);
    }
    assert_number(&c, "r", 9999.0);
    assert_number(&c, "v", 27.0);
}

#[test]
fn column_name() {
    let c = script::load("v = ColumnName(A1)\nw = ColumnName((1,1))").unwrap();
    assert_eq!(c.text(c.id("v").unwrap()), Some("A"));
    assert_eq!(c.text(c.id("w").unwrap()), None);
}

#[test]
fn cell_lookup() {
    let mut c = script::load("A1 = 3\nB1 = 4\nn = 1\nv = Cell(n, 1)\nw = Cell(42, 4)").unwrap();
    assert_number(&c, "v", 3.0);
    assert_number(&c, "w", f64::NAN);
    script::exec(&mut c, "n = 2").unwrap();
    assert_number(&c, "v", 4.0);
    script::exec(&mut c, "B1 = 7").unwrap();
    assert_number(&c, "v", 7.0);
}

#[test]
fn fill_row() {
    let c = script::load("FillRow(4, {1, 2, 3, 4, 5})").unwrap();
    assert_number(&c, "A4", 1.0);
    assert_number(&c, "E4", 5.0);
}

#[test]
fn fill_column() {
    let c = script::load("FillColumn(13, {1, 2, 3, 4, 5})").unwrap();
    assert_number(&c, "M1", 1.0);
    assert_number(&c, "M5", 5.0);
}

#[test]
fn fill_cells() {
    let c = script::load("FillCells(A1, {1,2,3,4,5})\nFillCells(A1, {{1,2},{3,4}})\nFillCells(A3:C4, {5,6})\nFillCells(F1:F2, A1+1)").unwrap();
    assert_number(&c, "E1", 5.0);
    assert_number(&c, "B2", 4.0);
    assert_number(&c, "A4", 6.0);
    assert_number(&c, "F1", 2.0);
    assert_number(&c, "F2", 4.0);
}

#[test]
fn rejects_oversized_ranges_and_fills_without_creating_cells() {
    let mut c = Construction::new();
    for line in [
        "v = A1:NTO9999",
        "v = CellRange(A1, NTO9999)",
        "FillCells(A1:NTO9999, 1)",
        "FillCells(A1:NTO9999, {1,2})",
        "$spreadsheetDrag(A1:A1025, 1)",
        "FillCells(NTO9999, {1,2})",
        "FillRow(1, Sequence(n,n,1,5000))",
        "FillColumn(1, Sequence(n,n,1,5000))",
        "FillCells(A1, Sequence(n,n,1,5000))",
    ] {
        let error = script::exec(&mut c, line).unwrap_err();
        assert!(error.contains("spreadsheet limit"), "{line}: {error}");
        assert!(c.is_empty(), "{line}");
    }
}

#[test]
fn a_fill_checks_a_cycle_across_all_destinations_before_replacing_them() {
    let mut c = script::load("B1 = 1\nB2 = 2\nB3 = 3\nB4 = 4").unwrap();
    let error = script::exec(&mut c, "FillCells(B2:B3, B1+B3)").unwrap_err();
    assert!(error.contains("dependency cycle"), "{error}");
    assert_number(&c, "B2", 2.0);
    assert_number(&c, "B3", 3.0);
    assert_eq!(c.len(), 4);
}

#[test]
fn repeated_ranges_and_editor_inputs_have_a_shared_bound() {
    use geo_kernel::spreadsheet::{Address, MAX_INPUT_BYTES};
    let mut c = Construction::new();
    let error = script::exec(&mut c, "h = Sum(A1:A600) + Sum(A1:A600)").unwrap_err();
    assert!(error.contains("spreadsheet limit"), "{error}");
    assert!(c.is_empty());
    let input = "x".repeat(MAX_INPUT_BYTES + 1);
    assert!(c
        .edit_spreadsheet_cell(Address::parse("A1").unwrap(), &input)
        .is_err());
    assert!(c.is_empty());
}

#[test]
fn lookup_limits_the_number_of_dynamic_dependencies() {
    let mut c = script::load("FillCells(A1:A1024, 1)\nB1 = 2\nn = 1").unwrap();
    let error = script::exec(&mut c, "v = Cell(n, 1)").unwrap_err();
    assert!(error.contains("spreadsheet limit"), "{error}");
    assert!(c.id("v").is_none());
}

#[test]
fn a_fill_bounds_dependency_walks_and_copied_text() {
    use std::fmt::Write as _;

    let mut source = String::from("a0 = 1\n");
    for index in 1..=4_200 {
        writeln!(source, "a{index} = a{} + 1", index - 1).unwrap();
    }
    let mut c = script::load(&source).unwrap();
    let error = script::exec(&mut c, "FillCells(A1:B1, a4200 + 1)").unwrap_err();
    assert!(error.contains("spreadsheet limit"), "{error}");
    assert!(c.spreadsheet_cells().next().is_none());

    let text = "abc".repeat(50);
    let error = script::exec(&mut c, &format!("FillCells(A1:Y40, \"{text}\")")).unwrap_err();
    assert!(error.contains("spreadsheet limit"), "{error}");
    assert!(c.spreadsheet_cells().next().is_none());
}

#[test]
fn a_lookup_observes_the_initial_address_even_when_created_later() {
    let mut c = script::load("n = 4\nv = Cell(n + 1, 1)\nw = v + 1").unwrap();
    assert_number(&c, "v", f64::NAN);
    script::exec(&mut c, "E1 = 9").unwrap();
    assert_number(&c, "v", 9.0);
    assert_number(&c, "w", 10.0);
    script::exec(&mut c, "E1 = 12").unwrap();
    assert_number(&c, "w", 13.0);
}

#[test]
fn rolling_back_a_later_cell_restores_its_lookup_and_dependents() {
    let mut c = script::load("n = 1\nA1 = 2\nv = Cell(n, 1)\nw = v + 1").unwrap();
    c.set_number(c.id("n").unwrap(), 5.0).unwrap();
    let before = c.checkpoint();
    script::exec(&mut c, "E1 = 9").unwrap();
    assert_number(&c, "w", 10.0);
    c.rollback(before).unwrap();
    assert_number(&c, "w", f64::NAN);
    script::exec(&mut c, "E1 = 2").unwrap();
    assert_number(&c, "w", 3.0);
}

#[test]
fn a_row_or_column_fill_sets_the_value_of_an_existing_slider() {
    // `setSpreadsheetCell` ends in `processReplace`, which sets the value of
    // an independent number instead of redefining the slider.
    let mut c = script::load("B1 = Slider(0,10)\nq = B1 * 2").unwrap();
    let (b1, q) = (c.id("B1").unwrap(), c.id("q").unwrap());
    script::exec(&mut c, "FillRow(1,{7,8})").unwrap();
    assert_number(&c, "A1", 7.0);
    assert_number(&c, "B1", 8.0);
    assert_eq!(c.id("B1"), Some(b1));
    assert_eq!(c.slider_bounds(b1), [Some(0.0), Some(10.0)]);
    assert_number(&c, "q", 16.0);
    script::exec(&mut c, "FillColumn(2,{9})").unwrap();
    assert_number(&c, "B1", 9.0);
    assert_eq!(c.slider_bounds(b1), [Some(0.0), Some(10.0)]);
    assert_number(&c, "q", 18.0);
    // An angle is a number of a compatible type: its value goes in radians.
    script::exec(&mut c, "FillColumn(2,{90°})").unwrap();
    assert_number(&c, "B1", std::f64::consts::FRAC_PI_2);
    assert_eq!(c.kind(b1), Kind::Number);
    assert_eq!(c.slider_bounds(b1), [Some(0.0), Some(10.0)]);
    // An undefined value keeps the slider too.
    script::exec(&mut c, "FillColumn(2,{0/0})").unwrap();
    assert_eq!(c.value(b1), Value::Undefined);
    assert_eq!(c.slider_bounds(b1), [Some(0.0), Some(10.0)]);
    assert_eq!(c.value(q), Value::Undefined);
}

#[test]
fn a_drag_sets_the_value_of_an_existing_slider() {
    // `RelativeCopy.updateOldValue` redefines in place, so a constant
    // replaces the slider's value and a formula the slider itself.
    use geo_kernel::spreadsheet::drag_line;
    let mut c = script::load(
        "A1 = 7\nA3 = 7\nA2 = $A$3 + 1\nB1 = Slider(0,10)\nB2 = Slider(0,10)\nq = B2 * 2",
    )
    .unwrap();
    let (b1, b2) = (c.id("B1").unwrap(), c.id("B2").unwrap());
    let line = drag_line(
        &c,
        Address::parse("A1").unwrap(),
        Address::parse("B1").unwrap(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(line, "$spreadsheetDrag(B1:B1, 7)");
    script::exec(&mut c, &line).unwrap();
    assert_number(&c, "B1", 7.0);
    assert_eq!(c.slider_bounds(b1), [Some(0.0), Some(10.0)]);
    let line = drag_line(
        &c,
        Address::parse("A2").unwrap(),
        Address::parse("B2").unwrap(),
    )
    .unwrap()
    .unwrap();
    script::exec(&mut c, &line).unwrap();
    assert_number(&c, "B2", 8.0);
    assert_eq!(c.slider_bounds(b2), [None, None]);
    assert_number(&c, "q", 16.0);
}

#[test]
fn a_value_assigned_outside_a_slider_interval_widens_its_literal_bounds() {
    // `GeoNumeric.extendMinMax`: the next 2, 5 or 10 times a power of ten,
    // or zero when that would cross it.
    let mut c = script::load("A1 = Slider(0,10)\nlo = 0\nhi = 10\na = Slider(lo,hi)").unwrap();
    let (a1, a) = (c.id("A1").unwrap(), c.id("a").unwrap());
    script::exec(&mut c, "FillRow(1,{50})").unwrap();
    assert_number(&c, "A1", 50.0);
    assert_eq!(c.slider_bounds(a1), [Some(0.0), Some(50.0)]);
    script::exec(&mut c, "FillRow(1,{-7})").unwrap();
    assert_eq!(c.slider_bounds(a1), [Some(-10.0), Some(50.0)]);
    script::exec(&mut c, "FillRow(1,{12.5})").unwrap();
    assert_eq!(c.slider_bounds(a1), [Some(-10.0), Some(50.0)]);
    // A typed assignment widens the same way.
    script::exec(&mut c, "b = Slider(0,10)").unwrap();
    script::exec(&mut c, "b = 12.5").unwrap();
    assert_eq!(c.slider_bounds(c.id("b").unwrap()), [Some(0.0), Some(20.0)]);
    script::exec(&mut c, "b = -0.5").unwrap();
    assert_eq!(
        c.slider_bounds(c.id("b").unwrap()),
        [Some(-0.5), Some(20.0)]
    );
    // Endpoints that name objects are not changeable and clamp the value
    // (`locus-sliderassign-008`).
    script::exec(&mut c, "a = 50").unwrap();
    assert_number(&c, "a", 10.0);
    assert_eq!(c.slider_bounds(a), [Some(0.0), Some(10.0)]);
}

#[test]
fn a_slider_replaced_by_another_definition_loses_its_bounds() {
    // `FillCells` removes the destination before it writes, and a value of
    // another type redefines the slider: neither keeps a slider.
    let mut c = script::load("B1 = Slider(0,10)\nq = B1 * 2\nB2 = Slider(0,10)\nB3 = Slider(0,10)")
        .unwrap();
    let (b1, b2, b3) = (
        c.id("B1").unwrap(),
        c.id("B2").unwrap(),
        c.id("B3").unwrap(),
    );
    script::exec(&mut c, "FillCells(A1:B1, 3)").unwrap();
    assert_number(&c, "A1", 3.0);
    assert_number(&c, "B1", 3.0);
    assert_eq!(c.id("B1"), Some(b1));
    assert_eq!(c.slider_bounds(b1), [None, None]);
    assert!(!c.has_slider_bounds(b1));
    // A dependent follows the value of the redefined cell.
    assert_number(&c, "q", 6.0);
    script::exec(&mut c, "FillCells(B2, {5})").unwrap();
    assert_number(&c, "B2", 5.0);
    assert_eq!(c.slider_bounds(b2), [None, None]);
    script::exec(&mut c, "FillCells(A3:B3, {5})").unwrap();
    assert_number(&c, "B3", 5.0);
    assert_eq!(c.slider_bounds(b3), [None, None]);
    // A value of another type redefines the slider in its place.
    script::exec(&mut c, "C1 = Slider(0,10)").unwrap();
    script::exec(&mut c, "A4 = Slider(0,10)").unwrap();
    script::exec(&mut c, "FillColumn(3,{\"text\"})").unwrap();
    assert_eq!(c.text(c.id("C1").unwrap()), Some("text"));
    assert!(!c.has_slider_bounds(c.id("C1").unwrap()));
    script::exec(&mut c, "FillRow(4,{(1,2)})").unwrap();
    assert_eq!(
        c.value(c.id("A4").unwrap()),
        Value::Point { x: 1.0, y: 2.0 }
    );
    assert!(!c.has_slider_bounds(c.id("A4").unwrap()));
}

#[test]
fn a_fill_that_cannot_replace_a_cell_changes_no_cells() {
    // A formula is compiled for the kind of its input: the fill is refused
    // before any destination changes.
    let mut c = script::load("A1 = Slider(0,10)\nq = A1 * 2\nB1 = 3\nr = B1 * 2").unwrap();
    let a1 = c.id("A1").unwrap();
    let error = script::exec(&mut c, "FillRow(1,{7,\"text\",1})").unwrap_err();
    assert!(
        error.contains("a dependent object requires the original cell kind"),
        "{error}"
    );
    assert_eq!(c.value(a1), Value::Number(0.0));
    assert_eq!(c.slider_bounds(a1), [Some(0.0), Some(10.0)]);
    assert_number(&c, "B1", 3.0);
    assert!(c.id("C1").is_none());
    // A slider that a formula reads cannot become a text either.
    let error = script::exec(&mut c, "FillRow(1,{\"text\"})").unwrap_err();
    assert!(
        error.contains("a dependent object requires the original cell kind"),
        "{error}"
    );
    assert_eq!(c.value(a1), Value::Number(0.0));
    assert_eq!(c.slider_bounds(a1), [Some(0.0), Some(10.0)]);
    assert_number(&c, "q", 0.0);
}

#[test]
fn a_labelled_fill_keeps_the_written_list_under_its_label() {
    // GeoGebra's fill commands return their list argument unlabelled. The
    // kernel keeps that return value under the label it was given, as an
    // independent list of the written values: nothing of the fill reads a
    // cell as the kind it had before, so A1 may become a text.
    use geo_kernel::expr::Element;
    let mut c = script::load("A1 = 3").unwrap();
    let r = script::exec(&mut c, r#"r = FillRow(1,{"text",A1^2})"#)
        .unwrap()
        .unwrap();
    assert_eq!(c.label(r), "r");
    assert_eq!(c.text(c.id("A1").unwrap()), Some("text"));
    assert_number(&c, "B1", 9.0);
    let list = c.elements(r).unwrap();
    assert!(matches!(list.get(0), Some(Element::Text("text"))));
    assert!(matches!(
        list.get(1),
        Some(Element::Value(Kind::Number, Value::Number(9.0)))
    ));
    // The list is what the fill wrote: it does not follow the cells.
    script::exec(&mut c, "B1 = 11").unwrap();
    assert_number(&c, "B1", 11.0);
    assert!(matches!(
        c.elements(r).unwrap().get(1),
        Some(Element::Value(Kind::Number, Value::Number(9.0)))
    ));
    script::exec(&mut c, "s = FillColumn(1,{7})").unwrap();
    assert_number(&c, "A1", 7.0);
    assert!(matches!(
        c.elements(c.id("s").unwrap()).unwrap().get(0),
        Some(Element::Value(Kind::Number, Value::Number(7.0)))
    ));
    // A label that names an object or a cell is refused.
    let error = script::exec(&mut c, "r = FillRow(1,{1})").unwrap_err();
    assert_eq!(error, "a fill result needs a fresh non-cell label");
    assert_eq!(c.elements(r).unwrap().len(), 2);
    let error = script::exec(&mut c, "A1 = FillRow(1,{1})").unwrap_err();
    assert_eq!(error, "a fill result needs a fresh non-cell label");
    assert_number(&c, "A1", 7.0);
}

#[test]
fn a_constant_assignment_sets_a_slider_and_another_definition_replaces_it() {
    // `processReplace`: an independent number of the same type sets the
    // value, anything else redefines the slider without its bounds.
    let mut c = script::load("a = Slider(0,10)\nb = 3").unwrap();
    let a = c.id("a").unwrap();
    assert!(script::is_slider_assignment(&c, "a = 3 + 5"));
    assert!(script::is_slider_assignment(&c, "a = sqrt(2)"));
    assert!(script::is_slider_assignment(&c, "a = 90°"));
    assert!(script::is_slider_assignment(&c, "a = 5!"));
    assert!(script::is_slider_assignment(&c, "a = nCr(5,2)"));
    assert!(!script::is_slider_assignment(&c, "a = b + 1"));
    assert!(!script::is_slider_assignment(&c, "a = ? + b"));
    // A command GeoGebra computes with an algorithm is dependent over
    // constants too: `Max(1,2)` replaces the slider.
    assert!(!script::is_slider_assignment(&c, "a = Max(1,2)"));
    script::exec(&mut c, "a = Max(1,2)").unwrap();
    assert_number(&c, "a", 2.0);
    assert!(!c.has_slider_bounds(a));
    script::exec(&mut c, "a = Slider(0,10)").unwrap();
    // CmdSlider reuses the result of Max and leaves its algorithm.
    // A constant therefore replaces the algorithm. The window shows
    // this new free number using the usual independent interval.
    assert!(!c.is_free_scalar(a));
    assert_number(&c, "a", 2.0);
    assert_eq!(c.slider_bounds(a), [Some(0.0), Some(10.0)]);
    assert!(!script::is_slider_assignment(&c, "a = 3 + 5"));
    script::exec(&mut c, "a = 3 + 5").unwrap();
    assert!(c.is_free_scalar(a));
    assert_number(&c, "a", 8.0);
    assert!(!c.has_slider_bounds(a));
    script::exec(&mut c, "a = Slider(0,10)").unwrap();
    assert!(script::is_slider_assignment(&c, "a = 3 + 5"));
    assert!(script::is_slider_assignment(&c, "a = sqrt(2)"));
    assert!(!script::is_slider_assignment(&c, "a = b + 1"));
    assert!(!script::is_slider_assignment(&c, "a = ? + b"));
    script::exec(&mut c, "a = 3 + 5").unwrap();
    assert_number(&c, "a", 8.0);
    assert_eq!(c.slider_bounds(a), [Some(0.0), Some(10.0)]);
    script::exec(&mut c, "a = sqrt(2)").unwrap();
    assert_number(&c, "a", std::f64::consts::SQRT_2);
    script::exec(&mut c, "a = ?").unwrap();
    assert_eq!(c.value(a), Value::Undefined);
    assert_eq!(c.slider_bounds(a), [Some(0.0), Some(10.0)]);
    script::exec(&mut c, "a = b + 1").unwrap();
    assert_number(&c, "a", 4.0);
    assert_eq!(c.slider_bounds(a), [None, None]);
    script::exec(&mut c, "b = 5").unwrap();
    assert_number(&c, "a", 6.0);
    script::exec(&mut c, "c = Slider(0,10)").unwrap();
    script::exec(&mut c, "c = \"text\"").unwrap();
    assert_eq!(c.text(c.id("c").unwrap()), Some("text"));
    assert!(!c.has_slider_bounds(c.id("c").unwrap()));
}

#[test]
fn range_and_dynamic_lookup_share_the_cell_budget() {
    let mut c = script::load("FillCells(A1:A1000, 1)\nn = 1").unwrap();
    let error = script::exec(&mut c, "v = Cell(n,1) + Sum(A1:A25)").unwrap_err();
    assert!(error.contains("spreadsheet limit"), "{error}");
    assert!(c.id("v").is_none());
}

#[test]
fn reserving_lookup_coordinates_charges_expanded_function_work() {
    use std::fmt::Write as _;

    let mut source = String::from("f0(x) = x\n");
    for i in 1..=13 {
        writeln!(source, "f{i}(x) = f{}(x) + f{}(x)", i - 1, i - 1).unwrap();
    }
    let mut c = script::load(&source).unwrap();
    let error = script::exec(&mut c, "v = Cell(f13(1) / 8192, 1)").unwrap_err();
    assert!(error.contains("spreadsheet limit"), "{error}");
    assert!(c.id("v").is_none());
    assert!(c.id("A1").is_none());
}

#[test]
fn a_range_keeps_its_budget_when_command_parsing_backtracks() {
    let c = script::load("FillCells(A1:A600, {1})\nv = Sum(A1:A600)\nn = Length(A1:A600)").unwrap();
    assert_number(&c, "v", 600.0);
    assert_number(&c, "n", 600.0);
}

#[test]
fn spreadsheet_watch_classification_spends_the_deletion_budget() {
    let c = script::load("A1 = 1\nB1 = 2\nn = 1\nv = Cell(n,1)\nw = Cell(n,1)+B1").unwrap();
    let b1 = c.id("B1").unwrap();
    let v = c.id("v").unwrap();
    let w = c.id("w").unwrap();
    let mut remaining = 100;
    assert!(c.outlives(v, b1, &mut remaining).unwrap());
    assert!(remaining < 100);
    assert!(!c.outlives(w, b1, &mut remaining).unwrap());
    assert!(c.outlives(v, b1, &mut 0).is_err());
}

#[test]
fn fill_counts_distinct_source_cells_across_shifted_formulas() {
    let mut c = Construction::new();
    let before = c.len();
    let error = script::exec(&mut c, "FillCells(A1:B1,Sum(C1:C600))").unwrap_err();
    assert_eq!(error, "spreadsheet limit exceeded");
    assert_eq!(c.len(), before);
    assert_eq!(c.spreadsheet_cells().count(), 0);

    script::exec(&mut c, "FillCells(B1:B2,Sum(C1:C600))").unwrap();
    assert_eq!(c.spreadsheet_display(Address::parse("B1").unwrap()), "0");
    assert_eq!(c.spreadsheet_display(Address::parse("B2").unwrap()), "0");
}

#[test]
fn a_table_text_prints_a_function_cell_as_latex() {
    // `AlgoTableText` writes `toLaTeXString(false)` of each object.
    let mut c = Construction::new();
    for (cell, input) in [("A1", "name"), ("B1", "x^2"), ("A2", "p"), ("B2", "=1/3")] {
        c.edit_spreadsheet_cell(Address::parse(cell).unwrap(), input)
            .unwrap();
    }
    assert_eq!(c.kind(c.id("B1").unwrap()), Kind::Function);
    script::exec(&mut c, "t = TableText({{A1, B1}, {A2, B2}}, \"|_ll\")").unwrap();
    let text = c.text(c.id("t").unwrap()).unwrap();
    assert!(text.contains("{x^{2}}"), "{text}");
    assert!(!text.contains('?'), "{text}");
}
