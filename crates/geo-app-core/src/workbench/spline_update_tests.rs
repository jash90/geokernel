//! The updates that a spline ends with an exception, or that it needs to
//! refuse its degree: how a document reports, repeats and keeps them.

use super::Workbench;
use crate::errors::{INVALID_INPUT, REPLACE_FAILED};
use geo_kernel::script::saved::Property;
use geo_kernel::{Construction, Value};

/// A document made of typed lines, whose scripts may run.
fn document(script: &str) -> Workbench {
    let mut wb = Workbench::default();
    wb.set_scripts_allowed(true);
    for line in script.lines() {
        wb.run_line(line)
            .unwrap_or_else(|error| panic!("`{line}`: {error}"));
    }
    wb
}

const THREES: &str = "Sequence((k, Mod(k, 3)), k, 1, n)";

fn value(c: &Construction, label: &str) -> Option<f64> {
    match c.value(c.id(label).unwrap_or_else(|| panic!("`{label}` is gone"))) {
        Value::Number(value) => Some(value),
        _ => None,
    }
}

fn is_defined(wb: &Workbench, label: &str) -> bool {
    let c = wb.construction();
    c.value(c.id(label).unwrap()).is_defined()
}

/// Whether `s` is defined, and the numbers `labels`.
fn state(wb: &Workbench, labels: &[&str]) -> (bool, Vec<Option<f64>>) {
    let c = wb.construction();
    let numbers = labels.iter().map(|label| value(c, label)).collect();
    (is_defined(wb, "s"), numbers)
}

/// Every named object with its value, the elements of a list and a point of
/// a curve, but for `without`.
fn objects(c: &Construction, without: &str) -> Vec<String> {
    c.ids()
        .filter(|&id| !c.label(id).starts_with('\0') && c.label(id) != without)
        .map(|id| {
            let elements = c.elements(id).map(|list| format!("{list:?}"));
            let point = c.curve_sample(id, 0.35);
            format!("{} {:?} {elements:?} {point:?}", c.label(id), c.value(id))
        })
        .collect()
}

/// A saved script opens with the state of the document, and the deletion of
/// the number `j`, which nothing reads, leaves everything else as it is.
fn check_replays(wb: &mut Workbench, what: &str) {
    let live = objects(wb.construction(), "j");
    let mut again = Workbench::default();
    again.load_script(&wb.snapshot_text()).unwrap();
    assert_eq!(objects(again.construction(), "j"), live, "saved: {what}");
    wb.run_line("Delete(j)").unwrap();
    assert_eq!(objects(wb.construction(), "j"), live, "deleted: {what}");
}

/// The lines run in order; one that starts with `!` reports an error.
fn run_all(wb: &mut Workbench, lines: &[&str]) {
    for line in lines {
        match line.strip_prefix('!') {
            Some(line) => assert!(wb.run_line(line).is_err(), "{line}"),
            None => wb.run_line(line).unwrap(),
        }
    }
}

/// An update that keeps every value can settle a spline. `Delete` does not
/// rebuild the construction in the reference, so the spline stays as that
/// update left it (`funcrest-splinefault-015`, `-023` and `-044`).
#[test]
fn the_journal_keeps_an_update_that_changes_no_input() {
    let point =
        "j = 1\nA = (6, 0)\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, x(A)), 5)\nu = 2 x(A)";
    let number = format!("j = 1\nn = 4\ns = Spline({THREES})\nu = 2 n");
    let cases: [(&str, &[&str], f64); 6] = [
        (point, &["!SetCoords(A, 3, 0)", "SetCoords(A, 3, 0)"], 6.0),
        (point, &["!A = (3, 0)", "A = (3, 0)"], 6.0),
        (&number, &["!SetValue(n, 1)", "UpdateConstruction()"], 2.0),
        // accepted on two points, and refused by the next update
        (&number, &["SetValue(n, 2)", "UpdateConstruction()"], 4.0),
        (&number, &["!n = 1", "SetTooltipMode(n, 1)"], 2.0),
        (
            &number,
            &["!SetValue(n, 1)", "SetVisibleInView(n, 1, false)"],
            2.0,
        ),
    ];
    for (script, lines, doubled) in cases {
        let mut wb = document(script);
        run_all(&mut wb, lines);
        assert_eq!(
            state(&wb, &["u"]),
            (false, vec![Some(doubled)]),
            "{lines:?}"
        );
        check_replays(&mut wb, &format!("{lines:?}"));
    }
}

