//! Cells with equations in the kernel alone. The recordings of the same rules
//! are the golden topics `spreadsheet-equation*` and `spreadsheet-glued*`.

use crate::script::{exec, load, typed_cell_range_start};
use crate::{Construction, Value};

#[test]
fn a_typed_colon_between_two_cells_opens_a_range_not_a_label() {
    // Desktop at pin 112919f, after `B1=4`: these lines make no `A1`.
    for line in [
        "A1:B1*x^2+4*y^2=36",
        "A1: B1*x^2+4*y^2=36",
        "A1:B1 x^2+4 y^2=36",
        "  A1 : B1 * x^2 + 4 * y^2 = 36  # note: a = b",
        "B12:C3+x=y",
        // The later probes: an implicit product, absolute and mixed
        // names, a bare assignment, an index and a spaced parenthesis.
        "A1:B1 x+y=36",
        "A1:B1=3",
        "A1: B1 = 3",
        "A1:$B$1*x^2+4*y^2=36",
        "A1: $B$1*x^2 + 4*y^2 = 36",
        "A1:B$1*x^2+4*y^2=36",
        "A1: B$1*x^2 + 4*y^2 = 36",
        "A1:$B1*x^2+4*y^2=36",
        "A1:$B$1 x+y=36",
        "A1:$B$1=3",
        "A1:B$1=3",
        "A1:$B1=3",
        "A1:B1[1]=y",
        "A1:$B$1[1]=y",
        "A1:B1 (x)=y",
        "A1: B1 (x) = y",
        "A1:$B1 (x)=y",
    ] {
        assert_eq!(
            typed_cell_range_start(line),
            Some(line.trim_start().split([' ', ':']).next().unwrap()),
            "{line}"
        );
    }
    // The same probe: these lines define the conic `A1`.
    for line in [
        "A1:(B1)*x^2+4*y^2=36",
        "A1:4*y^2+B1*x^2=36",
        "A1:x^2*B1+4*y^2=36",
        "A1: x^2 + y^2 = B1",
        // A call right after the name, a longer name, parentheses.
        "A1:B1(x+1)+y^2=9",
        "A1:B1(x)=x^2",
        "A1:B1(x)=y",
        "A1:B1x^2+y^2=36",
        "A1:(B1)*x^2+y^2=36",
    ] {
        assert_eq!(typed_cell_range_start(line), None, "{line}");
    }
    // Labels that are no cells, ranges inside arguments, assignments
    // and the forms left as they were. The probes moved `A1: $B$1*…`,
    // `A1: B$1*…` and `A1: B1 = 3` to the ranges above.
    for line in [
        "c: B1*x^2 + 4*y^2 = 36",
        "a1: B1*x^2 + 4*y^2 = 36",
        "$A$1: B1*x^2 + 4*y^2 = 36",
        "A1: B1x^2 + 4*y^2 = 36",
        "A1: B1_2*x^2 + 4*y^2 = 36",
        "A1: B1(x) = y",
        "A1 = 7",
        "A1:$B$1",
        "A1:B1 (x)",
        "A1:B1[1]",
        "A1 := B1*x^2",
        "A1 = B1*x^2",
        "A1 = Sum(B1:B3)",
        "s = Sum(A1:B1) + 1",
        "Sum(A1:B1) = 3",
        "{A1:B1} = {1, 2}",
        "FillCells(A2:A3, A1)",
        "A1:B1",
        "A1:B1 + 1",
        "A1: \"B1 = 4\"",
        "t = \"A1:B1 = 4\"",
        "A1 = $cell(\"B1:C1*x = 2\")",
        "",
    ] {
        assert_eq!(typed_cell_range_start(line), None, "{line}");
    }
}

#[test]
fn the_journal_form_of_a_conic_cell_keeps_its_label() {
    // The journal and a saved document write `A1: B1*x^2 + …` for the
    // conic the user typed as `A1:(B1)*x^2 + …`: their reader takes the
    // colon as the label separator, whatever the typed rule says.
    let c = load("B1 = 4\nA1: B1*x^2 + 4*y^2 = 36").unwrap();
    assert_eq!(circle_cell(&c, "A1"), Some(9.0));
    assert!(!c.is_independent_equation(c.id("A1").unwrap()));
}

