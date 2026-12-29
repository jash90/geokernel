//! Cells with equations in the document: fills, edits, undo, the file and the
//! text of the document.

use super::*;

#[test]
fn a_typed_colon_between_two_cells_is_a_range_and_defines_no_cell() {
    use crate::spreadsheet::Selection;
    use geo_kernel::spreadsheet::Address;

    // Desktop at pin 112919f: after `B1=4`, `B2=9`, `B3=16` these lines
    // make no `A1`, since `A1:B1` starts a spreadsheet range. A drag down
    // from `A1` then has no conic to copy.
    let [a1, a2, a3] = ["A1", "A2", "A3"].map(|cell| Address::parse(cell).unwrap());
    let cells = ["A1", "A2", "A3"];
    let numbers = "B1 = 4\nB2 = 9\nB3 = 16";
    for line in [
        "A1:B1*x^2+4*y^2=36",
        "A1: B1*x^2+4*y^2=36",
        "A1:B1 x^2+4 y^2=36",
        // The later probes of the same build.
        "A1:B1 x+y=36",
        "A1:B1=3",
        "A1:$B$1*x^2+4*y^2=36",
        "A1:B$1*x^2+4*y^2=36",
        "A1: $B1*x^2+4*y^2=36",
        "A1:$B$1=3",
        "A1:B1[1]=y",
        "A1:B1 (x)=y",
    ] {
        let mut wb = Workbench::from_script(numbers).unwrap();
        let (text, version) = (wb.snapshot_text(), wb.version());
        let (len, depth) = (wb.construction().len(), wb.undo_depth());
        assert!(wb.run_line(line).is_err(), "{line}");
        assert!(wb.run_input_line(line).is_err(), "{line}");
        assert!(wb.construction().id("A1").is_none(), "{line}");
        assert_eq!(wb.construction().len(), len, "{line}");
        assert_eq!(wb.snapshot_text(), text, "{line}");
        assert_eq!(wb.version(), version, "{line}");
        assert_eq!(wb.undo_depth(), depth, "{line}");
        assert_eq!(wb.history.len(), 0, "{line}");
        let _ = wb.fill_cells(Selection::cells(a1, a1), (a2, a3));
        assert_eq!(circle_cells(&wb, cells), [None; 3], "{line}");
    }

    // The same probe: with the operand in parentheses, or with another
    // operand first, the colon is the label separator and `A1` is the conic
    // `4x² + 4y² = 36` that follows `B1`.
    for line in [
        "A1:(B1)*x^2+4*y^2=36",
        "A1:4*y^2+B1*x^2=36",
        "A1:x^2*B1+4*y^2=36",
    ] {
        let mut wb = Workbench::from_script(numbers).unwrap();
        wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(circle_cells(&wb, ["A1"]), [Some(9.0)], "{line}");
        let c = wb.construction();
        assert!(!c.is_independent_equation(c.id("A1").unwrap()), "{line}");
        assert_eq!(wb.history.len(), 1, "{line}");
        // The journal writes the label with a colon, and reads it again.
        let mut restored = Workbench::default();
        assert!(restored
            .restore_text(&wb.snapshot_text())
            .unwrap()
            .is_empty());
        assert_eq!(circle_cells(&restored, ["A1"]), [Some(9.0)], "{line}");
    }

    // The later probes: a call right after the cell name, a longer name
    // and parentheses keep the label, so the range rule lets them through.
    // What `A1` becomes is the kernel's reading and was not measured.
    for line in [
        "A1:B1(x+1)+y^2=9",
        "A1:B1(x)=x^2",
        "A1:B1(x)=y",
        "A1:B1x^2+y^2=36",
        "A1:(B1)*x^2+y^2=36",
    ] {
        let mut wb = Workbench::from_script(numbers).unwrap();
        match wb.run_line(line) {
            Ok(()) => assert!(wb.construction().id("A1").is_some(), "{line}"),
            Err(error) => assert!(!error.contains("start a range of cells"), "{line}: {error}"),
        }
    }

    // `A1=7` is an assignment as before.
    let mut wb = Workbench::from_script(numbers).unwrap();
    wb.run_line("A1=7").unwrap();
    let c = wb.construction();
    assert_eq!(c.value(c.id("A1").unwrap()), Value::Number(7.0));
}