/// An accepted solve on four points without a result leaves a count that
/// refuses three points (`funcrest-splinefault-037`). Without it, the set to
/// three meets the exception.
#[test]
fn the_journal_keeps_a_set_whose_count_the_next_one_needs() {
    let script = format!("j = 1\nn = 6\ns = Spline({THREES}, 5)\nu = 2 n");
    let mut wb = document(&script);
    run_all(&mut wb, &["SetValue(n, 4)", "SetValue(n, 3)"]);
    assert_eq!(state(&wb, &["u"]), (false, vec![Some(6.0)]));
    check_replays(&mut wb, "from six to four and three points");
}

/// Sets that a spline passes from any count are still one entry.
#[test]
fn sets_that_a_spline_accepts_from_any_count_are_merged() {
    let mut wb = document(&format!("n = 9\ns = Spline({THREES})\nu = 2 n"));
    let n = wb.construction().id("n").unwrap();
    wb.set_number(n, 8.0);
    let length = wb.log.len();
    for value in [7.0, 5.0, 4.0, 6.0, 9.0] {
        wb.set_number(n, value);
    }
    assert_eq!(wb.log.len(), length);
}

/// `Construction.replace` makes every algorithm anew when it reads its file
/// again, and keeps them all when only constants of the command change
/// (`funcrest-splinefault-030`, `-050` and `-051`).
#[test]
fn only_a_rebuilding_definition_makes_the_splines_anew() {
    let script = format!(
        "j = 1\nn = 6\ns = Spline({THREES})\nO = (0, 0)\nB = (0, 3)\nc = Circle(O, 1)\nr = Radius(c)\n\
         a = Distance(O, (1, 1))\ni = a + 1\nw = i + 1"
    );
    for (line, anew) in [
        ("c = Circle(O, 2)", false),
        ("c = Circle(O, B)", true),
        ("a = Distance(O, (2, 2))", false),
        ("a = Distance(O, B)", true),
        ("i = a + 2", true),
    ] {
        let mut wb = document(&script);
        run_all(&mut wb, &["SetValue(n, 2)", "SetValue(n, 6)"]);
        assert!(!is_defined(&wb, "s"));
        wb.run_line(line).unwrap();
        assert_eq!(is_defined(&wb, "s"), anew, "{line}");
        check_replays(&mut wb, line);
    }
}

/// The handler of an input box takes the exception for a wrong text: the box
/// keeps it and its object is undefined. `SetValue` of the box reports
/// nothing (`funcrest-splinefault-038` and `-039`).
#[test]
fn an_input_box_keeps_the_text_that_a_spline_threw_at() {
    let script = format!("j = 1\nn = 6\ns = Spline({THREES}, 5)\nu = 2 n\nb = InputBox(n)");
    let text = |wb: &Workbench| {
        let c = wb.construction();
        let text = c.input_box_temporary_text(c.id("b").unwrap());
        text.map(str::to_owned)
    };
    for typed in [false, true] {
        let mut wb = document(&script);
        let submit = |wb: &mut Workbench, number: &str| {
            if typed {
                let field = wb.construction().id("b").unwrap();
                wb.submit_input_box(field, number)
            } else {
                wb.run_line(&format!("SetValue(b, \"{number}\")"))
            }
        };
        assert_eq!(submit(&mut wb, "3").is_err(), typed);
        assert_eq!(state(&wb, &["n", "u"]), (false, vec![None, None]));
        assert_eq!(text(&wb).as_deref(), Some("3"));
        submit(&mut wb, "3").unwrap();
        assert_eq!(state(&wb, &["n", "u"]), (false, vec![Some(3.0), Some(6.0)]));
        assert_eq!(text(&wb), None);
        check_replays(&mut wb, "an input box");
    }
}

