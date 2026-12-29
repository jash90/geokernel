//! Saving a root command whose algorithm removed some of its outputs.

use super::*;
use crate::properties::Field;

const ROOTS: &str = "b = 10\nf(x) = sin(x)\nR = Roots(f, 1, b)";
const GROWN: &str = "b = 4\nf(x) = sin(x)\nR = Roots(f, 1, b)";
const PARTLY: &str = "P = (1, 1)\nb = 10\nf(x) = sin(x)\n{A, B, C} = Roots(f, 1, b)";
const EXTREMA: &str = "b = 10\nf(x) = sin(x)\nE = Extremum(f, 1, b)";
const VIEW_ROOTS: &str = "b = 4\nf(x) = (x - 1) (x^2 - b) + sin(x) / 10\nR = Root(f)";
const VIEW_EXTREMA: &str = "b = 2\nf(x) = x^4 - b x^2 + sin(x) / 10\nE = Extremum(f)";
const INTERVAL: &str = "b = 7\nf(x) = sin(x)\nh(x) = 0\nR = Intersect(f, h, 1, b)";

/// Runs lines, sets `b` and edits the history.
fn edit(w: &mut Workbench, edits: &[&str]) {
    for edit in edits {
        if let Ok(value) = edit.parse::<f64>() {
            let b = w.construction().id("b").unwrap();
            assert!(w.set_number(b, value), "{edit}");
        } else if let Some(label) = edit.strip_prefix("delete ") {
            let id = w.construction().id(label).unwrap();
            assert!(w.delete(id), "{edit}");
        } else {
            match *edit {
                "undo" => assert!(w.undo()),
                "redo" => assert!(w.redo()),
                "reopen" => *w = reopened(w),
                line => w.run_line(line).unwrap(),
            }
        }
    }
}

fn edited(script: &str, edits: &[&str]) -> Workbench {
    let mut w = Workbench::from_script(script).unwrap();
    edit(&mut w, edits);
    w
}

fn reopened(w: &Workbench) -> Workbench {
    let bytes = w.export_ggb(None).unwrap();
    let mut opened = Workbench::default();
    opened.load_for_export(&bytes, "saved.ggb").unwrap();
    opened
}

/// The saved outputs of the root command.
fn outputs(w: &Workbench) -> String {
    let bytes = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let names = ["Root", "Roots", "Extremum", "Intersect"];
    let command = names.map(|name| format!("<command name=\"{name}\">"));
    let lines = xml
        .lines()
        .skip_while(|line| !command.iter().any(|c| c == line));
    lines.skip(2).take(1).collect()
}

/// The labelled points and numbers with their first coordinate.
fn values(w: &Workbench) -> String {
    let c = w.construction();
    let mut values: Vec<_> = c
        .ids()
        .filter(|&id| !c.label(id).starts_with('\0') && c.label(id) != "b")
        .filter_map(|id| match c.value(id) {
            Value::Point { x, .. } | Value::Number(x) => Some(format!("{}={x:.2}", c.label(id))),
            Value::Undefined => Some(format!("{}=?", c.label(id))),
            _ => None,
        })
        .collect();
    values.sort();
    values.join(" ")
}

const MISMATCH: &str = "the points of a root command do not match its roots, \
                        which the export cannot save";

/// Why the document is not saved.
fn refusal(w: &Workbench) -> String {
    w.export_ggb(None)
        .map_or_else(|error| error.to_string(), |_| "saved".into())
}

#[test]
fn a_root_command_is_saved_with_the_empty_slots_of_its_lost_outputs() {
    for (script, few, many, saved, found) in [
        (ROOTS, "4", "10", "R_{1}", "A=6.28 B=9.42 R_{1}=3.14"),
        (EXTREMA, "3", "10", "E_{1}", "A=4.71 B=7.85 E_{1}=1.57"),
        (VIEW_ROOTS, "-1", "4", "R_{1}", "A=1.03 B=1.98 R_{1}=-1.99"),
        (
            VIEW_EXTREMA,
            "-1",
            "2",
            "E_{1}",
            "A=0.03 B=0.99 E_{1}=-1.01",
        ),
    ] {
        let mut w = edited(script, &[few]);
        for _ in 0..2 {
            let slots = format!("<output a0=\"{saved}\" a1=\"\" a2=\"\"/>");
            assert_eq!(outputs(&w), slots, "{script}");
            let before = values(&w);
            w = reopened(&w);
            assert_eq!(values(&w), before, "{script}");
            edit(&mut w, &[many]);
            assert_eq!(values(&w), found, "{script}");
            assert_eq!(values(&reopened(&w)), found, "{script}");
            edit(&mut w, &[few]);
        }
    }
}

#[test]
fn an_object_keeps_the_label_it_took_from_a_lost_root() {
    let mut w = edited(ROOTS, &["4", "R_{2} = (9, 9)", "reopen"]);
    assert_eq!(values(&w), "R_{1}=3.14 R_{2}=9.00");
    edit(&mut w, &["10"]);
    assert_eq!(values(&w), "A=6.28 B=9.42 R_{1}=3.14 R_{2}=9.00");

    let mut w = edited(GROWN, &["10", "4", "A = (9, 9)", "reopen"]);
    assert_eq!(values(&w), "A=9.00 R=3.14");
    edit(&mut w, &["10"]);
    assert_eq!(values(&w), "A=9.00 B=6.28 C=9.42 R=3.14");
}

#[test]
fn a_document_can_be_saved_after_its_roots_went_and_returned() {
    let read = ROOTS.to_owned() + "\nd = x(R_{3})";
    let rename = "Rename(f, \"g\")";
    for (script, edits, saved) in [
        (ROOTS, &["4", "10"][..], ["R_{1}", "A", "B"]),
        (GROWN, &["10", "4", "10"], ["R", "A", "B"]),
        (GROWN, &["10", "4", "10", "undo", "redo"], ["R", "A", "B"]),
        // The construction is rebuilt while the roots are lost.
        (GROWN, &["10", "4", "undo", "redo", "10"], ["R", "A", "B"]),
        (GROWN, &["10", "4", rename, "10"], ["R", "A", "B"]),
        (GROWN, &["10", "4", "A = (9, 9)", "10"], ["R", "B", "C"]),
        // With no root left the first point goes too and returns as `R`.
        (&read, &["2", "10"], ["R", "A", "R_{3}"]),
        (&read, &["2", "10", "undo", "redo"], ["R", "A", "R_{3}"]),
        (INTERVAL, &["10", "d = x(A)", "2", "10"], ["R", "B", "A"]),
    ] {
        let mut w = edited(script, edits);
        for _ in 0..2 {
            let [a, b, c] = saved;
            let slots = format!("<output a0=\"{a}\" a1=\"{b}\" a2=\"{c}\"/>");
            assert_eq!(outputs(&w), slots, "{script} {edits:?}");
            let before = values(&w);
            w = reopened(&w);
            assert_eq!(values(&w), before, "{script} {edits:?}");
        }
    }
}