#[test]
fn the_cell_range_rule_does_not_reach_fills_and_cell_formulas() {
    use crate::spreadsheet::Selection;
    use geo_kernel::spreadsheet::Address;

    let at = |cell: &str| Address::parse(cell).unwrap();
    let cells = ["A1", "A2", "A3"];
    // The copies a drag writes, `A2: B2*x^2 + …` and `A2: $B$1*x^2 + …`,
    // are lines the typed rule would refuse: fills do not ask it.
    for (source, filled) in [
        (
            "A1: B1*x^2 + B1*y^2 = 36",
            [Some(9.0), Some(4.0), Some(2.25)],
        ),
        ("A1: $B$1*x^2 + $B$1*y^2 = 36", [Some(9.0); 3]),
    ] {
        let script = format!("B1 = 4\nB2 = 9\nB3 = 16\n{source}");
        let mut wb = Workbench::from_script(&script).unwrap();
        wb.fill_cells(Selection::cells(at("A1"), at("A1")), (at("A2"), at("A3")))
            .unwrap_or_else(|_| panic!("{source}"));
        assert_eq!(circle_cells(&wb, cells), filled, "{source}");
        assert_eq!(reread_circle_cells(&wb, cells), [filled; 2], "{source}");
    }

    // A formula typed into a cell and dragged down.
    let mut wb = Workbench::from_script("B1 = 4\nB2 = 9\nB3 = 16").unwrap();
    wb.edit_spreadsheet_cell(at("C1"), "=B1").unwrap();
    wb.fill_cells(Selection::cells(at("C1"), at("C1")), (at("C2"), at("C3")))
        .unwrap_or_else(|_| panic!("formula fill"));
    let c = wb.construction();
    for (cell, value) in [("C1", 4.0), ("C2", 9.0), ("C3", 16.0)] {
        assert_eq!(c.value(c.id(cell).unwrap()), Value::Number(value), "{cell}");
    }
}

#[test]
fn the_cell_range_rule_leaves_saved_forms_labels_and_references_alone() {
    // The internal form of the journal and of a saved document: the colon
    // after `A1` is the label separator there, also before a cell name.
    let saved = "B1 = 4\nB2 = 9\nB3 = 16\nA1: B1*x^2 + 4*y^2 = 36";
    let wb = Workbench::from_script(saved).unwrap();
    assert_eq!(circle_cells(&wb, ["A1"]), [Some(9.0)]);
    assert_eq!(reread_circle_cells(&wb, ["A1"]), [[Some(9.0)]; 2]);

    // A cell that exists is redefined as before: the redefine dialog and
    // the properties write `A1: <equation>` for the equation the reference
    // parses alone (`changeGeoElementNoExceptionHandling`).
    let mut wb = Workbench::from_script("B1 = 4\nA1: x^2 + y^2 = B1").unwrap();
    assert_eq!(circle_cells(&wb, ["A1"]), [Some(4.0)]);
    let depth = wb.undo_depth();
    assert!(wb.run_input_line("A1: B1*x^2 + 4*y^2 = 36").is_err());
    assert_eq!(wb.undo_depth(), depth);
    assert_eq!(circle_cells(&wb, ["A1"]), [Some(4.0)]);
    wb.run_redefinition("A1: B1*x^2 + 4*y^2 = 36").unwrap();
    assert_eq!(circle_cells(&wb, ["A1"]), [Some(9.0)]);

    // A label that is no cell, a cell label before another operand, ranges
    // inside arguments and absolute references are read as before.
    let mut wb = Workbench::from_script("B1 = 4\nB2 = 9\nB3 = 16\nC1 = 1").unwrap();
    wb.run_line("c: B1*x^2 + 4*y^2 = 36").unwrap();
    wb.run_line("A1: x^2 + y^2 = B1").unwrap();
    wb.run_line("A2: x^2 + y^2 = $B$1 + C$1").unwrap();
    wb.run_line("s = Sum(B1:B3)").unwrap();
    wb.run_line("FillCells(D1:E1, 3)").unwrap();
    assert_eq!(
        circle_cells(&wb, ["c", "A1", "A2"]),
        [Some(9.0), Some(4.0), Some(5.0)]
    );
    let c = wb.construction();
    assert_eq!(c.value(c.id("s").unwrap()), Value::Number(29.0));
    assert_eq!(c.value(c.id("E1").unwrap()), Value::Number(3.0));
}