/// `SetValue` of a random number starts the cascade of any other number
/// (`funcrest-splinefault-040` and `-059`).
#[test]
fn a_set_of_a_random_number_reports_the_exception() {
    let script = format!(
        "j = 1\na = 6\nr = Spline(Sequence((k, Mod(k, 3)), k, 1, a), 5)\nn = RandomBetween(a, 6)\n\
         s = Spline({THREES}, 5)\nu = 2 n"
    );
    let mut wb = document(&script);
    // `r` throws before `n` is reached
    assert_eq!(wb.run_line("SetValue(a, 3)").unwrap_err(), INVALID_INPUT);
    assert_eq!(state(&wb, &["n", "u"]), (true, vec![Some(6.0), Some(12.0)]));
    assert_eq!(wb.run_line("SetValue(n, 3)").unwrap_err(), INVALID_INPUT);
    assert_eq!(state(&wb, &["n", "u"]), (true, vec![Some(3.0), Some(12.0)]));
    // a number that the command refuses updates nothing
    wb.run_line("SetValue(n, 9)").unwrap();
    assert_eq!(state(&wb, &["n", "u"]), (true, vec![Some(3.0), Some(12.0)]));
    check_replays(&mut wb, "a random number whose update ended");
    wb.run_line("SetValue(n, 3)").unwrap();
    assert_eq!(state(&wb, &["n", "u"]), (false, vec![Some(3.0), Some(6.0)]));
    wb.run_line("j = 1").unwrap();
    check_replays(&mut wb, "a random number set twice");
}

/// `Kernel.updateConstruction` of F9, of a template and of the command: the
/// algorithms compute once and in order, and an exception ends them
/// (`funcrest-splinefault-042` and `-043`).
#[test]
fn an_update_of_the_construction_ends_at_the_exception() {
    let script = format!(
        "j = 1\nn = 6\ns = Spline({THREES}, 5)\nr = RandomBetween(n, n)\n\
         t = Spline(Sequence((k, Mod(k, 3)), k, 1, r), 5)\nu = 2 r\nw = 3 n"
    );
    type Update = fn(&mut Workbench) -> Result<(), String>;
    let updates: [(&str, bool, Update); 3] = [
        ("command", true, |wb| wb.run_line("UpdateConstruction()")),
        ("F9", false, |wb| {
            wb.recompute_construction();
            Ok(())
        }),
        ("command with a count", true, |wb| {
            wb.run_line("UpdateConstruction(3)")
        }),
    ];
    for (name, reports, update) in updates {
        let mut wb = document(&script);
        assert!(wb.run_line("SetValue(n, 3)").is_err());
        let numbers = ["r", "u", "w"];
        assert_eq!(
            state(&wb, &numbers),
            (true, vec![Some(6.0), Some(12.0), Some(18.0)])
        );
        // `s` is settled and `t` throws at the three points of the new `r`
        assert_eq!(update(&mut wb).is_err(), reports, "{name}");
        assert_eq!(
            state(&wb, &numbers),
            (false, vec![Some(3.0), Some(12.0), Some(18.0)]),
            "{name}"
        );
        assert!(is_defined(&wb, "t"), "{name}");
        check_replays(&mut wb, name);
        update(&mut wb).unwrap();
        assert_eq!(
            state(&wb, &numbers),
            (false, vec![Some(3.0), Some(6.0), Some(9.0)]),
            "{name}"
        );
        assert!(!is_defined(&wb, "t"), "{name}");
        wb.run_line("j = 1").unwrap();
        check_replays(&mut wb, name);
    }
}

/// A template, the options of the numbers and a paste end with
/// `updateConstruction(false)`, within their own step.
#[test]
fn a_change_of_the_document_updates_a_spline_that_threw() {
    type Change = fn(&mut Workbench);
    let changes: [(&str, Change); 4] = [
        ("template", |wb| {
            wb.apply_template(&Workbench::default(), &[]);
        }),
        ("rounding", |wb| {
            wb.set_option(crate::options::Opt::Rounding, "4").unwrap();
        }),
        ("angle unit", |wb| {
            wb.set_option(crate::options::Opt::AngleUnit, "1").unwrap();
        }),
        ("paste", |wb| {
            let copied = wb.copy_objects(&["j".to_owned()]).unwrap();
            let mut clipboard = copied.expect("a number can be copied");
            wb.paste_objects(&mut clipboard).unwrap();
        }),
    ];
    for (name, change) in changes {
        let mut wb = document(&format!("j = 1\nn = 4\ns = Spline({THREES})\nu = 2 n"));
        assert!(wb.run_line("SetValue(n, 1)").is_err());
        assert_eq!(state(&wb, &["u"]), (true, vec![Some(8.0)]), "{name}");
        let depth = wb.undo_depth().0;
        change(&mut wb);
        assert_eq!(state(&wb, &["u"]), (false, vec![Some(2.0)]), "{name}");
        assert_eq!(wb.undo_depth().0, depth + 1, "{name}");
        check_replays(&mut wb, name);
    }
}

