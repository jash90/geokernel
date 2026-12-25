//! What reads a deleted object goes with it, also when its name can be read
//! otherwise without the object: `s12` as `s1 2`, `e` as Euler's number, `t`
//! as a variable. A line typed before the object was made did not read it and
//! stays, and so does a line that has the name in a text only.

use geo_app_core::workbench::Workbench;
use geo_kernel::spreadsheet::Address;

/// Lines, the deleted object, what goes with it and what stays as it is.
type Case<'a> = (&'a [&'a str], &'a str, &'a [&'a str], &'a [&'a str]);

fn document(lines: &[&str]) -> Workbench {
    let mut w = Workbench::default();
    w.set_scripts_allowed(true);
    run(&mut w, lines);
    w
}

fn run(w: &mut Workbench, lines: &[&str]) {
    for line in lines {
        w.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}

fn reopened(w: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    let bytes = w.export_ggb(None).unwrap();
    assert_eq!(again.load_bytes(&bytes, "names.ggb"), Ok(()));
    assert_eq!(again.file_import_losses(), (0, 0));
    again.set_scripts_allowed(true);
    again
}

/// The value of an object, `None` without the object.
fn seen(w: &Workbench, label: &str) -> Option<String> {
    let c = w.construction();
    let id = c.id(label)?;
    let text = c.text(id).map(str::to_owned);
    Some(text.unwrap_or_else(|| format!("{:?}", c.value(id))))
}

fn all_seen(w: &Workbench, labels: &[&str]) -> Vec<Option<String>> {
    labels.iter().map(|label| seen(w, label)).collect()
}

/// Deletes `label` from `w` and checks the document then, after undo and redo
/// and in a file.
fn check_deletion(mut w: Workbench, cut: bool, (lines, label, gone, kept): Case) {
    let case = format!("{lines:?} without `{label}`");
    let before = all_seen(&w, kept);
    assert!(before.iter().all(Option::is_some), "{case}: {before:?}");
    assert!(all_seen(&w, gone).iter().all(Option::is_some), "{case}");
    let deleted = if cut {
        w.delete_objects(&[label.into()], true)
    } else {
        w.delete(w.construction().id(label).expect(label))
    };
    assert!(deleted, "{case}: refused");
    let check = |w: &Workbench, step: &str| {
        assert_eq!(seen(w, label), None, "{case}: {step}");
        assert_eq!(all_seen(w, gone), vec![None; gone.len()], "{case}: {step}");
        assert_eq!(all_seen(w, kept), before, "{case}: {step}");
    };
    check(&w, "deleted");
    check(&reopened(&w), "reopened");
    assert!(w.undo(), "{case}");
    assert!(all_seen(&w, gone).iter().all(Option::is_some), "{case}");
    assert!(w.redo(), "{case}");
    check(&w, "redo");
}

fn check(cases: &[Case]) {
    for &case in cases {
        check_deletion(document(case.0), false, case);
        check_deletion(document(case.0), true, case);
        check_deletion(reopened(&document(case.0)), false, case);
    }
}

#[test]
fn an_object_goes_with_a_name_that_would_read_otherwise() {
    check(&[
        (
            &["s1 = 5", "s12 = 7", "P = (s12, 4)"],
            "s12",
            &["P"],
            &["s1"],
        ),
        (
            &["s1 = 5", "s12 = 7", "u = s12 + 1", "P = (u, 4)"],
            "s12",
            &["u", "P"],
            &["s1"],
        ),
        (
            &["s_1 = 5", "s_{12} = 7", "P = (s_12, 4)"],
            "s_{12}",
            &["P"],
            &["s_1"],
        ),
        (
            &["a = 2", "b = 3", "ab = 7", "P = (ab, 1)"],
            "ab",
            &["P"],
            &["a", "b"],
        ),
        (
            &["e = 5", "P = (e, 1)", "f(x) = e^x", "n = f(1)"],
            "e",
            &["P", "f", "n"],
            &[],
        ),
        (
            &["s1 = 5", "s12 = 7", "T = \"v\" + s12", "n = s12 - s12"],
            "s12",
            &["T", "n"],
            &["s1"],
        ),
        (
            &["f(x) = x^2", "f'(x) = 2x + 5", "n = f'(1)"],
            "f'",
            &["n"],
            &["f"],
        ),
        (
            &["t = 3", "b = t + 1", "A1 = 2", "n = A1 + 1"],
            "t",
            &["b"],
            &["A1", "n"],
        ),
    ]);
}

#[test]
fn an_object_goes_with_a_name_beside_a_number_or_a_power() {
    check(&[
        (
            &["a = 3", "b = 4", "c = sqrt(a² + b²)", "f(x) = 2a x"],
            "a",
            &["c", "f"],
            &["b"],
        ),
        (
            &["s1 = 5", "s12 = 7", "n = s12²", "P = (2s12, 1)", "m = 3s1²"],
            "s12",
            &["n", "P"],
            &["s1", "m"],
        ),
        (&["e = 5", "n = 2e", "m = e²"], "e", &["n", "m"], &[]),
        (&["t = 3", "n = 2t", "m = 1.5t²"], "t", &["n", "m"], &[]),
        (&["f(x) = x^2", "g(x) = 2f(x)"], "f", &["g"], &[]),
        (
            &["a = 5", "A2 = a", "n = 2A2", "m = A2²"],
            "a",
            &["A2", "n", "m"],
            &[],
        ),
        (&["E3 = 5", "n = 2E3", "m = 2 E3"], "E3", &["m"], &["n"]),
    ]);
}

#[test]
fn a_cell_goes_with_a_name_that_would_read_otherwise() {
    let lines = ["s1 = 5", "s12 = 7", "B1 = 2"];
    for input in ["=s12", "s12"] {
        let mut w = document(&lines);
        let cell = Address::parse("A1").unwrap();
        w.edit_spreadsheet_cell(cell, input).unwrap();
        run(&mut w, &["n = A1 + 1", "m = B1 + 1"]);
        check_deletion(w, false, (&lines, "s12", &["A1", "n"], &["s1", "B1", "m"]));
    }
    let mut w = document(&["A1 = 5", "A12 = 7", "P = (A12, 4)", "Q = (A1, 4)"]);
    let cell = Address::parse("A12").unwrap();
    assert_eq!(w.delete_cells(cell, cell, false), Ok(()));
    assert_eq!(seen(&w, "P"), None);
    assert!(seen(&w, "Q").is_some());
}

#[test]
fn a_line_typed_before_the_object_stays() {
    check(&[
        (
            &["s1 = 5", "P = (s12, 4)", "s12 = 7", "Q = (s12, 1)"],
            "s12",
            &["Q"],
            &["s1", "P"],
        ),
        (
            &["P = (e, 4)", "f(x) = e^x", "n = f(1)", "e = 7"],
            "e",
            &[],
            &["P", "f", "n"],
        ),
    ]);
    // A file does not keep a function of `t` without its variable.
    let mut w = document(&["b = t + 1", "n = b(4)", "t = 3", "m = t + 1"]);
    let before = all_seen(&w, &["b", "n"]);
    assert!(w.delete(w.construction().id("t").unwrap()));
    assert_eq!(all_seen(&w, &["b", "n"]), before);
    assert_eq!(seen(&w, "m"), None);
}

#[test]
fn a_name_in_a_text_is_no_reader() {
    check(&[
        (&["t = 3", "T = \"t\""], "t", &[], &["T"]),
        (&["e = 3", "T = \"e\" + 1"], "e", &[], &["T"]),
        (
            &["s1 = 5", "s12 = 7", "T = \"s12\"", "U = \"s12\" + s1"],
            "s12",
            &[],
            &["s1", "T", "U"],
        ),
        (
            &["a = 5", "A2 = a", "T = \"A2\"", "n = A2 + 1"],
            "a",
            &["A2", "n"],
            &["T"],
        ),
    ]);
}

#[test]
fn bound_names_commands_and_ranges_are_no_readers() {
    check(&[
        (
            &["k = 3", "L = Sequence(k, k, 1, 3)", "f(k) = k^2", "m = k"],
            "k",
            &["m"],
            &["L", "f"],
        ),
        (
            &["k = 3", "L = Sequence(2k, k, 1, 3)", "f(k) = 2k + k²"],
            "k",
            &[],
            &["L", "f"],
        ),
        (
            &["Line = 3", "A = (0, 0)", "B = (1, 1)", "g = Line(A, B)"],
            "Line",
            &[],
            &["A", "B", "g"],
        ),
    ]);
    let mut w = document(&["A1 = 1", "A2 = 2", "A3 = 3", "n = Sum(A1:A3)"]);
    run(&mut w, &["m = A2 + 1"]);
    let cell = Address::parse("A2").unwrap();
    assert_eq!(w.delete_cells(cell, cell, false), Ok(()));
    assert!(seen(&w, "n").is_some());
    assert_eq!(seen(&w, "m"), None);
}

#[test]
fn an_object_typed_again_without_the_name_stays() {
    check(&[
        (
            &["s1 = 5", "s12 = 7", "P = (s12, 4)", "P = (1, 1)"],
            "s12",
            &[],
            &["s1", "P"],
        ),
        (
            &["s1 = 5", "s12 = 7", "P = (1, 1)", "P = (s12, 4)"],
            "s12",
            &["P"],
            &["s1"],
        ),
        (
            &["s1 = 5", "t = s1", "t = 4", "b = t + 1"],
            "s1",
            &[],
            &["t", "b"],
        ),
    ]);
}

#[test]
fn an_object_with_the_name_of_a_deleted_one_keeps_its_readers() {
    let mut w = document(&["s1 = 5", "s12 = 7", "P = (s12, 4)", "k = 1"]);
    assert!(w.delete(w.construction().id("s12").unwrap()));
    assert_eq!(seen(&w, "P"), None);
    run(&mut w, &["s12 = 9", "Q = (s12, 1)"]);
    let before = seen(&w, "Q");
    assert!(w.delete(w.construction().id("k").unwrap()));
    assert_eq!(seen(&w, "Q"), before);
    assert!(w.undo() && w.undo() && w.undo() && w.undo());
    assert!(seen(&w, "P").is_some());
}

fn ends(w: &Workbench) -> [Option<f64>; 2] {
    let c = w.construction();
    c.slider_bounds(c.id("w").unwrap())
}

#[test]
fn a_slider_keeps_an_end_whose_name_would_read_otherwise() {
    for (end, max) in [("s12", 7.0), ("2s12", 14.0), ("s12²", 49.0)] {
        let typed = format!("w = Slider(0, {end}, 0.1)");
        let mut w = document(&["s1 = 5", "s12 = 7", &typed, "d = 2 w"]);
        run(&mut w, &["SetValue(w, 6)"]);
        assert!(w.delete(w.construction().id("s12").unwrap()), "{end}");
        for mut w in [reopened(&w), w] {
            run(&mut w, &["s1 = 1"]);
            assert_eq!(ends(&w), [Some(0.0), Some(max)], "{end}");
            assert_eq!(seen(&w, "d").as_deref(), Some("Number(12.0)"), "{end}");
        }
    }
}

/// The end of a slider typed before the object reads `s1 2`, also without
/// the object.
#[test]
fn a_slider_typed_before_the_object_still_follows_its_end() {
    let mut w = document(&["s1 = 5", "w = Slider(0, s12, 0.1)", "s12 = 7"]);
    assert!(w.delete(w.construction().id("s12").unwrap()));
    for mut w in [reopened(&w), w] {
        assert_eq!(ends(&w), [Some(0.0), Some(10.0)]);
        run(&mut w, &["s1 = 1"]);
        assert_eq!(ends(&w), [Some(0.0), Some(2.0)]);
    }
}