/// The right sides `r` of the circles `x² + y² = r` in the cells, `None`
/// for a cell that holds no conic of an equation.
fn circle_cells<const N: usize>(wb: &Workbench, cells: [&str; N]) -> [Option<f64>; N] {
    let c = wb.construction();
    cells.map(|cell| {
        let id = c.id(cell).filter(|&id| c.is_equation_conic(id))?;
        let v = c.equation_coefficient_values(id)?;
        assert!((v[2] / v[0] - 1.0).abs() < 1e-9, "{cell}: {v:?}");
        assert!(v[1].abs() < 1e-9 && v[3].abs() < 1e-9 && v[4].abs() < 1e-9);
        Some(((-v[5] / v[0]) * 1e9).round() / 1e9)
    })
}

/// The same cells after the file and the text of the document are read.
fn reread_circle_cells<const N: usize>(wb: &Workbench, cells: [&str; N]) -> [[Option<f64>; N]; 2] {
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "conic-cells.ggb")
        .unwrap();
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&wb.snapshot_text())
        .unwrap()
        .is_empty());
    [
        circle_cells(&reopened, cells),
        circle_cells(&restored, cells),
    ]
}

#[test]
fn a_drag_from_a_conic_cell_makes_conics_of_the_shifted_equation() {
    use crate::spreadsheet::Selection;
    use geo_kernel::spreadsheet::Address;

    // The recording behind "Filling cells from a conic": `RelativeCopy
    // .doDragCopy` of `A1: x² + y² = B1` puts `x² + y² = B2` into A2.
    let [a1, a2, a3] = ["A1", "A2", "A3"].map(|cell| Address::parse(cell).unwrap());
    let cells = ["A1", "A2", "A3"];
    let mut wb = Workbench::from_script("B1 = 4\nB2 = 9\nB3 = 16\nA1: x^2 + y^2 = B1").unwrap();
    let before = [Some(4.0), None, None];
    let after = [Some(4.0), Some(9.0), Some(16.0)];
    assert_eq!(circle_cells(&wb, cells), before);
    let depth = wb.undo_depth().0;
    wb.fill_cells(Selection::cells(a1, a1), (a2, a3)).unwrap();
    assert_eq!(circle_cells(&wb, cells), after);
    assert_eq!(wb.undo_depth().0, depth + 1);
    for cell in ["A2", "A3"] {
        let c = wb.construction();
        assert!(!c.is_independent_equation(c.id(cell).unwrap()), "{cell}");
    }
    assert!(wb.undo());
    assert_eq!(circle_cells(&wb, cells), before);
    assert!(wb.redo());
    assert_eq!(circle_cells(&wb, cells), after);
    assert_eq!(reread_circle_cells(&wb, cells), [after, after]);

    // Each copy follows its own predecessor.
    let b3 = wb.construction().id("B3").unwrap();
    assert!(wb.set_number(b3, 25.0));
    let moved = [Some(4.0), Some(9.0), Some(25.0)];
    assert_eq!(circle_cells(&wb, cells), moved);
    assert_eq!(reread_circle_cells(&wb, cells), [moved, moved]);

    // A copy is a source like the cell it came from.
    let a4 = Address::parse("A4").unwrap();
    wb.edit_spreadsheet_cell(Address::parse("B4").unwrap(), "49")
        .unwrap();
    wb.fill_cells(Selection::cells(a3, a3), (a4, a4)).unwrap();
    assert_eq!(circle_cells(&wb, ["A3", "A4"]), [Some(25.0), Some(49.0)]);
}