/// The right side `r` of the circle `x² + y² = r` in the cell `label`,
/// `None` when the cell holds no conic of an equation.
fn circle_cell(c: &Construction, label: &str) -> Option<f64> {
    let id = c.id(label).filter(|&id| c.is_equation_conic(id))?;
    let v = c.equation_coefficient_values(id)?;
    assert!((v[2] / v[0] - 1.0).abs() < 1e-9, "{label}: {v:?}");
    assert!(v[1].abs() < 1e-9 && v[3].abs() < 1e-9 && v[4].abs() < 1e-9);
    Some(((-v[5] / v[0]) * 1e9).round() / 1e9)
}

#[test]
fn fill_cells_copies_the_equation_of_a_conic_cell() {
    // The recording behind the row "Filling cells from a conic":
    // `CmdFillCells` copies `A1` with `RelativeCopy`, and the offset of
    // the references counts from the first cell of the range.
    let mut c = load("B1 = 4\nB2 = 9\nB3 = 16\nA1: x^2 + y^2 = B1").unwrap();
    assert_eq!(exec(&mut c, "FillCells(A2:A3, A1)").unwrap(), None);
    assert_eq!(circle_cell(&c, "A1"), Some(4.0));
    assert_eq!(circle_cell(&c, "A2"), Some(4.0));
    assert_eq!(circle_cell(&c, "A3"), Some(9.0));
    for label in ["A2", "A3"] {
        assert!(!c.is_independent_equation(c.id(label).unwrap()), "{label}");
    }
    // The copies are dependent conics: they follow their own cells.
    c.set_number(c.id("B2").unwrap(), 25.0).unwrap();
    assert_eq!(circle_cell(&c, "A3"), Some(25.0));
    assert_eq!(circle_cell(&c, "A2"), Some(4.0));
    c.set_number(c.id("B1").unwrap(), 1.0).unwrap();
    assert_eq!(circle_cell(&c, "A1"), Some(1.0));
    assert_eq!(circle_cell(&c, "A2"), Some(1.0));
    // A copy can be copied again.
    exec(&mut c, "FillCells(D1:D2, A3)").unwrap();
    assert_eq!(circle_cell(&c, "D1"), Some(25.0));
    assert_eq!(circle_cell(&c, "D2"), Some(16.0));
}

#[test]
fn a_conic_fill_keeps_absolute_and_mixed_references() {
    let mut c = load(
        "B1 = 4\nB2 = 9\nC1 = 1\nC2 = 2\nD1 = 3\nD2 = 7\n\
         A1: x^2 + y^2 = $B$1 + C$1 + $D1",
    )
    .unwrap();
    exec(&mut c, "FillCells(E2:F3, A1)").unwrap();
    // `$B$1` stays, `C$1` moves with the column, `$D1` with the row.
    assert_eq!(circle_cell(&c, "E2"), Some(4.0 + 1.0 + 3.0));
    assert_eq!(circle_cell(&c, "F2"), Some(4.0 + 3.0 + 3.0));
    assert_eq!(circle_cell(&c, "E3"), Some(4.0 + 1.0 + 7.0));
    assert_eq!(circle_cell(&c, "F3"), Some(4.0 + 3.0 + 7.0));
}

#[test]
fn a_free_conic_fills_with_its_present_equation() {
    let mut c = load("A1: x^2 + y^2 = 4").unwrap();
    exec(&mut c, "FillCells(A2:A3, A1)").unwrap();
    for label in ["A2", "A3"] {
        assert_eq!(circle_cell(&c, label), Some(4.0), "{label}");
        assert!(c.is_independent_equation(c.id(label).unwrap()), "{label}");
    }
    // A moved conic has lost the typed equation (`GeoConicND
    // .translate`): the copy is the conic where it is now.
    let a1 = c.id("A1").unwrap();
    c.set_equation_coefficients(a1, &[1.0, 0.0, 1.0, 0.0, 0.0, -36.0])
        .unwrap();
    exec(&mut c, "FillCells(C1:C2, A1)").unwrap();
    assert_eq!(circle_cell(&c, "C1"), Some(36.0));
    assert_eq!(circle_cell(&c, "C2"), Some(36.0));
    assert_eq!(circle_cell(&c, "A2"), Some(4.0));
}

