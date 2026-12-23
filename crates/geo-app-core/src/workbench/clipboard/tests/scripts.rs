//! The scripts of inserted objects. `crates/geo-golden/tests/clipboard.rs`
//! compares their texts with the reference; here the scripts run.

use super::*;
use crate::workbench::Consent;
use geo_kernel::kernel::control::encode_text;

/// The file of `script` with GGB scripts, as Insert File opens it.
fn file(script: &str, scripts: &[(&str, &str, &str)]) -> Workbench {
    let mut w = wb(script);
    for (label, event, text) in scripts {
        w.attach_script(label, event, text).unwrap();
    }
    reopened(&w)
}

fn insert(w: &mut Workbench, source: &Workbench, overwrite: bool) {
    let mut copy = source.copy_for_insert().unwrap().unwrap();
    w.insert_objects(&mut copy, overwrite).unwrap();
}

fn number(w: &Workbench, label: &str) -> f64 {
    let c = w.construction();
    match c.value(c.id(label).unwrap_or_else(|| panic!("no {label}"))) {
        geo_kernel::Value::Number(value) => value,
        value => panic!("{label} is {value:?}"),
    }
}

fn text<'a>(w: &'a Workbench, label: &str, event: &str) -> &'a str {
    let script = w.construction().ggbscript(label, event);
    script.map_or("", |script| &script.text)
}

fn update(w: &mut Workbench, label: &str) {
    w.run_command(&format!("RunUpdateScript({label})")).unwrap();
}

/// `check` on the document, after undo and redo of the last step, on its
/// snapshot and on its file.
fn on_every_copy(w: &mut Workbench, check: impl Fn(&mut Workbench, &str)) {
    let snapshot = Workbench::from_script(&w.snapshot_text()).unwrap();
    for (mut copy, name) in [(snapshot, "snapshot"), (reopened(w), "file")] {
        copy.set_scripts_allowed(true);
        check(&mut copy, name);
    }
    assert!(w.undo());
    assert!(w.redo());
    w.set_scripts_allowed(true);
    check(w, "document");
}

/// A file keeps the scripts of a button, a checkbox and an input box in the
/// line that defines them, those of other objects beside it.
const SOURCE: &str =
    "a = 1\nA = (0, 0)\nb = Button(\"go\")\ni = $inputBox(a, _)\nk = true\nt = \"x\"";
const SCRIPTS: [(&str, &str, &str); 6] = [
    ("b", "click", "SetValue(a, 2)"),
    ("i", "click", "SetValue(a, 3)"),
    ("k", "update", "SetValue(a, 4)"),
    ("A", "click", "SetValue(a, 5)"),
    ("A", "update", "SetValue(a, 6)"),
    ("t", "update", "SetValue(a, 7)"),
];

#[test]
fn inserted_scripts_change_the_inserted_objects() {
    let source = file(SOURCE, &SCRIPTS);
    let lines = source.snapshot_text();
    for (form, scripts) in [("$button(", 1), ("$inputBox(", 1), ("$checkBox(", 1)] {
        let line = lines.lines().find(|line| line.contains(form)).unwrap();
        let script = encode_text("SetValue(a, ");
        assert_eq!(line.matches(&script[1..]).count(), scripts, "{line}");
    }
    let mut w = wb("a = 1\nA = (9, 9)");
    insert(&mut w, &source, false);
    on_every_copy(&mut w, |w, name| {
        for (label, event, value) in [
            ("b", "click", 2.0),
            ("i", "click", 3.0),
            ("k", "update", 4.0),
            ("A_{1}", "click", 5.0),
            ("A_{1}", "update", 6.0),
            ("t", "update", 7.0),
        ] {
            assert_eq!(text(w, label, event), format!("SetValue(a_{{1}}, {value})"));
            if event == "click" {
                w.click(label, None).unwrap();
            } else {
                update(w, label);
            }
            let values = ["a", "a_{1}"].map(|label| number(w, label));
            assert_eq!(values, [1.0, value], "{label} {event} in the {name}");
        }
        assert_eq!(text(w, "A", "click"), "");
    });
    // One undo step for the click and one for the insert.
    let mut w = wb("a = 1");
    insert(&mut w, &source, false);
    w.set_scripts_allowed(true);
    w.click("b", None).unwrap();
    assert!(w.undo());
    assert_eq!(number(&w, "a_{1}"), 1.0);
    assert!(w.undo());
    assert!(w.construction().id("b").is_none());
    assert_eq!(number(&w, "a"), 1.0);
    assert!(w.redo() && w.redo());
    assert_eq!([number(&w, "a"), number(&w, "a_{1}")], [1.0, 2.0]);
}

#[test]
fn an_object_that_overwrites_another_brings_its_script() {
    let source = file(SOURCE, &SCRIPTS);
    let mut w = wb("a = 1\nA = (9, 9)\nb = Button(\"old\")\nc = 1");
    w.attach_script("b", "click", "SetValue(c, 5)").unwrap();
    w.attach_script("A", "dragEnd", "SetValue(c, 6)").unwrap();
    insert(&mut w, &source, true);
    on_every_copy(&mut w, |w, name| {
        assert_eq!(text(w, "A", "dragEnd"), "", "{name}");
        w.click("b", None).unwrap();
        assert_eq!([number(w, "a"), number(w, "c")], [2.0, 1.0], "{name}");
        update(w, "A");
        assert_eq!([number(w, "a"), number(w, "c")], [6.0, 1.0], "{name}");
    });
}

/// The file on disk stays as it is, so it can be inserted again.
#[test]
fn a_file_inserted_twice_makes_two_independent_buttons() {
    let source = file(SOURCE, &SCRIPTS);
    let mut w = wb("a = 1");
    insert(&mut w, &source, false);
    insert(&mut w, &source, false);
    assert_eq!(text(&source, "b", "click"), "SetValue(a, 2)");
    on_every_copy(&mut w, |w, name| {
        w.click("b_{1}", None).unwrap();
        let values = ["a", "a_{1}", "a_{2}"].map(|label| number(w, label));
        assert_eq!(values, [1.0, 1.0, 2.0], "{name}");
    });
}

#[test]
fn an_insert_with_scripts_asks_again_and_runs_none() {
    let source = file(SOURCE, &SCRIPTS);
    for (before, after) in [
        (Some(true), Consent::Undecided),
        (Some(false), Consent::Refused),
        (None, Consent::Undecided),
    ] {
        let mut w = wb("a = 1");
        if let Some(allowed) = before {
            w.set_scripts_allowed(allowed);
        }
        insert(&mut w, &source, false);
        assert_eq!(w.script_consent(), after);
        assert_eq!([number(&w, "a"), number(&w, "a_{1}")], [1.0, 1.0]);
        w.click("b", None).unwrap();
        assert_eq!([number(&w, "a"), number(&w, "a_{1}")], [1.0, 1.0]);
    }
}