#[test]
fn a_drag_from_a_conic_cell_keeps_absolute_and_mixed_references() {
    use crate::spreadsheet::Selection;
    use geo_kernel::spreadsheet::Address;

    let [a1, a2, d1] = ["A1", "A2", "D1"].map(|cell| Address::parse(cell).unwrap());
    let mut wb = Workbench::from_script(
        "B1 = 4\nB2 = 9\nC1 = 1\nC2 = 2\nA1: x^2 + y^2 = $B$1 + B$1 + $C1 + C1",
    )
    .unwrap();
    assert_eq!(circle_cells(&wb, ["A1"]), [Some(4.0 + 4.0 + 1.0 + 1.0)]);
    // Down: `$B$1` and `B$1` stay, `$C1` and `C1` become `$C2` and `C2`.
    wb.fill_cells(Selection::cells(a1, a1), (a2, a2)).unwrap();
    let cells = ["A1", "A2"];
    let after = [Some(10.0), Some(4.0 + 4.0 + 2.0 + 2.0)];
    assert_eq!(circle_cells(&wb, cells), after);
    assert_eq!(reread_circle_cells(&wb, cells), [after, after]);
    assert!(wb.undo());
    assert_eq!(circle_cells(&wb, cells), [Some(10.0), None]);
    assert!(wb.redo());
    assert_eq!(circle_cells(&wb, cells), after);

    // A free conic is copied as it is, and stays free.
    let mut free = Workbench::from_script("A1: x^2 + y^2 = 4").unwrap();
    free.fill_cells(Selection::cells(a1, a1), (a2, a2)).unwrap();
    assert_eq!(circle_cells(&free, cells), [Some(4.0), Some(4.0)]);
    let c = free.construction();
    assert!(c.is_independent_equation(c.id("A2").unwrap()));
    assert_eq!(
        reread_circle_cells(&free, cells),
        [[Some(4.0), Some(4.0)]; 2]
    );
    // Other cells drag as before.
    let mut numbers = Workbench::from_script("A1 = 2\nA2 = 5\nD1 = A1 + 1").unwrap();
    let d2 = Address::parse("D2").unwrap();
    numbers
        .fill_cells(Selection::cells(d1, d1), (d2, d2))
        .unwrap();
    assert_eq!(numbers.spreadsheet_display(d1), "3");
    assert_eq!(numbers.spreadsheet_display(d2), "6");
}

#[test]
fn fill_cells_from_a_conic_cell_makes_conics() {
    // `CmdFillCells` copies `A1` with `RelativeCopy.doCopyNoStoringUndoInfo0`
    // and the offset from the first cell of the range: `FillCells(A2:A3, A1)`
    // makes `x² + y² = B1` and `x² + y² = B2`.
    let cells = ["A1", "A2", "A3"];
    let mut wb = Workbench::from_script("B1 = 4\nB2 = 9\nB3 = 16\nA1: x^2 + y^2 = B1").unwrap();
    let before = [Some(4.0), None, None];
    let after = [Some(4.0), Some(4.0), Some(9.0)];
    wb.run_line("FillCells(A2:A3, A1)").unwrap();
    assert_eq!(circle_cells(&wb, cells), after);
    assert!(wb.undo());
    assert_eq!(circle_cells(&wb, cells), before);
    assert!(wb.redo());
    assert_eq!(circle_cells(&wb, cells), after);
    assert_eq!(reread_circle_cells(&wb, cells), [after, after]);

    let b2 = wb.construction().id("B2").unwrap();
    assert!(wb.set_number(b2, 25.0));
    let moved = [Some(4.0), Some(4.0), Some(25.0)];
    assert_eq!(circle_cells(&wb, cells), moved);
    assert_eq!(reread_circle_cells(&wb, cells), [moved, moved]);

    // Absolute and mixed references, over a block of two columns.
    let mut mixed =
        Workbench::from_script("B1 = 4\nC1 = 1\nD1 = 3\nD2 = 7\nA1: x^2 + y^2 = $B$1 + C$1 + $D1")
            .unwrap();
    mixed.run_line("FillCells(E2:F3, A1)").unwrap();
    let block = ["E2", "F2", "E3", "F3"];
    let filled = [Some(8.0), Some(10.0), Some(12.0), Some(14.0)];
    assert_eq!(circle_cells(&mixed, block), filled);
    assert_eq!(reread_circle_cells(&mixed, block), [filled, filled]);

    // A free conic fills with its equation, and a number as before.
    let mut free = Workbench::from_script("A1: x^2 + y^2 = 4\nB1 = 5").unwrap();
    free.run_line("FillCells(A2:A3, A1)").unwrap();
    assert_eq!(circle_cells(&free, cells), [Some(4.0); 3]);
    let c = free.construction();
    assert!(c.is_independent_equation(c.id("A3").unwrap()));
    free.run_line("FillCells(C1:C2, B1)").unwrap();
    let c2 = geo_kernel::spreadsheet::Address::parse("C2").unwrap();
    assert_eq!(free.spreadsheet_display(c2), "5");
}