#[test]
fn a_drag_line_of_a_conic_cell_shifts_its_equation() {
    use crate::spreadsheet::{drag_line, Address};

    // `RelativeCopy.doDragCopy` counts the offset from the source cell.
    let mut c = load("B1 = 4\nB2 = 9\nB3 = 16\nA1: x^2 + y^2 = B1").unwrap();
    let [a1, a3] = ["A1", "A3"].map(|cell| Address::parse(cell).unwrap());
    let line = drag_line(&c, a1, a3).unwrap().unwrap();
    exec(&mut c, &line).unwrap();
    assert_eq!(circle_cell(&c, "A2"), Some(9.0));
    assert_eq!(circle_cell(&c, "A3"), Some(16.0));
    // Numbers still drag as numbers.
    let b3 = Address::parse("B3").unwrap();
    let b4 = Address::parse("B4").unwrap();
    let line = drag_line(&c, b3, b4).unwrap().unwrap();
    exec(&mut c, &line).unwrap();
    assert_eq!(c.value(c.id("B4").unwrap()), Value::Number(16.0));
}

/// The slope `m` and the intercept `b` of the line `y = m x + b` in the
/// cell `label`, `None` when the cell holds no line of an equation.
fn line_cell(c: &Construction, label: &str) -> Option<(f64, f64)> {
    let id = c.id(label).filter(|&id| c.is_equation_line(id))?;
    let v = c.equation_coefficient_values(id)?;
    let round = |n: f64| (n * 1e9).round() / 1e9;
    Some((round(-v[0] / v[1]), round(-v[2] / v[1])))
}

/// Whether the line or conic in the cell `label` has no value: the
/// equation reads a cell that is empty.
fn undefined_cell(c: &Construction, label: &str) -> bool {
    let id = c.id(label).unwrap();
    !c.value(id).is_defined()
        || c.equation_coefficient_values(id)
            .is_none_or(|v| v.iter().any(|n| !n.is_finite()))
}

#[test]
fn fill_cells_copies_an_equation_typed_as_its_source() {
    // Probe of the pin: `FillCells(A2:A3, x^2 + y^2 = B1)` makes the
    // conics A2 and A3, which read B1 and B2. `resArgs` evaluates the
    // equation into an unlabelled conic and `RelativeCopy` copies its
    // definition with the offset from the first cell of the range.
    let mut c = load("B1 = 4\nB2 = 9\nB3 = 16").unwrap();
    assert_eq!(
        exec(&mut c, "FillCells(A2:A3, x^2 + y^2 = B1)").unwrap(),
        None
    );
    assert!(c.id("A1").is_none());
    assert_eq!(circle_cell(&c, "A2"), Some(4.0));
    assert_eq!(circle_cell(&c, "A3"), Some(9.0));
    for label in ["A2", "A3"] {
        assert!(!c.is_independent_equation(c.id(label).unwrap()), "{label}");
    }
    // Each copy follows its own predecessor.
    c.set_number(c.id("B2").unwrap(), 25.0).unwrap();
    assert_eq!(circle_cell(&c, "A2"), Some(4.0));
    assert_eq!(circle_cell(&c, "A3"), Some(25.0));
    // The copy kept its equation: it is a source like a typed cell.
    exec(&mut c, "FillCells(C1:C2, A3)").unwrap();
    assert_eq!(circle_cell(&c, "C1"), Some(25.0));
    assert_eq!(circle_cell(&c, "C2"), Some(16.0));
    // The equation of a line, with an absolute reference.
    exec(&mut c, "FillCells(D1:D2, y = B1*x + $B$3)").unwrap();
    assert_eq!(line_cell(&c, "D1"), Some((4.0, 16.0)));
    assert_eq!(line_cell(&c, "D2"), Some((25.0, 16.0)));
    // An expression is still shifted from the first destination.
    exec(&mut c, "FillCells(E1:E2, B1 + 1)").unwrap();
    assert_eq!(c.value(c.id("E1").unwrap()), Value::Number(5.0));
    assert_eq!(c.value(c.id("E2").unwrap()), Value::Number(26.0));
}

