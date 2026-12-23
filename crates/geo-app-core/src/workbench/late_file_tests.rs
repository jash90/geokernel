//! Late labels in an opened file, and the inputs that it saved for its cells.

use super::late_reader_tests::{assert_same, state, without, POLYGON};
use super::late_tests::{assert_replays, documents, labels, set, HYPERBOLA};
use super::Workbench;
use geo_kernel::spreadsheet::Address;

/// The lines of a file that leave a name out are read with default names in
/// every rebuild, the ones typed after them are not.
#[test]
fn a_file_keeps_default_names_that_its_lines_do_not_state() {
    let file = "k = -1\nc: x^2 + k y^2 = 4\n{V_{1}, V_{2}, , } = Vertex(c)\n\
                E1 = $cell(\"A\")\nSetValue(k, 1)";
    let mut wb = Workbench::default();
    wb.load_imported(file, &[], None).unwrap();
    let names = ["A", "B", "E1", "V_{1}", "V_{2}", "c", "k"];
    assert_eq!(labels(&wb), names);
    for line in [
        "n = -1",
        "h: x^2 + n y^2 = 4",
        "W = Vertex(h)",
        "Z = (9, 9)",
    ] {
        wb.run_line(line).unwrap();
    }
    for n in [4.0, 5.0] {
        let before = state(&wb);
        wb.rename_object("Z", "Y").unwrap();
        assert_same(
            &without(&state(&wb), "Y"),
            &without(&before, "Z"),
            "renamed",
        );
        wb.rename_object("Y", "Z").unwrap();
        assert!(wb.log.rebuild().is_ok_and(|(_, log)| log == wb.log));
        set(&mut wb, "n", n);
        assert!(
            labels(&wb).contains(&"W_{3}".to_owned()),
            "{:?}",
            labels(&wb)
        );
    }
}

/// An opened file has its own rules for the outputs it lists without a name,
/// a line that is typed into it has those of every other document.
#[test]
fn a_polygon_typed_into_an_opened_file_waits_for_the_names_of_its_vertices() {
    let script = "A = (0, 0)\nB = (2, 0)\nn = -1\nm = -1\nC = (2, sqrt(n))\n\
                  D = (sqrt(m) - 1, 1)\np = Polygon(A, B, C, D)";
    for (at, mut wb) in documents(script).into_iter().enumerate() {
        set(&mut wb, "n", 4.0);
        wb.run_line("Z = (9, 9)").unwrap();
        let z = wb.construction().id("Z").unwrap();
        assert!(wb.delete(z));
        set(&mut wb, "m", 1.0);
        let all = ["A", "B", "C", "D", "a", "b", "c", "d", "m", "n", "p"];
        assert_eq!(labels(&wb), all, "{at}");
        assert_replays(&wb, "sides");
    }
}

#[test]
fn a_rename_beside_waiting_sides_is_done_in_an_opened_file_too() {
    for (from, to) in [("p", "q"), ("c", "w")] {
        for (at, mut wb) in documents(POLYGON).into_iter().enumerate() {
            wb.rename_object(from, to)
                .unwrap_or_else(|e| panic!("{from}, {at}: {e}"));
            set(&mut wb, "k", 4.0);
            let mut all = vec!["A", "B", "C", "a", "b", "c", "k", "p"];
            all.retain(|label| *label != from);
            all.push(to);
            all.sort_unstable();
            assert_eq!(labels(&wb), all, "{at}");
            assert_replays(&wb, "renamed");
        }
    }
}

/// The groups of the file take default names, the typed ones do not, in
/// whatever order they get them.
#[test]
fn a_file_with_waiting_outputs_takes_typed_ones_beside_them() {
    let bytes = Workbench::from_script(HYPERBOLA)
        .unwrap()
        .export_ggb(None)
        .unwrap();
    let typed = "A_{1} = (0, 0)\nB_{1} = (2, 0)\nn = -1\nC_{1} = (0, sqrt(n))\n\
                 p = Polygon(A_{1}, B_{1}, C_{1})\nh: x^2 + n y^2 = 4\nW = Vertex(h)\nZ = (9, 9)";
    for file_first in [false, true] {
        let mut wb = Workbench::default();
        wb.load_bytes(&bytes, "waiting.ggb").unwrap();
        for line in typed.lines() {
            wb.run_line(line).unwrap();
        }
        wb.rename_object("W_{1}", "U").unwrap();
        wb.rename_object("U", "W_{1}").unwrap();
        let mut order = ["n", "k"];
        if file_first {
            order.reverse();
        }
        for name in order {
            set(&mut wb, name, 4.0);
            wb.run_line("Y = (8, 8)").unwrap();
            let y = wb.construction().id("Y").unwrap();
            assert!(wb.delete(y));
        }
        for label in ["A", "B", "a_{1}", "b_{1}", "c_{1}", "W_{3}", "W_{4}"] {
            assert!(
                wb.construction().id(label).is_some(),
                "{label}: {:?}",
                labels(&wb)
            );
        }
        assert_replays(&wb, "both");
    }
}