/// The slopes `m` of the lines `y = m x` in the cells, `None` for a cell
/// that holds no line of an equation.
fn line_slopes<const N: usize>(wb: &Workbench, cells: [&str; N]) -> [Option<f64>; N] {
    let c = wb.construction();
    cells.map(|cell| {
        let id = c.id(cell).filter(|&id| c.is_equation_line(id))?;
        let v = c.equation_coefficient_values(id)?;
        Some(((-v[0] / v[1]) * 1e9).round() / 1e9)
    })
}

/// The same slopes after the file and the text of the document are read.
fn reread_line_slopes<const N: usize>(wb: &Workbench, cells: [&str; N]) -> [[Option<f64>; N]; 2] {
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "line-cells.ggb")
        .unwrap();
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&wb.snapshot_text())
        .unwrap()
        .is_empty());
    [line_slopes(&reopened, cells), line_slopes(&restored, cells)]
}

#[test]
fn the_cell_editor_takes_the_equation_of_a_conic_or_a_line() {
    use crate::spreadsheet::Selection;
    use geo_kernel::spreadsheet::Address;

    // Desktop at pin 112919f, `RelativeCopy
    // .prepareAddingValueToTableNoStoringUndoInfo` with `internal` off and
    // `B1=4`, `B2=9`, `B3=16`: the input makes the GeoConic A1 that reads
    // B1 in an empty cell, over the number `A1=2` and over the conic the
    // cell already holds, and the drag down reads B2 and B3.
    let [a1, a2, a3] = ["A1", "A2", "A3"].map(|cell| Address::parse(cell).unwrap());
    let cells = ["A1", "A2", "A3"];
    let numbers = "B1 = 4\nB2 = 9\nB3 = 16";
    let typed = [Some(4.0), None, None];
    let dragged = [Some(4.0), Some(9.0), Some(16.0)];
    for (first, input) in [
        ("", "x^2+y^2=B1"),
        ("", "=x^2+y^2=B1"),
        ("\nA1 = 2", "x^2+y^2=B1"),
        ("\nA1 = 2", "=x^2+y^2=B1"),
        ("\nA1: x^2+y^2=B1", "x^2+y^2=B1"),
        ("\nA1: x^2+y^2=B1", "=x^2+y^2=B1"),
    ] {
        let case = format!("`{}` over `{}`", input, first.trim());
        let mut wb = Workbench::from_script(&format!("{numbers}{first}")).unwrap();
        let before = circle_cells(&wb, cells);
        wb.edit_spreadsheet_cell(a1, input)
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        assert_eq!(circle_cells(&wb, cells), typed, "{case}");
        let c = wb.construction();
        let id = c.id("A1").unwrap();
        assert!(c.text(id).is_none(), "{case}");
        assert!(!c.is_independent_equation(id), "{case}");
        assert_eq!(reread_circle_cells(&wb, cells), [typed, typed], "{case}");
        assert!(wb.undo(), "{case}");
        assert_eq!(circle_cells(&wb, cells), before, "{case}");
        assert!(wb.redo(), "{case}");
        assert_eq!(circle_cells(&wb, cells), typed, "{case}");

        wb.fill_cells(Selection::cells(a1, a1), (a2, a3)).unwrap();
        assert_eq!(circle_cells(&wb, cells), dragged, "{case}");
        // The editor commits the equation again: the conics stay.
        wb.edit_spreadsheet_cell(a1, input)
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        assert_eq!(circle_cells(&wb, cells), dragged, "{case}");
        assert_eq!(
            reread_circle_cells(&wb, cells),
            [dragged, dragged],
            "{case}"
        );
    }

    // `y=B1x` and `y=B1*x` make the line `y = 4x`; the drag `y = 9x` and
    // `y = 16x`.
    let typed = [Some(4.0), None, None];
    for input in ["y=B1x", "y=B1*x"] {
        let mut wb = Workbench::from_script(numbers).unwrap();
        wb.edit_spreadsheet_cell(a1, input)
            .unwrap_or_else(|error| panic!("{input}: {error}"));
        assert_eq!(line_slopes(&wb, cells), typed, "{input}");
        wb.fill_cells(Selection::cells(a1, a1), (a2, a3)).unwrap();
        assert_eq!(line_slopes(&wb, cells), dragged, "{input}");
        wb.edit_spreadsheet_cell(a1, input)
            .unwrap_or_else(|error| panic!("{input}: {error}"));
        assert_eq!(line_slopes(&wb, cells), dragged, "{input}");
        assert_eq!(
            reread_line_slopes(&wb, cells),
            [dragged, dragged],
            "{input}"
        );
    }

    // A text in quotes and a formula are read as before.
    let mut wb = Workbench::from_script(numbers).unwrap();
    wb.edit_spreadsheet_cell(a1, "\"x^2+y^2=B1\"").unwrap();
    wb.edit_spreadsheet_cell(a2, "=B1+1").unwrap();
    assert_eq!(circle_cells(&wb, cells), [None; 3]);
    assert_eq!(wb.spreadsheet_display(a1), "x^2+y^2=B1");
    assert_eq!(wb.spreadsheet_display(a2), "5");
}