#[test]
fn a_copied_equation_reads_a_missing_cell_until_it_has_a_value() {
    // Probe of the pin: with `B2` missing, `FillCells(A2:A3, A1)` makes
    // A3 an undefined conic that reads the new empty cell B2
    // (`lookupLabel` with `autoCreate`), and `SetValue(B2, 1)` makes it
    // the circle of radius 1.
    let mut c = load("B1 = 4\nA1: x^2 + y^2 = B1").unwrap();
    exec(&mut c, "FillCells(A2:A3, A1)").unwrap();
    assert_eq!(circle_cell(&c, "A2"), Some(4.0));
    let a3 = c.id("A3").unwrap();
    let b2 = c.id("B2").expect("the copy made the cell it reads");
    assert!(c.is_equation_conic(a3));
    assert!(c.is_blank_cell(b2));
    assert!(c.reads(a3).contains(&b2));
    assert!(undefined_cell(&c, "A3"));
    exec(&mut c, "B2 = 1").unwrap();
    assert_eq!(circle_cell(&c, "A3"), Some(1.0));
    assert_eq!(circle_cell(&c, "A2"), Some(4.0));

    // The line the fill wrote is read again without the cell: this is
    // what the journal and a restored document run.
    let mut replayed = load("B1 = 4\nA3: x^2 + y^2 = B2").unwrap();
    assert!(undefined_cell(&replayed, "A3"));
    assert!(replayed.is_blank_cell(replayed.id("B2").unwrap()));
    exec(&mut replayed, "B2 = 1").unwrap();
    assert_eq!(circle_cell(&replayed, "A3"), Some(1.0));
    // A refused equation leaves no cell behind.
    assert!(exec(&mut replayed, "A4: x^2 + y^2 = B9 +").is_err());
    assert!(replayed.id("A4").is_none());
    assert!(replayed.id("B9").is_none());
}

#[test]
fn an_equation_names_the_empty_cell_it_reads() {
    // `lookupLabel` with `autoCreate` makes B2 an object of the
    // construction for the copied equation as it does for a formula, so
    // a file saves it. The text of the equation is the line of its cell.
    let mut c = load("B1 = 4\nA1: x^2 + y^2 = B1").unwrap();
    exec(&mut c, "FillCells(A2:A3, A1)").unwrap();
    let b2 = c.id("B2").unwrap();
    assert!(c.is_blank_cell(b2));
    assert!(c.is_named_blank_cell(b2));
    // `SetValue(B2, 1)` sets the number in place: the cell is still the
    // one the equation made, now with a value to save.
    c.set_number(b2, 1.0).unwrap();
    assert_eq!(circle_cell(&c, "A3"), Some(1.0));
    assert!(c.is_named_blank_cell(b2));

    // The line the journal replays names the cell as well.
    let replayed = load("B1 = 4\nA3: x^2 + y^2 = B2").unwrap();
    assert!(replayed.is_named_blank_cell(replayed.id("B2").unwrap()));
    // A cell with a definition of its own is no empty cell.
    let defined = load("B1 = 4\nB2 = 9\nA3: x^2 + y^2 = B2").unwrap();
    assert!(!defined.is_named_blank_cell(defined.id("B2").unwrap()));
    assert_eq!(circle_cell(&defined, "A3"), Some(9.0));
    // A free conic reads no cell and makes none.
    let mut free = load("A1: x^2 + y^2 = 4").unwrap();
    exec(&mut free, "FillCells(A2:A3, A1)").unwrap();
    assert!(free.id("B1").is_none() && free.id("B2").is_none());
}