/// These are the lines of the version before the empty slots.
#[test]
fn a_root_command_that_lost_nothing_is_saved_as_before() {
    let rename = "Rename(R_{2}, \"W\")";
    for (script, edits, saved) in [
        (ROOTS, &[][..], "a0=\"R_{1}\" a1=\"R_{2}\" a2=\"R_{3}\""),
        (
            ROOTS,
            &["4", "undo"],
            "a0=\"R_{1}\" a1=\"R_{2}\" a2=\"R_{3}\"",
        ),
        (
            ROOTS,
            &["reopen", "12.7"],
            "a0=\"R_{1}\" a1=\"R_{2}\" a2=\"R_{3}\" a3=\"A\"",
        ),
        (ROOTS, &[rename], "a0=\"R_{1}\" a1=\"W\" a2=\"R_{3}\""),
        (GROWN, &[], "a0=\"R\""),
        (GROWN, &["10"], "a0=\"R\" a1=\"A\" a2=\"B\""),
        (
            EXTREMA,
            &["12"],
            "a0=\"E_{1}\" a1=\"E_{2}\" a2=\"E_{3}\" a3=\"A\"",
        ),
        (VIEW_ROOTS, &["5"], "a0=\"R_{1}\" a1=\"R_{2}\" a2=\"R_{3}\""),
        (VIEW_EXTREMA, &[], "a0=\"E_{1}\" a1=\"E_{2}\" a2=\"E_{3}\""),
    ] {
        let w = edited(script, edits);
        assert_eq!(
            outputs(&w),
            format!("<output {saved}/>"),
            "{script} {edits:?}"
        );
    }
}

/// `AlgoRoots.initPoints` removes the first point too when no root is left
/// and another object reads a later one. The reopened command has only the
/// read point, which keeps its root; the others do not return.
#[test]
fn a_read_root_keeps_its_slot_when_no_root_is_left() {
    for (reader, slots, found) in [
        ("d = x(R_{3})", ["", "", "R_{3}"], "R_{3}=9.42 d=9.42"),
        ("d = x(R_{2})", ["", "R_{2}", ""], "R_{2}=6.28 d=6.28"),
        (
            "d = x(R_{2})\ne = x(R_{3})",
            ["", "R_{2}", "R_{3}"],
            "R_{2}=6.28 R_{3}=9.42 d=6.28 e=9.42",
        ),
    ] {
        let mut w = edited(&format!("{ROOTS}\n{reader}"), &["2"]);
        let [a, b, c] = slots;
        let slots = format!("<output a0=\"{a}\" a1=\"{b}\" a2=\"{c}\"/>");
        assert_eq!(outputs(&w), slots);
        for _ in 0..3 {
            let before = values(&w);
            w = reopened(&w);
            assert_eq!(values(&w), before);
            edit(&mut w, &["4"]);
            assert_eq!(values(&w), before);
            // Nothing is freed now, but the other slots stay empty, one for
            // every root there is.
            for many in ["10", "13"] {
                edit(&mut w, &[many]);
                assert_eq!(values(&w), found);
                assert_eq!(values(&reopened(&w)), found);
            }
            edit(&mut w, &["2"]);
        }
    }
}

/// The command would not find its second root again after such a file is
/// opened (see `the_empty_slot_of_a_file_is_saved_again`).
#[test]
fn a_lost_root_before_a_read_one_is_not_saved() {
    let mut w = edited(&format!("{ROOTS}\nd = x(R_{{3}})"), &["4"]);
    assert_eq!(values(&w), "R_{1}=3.14 R_{3}=? d=?");
    assert_eq!(refusal(&w), MISMATCH);
    edit(&mut w, &["10"]);
    assert_eq!(outputs(&w), "<output a0=\"R_{1}\" a1=\"A\" a2=\"R_{3}\"/>");
}

/// A file of the reference can have such a slot. Its point stays the third
/// root when the file is saved again.
#[test]
fn the_empty_slot_of_a_file_is_saved_again() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="b"><value val="4"/></element>
        <expression label="f" exp="f(x) = sin(x)" type="function"/>
        <element type="function" label="f"/>
        <command name="Roots"><input a0="f" a1="1" a2="b"/>
            <output a0="R" a1="" a2="C"/></command>
        <element type="point" label="R"/>
        <element type="point" label="C"/>
        <expression label="d" exp="x(C)" type="numeric"/>
        <element type="numeric" label="d"/>
    </construction></geogebra>"#;
    let mut w = Workbench::default();
    w.load_for_export(xml.as_bytes(), "gap.ggb").unwrap();
    for _ in 0..2 {
        assert_eq!(values(&w), "C=? R=3.14 d=?");
        assert_eq!(outputs(&w), r#"<output a0="R" a1="" a2="C"/>"#);
        w = reopened(&w);
    }
    // Why saving does not make such a gap: the second root gets no point
    // here, and the third one gets another point beside `C`.
    edit(&mut w, &["7"]);
    assert_eq!(values(&w), "C=? R=3.14 d=?");
    edit(&mut w, &["10"]);
    assert_eq!(values(&w), "A=9.42 C=9.42 R=3.14 d=9.42");
    assert_eq!(refusal(&w), MISMATCH);
}

/// The command has fewer points than slots, so that its new point gets the slot
/// of the last one.
#[test]
fn a_new_point_in_the_slot_of_another_one_is_not_saved() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="b"><value val="4"/></element>
        <expression label="f" exp="f(x) = sin(x)" type="function"/>
        <element type="function" label="f"/>
        <command name="Roots"><input a0="f" a1="1" a2="b"/>
            <output a0="R" a1="" a2="C" a3="D"/></command>
        <element type="point" label="R"/>
        <element type="point" label="C"/>
        <element type="point" label="D"/>
    </construction></geogebra>"#;
    let mut w = Workbench::default();
    w.load_for_export(xml.as_bytes(), "gap.ggb").unwrap();
    assert_eq!(outputs(&w), r#"<output a0="R" a1="" a2="C" a3="D"/>"#);
    edit(&mut w, &["13"]);
    assert_eq!(values(&w), "A=12.57 C=9.42 D=12.57 R=3.14");
    assert_eq!(refusal(&w), MISMATCH);
}

/// The later points of such a command would get other roots after opening
/// (see `the_empty_slot_of_a_file_is_saved_again`).
#[test]
fn a_missing_point_that_no_lost_root_left_is_not_saved() {
    let w = edited(GROWN, &["13", "B = (9, 9)"]);
    assert_eq!(values(&w), "A=6.28 B=9.00 C=12.57 R=3.14");
    assert_eq!(refusal(&w), MISMATCH);
}

/// The missing point would come back in the opened document, at once or later
/// with its root.
#[test]
fn a_missing_point_before_lost_roots_is_not_saved() {
    for (script, edits, found) in [
        (GROWN, &["13", "A = (9, 9)", "4"][..], "A=9.00 R=3.14"),
        (GROWN, &["13", "A = (9, 9)", "7"], "A=9.00 R=3.14"),
        (GROWN, &["13", "A = (9, 9)", "2", "7"], "A=9.00 R=3.14"),
    ] {
        let w = edited(script, edits);
        assert_eq!(values(&w), found, "{edits:?}");
        assert_eq!(refusal(&w), MISMATCH, "{edits:?}");
    }
}