/// The input of a cell follows a rename as the cell itself does: a text does
/// not.
#[test]
fn a_saved_cell_input_follows_a_rename_only_as_a_formula() {
    let mut wb = Workbench::from_script("k = 3").unwrap();
    for (cell, input) in [
        ("E1", "k value"),
        ("E2", "=k + 1"),
        ("E3", "\"k\""),
        ("E4", "k + 1"),
        ("E5", "=x(k)"),
    ] {
        wb.edit_spreadsheet_cell(Address::parse(cell).unwrap(), input)
            .unwrap();
    }
    let bytes = wb.export_ggb(None).unwrap();
    let mut opened = Workbench::default();
    opened.load_bytes(&bytes, "cells.ggb").unwrap();
    let shown = |wb: &Workbench, cell: &str| {
        let (c, cell) = (wb.construction(), Address::parse(cell).unwrap());
        let input = c.spreadsheet_input(cell).unwrap().into_owned();
        (input, c.spreadsheet_display(cell))
    };
    for mut wb in [wb, opened] {
        let texts = ["E1", "E3"].map(|cell| shown(&wb, cell));
        assert_eq!(texts[0].0, "k value");
        wb.rename_object("k", "m").unwrap();
        assert_eq!(["E1", "E3"].map(|cell| shown(&wb, cell)), texts);
        assert_eq!(shown(&wb, "E2"), ("=m + 1".to_owned(), "4".to_owned()));
        assert_eq!(shown(&wb, "E4"), ("m + 1".to_owned(), "4".to_owned()));
        // The sign says that it is one, whatever it made.
        assert_eq!(shown(&wb, "E5").0, "=x(m)");
    }
}

/// The lines of a cell before its last one made what they say, even if the
/// cell is a text now.
#[test]
fn a_formula_follows_a_rename_in_a_cell_that_is_a_text_now() {
    for formula in ["=k + 1", "k + 1"] {
        for (at, mut wb) in documents("k = 3").into_iter().enumerate() {
            let cell = Address::parse("E1").unwrap();
            wb.edit_spreadsheet_cell(cell, formula).unwrap();
            wb.run_line("n = E1 - 1").unwrap();
            wb.run_line("n = 7").unwrap();
            wb.edit_spreadsheet_cell(cell, "k is a note").unwrap();
            let before = state(&wb);
            wb.rename_object("k", "m")
                .unwrap_or_else(|e| panic!("{formula}, {at}: {e}"));
            assert_same(&without(&state(&wb), "m"), &without(&before, "k"), formula);
            assert!(wb.log.to_script().contains("m + 1"), "{formula}");
            assert_replays(&wb, formula);
            assert!(wb.undo());
            assert_same(&state(&wb), &before, "undone");
        }
    }
}

/// So does the input of a copied cell.
#[test]
fn a_copied_cell_input_follows_the_new_names_only_as_a_formula() {
    let cell = Address::parse("E1").unwrap();
    for (typed, shown) in [
        ("k + 1", "k_{1} + 1"),
        ("=k + 1", "=k_{1} + 1"),
        ("k value", "k value"),
        ("=x(k)", "=x(k_{1})"),
    ] {
        let mut wb = Workbench::from_script("k = 3").unwrap();
        wb.edit_spreadsheet_cell(cell, typed).unwrap();
        let mut source = Workbench::default();
        source
            .load_bytes(&wb.export_ggb(None).unwrap(), "cells.ggb")
            .unwrap();
        let mut copied = source.copy_for_insert().unwrap().unwrap();
        let mut target = Workbench::from_script("k = 8").unwrap();
        target.paste_objects(&mut copied).unwrap();
        let input = target.construction().spreadsheet_input(cell);
        assert_eq!(input.as_deref(), Some(shown), "{typed}");
    }
}

/// A command typed without the equals sign is a formula too.
#[test]
fn a_command_typed_without_an_equals_sign_follows_a_rename() {
    for mut wb in documents("k = -1\nc: x^2 + k y^2 = 4") {
        wb.edit_spreadsheet_cell(Address::parse("A1").unwrap(), "Vertex(c)")
            .unwrap();
        set(&mut wb, "k", 1.0);
        wb.rename_object("c", "d").unwrap();
        let cell = Address::parse("A1").unwrap();
        let input = wb.construction().spreadsheet_input(cell).unwrap();
        assert_eq!(input, "Vertex(d)");
        assert_replays(&wb, "typed");
    }
}