/// A refused command leaves the object that has its name
/// (`funcrest-splinefault-045` and `-047`).
#[test]
fn a_refused_command_keeps_the_object_of_its_name() {
    let mut wb = document(
        "a = Slider(1, 4)\na = 4\ns = Spline(Sequence((k, k^2), k, 1, a))\nP = Point(s, 0.5)\nO = (0, 0)\n\
         Q = Midpoint(P, O)\nl = 1\nm = l + 1\nd = 5",
    );
    let before = objects(wb.construction(), "");
    let depth = wb.undo_depth();
    for (line, argument) in [
        ("l = Locus(Q, a)", "a"),
        ("L = Locus(Q, a)", "a"),
        ("l = Spline({O, P, Q}, d)", "d"),
        ("s = Spline(Sequence((k, k^2), k, 1, a), d)", "d"),
    ] {
        let error = wb.run_line(line).unwrap_err();
        assert_eq!(error, format!("illegal argument `{argument}`"), "{line}");
        assert_eq!(objects(wb.construction(), ""), before, "{line}");
        assert_eq!(wb.undo_depth(), depth, "{line}");
    }
}

/// The message of `AlgebraProcessor.processReplace` for an assignment, that
/// of `ErrorHelper` for a command (`funcrest-splinefault-002`, `-003`,
/// `-016`, `-018`, `-020` and `-060`).
#[test]
fn an_assignment_reports_that_it_failed() {
    let list = "l0 = {(0, 0), (1, 2), (2, 1), (3, 3)}\ns = Spline(l0)";
    let boolean =
        "b = true\nn = If(b, 4, 1)\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, n))".to_owned();
    let number = format!("n = 6\ns = Spline({THREES}, 5)");
    let point = "A = (6, 0)\ns = Spline(Sequence((k, Mod(k, 3)), k, 1, x(A)), 5)";
    for (script, line, error) in [
        (number.as_str(), "n = 3", REPLACE_FAILED),
        (&number, "SetValue(n, 3)", INVALID_INPUT),
        (point, "A = (3, 0)", REPLACE_FAILED),
        (point, "SetCoords(A, 3, 0)", INVALID_INPUT),
        (list, "l0 = {(1, 1)}", REPLACE_FAILED),
        (&boolean, "b = false", REPLACE_FAILED),
    ] {
        assert_eq!(document(script).run_line(line).unwrap_err(), error);
        assert_eq!(document(script).run_command(line).unwrap_err(), error);
    }
    let error = document(&number).run_command("n = n - 3").unwrap_err();
    assert_eq!(error, REPLACE_FAILED);
    assert_eq!(
        crate::errors::polish(REPLACE_FAILED),
        "Ponowne zdefiniowanie nie powiodło się"
    );
    let mut wb = document(&format!("{number}\nB = (0, 0)"));
    wb.attach_script("B", "click", "n = 3").unwrap();
    assert!(wb.click("B", None).unwrap());
    assert_eq!(
        wb.script_error(),
        Some(
            "Błąd w skrypcie w wierszu 1 (o nazwie od B)\n\
             Ponowne zdefiniowanie nie powiodło się"
        )
    );
}

/// The update script of a number runs before the cascade, so its set is in
/// the journal before anybody knows whether it needs the one before it.
#[test]
fn a_number_with_an_update_script_keeps_both_sets() {
    let mut wb = document(&format!(
        "j = 1\nc = 0\nn = 6\ns = Spline({THREES})\nu = 2 n"
    ));
    // it leaves nothing in the journal between the two sets
    wb.attach_script("n", "update", "SetValue(c, 0)").unwrap();
    run_all(&mut wb, &["SetValue(n, 2)", "SetValue(n, 6)"]);
    assert_eq!(state(&wb, &["u"]), (false, vec![Some(12.0)]));
    check_replays(&mut wb, "a number with an update script");
}

