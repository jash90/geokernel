//! Saving a root command whose algorithm removed some of its outputs.

use super::*;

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
    w.export_ggb(None).unwrap_err().to_string()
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
    for (script, edits, found) in [
        (GROWN, ["13", "B = (9, 9)"], "A=6.28 B=9.00 C=12.57 R=3.14"),
        (
            ROOTS,
            ["13", "R_{1} = Extremum(f, 3, b)"],
            "A=? R_{1}=4.71 R_{2}=7.85",
        ),
    ] {
        let w = edited(script, &edits);
        assert_eq!(values(&w), found);
        assert_eq!(refusal(&w), MISMATCH);
    }
}

/// The missing point would come back in the opened document, at once or later
/// with its root.
#[test]
fn a_missing_point_before_lost_roots_is_not_saved() {
    let first = "R_{1} = Extremum(f, 3, b)";
    for (script, edits, found) in [
        (GROWN, &["13", "A = (9, 9)", "4"][..], "A=9.00 R=3.14"),
        (GROWN, &["13", "A = (9, 9)", "7"], "A=9.00 R=3.14"),
        (GROWN, &["13", "A = (9, 9)", "2", "7"], "A=9.00 R=3.14"),
        (ROOTS, &["13", first, "7"], "R_{1}=4.71"),
    ] {
        let w = edited(script, edits);
        assert_eq!(values(&w), found, "{edits:?}");
        assert_eq!(refusal(&w), MISMATCH, "{edits:?}");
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