#[test]
fn the_cell_editor_makes_the_conic_of_a_typed_equation() {
    use crate::spreadsheet::{drag_line, edit_line, Address};

    // Desktop at pin 112919f, `B1=4`, `B2=9`, `B3=16`: `RelativeCopy
    // .prepareAddingValueToTableNoStoringUndoInfo` with `x^2+y^2=B1` or
    // `=x^2+y^2=B1` makes the GeoConic A1 that reads B1, and the drag
    // down reads B2 and B3.
    let [a1, a3] = ["A1", "A3"].map(|cell| Address::parse(cell).unwrap());
    for input in ["x^2+y^2=B1", "=x^2+y^2=B1"] {
        let mut c = load("B1 = 4\nB2 = 9\nB3 = 16").unwrap();
        c.edit_spreadsheet_cell(a1, input).unwrap();
        let id = c.id("A1").unwrap();
        assert_eq!(circle_cell(&c, "A1"), Some(4.0), "{input}");
        assert!(c.text(id).is_none(), "{input}");
        assert!(!c.is_independent_equation(id), "{input}");
        assert!(c.reads(id).contains(&c.id("B1").unwrap()), "{input}");
        assert_eq!(c.spreadsheet_editor_input(id), Some(input));

        let line = drag_line(&c, a1, a3).unwrap().unwrap();
        exec(&mut c, &line).unwrap();
        assert_eq!(circle_cell(&c, "A2"), Some(9.0), "{input}");
        assert_eq!(circle_cell(&c, "A3"), Some(16.0), "{input}");
        c.set_number(c.id("B1").unwrap(), 25.0).unwrap();
        assert_eq!(circle_cell(&c, "A1"), Some(25.0), "{input}");
        assert_eq!(circle_cell(&c, "A2"), Some(9.0), "{input}");

        // The editor commits the equation again: the conic stays.
        c.edit_spreadsheet_cell(a1, input).unwrap();
        assert_eq!(c.id("A1"), Some(id));
        assert_eq!(circle_cell(&c, "A1"), Some(25.0), "{input}");
        assert_eq!(c.spreadsheet_editor_input(id), Some(input));
        // Another equation of a conic takes its place.
        c.edit_spreadsheet_cell(a1, "x^2+y^2=B2").unwrap();
        assert_eq!(c.id("A1"), Some(id));
        assert_eq!(circle_cell(&c, "A1"), Some(9.0), "{input}");

        // The journal replays the edit as the same conic.
        let script = format!("B1 = 4\nB2 = 9\nB3 = 16\n{}", edit_line(a1, input));
        let replayed = load(&script).unwrap();
        assert_eq!(circle_cell(&replayed, "A1"), Some(4.0), "{input}");
    }

    // A cell the equation reads is made when it is missing
    // (`lookupLabel` with `autoCreate`).
    let mut c = load("B1 = 4").unwrap();
    c.edit_spreadsheet_cell(a1, "x^2+y^2=B1+C7").unwrap();
    let a1_id = c.id("A1").unwrap();
    assert!(c.is_equation_conic(a1_id));
    assert!(undefined_cell(&c, "A1"));
    assert!(c.is_blank_cell(c.id("C7").unwrap()));
    exec(&mut c, "C7 = 5").unwrap();
    assert_eq!(circle_cell(&c, "A1"), Some(9.0));
}

#[test]
fn the_cell_editor_makes_the_line_of_a_typed_equation() {
    use crate::spreadsheet::{drag_line, Address};

    // The same probe: `y=B1x` and `y=B1*x` make the line `y = 4x`, and
    // the drag down `y = 9x` and `y = 16x`.
    let [a1, a3] = ["A1", "A3"].map(|cell| Address::parse(cell).unwrap());
    for input in ["y=B1x", "y=B1*x", "=y=B1x"] {
        let mut c = load("B1 = 4\nB2 = 9\nB3 = 16").unwrap();
        c.edit_spreadsheet_cell(a1, input).unwrap();
        let id = c.id("A1").unwrap();
        assert_eq!(line_cell(&c, "A1"), Some((4.0, 0.0)), "{input}");
        assert!(c.text(id).is_none(), "{input}");
        assert!(!c.is_independent_equation(id), "{input}");

        let line = drag_line(&c, a1, a3).unwrap().unwrap();
        exec(&mut c, &line).unwrap();
        assert_eq!(line_cell(&c, "A2"), Some((9.0, 0.0)), "{input}");
        assert_eq!(line_cell(&c, "A3"), Some((16.0, 0.0)), "{input}");

        // The editor commits the equation again: the line stays.
        c.edit_spreadsheet_cell(a1, input).unwrap();
        assert_eq!(c.id("A1"), Some(id));
        assert_eq!(line_cell(&c, "A1"), Some((4.0, 0.0)), "{input}");
        c.set_number(c.id("B1").unwrap(), 7.0).unwrap();
        assert_eq!(line_cell(&c, "A1"), Some((7.0, 0.0)), "{input}");
    }
}

