//! Commands with a fixed number of outputs of which some are not defined
//! when the command runs: every way to keep, read and edit the document.

use super::late_reader_tests::{assert_rebuilds_alike, value};
use super::late_tests::{assert_replays, documents, labels};
use super::Workbench;
use std::collections::BTreeSet;
use std::io::{Cursor, Read};

/// Two circles that cross have two common tangents, circles apart have four.
const CROSSING: &str = "A = (0, 0)\nB = (3.5, 0)\nc = Circle(A, 3)\nd = Circle(B, 1)\nZ = (9, 9)\n\
                        t = Tangent(c, d)";

pub(super) fn place(wb: &mut Workbench, label: &str, x: f64, y: f64) {
    let id = wb.construction().id(label).unwrap();
    assert!(wb.move_point(id, x, y), "{label}");
}

/// The labels of the command that made `label`, in the order of its outputs.
pub(super) fn slots(wb: &Workbench, label: &str) -> Vec<String> {
    let c = wb.construction();
    let id = c.id(label).unwrap_or_else(|| panic!("no {label}"));
    let name = |id| Some(c.label(id)).filter(|label| !label.starts_with('\0'));
    let slots = c.output_slots(id).expect("a command with fixed outputs");
    let label = |id| name(id).unwrap_or_default().to_owned();
    slots.into_iter().map(label).collect()
}

pub(super) fn reopen(wb: &Workbench) -> Workbench {
    let bytes = wb.export_ggb(None).unwrap();
    let mut opened = Workbench::default();
    opened.load_bytes(&bytes, "saved.ggb").unwrap();
    assert_eq!(opened.file_import_losses(), (0, 0), "{:?}", opened.notice);
    opened
}

pub(super) fn assert_defined(wb: &Workbench, names: &[&str]) {
    for label in names {
        let shown = format!("{:?}", value(wb, label));
        assert!(shown.starts_with("Line"), "{label}: {shown}");
    }
}

#[test]
fn an_undo_keeps_the_same_inner_line_at_the_next_exact_tangency_on_replay() {
    // At x = 8 all four lines are distinct. The next update exposes
    // a difference in the helper's state even when all four agree.
    for (r, s) in [(1.5, 2.0), (2.0, 1.5), (1.0, 2.0), (2.0, 1.0)] {
        for (start, middle) in [(3, 2), (2, 1), (1, 2)] {
            let script =
                format!("A = (0, 0)\nB = ({start}, 0)\nc = Circle(A, {r})\nd = Circle(B, {s})");
            for mut live in documents(&script) {
                live.run_line("t = Tangent(c, d)").unwrap();
                place(&mut live, "B", f64::from(middle), 0.0);
                live.run_line("N = (1, 0)").unwrap();
                assert!(live.undo());
                place(&mut live, "B", 8.0, 0.0);
                let journal = live.log.to_script();
                let mut replayed = Workbench::from_script(&journal).unwrap();
                let lines = |wb: &Workbench| {
                    let c = wb.construction();
                    c.ids()
                        .filter(|&id| c.kind(id) == geo_kernel::Kind::Line)
                        .map(|id| (c.label(id).to_owned(), c.value(id)))
                        .collect::<std::collections::BTreeMap<_, _>>()
                };
                for x in [8.0, r + s, 6.0] {
                    if x != 8.0 {
                        place(&mut live, "B", x, 0.0);
                        place(&mut replayed, "B", x, 0.0);
                    }
                    assert_eq!(
                        lines(&live),
                        lines(&replayed),
                        "B = {x} after {start}, {middle}\n{journal}"
                    );
                }
            }
        }
    }
}

#[test]
fn common_tangents_of_crossing_circles_are_saved_and_get_the_other_two_later() {
    for mut wb in documents(CROSSING) {
        assert_eq!(slots(&wb, "t_{1}"), ["t_{1}", "t_{2}", "", ""]);
        let mut opened = reopen(&wb);
        assert_eq!(slots(&opened, "t_{1}"), ["t_{1}", "t_{2}", "", ""]);
        assert_rebuilds_alike(&mut opened, "opened");
        for (wb, inner) in [(&mut wb, ["t_{4}", "t_{3}"]), (&mut opened, ["f", "g"])] {
            place(wb, "B", 6.0, 0.0);
            let all = ["t_{1}", "t_{2}", inner[0], inner[1]];
            assert_eq!(slots(wb, "t_{1}"), all);
            assert_defined(wb, &all);
            assert_rebuilds_alike(wb, "apart");
            assert_eq!(slots(&reopen(wb), "t_{1}"), all);
            // The inner ones are not defined again, and keep their labels.
            place(wb, "B", 3.5, 0.0);
            assert_eq!(slots(wb, "t_{1}"), all);
            assert_rebuilds_alike(wb, "crossing again");
        }
    }
    // An undo step is read as a file, which has no name for them.
    for mut wb in documents(CROSSING) {
        assert_rebuilds_alike(&mut wb, "crossing");
        place(&mut wb, "B", 6.0, 0.0);
        assert_eq!(slots(&wb, "t_{1}"), ["t_{1}", "t_{2}", "f", "g"]);
    }
}