#[test]
fn fill_cells_takes_an_equation_typed_as_its_source() {
    // Probe of the pin: `FillCells(A2:A3, x^2 + y^2 = B1)` makes the conics
    // A2 and A3, which read B1 and B2 (`CmdFillCells` copies the unlabelled
    // conic of the argument with `RelativeCopy`).
    let cells = ["A1", "A2", "A3"];
    let mut wb = Workbench::from_script("B1 = 4\nB2 = 9\nB3 = 16").unwrap();
    let after = [None, Some(4.0), Some(9.0)];
    wb.run_line("FillCells(A2:A3, x^2 + y^2 = B1)").unwrap();
    assert_eq!(circle_cells(&wb, cells), after);
    assert!(wb.undo());
    assert_eq!(circle_cells(&wb, cells), [None; 3]);
    assert!(wb.redo());
    assert_eq!(circle_cells(&wb, cells), after);
    assert_eq!(reread_circle_cells(&wb, cells), [after, after]);

    let b2 = wb.construction().id("B2").unwrap();
    assert!(wb.set_number(b2, 25.0));
    let moved = [None, Some(4.0), Some(25.0)];
    assert_eq!(circle_cells(&wb, cells), moved);
    assert_eq!(reread_circle_cells(&wb, cells), [moved, moved]);
}

#[test]
fn a_filled_conic_reads_a_missing_cell_until_it_has_a_value() {
    use geo_kernel::spreadsheet::Address;

    // Probe of the pin: with `B2` missing A3 is an undefined conic that
    // reads the new empty cell B2, and a value of 1 there makes it the
    // circle of radius 1.
    let cells = ["A1", "A2", "A3"];
    let mut wb = Workbench::from_script("B1 = 4\nA1: x^2 + y^2 = B1").unwrap();
    wb.run_line("FillCells(A2:A3, A1)").unwrap();
    assert_eq!(circle_cells(&wb, ["A1", "A2"]), [Some(4.0); 2]);
    let c = wb.construction();
    let a3 = c.id("A3").unwrap();
    let b2 = c.id("B2").expect("the copy made the cell it reads");
    assert!(c.is_equation_conic(a3));
    assert!(c.reads(a3).contains(&b2));
    assert!(
        !c.value(a3).is_defined()
            || c.equation_coefficient_values(a3)
                .is_none_or(|v| v.iter().any(|n| !n.is_finite()))
    );
    wb.edit_spreadsheet_cell(Address::parse("B2").unwrap(), "1")
        .unwrap();
    let defined = [Some(4.0), Some(4.0), Some(1.0)];
    assert_eq!(circle_cells(&wb, cells), defined);
    assert_eq!(reread_circle_cells(&wb, cells), [defined, defined]);
}

/// Whether the cell holds a conic of an equation that has no value: the
/// equation reads a cell that is empty.
fn undefined_conic_cell(wb: &Workbench, cell: &str) -> bool {
    let c = wb.construction();
    let id = c.id(cell).expect("the cell exists");
    c.is_equation_conic(id)
        && (!c.value(id).is_defined()
            || c.equation_coefficient_values(id)
                .is_none_or(|v| v.iter().any(|n| !n.is_finite())))
}