#[test]
fn an_equation_edit_keeps_what_it_cannot_replace_and_other_inputs() {
    use crate::spreadsheet::Address;

    let at = |cell: &str| Address::parse(cell).unwrap();
    // A number is not replaced by a conic in place: the refusal goes
    // to the workbench, which builds the construction again. The cell
    // is no text, and the cell the equation would read is not made.
    let mut c = load("B1 = 4\nA1 = 2").unwrap();
    let a1 = c.id("A1").unwrap();
    let before = c.len();
    let error = c
        .edit_spreadsheet_cell(at("A1"), "x^2+y^2=B1+C9")
        .unwrap_err();
    assert!(
        error.contains("in place") || error.contains("one visible output"),
        "{error}"
    );
    assert_eq!(c.value(a1), Value::Number(2.0));
    assert!(c.text(a1).is_none());
    assert!(c.id("C9").is_none());
    assert_eq!(c.len(), before);

    // A circular equation is refused as before.
    assert!(c.edit_spreadsheet_cell(at("A1"), "x^2+y^2=A1").is_err());
    assert_eq!(c.value(a1), Value::Number(2.0));
    assert!(c.edit_spreadsheet_cell(at("D1"), "x^2+y^2=D1").is_err());
    assert!(c.id("D1").is_none());

    // A quoted text, arithmetic, a comparison, an input without `x`
    // and `y` and a word are read as before.
    c.edit_spreadsheet_cell(at("A2"), "\"x^2+y^2=B1\"").unwrap();
    assert_eq!(c.text(c.id("A2").unwrap()), Some("x^2+y^2=B1"));
    c.edit_spreadsheet_cell(at("A3"), "=B1+1").unwrap();
    assert_eq!(c.value(c.id("A3").unwrap()), Value::Number(5.0));
    c.edit_spreadsheet_cell(at("A4"), "B1==4").unwrap();
    c.edit_spreadsheet_cell(at("A5"), "B1 = 4").unwrap();
    for cell in ["A2", "A3", "A4", "A5"] {
        assert!(!c.is_equation_copy(c.id(cell).unwrap()), "{cell}");
    }
    c.edit_spreadsheet_cell(at("A6"), "hello").unwrap();
    assert_eq!(c.text(c.id("A6").unwrap()), Some("hello"));
    assert_eq!(c.value(c.id("B1").unwrap()), Value::Number(4.0));
}