/// `label` of the tangents is renamed or deleted with the others.
#[test]
fn common_tangents_of_crossing_circles_can_be_edited() {
    for mut wb in documents(CROSSING) {
        for (from, to) in [("t_{1}", "v"), ("t_{2}", "w")] {
            wb.rename_object(from, to).unwrap();
            assert_rebuilds_alike(&mut wb, to);
        }
        assert_eq!(slots(&wb, "v"), ["v", "w", "", ""]);
        // An undo step is read as a file, which has no name for the others.
        place(&mut wb, "B", 6.0, 0.0);
        assert_eq!(slots(&wb, "v"), ["v", "w", "f", "g"]);
        assert_rebuilds_alike(&mut wb, "apart");
        wb.rename_object("f", "u").unwrap();
        assert_eq!(slots(&wb, "v"), ["v", "w", "u", "g"]);
        assert_rebuilds_alike(&mut wb, "renamed");
        assert!(wb.undo() && wb.undo());
        assert_eq!(slots(&wb, "v"), ["v", "w", "", ""]);
        assert!(wb.undo());
        assert_eq!(slots(&wb, "v"), ["v", "t_{2}", "", ""]);
        assert!(wb.redo());
        assert_eq!(slots(&wb, "v"), ["v", "w", "", ""]);
    }
    for mut wb in documents(CROSSING) {
        for x in [4.0, 6.0] {
            place(&mut wb, "B", x, 0.0);
            let mut before = labels(&wb);
            // expressionargs-touching-003 and -006: undo reads the file.
            if x == 4.0 {
                before.push("f".to_owned());
                before.sort();
            }
            let id = wb.construction().id("t_{2}").unwrap();
            assert!(wb.delete(id), "{x}: {:?}", wb.notice);
            assert_eq!(labels(&wb), ["A", "B", "Z", "c", "d"], "{x}");
            assert_replays(&wb, "deleted");
            assert!(wb.undo());
            assert_eq!(labels(&wb), before, "{x}");
            assert_rebuilds_alike(&mut wb, "undone");
        }
    }
}

/// The construction in the saved file of `wb`.
fn saved_xml(wb: &Workbench) -> String {
    let bytes = wb.export_ggb(None).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    let mut file = zip.by_name("geogebra.xml").unwrap();
    file.read_to_string(&mut xml).unwrap();
    xml
}

/// The third tangent appears alone when the circles touch.
#[test]
fn a_common_tangent_of_touching_circles_can_be_edited() {
    for mut wb in documents(CROSSING) {
        place(&mut wb, "B", 4.0, 0.0);
        assert_eq!(slots(&wb, "t_{1}"), ["t_{1}", "t_{2}", "t_{3}", ""]);
        assert_eq!(wb.definition("t_{3}"), Some("Tangent(c, d)"));
        place(&mut wb, "B", 6.0, 0.0);
        let all = ["t_{1}", "t_{2}", "t_{4}", "t_{3}"];
        assert_eq!(slots(&wb, "t_{1}"), all);
        assert_rebuilds_alike(&mut wb, "apart");
        assert!(wb.undo());
        // expressionargs-touching-002: the XML reload materializes the
        // repeated inner tangent and gives it the first free line name.
        assert_eq!(slots(&wb, "t_{1}"), ["t_{1}", "t_{2}", "t_{3}", "f"]);
        assert_eq!(value(&wb, "t_{3}"), value(&wb, "f"));
        assert_defined(&wb, &["t_{3}", "f"]);
        assert_rebuilds_alike(&mut wb, "touching");
        wb.rename_object("t_{3}", "v").unwrap();
        assert_rebuilds_alike(&mut wb, "renamed");
        let id = wb.construction().id("v").unwrap();
        assert!(wb.delete(id), "{:?}", wb.notice);
        assert_eq!(labels(&wb), ["A", "B", "Z", "c", "d"]);
        assert!(wb.undo());
        assert_eq!(slots(&wb, "t_{1}"), ["t_{1}", "t_{2}", "v", "f"]);
    }
}