/// A clean document with scripts allowed after `B1=4`, `A1:x^2+y^2=B1` and
/// `FillCells(A2:A3,A1)`: A3 reads the empty cell B2 the copy made.
fn conic_filled_over_a_missing_cell() -> Workbench {
    let mut wb = Workbench::default();
    wb.set_scripts_allowed(true);
    for line in ["B1=4", "A1:x^2+y^2=B1", "FillCells(A2:A3,A1)"] {
        wb.run_line(line).unwrap();
    }
    wb
}

#[test]
fn a_value_set_in_the_empty_cell_of_a_filled_conic_survives_the_file() {
    // Recorded against the pin: after `SetValue(B2,1)` A3 has the matrix
    // [1, 1, -1, 0, 0, 0], and the saved file keeps A3 and B2. `RelativeCopy`
    // made B2 with `lookupLabel` and `autoCreate`, so it is an object of the
    // construction and `SetValue` only gives it a value: no line defines it.
    // The export used to leave such a cell out when only an equation named
    // it, and the file then read A3 with a new empty B2.
    let cells = ["A1", "A2", "A3"];
    let mut wb = conic_filled_over_a_missing_cell();
    assert_eq!(circle_cells(&wb, ["A1", "A2"]), [Some(4.0); 2]);
    assert!(undefined_conic_cell(&wb, "A3"));
    wb.run_line("SetValue(B2,1)").unwrap();
    let defined = [Some(4.0), Some(4.0), Some(1.0)];
    assert_eq!(circle_cells(&wb, cells), defined);

    let bytes = wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "test.ggb").unwrap();
    assert_eq!(circle_cells(&reopened, cells), defined);
    let c = reopened.construction();
    let (a3, b2) = (c.id("A3").unwrap(), c.id("B2").expect("the file kept B2"));
    assert_eq!(c.value(b2), Value::Number(1.0));
    assert!(c.reads(a3).contains(&b2));
    // x² + y² - 1 = 0, the matrix [1, 1, -1, 0, 0, 0] of the reference.
    let coefficients = c.equation_coefficient_values(a3).unwrap();
    for (found, expected) in coefficients.iter().zip([1.0, 0.0, 1.0, 0.0, 0.0, -1.0]) {
        assert!((found - expected).abs() < 1e-9, "{coefficients:?}");
    }
    // The text of the document replays to the same cells.
    assert_eq!(reread_circle_cells(&wb, cells), [defined, defined]);

    // The reopened conic still follows its cell.
    reopened.set_scripts_allowed(true);
    reopened.run_line("SetValue(B2,9)").unwrap();
    let updated = [Some(4.0), Some(4.0), Some(9.0)];
    assert_eq!(circle_cells(&reopened, cells), updated);
    assert_eq!(reread_circle_cells(&reopened, cells), [updated, updated]);
}

#[test]
fn a_filled_conic_over_a_still_empty_cell_survives_the_file() {
    // Without a value B2 stays the undefined object the copy made, and the
    // reopened A3 waits for it as before.
    let wb = conic_filled_over_a_missing_cell();
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "test.ggb")
        .unwrap();
    assert_eq!(circle_cells(&reopened, ["A1", "A2"]), [Some(4.0); 2]);
    assert!(undefined_conic_cell(&reopened, "A3"));
    reopened.set_scripts_allowed(true);
    reopened.run_line("SetValue(B2,1)").unwrap();
    let defined = [Some(4.0), Some(4.0), Some(1.0)];
    assert_eq!(circle_cells(&reopened, ["A1", "A2", "A3"]), defined);
}

#[test]
fn undo_and_redo_keep_the_value_set_in_the_empty_cell_of_a_filled_conic() {
    let cells = ["A1", "A2", "A3"];
    let mut wb = conic_filled_over_a_missing_cell();
    wb.run_line("SetValue(B2,1)").unwrap();
    let defined = [Some(4.0), Some(4.0), Some(1.0)];
    assert_eq!(circle_cells(&wb, cells), defined);
    assert!(wb.undo());
    assert_eq!(circle_cells(&wb, ["A1", "A2"]), [Some(4.0); 2]);
    assert!(undefined_conic_cell(&wb, "A3"));
    assert!(wb.redo());
    assert_eq!(circle_cells(&wb, cells), defined);
    // The file and the text written after the redo read back the same.
    assert_eq!(reread_circle_cells(&wb, cells), [defined, defined]);
}