#[test]
fn fills_and_drags_copy_the_equation_of_a_line_cell() {
    use crate::spreadsheet::{drag_line, Address};

    // Probe of the pin: `FillCells(A2:A3, A1)` of `A1: y = B1*x` reads
    // B1 and B2 (the offset counts from the first cell of the range).
    let script = "B1 = 2\nB2 = 3\nB3 = 5\nA1: y = B1*x";
    let mut c = load(script).unwrap();
    assert_eq!(line_cell(&c, "A1"), Some((2.0, 0.0)));
    assert_eq!(exec(&mut c, "FillCells(A2:A3, A1)").unwrap(), None);
    assert_eq!(line_cell(&c, "A2"), Some((2.0, 0.0)));
    assert_eq!(line_cell(&c, "A3"), Some((3.0, 0.0)));
    for label in ["A2", "A3"] {
        assert!(!c.is_independent_equation(c.id(label).unwrap()), "{label}");
    }
    c.set_number(c.id("B2").unwrap(), 7.0).unwrap();
    assert_eq!(line_cell(&c, "A2"), Some((2.0, 0.0)));
    assert_eq!(line_cell(&c, "A3"), Some((7.0, 0.0)));

    // The drag counts from the source: `y = B2*x` and `y = B3*x`.
    let mut dragged = load(script).unwrap();
    let [a1, a3] = ["A1", "A3"].map(|cell| Address::parse(cell).unwrap());
    let line = drag_line(&dragged, a1, a3).unwrap().unwrap();
    exec(&mut dragged, &line).unwrap();
    assert_eq!(line_cell(&dragged, "A2"), Some((3.0, 0.0)));
    assert_eq!(line_cell(&dragged, "A3"), Some((5.0, 0.0)));

    // Absolute references stay.
    let mut mixed = load("B1 = 2\nB2 = 3\nC1 = 1\nC2 = 4\nA1: y = $B$1*x + C1").unwrap();
    exec(&mut mixed, "FillCells(D2:D3, A1)").unwrap();
    assert_eq!(line_cell(&mixed, "D2"), Some((2.0, 1.0)));
    assert_eq!(line_cell(&mixed, "D3"), Some((2.0, 4.0)));

    // A free line is copied as it is, and stays free.
    let mut free = load("A1: y = 2x + 1").unwrap();
    exec(&mut free, "FillCells(A2:A3, A1)").unwrap();
    for label in ["A2", "A3"] {
        assert_eq!(line_cell(&free, label), Some((2.0, 1.0)), "{label}");
        assert!(
            free.is_independent_equation(free.id(label).unwrap()),
            "{label}"
        );
    }

    // A missing cell leaves the copy undefined until it has a value.
    let mut missing = load("B1 = 2\nA1: y = B1*x").unwrap();
    exec(&mut missing, "FillCells(A2:A3, A1)").unwrap();
    assert!(missing.is_equation_line(missing.id("A3").unwrap()));
    assert!(undefined_cell(&missing, "A3"));
    exec(&mut missing, "B2 = 4").unwrap();
    assert_eq!(line_cell(&missing, "A3"), Some((4.0, 0.0)));
}

#[test]
fn a_drag_against_the_edge_of_the_sheet_keeps_the_references() {
    use crate::spreadsheet::{drag_line, Address};

    // `updateCellNameWithOffset` moves nothing into the first column or
    // above the first row (`spreadsheet-equationfill-011` to `-013`).
    let at = |cell: &str| Address::parse(cell).unwrap();
    let mut c = load("B1 = 4\nC2 = B1*2\nE2: x^2 + y^2 = C1\nC1 = 5").unwrap();
    let line = drag_line(&c, at("C2"), at("A2")).unwrap().unwrap();
    assert_eq!(line, "$spreadsheetDrag(A2:B2, B1*2, C2)");
    exec(&mut c, &line).unwrap();
    for cell in ["A2", "B2"] {
        assert_eq!(c.value(c.id(cell).unwrap()), Value::Number(8.0), "{cell}");
    }
    // Only the nearest copy has room for its reference.
    let line = drag_line(&c, at("E2"), at("B3")).unwrap();
    assert_eq!(
        line.as_deref(),
        Some("$spreadsheetDrag(E3:E3, x^2 + y^2 = C2)")
    );
    let mut c = load("B1 = 4\nC1 = 5\nE2: x^2 + y^2 = C1").unwrap();
    let line = drag_line(&c, at("E2"), at("A2")).unwrap().unwrap();
    exec(&mut c, &line).unwrap();
    let circles = ["A2", "B2", "C2", "D2"].map(|cell| circle_cell(&c, cell));
    assert_eq!(circles, [Some(5.0), Some(5.0), Some(5.0), Some(4.0)]);
    // The line of an older journal has two arguments.
    exec(&mut c, "$spreadsheetDrag(F1:G1, B1 + 1)").unwrap();
    assert_eq!(c.value(c.id("F1").unwrap()), Value::Number(5.0));
}