#[test]
fn renaming_a_circle_keeps_the_contact_branches_on_the_next_edit() {
    for mut wb in documents(CROSSING) {
        let mut control = Workbench::from_script(CROSSING).unwrap();
        for target in [&mut wb, &mut control] {
            place(target, "B", 4.0, 0.0);
            place(target, "B", 6.0, 0.0);
        }
        wb.rename_object("c", "k").unwrap();
        wb.run_line("k = Circle(A, 2.5)").unwrap();
        control.run_line("c = Circle(A, 2.5)").unwrap();
        for x in [6.5, 2.0, 3.5, 5.0] {
            for target in [&mut wb, &mut control] {
                place(target, "B", x, 0.0);
            }
            assert_eq!(slots(&wb, "t_{1}"), slots(&control, "t_{1}"));
            for name in slots(&control, "t_{1}") {
                assert_eq!(value(&wb, &name), value(&control, &name), "{x}: {name}");
            }
        }
    }
}

/// A rejected batch rolls back in memory. It does not read a saved file
/// and must not allocate a name for the repeated inner tangent.
#[test]
fn a_rejected_batch_keeps_the_hidden_tangent_hidden() {
    for mut wb in documents(CROSSING) {
        place(&mut wb, "B", 4.0, 0.0);
        let before = labels(&wb);
        let xml = saved_xml(&wb);
        assert!(wb
            .run_lines(&["Q = (7, 0)".into(), "V = (".into()])
            .is_err());
        assert_eq!(labels(&wb), before);
        assert_eq!(slots(&wb, "t_{1}"), ["t_{1}", "t_{2}", "t_{3}", ""]);
        assert_eq!(saved_xml(&wb), xml);
        place(&mut wb, "B", 6.0, 0.0);
        assert_eq!(slots(&wb, "t_{1}"), ["t_{1}", "t_{2}", "t_{4}", "t_{3}"]);
    }
}

#[test]
fn the_next_drag_after_a_failed_operand_change_uses_the_previous_contact_order() {
    let source = CROSSING.replace("3.5", "1.5");
    for mut wb in documents(&source) {
        let mut control = Workbench::from_script(&source).unwrap();
        for x in [3.0, 4.0, 6.0, 4.0, 2.5] {
            for target in [&mut wb, &mut control] {
                place(target, "B", x, 0.0);
            }
            assert_eq!(slots(&wb, "t_{1}"), slots(&control, "t_{1}"));
            for label in slots(&control, "t_{1}").iter().filter(|s| !s.is_empty()) {
                assert_eq!(value(&wb, label), value(&control, label), "{x}: {label}");
            }
            assert!(wb
                .run_lines(&["B = (7, 0)".into(), "V = (".into()])
                .is_err());
        }
    }
}

#[test]
fn a_replayed_undo_keeps_the_contact_order_of_the_next_move() {
    let mut wb = Workbench::from_script(CROSSING).unwrap();
    place(&mut wb, "B", 5.0, 1.0);
    wb.run_line("N = (1, 0)").unwrap();
    assert!(wb.undo());
    let mut copy = Workbench::from_script(&wb.log.to_script()).unwrap();
    for x in [4.0, 3.0, 4.0, 5.0] {
        for target in [&mut wb, &mut copy] {
            place(target, "B", x, 0.0);
        }
        assert_eq!(slots(&wb, "t_{1}"), slots(&copy, "t_{1}"));
        for label in slots(&wb, "t_{1}").iter().filter(|s| !s.is_empty()) {
            assert_eq!(value(&wb, label), value(&copy, label), "{x}: {label}");
        }
    }
}