/// After every step of generated edits, a replay of the journal and a saved
/// script give the document that is there.
#[test]
fn generated_updates_are_replayed_exactly() {
    const SCRIPT: &str =
        "j = 1\nn = 6\nm = 5\nA = (6, 0)\nr = RandomBetween(1, 6)\nk = Slider(1, 6)\n\
        O = (0, 0)\nB = (0, 3)\nd = Circle(O, 1)\nq = 2 n\n\
        s = Spline(Sequence((k, Mod(k, 3)), k, 1, n), m)\nl = {n, n + 1, {n, 2 n}}\n\
        t = Spline(Sequence((k, Mod(k^2, 7)), k, 1, n + x(A) - 6), 4)\n\
        v = Spline(Sequence((i, Mod(i, 2)), i, 1, min(r, k + 3)))\nu = 2 n + x(A) + r + k\n\
        P = Point(t, 0.5)\nw = x(P) + u + Length(l) + Radius(d)\nb = InputBox(n)";
    let mut seed = 20_261_229_u64;
    let mut next = |bound: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % bound
    };
    let mut threw = 0;
    for round in 0..150 {
        let mut wb = document(SCRIPT);
        if round % 3 == 0 {
            wb.attach_script("n", "update", "SetValue(j, 1)").unwrap();
        }
        if round % 4 == 0 {
            let k = wb.construction().id("k").unwrap();
            assert!(wb.construction.set_slider_random(k, true));
            wb.log.record_saved_property(Property::SliderRandom {
                label: "k".to_owned(),
                random: true,
            });
        }
        let mut done = Vec::new();
        for _ in 0..7 {
            let number = next(7) + 1;
            let line = match next(18) {
                0..=2 => format!("SetValue(n, {number})"),
                3 => format!("n = {number}"),
                4 => format!("SetValue(m, {})", number.max(3)),
                5 => format!("SetCoords(A, {number}, 0)"),
                6 => format!("A = ({number}, 0)"),
                7 => format!("SetValue(r, {number})"),
                8 => "UpdateConstruction()".to_owned(),
                9 => "F9".to_owned(),
                10 => "SetTooltipMode(n, 1)".to_owned(),
                11 => "undo".to_owned(),
                12 => "redo".to_owned(),
                13 => format!("SetValue(b, \"{number}\")"),
                14 => format!("SetValue(k, {number})"),
                15 => format!("d = Circle(O, {number})"),
                16 => "d = Circle(O, B)".to_owned(),
                _ => format!("q = {number} n"),
            };
            match line.as_str() {
                "F9" => _ = wb.recompute_construction(),
                "undo" => _ = wb.undo(),
                "redo" => _ = wb.redo(),
                line => threw += usize::from(wb.run_line(line).is_err()),
            }
            done.push(line);
            let live = objects(wb.construction(), "");
            let (replayed, _) = wb.log.rebuild().unwrap();
            assert_eq!(objects(&replayed, ""), live, "round {round}: {done:?}");
            let mut again = Workbench::default();
            again.load_script(&wb.snapshot_text()).unwrap();
            assert_eq!(
                objects(again.construction(), ""),
                live,
                "round {round}: saved {done:?}"
            );
        }
    }
    assert!(threw > 50, "only {threw} updates ended with an exception");
}

/// Changing only the degree keeps the spline's earlier point counts
/// (funcrest-splinefault-052).
#[test]
fn replacing_a_spline_constant_keeps_the_input_history() {
    let mut wb = document(&format!(
        "n = 6\nl0 = {THREES}\ns = Spline(l0, 4)\nP = Point(s, 0.5)\nt = Spline(l0)\nQ = Point(t, 0.5)"
    ));
    run_all(&mut wb, &["!SetValue(n, 2)", "SetValue(n, 6)"]);
    for line in ["s = Spline(l0, 5)", "t = Spline(l0, 4)", "SetValue(n, 7)"] {
        wb.run_line(line).unwrap();
        assert!(!is_defined(&wb, "s"), "{line}");
        assert!(!is_defined(&wb, "P"), "{line}");
    }
}