#[test]
fn fills_and_drags_from_a_line_cell_make_lines() {
    use crate::spreadsheet::Selection;
    use geo_kernel::spreadsheet::Address;

    // Probe of the pin: `FillCells(A2:A3, A1)` of `A1: y = B1*x` reads B1
    // and B2, and the drag of A1 down to A3 makes `y = B2*x` and `y = B3*x`.
    let [a1, a2, a3] = ["A1", "A2", "A3"].map(|cell| Address::parse(cell).unwrap());
    let cells = ["A1", "A2", "A3"];
    let script = "B1 = 2\nB2 = 3\nB3 = 5\nA1: y = B1*x";
    let before = [Some(2.0), None, None];

    let mut filled = Workbench::from_script(script).unwrap();
    assert_eq!(line_slopes(&filled, cells), before);
    filled.run_line("FillCells(A2:A3, A1)").unwrap();
    let after = [Some(2.0), Some(2.0), Some(3.0)];
    assert_eq!(line_slopes(&filled, cells), after);
    assert!(filled.undo());
    assert_eq!(line_slopes(&filled, cells), before);
    assert!(filled.redo());
    assert_eq!(line_slopes(&filled, cells), after);
    assert_eq!(reread_line_slopes(&filled, cells), [after, after]);

    let mut dragged = Workbench::from_script(script).unwrap();
    let depth = dragged.undo_depth().0;
    dragged
        .fill_cells(Selection::cells(a1, a1), (a2, a3))
        .unwrap();
    let after = [Some(2.0), Some(3.0), Some(5.0)];
    assert_eq!(line_slopes(&dragged, cells), after);
    assert_eq!(dragged.undo_depth().0, depth + 1);
    assert!(dragged.undo());
    assert_eq!(line_slopes(&dragged, cells), before);
    assert!(dragged.redo());
    assert_eq!(line_slopes(&dragged, cells), after);
    // Each copy follows its own predecessor.
    let b3 = dragged.construction().id("B3").unwrap();
    assert!(dragged.set_number(b3, 7.0));
    let moved = [Some(2.0), Some(3.0), Some(7.0)];
    assert_eq!(line_slopes(&dragged, cells), moved);
    assert_eq!(reread_line_slopes(&dragged, cells), [moved, moved]);
}

#[test]
fn an_equation_typed_into_a_cell_keeps_its_curve_under_another_name() {
    use geo_kernel::spreadsheet::Address;

    let a1 = Address::parse("A1").unwrap();
    for (input, name) in [
        ("x^2+y^2=B1", "c"),
        ("=y=B1x", "g"),
        ("d: x^2+y^2=B1", "C5"),
    ] {
        let mut wb = Workbench::from_script("B1 = 4").unwrap();
        wb.edit_spreadsheet_cell(a1, input).unwrap();
        wb.rename_object("A1", name).unwrap();
        let mut reopened = Workbench::default();
        let bytes = wb.export_ggb(None).unwrap();
        reopened.load_bytes(&bytes, "renamed.ggb").unwrap();
        let mut restored = Workbench::default();
        let missing = restored.restore_text(&wb.snapshot_text()).unwrap();
        assert!(missing.is_empty(), "{input}");
        for mut wb in [wb, reopened, restored] {
            let c = wb.construction();
            assert!(c.id("A1").is_none(), "{input}");
            let id = c.id(name).unwrap();
            assert!(!c.is_independent_equation(id), "{input}");
            let b1 = c.id("B1").unwrap();
            assert!(wb.set_number(b1, 9.0));
            let c = wb.construction();
            let v = c.equation_coefficient_values(id).unwrap();
            let moved = if v.len() == 3 {
                -v[0] / v[1]
            } else {
                -v[5] / v[0]
            };
            assert!((moved - 9.0).abs() < 1e-9, "{input}: {v:?}");
        }
    }
}