/// expressionargs-limited-012 has its first named output in slot 1.
#[test]
fn a_newly_named_tangent_does_not_remove_the_leading_empty_slot_on_save() {
    let mut wb = Workbench::from_script(
        "O = (0, 0)\nA = (1, -1.5)\nB = (1, 1.5)\nc = CircularArc(O, A, B)\n\
         D = (4, 0)\nd = Circle(D, 1)\nt = Tangent(c, d)",
    )
    .unwrap();
    assert!(wb.move_point(wb.construction().id("D").unwrap(), 4.0, -2.0));
    assert_eq!(slots(&wb, "t_{1}"), ["", "t_{1}", "t_{3}", "t_{2}"]);
    let xml = saved_xml(&wb);
    assert!(xml.contains(r#"<output a0="" a1="t_{1}" a2="t_{3}" a3="t_{2}"/>"#));
    let opened = reopen(&wb);
    assert_eq!(slots(&opened, "t_{1}"), ["f", "t_{1}", "t_{3}", "t_{2}"]);
    assert_eq!(value(&opened, "f"), value(&wb, "t_{1}"));
    assert_eq!(value(&opened, "t_{1}"), value(&wb, "t_{2}"));
    assert_eq!(value(&opened, "t_{2}"), geo_kernel::Value::Undefined);

    let mut baseline = Workbench::default();
    baseline.load_bytes(xml.as_bytes(), "original.ggb").unwrap();
    assert_eq!(baseline.file_import_losses(), (0, 0));
    // Every saved line must belong to one and the same contact order.
    // Individually valid lines repeated in two slots are not enough.
    let coords = |label: &str| {
        let start = xml
            .find(&format!("type=\"line\" label=\"{label}\""))
            .unwrap();
        let coords = &xml[start..];
        let coords = &coords[coords.find("<coords ").unwrap()..];
        &coords[..coords.find("/>").unwrap() + 2]
    };
    for name in ["t_{1}", "t_{2}", "t_{3}"] {
        let start = xml
            .find(&format!("<element type=\"line\" label=\"{name}\""))
            .unwrap();
        let end = start + xml[start..].find("</element>").unwrap() + "</element>".len();
        for edited in [
            xml.replacen(&xml[start..end], "", 1),
            xml.replacen(
                &xml[start..end],
                &xml[start..end].replace(coords(name), ""),
                1,
            ),
            xml.replacen(
                &xml[start..end],
                &xml[start..end].replace(coords(name), r#"<coords x="1" y="2" z="3"/>"#),
                1,
            ),
        ] {
            let mut check = Workbench::default();
            check.load_bytes(edited.as_bytes(), "invalid.ggb").unwrap();
            assert_ne!(check.file_import_losses().1, 0, "{name}");
        }
    }
    for bad in [
        coords("t_{2}"),
        r#"<coords x="1" y="2" z="3"/>"#,
        r#"<coords x="0" y="0" z="0"/>"#,
        r#"<coords x="1e308" y="1e308" z="-1e308"/>"#,
    ] {
        let edited = xml.replacen(coords("t_{1}"), bad, 1);
        let mut check = Workbench::default();
        check.load_bytes(edited.as_bytes(), "invalid.ggb").unwrap();
        assert_ne!(check.file_import_losses().1, 0, "{bad}");
    }
}

/// Files of version 1.4.0 name only the tangents that were defined, and with
/// an arc they are not always the first ones.
#[test]
fn a_file_that_names_only_the_defined_common_tangents_opens() {
    let arc = |command: &str, from: &str, to: &str| {
        format!("A = {from}\nB = {to}\nc = {command}(O, A, B)")
    };
    let mut places = BTreeSet::new();
    for first in [
        "c = Circle(O, 3.5)".to_owned(),
        "c = Circle(O, 1)".to_owned(),
        "c = Circle(O, 6)".to_owned(),
        arc("CircularArc", "(1, 0)", "(0, 1)"),
        arc("CircularSector", "(0, -1)", "(1, 0)"),
        arc("CircularSector", "(-1, -1)", "(1, 0)"),
        arc("CircularArc", "(1, 0)", "(-1, -1)"),
        arc("CircularArc", "(1, 1)", "(1, -1)"),
        arc("CircularArc", "(1, -1.5)", "(1, 1.5)"),
        arc("CircularArc", "(1, 0)", "(1, 1.8)"),
    ] {
        let script = format!("O = (0, 0)\n{first}\nD = (4, 0)\nd = Circle(D, 1)");
        let live = Workbench::from_script(&format!("{script}\nt = Tangent(c, d)")).unwrap();
        let named = labels(&live).into_iter().find(|l| l.starts_with('t'));
        let named = named.unwrap();
        let all = slots(&live, &named);
        places.insert(all.iter().map(String::is_empty).collect::<Vec<_>>());
        let output = |names: Vec<&String>| -> String {
            let names = names.into_iter().enumerate();
            let names = names.map(|(at, name)| format!(" a{at}=\"{name}\""));
            format!("<output{}/>", names.collect::<String>())
        };
        let xml = saved_xml(&live);
        let full = output(all.iter().collect());
        assert!(xml.contains(&full), "{first}: no {full}");
        let short = output(all.iter().filter(|name| !name.is_empty()).collect());
        let mut opened = Workbench::default();
        opened
            .load_for_export(xml.replace(&full, &short).as_bytes(), "short.ggb")
            .unwrap_or_else(|e| panic!("{first}: {e}"));
        assert_eq!(slots(&opened, &named), all, "{first}");
        for label in all.iter().filter(|name| !name.is_empty()) {
            assert_eq!(value(&opened, label), value(&live, label), "{label}");
        }
        assert_replays(&opened, "short");
        // A subsequent save writes the four slots. The pole-based
        // reassignment on read is recorded in expressionargs-limited.
        let mut expected = all.clone();
        if first.contains("Circular") {
            match all
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice()
            {
                ["t_{1}", "", "t_{2}", ""] => expected[3] = "f".into(),
                ["", "", "t_{1}", "t_{2}"] => {
                    expected[0] = "f".into();
                    expected[1] = "g".into();
                }
                ["", "", "t", ""] => expected[0] = "f".into(),
                ["t_{1}", "t_{2}", "t_{3}", "t_{4}"] => {}
                _ => panic!("unexpected initial slots: {all:?}"),
            }
        }
        assert_eq!(slots(&reopen(&opened), &named), expected, "{first}");
    }
    assert!(places.len() >= 5, "{places:?}");
}