/// The new command keeps the names of the old one, and later points come back
/// with new names (`other-roots-extremum-fewer` in the recording of the
/// redefinitions).
#[test]
fn a_command_that_replaced_a_grown_one_is_saved_with_its_roots() {
    let first = "R_{1} = Extremum(f, 3, b)";
    for (edits, found, saved, later) in [
        (
            &["13", first][..],
            // the fourth root should go with the old command
            "A=? R_{1}=4.71 R_{2}=7.85 R_{3}=11.00",
            "R_{1}=4.71 R_{2}=7.85 R_{3}=11.00",
            &["7", "13"][..],
        ),
        (&["13", first, "7"], "R_{1}=4.71", "R_{1}=4.71", &["13"]),
    ] {
        let mut w = edited(ROOTS, edits);
        assert_eq!(values(&w), found, "{edits:?}");
        let mut opened = reopened(&w);
        assert_eq!(values(&opened), saved, "{edits:?}");
        for w in [&mut w, &mut opened] {
            edit(w, later);
            assert_eq!(values(w), "A=7.85 B=11.00 R_{1}=4.71", "{edits:?}");
        }
    }
}

/// The last point was typed again, and then its root and one before it went.
#[test]
fn a_command_that_lost_the_root_of_a_typed_point_is_saved() {
    let mut w = edited(PARTLY, &["3", "13", "D = (9, 9)", "7"]);
    assert_eq!(outputs(&w), r#"<output a0="A" a1="B" a2=""/>"#);
    let mut opened = reopened(&w);
    for (edits, found) in [
        (&[][..], "A=3.14 B=6.28 D=9.00 P=1.00"),
        (&["10"], "A=3.14 B=6.28 C=9.42 D=9.00 P=1.00"),
        (&["13"], "A=3.14 B=6.28 C=9.42 D=9.00 E=12.57 P=1.00"),
    ] {
        for w in [&mut w, &mut opened] {
            edit(w, edits);
            assert_eq!(values(w), found);
        }
    }
}

/// A rebuild makes the point of a returned root after the points of the later
/// ones.
#[test]
fn the_points_of_a_root_command_are_saved_in_the_order_of_its_roots() {
    let script = "b = 2\nf(x) = sin(x)\nB = Roots(f, 1, b)";
    let typed = ["10", "7", "A = (1, 1)", "10", "d = x(C)"];
    for last in [&["undo", "redo"][..], &["Rename(d, \"e\")"]] {
        let w = edited(script, &[&typed[..], last].concat());
        assert_eq!(outputs(&w), r#"<output a0="B" a1="C" a2="D"/>"#, "{last:?}");
        assert_eq!(values(&reopened(&w)), values(&w), "{last:?}");
    }
    let script = "b = 10\nf(x) = sin(x)\n{R, , C} = Roots(f, 1, b)\nB = $boundarySlot(R, 2)";
    let w = edited(script, &[]);
    assert_eq!(outputs(&w), r#"<output a0="R" a1="B" a2="C"/>"#);
    assert_eq!(values(&reopened(&w)), values(&w));
}

/// A reader refuses a command that has more outputs than the file has slots.
/// The root gets its point when the file is opened, and here when `b` changes.
#[test]
fn a_last_root_without_a_point_is_saved_as_an_empty_slot() {
    let line = "b = 10\nf(x) = sin(x)\n{A, B, } = Roots(f, 1, b)";
    for (script, edits, saved) in [
        (line, &[][..], r#"<output a0="A" a1="B" a2=""/>"#),
        (
            &line.replace("B, ", ", "),
            &[],
            r#"<output a0="A" a1="" a2=""/>"#,
        ),
        (
            GROWN,
            &["13", "C = (9, 9)"],
            r#"<output a0="R" a1="A" a2="B" a3=""/>"#,
        ),
        (
            PARTLY,
            &["3", "13", "D = (9, 9)"],
            r#"<output a0="A" a1="B" a2="C" a3=""/>"#,
        ),
        (
            ROOTS,
            &["4", "10", "B = (9, 9)"],
            r#"<output a0="R_{1}" a1="A" a2=""/>"#,
        ),
    ] {
        let mut w = edited(script, edits);
        assert_eq!(outputs(&w), saved);
        let mut opened = reopened(&w);
        for w in [&mut w, &mut opened] {
            edit(w, &["13.1"]);
        }
        assert_eq!(values(&opened), values(&w), "{script} {edits:?}");
    }
}

/// The document of `script`, opened from a file that also has a command we
/// cannot read, with the object `input` as its argument.
fn partly_read(script: &str, input: &str) -> Workbench {
    let bytes = edited(script, &[]).export_ggb(None).unwrap();
    partly_read_file(&geo_import::archive::extract_xml(&bytes).unwrap(), input)
}

fn partly_read_file(xml: &str, input: &str) -> Workbench {
    let native = format!(
        r#"<command name="NoSuchCommand"><input a0="{input}"/><output a0="Native"/></command>
<element type="point" label="Native"><coords x="1" y="1" z="1"/></element>
</construction>"#
    );
    let mut w = Workbench::default();
    let xml = xml.replace("</construction>", &native);
    w.load_bytes(xml.as_bytes(), "native.ggb").unwrap();
    assert_eq!(w.file_import_losses(), (1, 0));
    w
}

#[test]
fn a_command_whose_first_name_was_taken_is_not_saved() {
    let read = ROOTS.to_owned() + "\nd = x(R_{3})\ne = x(R_{2})";
    let named = GROWN.replace("R =", "A =");
    let taken = ["10", "d = x(C)", "2", "A = (1, 1)", "10"];
    for (script, edits, reason) in [
        (
            &read,
            &["2", "10", "R_{1} = Extremum(f, 1, b)"][..],
            "missing definition for `R_{1}`",
        ),
        (&named, &taken[..4], "missing output `B`"),
        (&named, &taken, "duplicate output `B`"),
    ] {
        let error = edited(script, edits).export_ggb(None).unwrap_err();
        assert!(error.to_string().contains(reason), "{error}");
    }
}

fn saved_over(w: &Workbench) -> Result<String, String> {
    let bytes = w.preserve_native_save(w.export_ggb(None).unwrap())?;
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    Ok(xml.into_owned())
}

/// A new definition removes the other points, and the command that reads one
/// of them goes too. No root is lost: the file is saved as before.
#[test]
fn a_redefinition_with_fewer_roots_is_saved_over_a_partly_read_file() {
    for (script, line, found) in [
        (PARTLY, "A = Roots(f, 1, 4)", "A=3.14 P=1.00"),
        (
            "b = 4\nf(x) = x^2 - b\n{A, B} = Root(f)",
            "A = Root(x - 1)",
            "A=1.00",
        ),
    ] {
        let mut w = partly_read(script, "B");
        edit(&mut w, &[line]);
        assert_eq!(values(&w), found);
        let xml = saved_over(&w).unwrap();
        assert!(xml.contains(r#"<output a0="A"/>"#), "{xml}");
        assert!(!xml.contains("NoSuchCommand"), "{xml}");
    }
}

/// What reads the root would go with its label, or read the object that has
/// the label now. The reference keeps it.
#[test]
fn a_partly_read_file_is_not_saved_over_after_a_root_was_lost() {
    for input in ["P", "B"] {
        let mut w = partly_read(PARTLY, input);
        assert!(w.can_save_native());
        edit(&mut w, &["4"]);
        assert_eq!(values(&w), "A=3.14 P=1.00");
        assert!(!w.can_save_native());
        assert!(saved_over(&w).is_err());
        // A copy can be saved.
        assert_eq!(outputs(&w), r#"<output a0="A" a1="" a2=""/>"#);
        for (typed, found) in [
            (&[][..], "A=3.14 B=6.28 C=9.42 P=1.00"),
            (&["B = (5, 5)"], "A=3.14 B=5.00 C=6.28 D=9.42 P=1.00"),
            (
                &["R = Roots(f, 4, 10)", "Rename(R_{1}, \"B\")"],
                "A=3.14 B=6.28 C=6.28 D=9.42 P=1.00 R_{2}=9.42",
            ),
        ] {
            edit(&mut w, typed);
            edit(&mut w, &["10"]);
            assert_eq!(values(&w), found);
            assert!(!w.can_save_native(), "{typed:?}");
            assert!(saved_over(&w).is_err(), "{typed:?}");
            edit(&mut w, &["undo"]);
            edit(&mut w, &vec!["undo"; typed.len()]);
        }
        edit(&mut w, &["undo"]);
        let xml = saved_over(&w).unwrap();
        assert!(xml.contains(r#"<output a0="A" a1="B" a2="C"/>"#), "{xml}");
        let native = format!(r#"<command name="NoSuchCommand"><input a0="{input}"/>"#);
        assert!(xml.contains(&native), "{xml}");
    }
}

/// A file names a lost root that something reads, here a command we cannot
/// read. A rename, a deletion or an undo builds the document again from the
/// lines of the file, and the root gets its label back.
#[test]
fn a_partly_read_file_opened_with_a_lost_root_is_never_saved_over() {
    let mut wrong = Vec::new();
    for (script, few) in &LOSING[..3] {
        let file = xml(&edited(script, &["M = Midpoint(A, B)", few]));
        let file = file.replace("Midpoint", "NoSuchCommand");
        for edits in [
            &[][..],
            &["10"],
            &["Rename(P, \"Z\")"],
            &["Rename(P, \"Z\")", "10"],
            &["delete P"],
            &["delete P", "10"],
            &["k = 1", "undo"],
            &["k = 1", "undo", "redo"],
            &["10", "undo", "10"],
            &["P = Point(f)"],
        ] {
            let mut w = Workbench::default();
            w.load_bytes(file.as_bytes(), "native.ggb").unwrap();
            assert_eq!(w.file_import_losses(), (1, 0));
            edit(&mut w, edits);
            if w.can_save_native() || saved_over(&w).is_ok() {
                wrong.push(format!("{script:?} {edits:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "saved over:\n{}", wrong.join("\n"));
}

#[test]
fn a_partly_read_file_is_saved_over_after_a_root_command_got_new_roots() {
    let empty = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="b"><value val="10"/></element>
        <expression label="f" exp="f(x) = sin(x)" type="function"/>
        <element type="function" label="f"/>
        <command name="Roots"><input a0="f" a1="1" a2="b"/>
            <output a0="R" a1="A" a2=""/></command>
        <element type="point" label="R"/>
        <element type="point" label="A"/>
</construction></geogebra>"#;
    for (mut w, edits, saved) in [
        (
            partly_read(GROWN, "R"),
            &["7", "10"][..],
            r#"a0="R" a1="A" a2="B"/>"#,
        ),
        (
            partly_read(GROWN, "R"),
            &["13", "C = (9, 9)", "13.1"],
            r#"a0="R" a1="A" a2="B" a3="D"/>"#,
        ),
        (
            partly_read_file(empty, "R"),
            &["10.1"],
            r#"a0="R" a1="A" a2="B"/>"#,
        ),
    ] {
        edit(&mut w, edits);
        let xml = saved_over(&w).unwrap();
        assert!(xml.contains(saved), "{edits:?} {xml}");
        let native = r#"<command name="NoSuchCommand"><input a0="R"/>"#;
        assert!(xml.contains(native), "{xml}");
    }
}

fn xml(w: &Workbench) -> String {
    let bytes = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    xml.into_owned()
}

fn set(w: &mut Workbench, object: &str, field: Field, text: &str) {
    let set = w.edit_property(&[object.into()], field, text, None);
    assert!(set.is_ok(), "{object} {text}: {set:?}");
}

/// What the file of `w` says in the element `label`.
fn element(w: &Workbench, label: &str) -> String {
    let xml = xml(w);
    let (_, rest) = xml.split_once(&format!("label=\"{label}\">")).unwrap();
    rest.split_once("</element>").unwrap().0.to_owned()
}

/// Opens the file of `w` with other tags in the element `label`.
fn with_tags(w: &Workbench, label: &str, tags: &str) -> Workbench {
    let start = format!("label=\"{label}\">");
    let old = start.clone() + &element(w, label);
    let xml = xml(w).replace(&old, &(start + tags));
    let mut opened = Workbench::default();
    opened.load_for_export(xml.as_bytes(), "tags.ggb").unwrap();
    opened
}

/// Root commands, and the `b` that takes `B` and `C` from them.
const LOSING: [(&str, &str); 4] = [
    (PARTLY, "4"),
    (
        "P = (1, 1)\nb = 10\nf(x) = sin(x)\n{A, B, C} = Extremum(f, 1, b)",
        "4",
    ),
    (
        "P = (1, 1)\nb = 10\nf(x) = (x - 1) ((x - 4)^2 - b / 5) + sin(x) / 10\n{A, B, C} = Root(f)",
        "-1",
    ),
    (
        "P = (1, 1)\nb = 10\nf(x) = sin(x)\nh(x) = 0\n{A, B, C} = Intersect(f, h, 1, b)",
        "4",
    ),
];

/// A property that is kept as a text: its object, the line or the field of
/// the window that sets it, the text and the attribute that saves it.
type Reader = (
    &'static str,
    &'static str,
    Option<Field>,
    &'static str,
    &'static str,
);

const READERS: [Reader; 20] = [
    (
        "P",
        "SetDynamicColor(P, x(B) / 10, 0, 0)",
        None,
        "x(B) / 10",
        "dynamicr",
    ),
    ("P", "", Some(Field::DynamicGreen), "x(B) / 10", "dynamicg"),
    ("P", "", Some(Field::DynamicBlue), "x(B) / 10", "dynamicb"),
    (
        "c",
        "SetDynamicColor(c, 0, 0, 0, x(B) / 10)",
        None,
        "x(B) / 10",
        "dynamica",
    ),
    ("A", "", Some(Field::DynamicRed), "x(B) / 10", "dynamicr"),
    (
        "A1",
        "SetDynamicColor(A1, x(B) / 10, 0, 0)",
        None,
        "x(B) / 10",
        "dynamicr",
    ),
    ("P", "", Some(Field::VerticalIncrement), "x(B)", "val"),
    ("P", "", Some(Field::VerticalIncrement), "x(B(2))", "val"),
    ("P", "", Some(Field::AnimationStep), "x(B)", "step"),
    ("Q", "", Some(Field::AnimationStep), "x(B)", "step"),
    ("s", "s = Slider(0, 5, x(B))", None, "x(B)", "step"),
    ("s", "s = Slider(0, 5, 0.1, x(B))", None, "x(B)", "speed"),
    ("v", "", Some(Field::StartPoint), "B + (1, 1)", "exp"),
    ("v", "", Some(Field::StartPoint), "B", "exp"),
    ("v", "", Some(Field::StartPoint), "B(1)", "exp"),
    ("l", "", Some(Field::StartPoint), "B + (1, 1)", "exp"),
    ("l", "", Some(Field::StartPoint), "B", "exp"),
    (
        "P",
        "",
        Some(Field::AnimationStep),
        "Sum(k x(B), k, 1, 3)",
        "step",
    ),
    // The parser does not say which input of these is missing.
    (
        "P",
        "",
        Some(Field::DynamicRed),
        "Mean({x(B), 1})",
        "dynamicr",
    ),
    (
        "v",
        "",
        Some(Field::StartPoint),
        "Translate(B, (1, 1))",
        "exp",
    ),
];

/// The document of `script` with such a property that reads `point` in place
/// of `B`, its text and what the file has of it.
fn reading(script: &str, reader: Reader, point: &str) -> (Workbench, String, String) {
    let (object, line, field, text, attribute) = reader;
    let text = text.replace('B', point);
    let mut w = edited(script, &["c = Circle((0, 0), 1)", "Q = Point(c)"]);
    edit(&mut w, &["v = Vector((1, 1))", "l = {1, 2}", "A1 = 3"]);
    // Give the cell an explicit foreground to exercise a channel
    // serialized by GeoNumeric. The uncoloured case has its own test
    // below and in saved-new-look-006.
    if object == "A1" {
        edit(&mut w, &[r##"SetColor(A1, "#0A6E3C")"##]);
    }
    match field {
        Some(field) => set(&mut w, object, field, &text),
        None => edit(&mut w, &[&line.replace('B', point)]),
    }
    let saved = format!("{attribute}=\"{text}\"");
    (w, text, saved)
}

/// If a cell does not have a chosen colour, the channel is absent
/// from the saved XML. A lost root still blocks that save. Setting
/// the colour after the root returns must recover the live channel.
#[test]
fn a_lost_root_still_blocks_a_channel_with_no_colour_set() {
    for (script, few) in LOSING {
        let mut w = edited(script, &["A1 = 3", "SetDynamicColor(A1, x(B) / 10, 0, 0)"]);
        assert!(!element(&w, "A1").contains("<objColor"));
        let opened = reopened(&w);
        let id = opened.construction.id("A1").unwrap();
        assert!(opened
            .construction
            .appearance(id)
            .dynamic
            .channels
            .iter()
            .all(Option::is_none));
        edit(&mut w, &[few]);
        assert_eq!(refusal(&w), unsaved("A1", "x(B) / 10"));
        edit(&mut w, &["10"]);
        assert!(!element(&w, "A1").contains("<objColor"));
        edit(&mut w, &[r##"SetColor(A1, "#0A6E3C")"##]);
        for doc in [&w, &reopened(&w)] {
            assert!(element(doc, "A1").contains(r#"dynamicr="x(B) / 10""#));
        }
    }
}

#[test]
fn a_lost_root_blocks_a_slider_with_an_inherited_colour() {
    for (script, few) in LOSING {
        let mut w = edited(
            script,
            &[
                "n = 4",
                "sl = Slider(0, 5)",
                "SetDynamicColor(n, x(B) / 10, 0, 0)",
            ],
        );
        let src = w.construction.id("n").unwrap();
        let slider = w.construction.id("sl").unwrap();
        w.copy_visual_style(src, slider);
        w.finish_style_edits();
        assert!(w.construction.keeps_template_color(slider));
        assert!(!element(&w, "sl").contains("<objColor"));
        edit(&mut w, &["SetDynamicColor(n, 0, 0, 0)", few]);
        assert_eq!(refusal(&w), unsaved("sl", "x(B) / 10"));
    }
}

/// Why a document is not saved with the property `text` of `object`.
fn unsaved(object: &str, text: &str) -> String {
    format!(
        "a property of `{object}` names an object that is gone (`{text}`), \
         which the export cannot save while a command has a lost root"
    )
}

/// The open document gets the property back with the root, an opened file
/// would not.
#[test]
fn a_property_that_reads_a_lost_root_is_not_saved() {
    let mut wrong = Vec::new();
    for (script, few) in LOSING {
        for reader in READERS {
            let (mut w, text, saved) = reading(script, reader, "B");
            for _ in 0..2 {
                edit(&mut w, &[few]);
                if reader.0 == "s" {
                    // The command creates a dependent NumberValue for both
                    // step and speed, even before the file has been read.
                    assert!(w.construction().id("B").is_some(), "{script}: {saved}");
                    assert!(xml(&w).contains(&saved), "{script}: {saved}");
                } else if refusal(&w) != unsaved(reader.0, &text) {
                    let refusal = refusal(&w);
                    wrong.push(format!("{script:?} {} {saved}: {refusal}", reader.0));
                }
                edit(&mut w, &["10", "reopen"]);
                assert!(xml(&w).contains(&saved), "{script}: {saved}");
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // A file can have square brackets. The message names the first property.
    let lengths = "<incrementY val=\"Length[{A, B}]\"/>";
    let w = edited(PARTLY, &["SetDynamicColor(A, x(B) / 10, 0, 0)"]);
    let mut w = with_tags(&w, "P", &(element(&w, "P") + lengths));
    for _ in 0..2 {
        assert!(element(&w, "P").contains(lengths));
        edit(&mut w, &["4"]);
        assert_eq!(refusal(&w), unsaved("P", "Length[{A, B}]"));
        edit(&mut w, &["10", "reopen"]);
    }
}

/// Desktop 112919f. If the root was missing at XML read, its
/// coordinate is still the speed definition. The speed is zero until
/// the next read with the point defined, even when it reappears earlier.
#[test]
fn a_speed_read_while_its_root_is_undefined_keeps_the_label_on_open() {
    for (script, few) in LOSING {
        for source in ["x(B)", "x(B)+1"] {
            let mut w = edited(script, &["s = Slider(0, 5)"]);
            set(&mut w, "s", Field::AnimationSpeed, source);
            let speed = |w: &Workbench| {
                let c = w.construction();
                c.slider_speed_value(c.id("s").unwrap())
            };
            let initial = speed(&w);
            let saved = element(&w, "s");
            let tag = saved
                .split_once("speed=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap();
            let attr = format!("speed=\"{tag}\"");
            assert!(tag.contains("x(B)"));
            assert!(initial > 0.);
            edit(&mut w, &[few, "reopen"]);
            assert!(w.construction().id("B").is_some(), "{script}");
            assert!(element(&w, "s").contains(&attr));
            assert_eq!(speed(&w), 0.);
            edit(&mut w, &["10"]);
            assert!(w.construction().numeric_value("x(B)").unwrap().is_finite());
            assert_eq!(speed(&w), 0., "{script}");
            assert!(element(&w, "s").contains(&attr));
            edit(&mut w, &["reopen"]);
            assert_eq!(speed(&w), initial);
            edit(&mut w, &[few, "10"]);
            assert_eq!(speed(&w), initial);
            edit(&mut w, &["undo"]);
            assert_eq!(speed(&w), 0.);
            edit(&mut w, &["redo"]);
            assert_eq!(speed(&w), initial);
        }
    }
}

/// Only inputs that were already present at file read notify this
/// expression. An explicit construction update visits every algorithm.
#[test]
fn the_other_inputs_of_a_speed_still_trigger_an_update() {
    let mut w = edited(
        PARTLY,
        &[
            "k=2",
            "s=Slider(0,5,0.1,k x(B))",
            "t=Slider(0,5,0.1,x(B)+1)",
            "u=Slider(0,5,0.1,x(B)+b)",
            "4",
            "reopen",
            "10",
        ],
    );
    let speed = |w: &Workbench, name: &str| {
        let c = w.construction();
        c.slider_speed_value(c.id(name).unwrap())
    };
    let x = w.construction().numeric_value("x(B)").unwrap();
    assert_eq!(speed(&w, "s"), 0.);
    assert_eq!(speed(&w, "t"), 0.);
    assert_eq!(speed(&w, "u"), x + 10.);
    edit(&mut w, &["SetValue(k,3)"]);
    assert_eq!(speed(&w, "s"), 3. * x);
    assert_eq!(speed(&w, "t"), 0.);
    edit(&mut w, &["UpdateConstruction()"]);
    assert_eq!(speed(&w, "t"), x + 1.);
}

#[test]
fn replacing_a_speed_does_not_leave_a_reader_in_the_xml_snapshot() {
    for s in ["s=Slider(0,5)", "s=Slider(0,5,0.1,x(B))"] {
        let mut w = edited(PARTLY, &[s]);
        let id = w.construction().id("s").unwrap();
        if w.construction().slider_speed_source(id).is_none() {
            set(&mut w, "s", Field::AnimationSpeed, "x(B)");
        }
        set(&mut w, "s", Field::AnimationSpeed, "1");
        edit(&mut w, &["4"]);
        assert!(w.construction().id("B").is_some(), "{s}");
        assert!(!element(&w, "s").contains("x(B)"));
        edit(&mut w, &["10", "undo"]);
        assert!(w.construction().id("B").is_none(), "{s}");
        edit(&mut w, &["redo"]);
        assert!(w.construction().id("B").is_some(), "{s}");
        assert_eq!(refusal(&w), "saved");
        edit(&mut w, &["reopen", "4"]);
        assert!(w.construction().id("B").is_none(), "{s}");
    }
}

/// Only a file would lose the property.
#[test]
fn a_tool_is_made_beside_a_property_that_reads_a_lost_root() {
    let texts = geo_import::tools::draft::Texts {
        command: "Own".into(),
        ..Default::default()
    };
    let inputs = ["D".to_owned(), "E".to_owned()];
    let made = |w: &Workbench| {
        let made = w
            .tool_draft()?
            .create(&inputs, &["M".into()], &texts, w.custom_tools());
        made.map_err(|error| format!("{error:?}"))
    };
    let mut wrong = Vec::new();
    for (script, few) in LOSING {
        for reader in READERS {
            let (mut w, text, saved) = reading(script, reader, "B");
            edit(&mut w, &["D = (2, 2)", "E = (5, 3)", "M = Midpoint(D, E)"]);
            let tool = made(&w).unwrap();
            edit(&mut w, &[few]);
            if reader.0 == "s" {
                assert!(w.construction().id("B").is_some());
                assert!(xml(&w).contains(&saved));
            } else {
                assert_eq!(refusal(&w), unsaved(reader.0, &text));
            }
            if made(&w).as_ref() != Ok(&tool) {
                wrong.push(format!("{script:?} {} {text}: {:?}", reader.0, made(&w)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The parts of a chart are counted although the file is refused now.
#[test]
fn a_chart_needs_room_beside_a_property_that_reads_a_lost_root_too() {
    let numbers = "Sequence(k, k, 1, 250000)";
    let pie = format!("p = PieChart({numbers})");
    let color = "SetDynamicColor(P, x(B) / 10, 0, 0)";
    let mut w = edited(PARTLY, &[&pie, color, "4"]);
    let sticks = w.run_line(&format!("p = StickGraph({numbers}, {numbers})"));
    assert_eq!(sticks, Err("object appearance is too large".into()));
    assert_eq!(refusal(&w), unsaved("P", "x(B) / 10"));
    edit(&mut w, &["p = StickGraph({1, 2}, {1, 2})", "10"]);
    assert_eq!(refusal(&w), "saved");
}

/// Desktop 112919f, AnimationStepModel and CmdSlider. A coordinate
/// expression keeps the interval output even when it is undefined.
/// Reopening an undefined step makes it automatic. A later file read
/// omits that expression and releases its last reader.
#[test]
fn a_slider_increment_keeps_the_root_it_reads_until_its_last_reader_is_gone() {
    for (script, few) in LOSING {
        for input in ["command", "dialog"] {
            let at = format!("{script} {input}");
            let line = if input == "command" {
                "s=Slider(0,5,x(B))"
            } else {
                "s=Slider(0,5)"
            };
            let mut w = edited(script, &[line]);
            if input == "dialog" {
                set(&mut w, "s", Field::SliderStep, "x(B)");
            }
            let step = |doc: &Workbench| {
                let c = doc.construction();
                c.slider_step_value(c.id("s").unwrap())
            };
            let initial = step(&w);
            assert!(initial.is_finite(), "{at}");
            edit(&mut w, &[few]);
            let c = w.construction();
            assert!(c.id("B").is_some(), "{at}");
            assert!(step(&w).is_nan(), "{at}");
            assert!(element(&w, "s").contains("step=\"x(B)\""), "{at}");
            let mut opened = reopened(&w);
            assert!(opened.construction().id("B").is_some(), "{at}");
            assert_eq!(step(&opened), 0.1, "{at}");
            assert_eq!(outputs(&opened), r#"<output a0="A" a1="B" a2=""/>"#, "{at}");
            assert!(!element(&opened, "s").contains("step=\""), "{at}");
            edit(&mut opened, &["10", few]);
            assert!(opened.construction().id("B").is_some(), "{at}");
            assert_eq!(step(&opened), 0.1, "{at}");
            edit(&mut opened, &["reopen"]);
            assert!(opened.construction().id("B").is_none(), "{at}");
            edit(&mut w, &["10"]);
            assert_eq!(step(&w), initial, "{at}");
            edit(&mut w, &["undo"]);
            assert_eq!(step(&w), 0.1, "{at}");
            assert!(w.construction().id("B").is_some(), "{at}");
            edit(&mut w, &["redo"]);
            assert_eq!(step(&w), initial, "{at}");
            set(&mut w, "s", Field::SliderStep, "1");
            edit(&mut w, &[few]);
            assert!(w.construction().id("B").is_some(), "{at}");
            assert_eq!(step(&w), 1., "{at}");
            edit(&mut w, &["10", "undo"]);
            assert!(w.construction().id("B").is_none(), "{at}");
            assert_eq!(step(&w), 1., "{at}");
        }
    }
}

#[test]
fn a_slider_with_a_truly_missing_increment_input_is_not_saved() {
    let mut w = edited(PARTLY, &["s=Slider(0,5)", "4"]);
    assert!(w.construction().id("B").is_none());
    let id = w.construction().id("s").unwrap();
    let mut style = w.construction().slider_style(id).clone();
    style.step_expression = Some("x(B)".into());
    w.save_property(Property::SliderStyle {
        label: "s".into(),
        style,
    })
    .unwrap();
    assert_eq!(refusal(&w), unsaved("s", "x(B)"));
}

/// Desktop 112919f. A slider whose file had no animation tag and
/// the slider of a slow plot both keep live references on file.
/// Replacing a slider copies the step value and the speed expression.
#[test]
fn replacing_a_slider_that_reads_a_root_and_editing_its_step_differ() {
    let w = edited(PARTLY, &["s = Slider(0, 5)"]);
    let tags = element(&w, "s");
    let bare = tags.lines().filter(|tag| !tag.starts_with("<animation"));
    let bare = with_tags(&w, "s", &bare.collect::<String>());
    assert!(!element(&bare, "s").contains("<animation"));
    let plot = edited(PARTLY, &["SlowPlot(f)"]);
    for (mut w, slider) in [(bare, "s"), (plot, "a")] {
        let id = w.construction().id(slider).unwrap();
        let x = w.construction().numeric_value("x(B)").unwrap();

        // The live step retains its input even while it has no value.
        w.save_property(Property::SliderStepText {
            label: slider.to_owned(),
            step: "x(B)".to_owned(),
        })
        .unwrap();
        assert_eq!(w.construction().slider_step_source(id), Some("x(B)"));
        edit(&mut w, &["4"]);
        assert!(w.construction().id("B").is_some());
        assert!(w.construction().slider_step_value(id).is_nan());
        assert!(element(&w, slider).contains("step=\"x(B)\""));
        // TextPropertyModel ignores an empty edit of an empty field.
        assert_eq!(w.property_value(id, Field::SliderStep), "");
        w.edit_property(&[slider.into()], Field::SliderStep, "", None)
            .unwrap();
        assert!(w.construction().slider_step_value(id).is_nan());
        edit(&mut w, &["10"]);
        assert!(element(&w, slider).contains("step=\"x(B)\""));

        // The anonymous x(B) of a replacement holds the label while
        // the document is open, even though the step now holds a number.
        edit(&mut w, &[&format!("{slider} = Slider(0, 5, x(B))"), "4"]);
        assert!(w.construction().id("B").is_some());
        assert_eq!(w.construction().fixed_slider_step(id), Some(x));
        let fixed = format!("step=\"{x}\"");
        assert!(element(&w, slider).contains(&fixed));
        edit(&mut w, &["10", "undo"]);
        assert!(w.construction().id("B").is_none());
        assert!(element(&w, slider).contains(&fixed));
        edit(&mut w, &["redo"]);
        assert!(element(&w, slider).contains(&fixed));

        // The speed reads zero at the same point, retaining the label.
        edit(
            &mut w,
            &[&format!("{slider} = Slider(0, 5, 0.1, x(B))"), "4"],
        );
        let speed = |w: &Workbench| {
            let c = w.construction();
            c.animation_speed(c.id(slider).unwrap())
        };
        assert_eq!(speed(&w), Some(0.));
        assert!(element(&w, slider).contains("speed=\"x(B)\""));
        if slider == "s" {
            let opened = reopened(&w);
            assert!(opened.construction().id("B").is_some());
            assert_eq!(speed(&opened), Some(0.));
            assert!(element(&opened, slider).contains("speed=\"x(B)\""));
        }
        edit(&mut w, &["10"]);
        assert_eq!(speed(&w), Some(x));
        assert!(element(&w, slider).contains("speed=\"x(B)\""));
    }
}

/// Desktop 112919f. A discarded speed still retains a missing
/// root until undo or reload rebuilds the command without that reader.
#[test]
fn a_replaced_slider_speed_keeps_its_root_only_until_undo() {
    for speed in ["a+1", "2"] {
        let mut w = edited(PARTLY, &["a = Slider(0,5)"]);
        edit(
            &mut w,
            &[
                "StartAnimation(a,true)",
                "a = Slider(0,5,0.1,x(B))",
                &format!("a = Slider(0,5,0.1,{speed})"),
                "4",
            ],
        );
        assert!(w.construction().id("B").is_some());
        assert!(!element(&w, "a").contains("x(B)"));
        edit(&mut w, &["10", "undo"]);
        assert!(w.construction().id("B").is_none());
        edit(&mut w, &["redo"]);
        assert!(w.construction().id("B").is_some());
        let mut opened = reopened(&w);
        edit(&mut opened, &["4"]);
        assert!(opened.construction().id("B").is_none());
    }
}

#[test]
fn a_property_that_reads_a_kept_root_is_saved_beside_a_lost_one() {
    // The parser reads this text, but not the name of its command by itself.
    let command = (
        "P",
        "",
        Some(Field::DynamicRed),
        "LinearEccentricity(c) + x(B)",
        "dynamicr",
    );
    for (script, few) in LOSING {
        for reader in READERS.into_iter().chain([command]) {
            let (mut w, _, saved) = reading(script, reader, "A");
            edit(&mut w, &[few]);
            assert_eq!(outputs(&w), r#"<output a0="A" a1="" a2=""/>"#);
            for edits in [&["reopen"][..], &["10", "reopen"]] {
                assert!(xml(&w).contains(&saved), "{script}: {saved}");
                edit(&mut w, edits);
            }
            assert!(xml(&w).contains(&saved), "{script}: {saved}");
        }
    }
    // The file has the speed of the window in place of the typed one.
    let mut w = edited(PARTLY, &["s = Slider(0, 5, 0.1, x(B))"]);
    set(&mut w, "s", Field::AnimationSpeed, "x(A)");
    edit(&mut w, &["4"]);
    assert!(element(&w, "s").contains("speed=\"x(A)\""));
}

/// Without a lost root such a property is left out, but the step of a point on
/// a path is written as typed if it was not read from a file. A lost root has
/// no name that would tell it from the deleted object, which can come back too.
#[test]
fn a_property_that_reads_a_deleted_object_is_refused_only_beside_a_lost_root() {
    for (script, few) in LOSING {
        let script = script.to_owned() + "\nD = (2, 2)";
        for (opened, reader) in [false, true].iter().flat_map(|o| READERS.map(|r| (*o, r))) {
            let (mut w, text, saved) = reading(&script, reader, "D");
            if opened {
                edit(&mut w, &["reopen"]);
            }
            assert!(xml(&w).contains(&saved), "{saved}");
            if reader.4 == "val" {
                // A journal can be replayed with D missing. A live deletion
                // instead copies its definition, checked separately below.
                let mut next = w.copy(&w.log);
                assert!(next.remove("D", w.construction()));
                w.restore(next).unwrap();
            } else {
                edit(&mut w, &["delete D"]);
            }
            let written = xml(&w).contains(&saved);
            assert_eq!(written, reader.0 == "Q" && !opened, "{saved}");
            edit(&mut w, &[few]);
            let refusal = refusal(&w);
            edit(&mut w, &["10", "D = (2, 2)"]);
            // A deletion takes some properties from the open document as well.
            let expected = match xml(&w).contains(&saved) {
                true => unsaved(reader.0, &text),
                false => "saved".into(),
            };
            assert_eq!(refusal, expected, "{saved}");
            assert!(refusal != "saved" || reader.4 != "val", "{saved}");
        }
    }
}

#[test]
fn a_deleted_step_input_is_materialized_before_a_different_root_is_lost() {
    for (script, few) in LOSING {
        let script = script.to_owned() + "\nD = (2, 2)";
        for (opened, reader) in [false, true]
            .iter()
            .flat_map(|o| READERS.map(|r| (*o, r)))
            .filter(|(_, r)| r.4 == "val")
        {
            let (mut w, text, saved) = reading(&script, reader, "D");
            let value = geo_kernel::expr::point_increment_value(w.construction(), &text).unwrap();
            assert_eq!(value, if text == "x(D)" { 2. } else { 4. });
            if opened {
                edit(&mut w, &["reopen"]);
            }
            assert!(xml(&w).contains(&saved));
            edit(&mut w, &["delete D", few]);
            assert_eq!(refusal(&w), "saved");
            for edits in [&[][..], &["10", "D = (7, 8)", "reopen"][..]] {
                edit(&mut w, edits);
                let c = w.construction();
                let step = w.file_tag(c.id("P").unwrap(), "incrementY", "val").unwrap();
                assert!(!step.contains('D'), "{step}");
                assert_eq!(
                    geo_kernel::expr::point_increment_value(c, step),
                    Some(value),
                    "{step}"
                );
                assert!(element(&w, "P").contains("incrementY"));
            }
        }
    }
}

/// `Point(list)` keeps a deleted first point without a label too.
#[test]
fn a_deleted_point_of_a_list_is_no_lost_root() {
    let list = "L = If(b == 1, {{1, 2}}, {{1, 2}, {3, 4}})";
    let mut w = edited("P = (1, 1)\nb = 1", &[list, "D = Point(L)", "2"]);
    set(&mut w, "P", Field::VerticalIncrement, "x(D)");
    assert!(element(&w, "P").contains("val=\"x(D)\""));
    edit(&mut w, &["delete D"]);
    let c = w.construction();
    assert!(c.ids().any(|id| c.is_freed_output(id)));
    assert!(!element(&w, "P").contains("x(D)"));
}

/// The object is there, so its name is no lost root.
#[test]
fn a_property_that_reads_an_object_of_another_kind_is_left_out_as_before() {
    let script = PARTLY.to_owned() + "\nD = (2, 2)";
    // The parser has other words for these, or for one of their names.
    let kinds = ["e^x(B)", "x(B) pi", "sin x(B)"]
        .map(|text| ("P", "", Some(Field::VerticalIncrement), text, "val"));
    for reader in READERS.into_iter().chain(kinds) {
        let (mut w, _, saved) = reading(&script, reader, "D");
        edit(&mut w, &["D = 5"]);
        let written = xml(&w).contains(&saved);
        edit(&mut w, &["4"]);
        assert_eq!(xml(&w).contains(&saved), written, "{saved}");
    }
}

/// Text lengths and sums with a bound name have all their inputs.
/// Other properties below are dropped even without a lost root.
#[test]
fn a_text_with_no_missing_object_does_not_stop_a_file_with_a_lost_root() {
    for (object, field, text) in [
        ("P", Field::DynamicRed, "random()"),
        ("P", Field::DynamicRed, "t == \"hi\""),
        ("P", Field::VerticalIncrement, "Length(t)"),
        ("P", Field::VerticalIncrement, "Sum(k, k, 1, 3)"),
        ("P", Field::AnimationStep, "random()"),
        ("Q", Field::AnimationStep, "random()"),
    ] {
        let lines = ["t = \"hi\"", "c = Circle((0, 0), 1)", "Q = Point(c)"];
        let mut w = edited(PARTLY, &lines);
        set(&mut w, object, field, text);
        for b in ["10", "4"] {
            edit(&mut w, &[b]);
            assert_eq!(refusal(&w), "saved", "{text}");
            if field == Field::VerticalIncrement {
                assert!(element(&w, object).contains("incrementY"), "{text}");
            }
        }
    }
}

/// An object can have the name of a command.
#[test]
fn an_object_named_like_a_command_does_not_stop_a_file_with_a_lost_root() {
    let mut w = edited(PARTLY, &["Length = 7"]);
    set(&mut w, "P", Field::DynamicRed, "Length / 10");
    edit(&mut w, &["4"]);
    assert_eq!(refusal(&w), "saved");
    assert!(xml(&w).contains("dynamicr=\"Length / 10\""));
}

/// The kernel keeps a root that is read here, or the file has the text.
#[test]
fn what_else_reads_a_lost_root_is_saved_and_returns_with_it() {
    // A slider can go to another place of the file when a root returns.
    let sorted = |w: &Workbench| {
        let mut lines: Vec<_> = xml(w).lines().map(str::to_owned).collect();
        lines.sort();
        lines
    };
    let check = |mut w: Workbench, saved: &str| {
        for b in ["10", "4"] {
            edit(&mut w, &[b]);
            assert!(xml(&w).contains(saved), "{saved}");
        }
        let mut opened = reopened(&reopened(&w));
        edit(&mut w, &["10", "reopen"]);
        edit(&mut opened, &["10", "reopen"]);
        assert!(xml(&w).contains(saved), "{saved}");
        assert_eq!(sorted(&w), sorted(&opened), "{saved}");
    };
    let png = include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
    for (object, field, text, saved) in [
        ("P", Field::Condition, "x(B) > 3", "\"x(B) &gt; 3\""),
        ("s", Field::SliderMin, "x(B)", "min=\"x(B)\""),
        ("s", Field::SliderMax, "x(B)", "max=\"x(B)\""),
        ("t", Field::Anchor, "B", "<startPoint exp=\"B\""),
        ("pic1", Field::ImageCorner1, "B", "number=\"0\" exp=\"B\""),
        ("pic1", Field::ImageCorner2, "B", "number=\"1\" exp=\"B\""),
        ("pic1", Field::ImageCorner4, "B", "number=\"2\" exp=\"B\""),
        ("pic1", Field::ImageCenter, "B", "number=\"3\" exp=\"B\""),
    ] {
        let mut w = edited(PARTLY, &["s = Slider(0, 5)", "t = \"hi\""]);
        w.insert_images(vec![png.to_vec()], [(0., 0.), (2., 0.)]);
        if field == Field::ImageCenter {
            set(&mut w, object, Field::CenterImage, "true");
        }
        set(&mut w, object, field, text);
        check(w, saved);
    }
    for (line, saved) in [
        ("t = Text(\"hi\", B + (1, 1))", "a1=\"B + (1, 1)\""),
        ("A1 = x(B)", "label=\"A1\" exp=\"x(B)\""),
    ] {
        check(edited(PARTLY, &[line]), saved);
    }
    let mut w = edited(PARTLY, &["t = \"hi\" + x(B)"]);
    set(&mut w, "P", Field::DynamicCaption, "t");
    check(w, "<dynamicCaption val=\"t\"/>");
    let mut w = edited(PARTLY, &[]);
    assert!(w.submit_cas(0, "x(B) + 1"));
    check(w, "<expression value=\"x(B) + 1\"/>");
    let mut w = edited(PARTLY, &[]);
    w.add_trace("B", None).unwrap();
    check(w, "<spreadsheetTrace val=\"true\"");
    let w = edited(PARTLY, &["g(x) = x(B) x"]);
    for (object, tag) in [
        ("g", "<tableview column=\"1\" points=\"true\"/>"),
        ("P", "<ggbscript val=\"SetValue[P, B]\"/>"),
    ] {
        check(with_tags(&w, object, &(element(&w, object) + tag)), tag);
    }
}
