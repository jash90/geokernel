//! What a document from a file holds when it is saved and opened again, and
//! what the properties window reads of it.

use super::*;

fn opened(name: &str) -> Workbench {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let mut wb = Workbench::default();
    let bytes = std::fs::read(format!("{dir}/{name}")).unwrap();
    wb.load_bytes(&bytes, name).unwrap();
    wb
}

fn reopened(wb: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    again
        .load_bytes(&wb.export_ggb(None).unwrap(), "file.ggb")
        .unwrap();
    again
}

fn property(wb: &Workbench, label: &str, field: Field) -> String {
    wb.property_value(wb.construction.id(label).unwrap(), field)
}

#[test]
fn a_number_keeps_its_fraction_until_its_value_changes() {
    let wb = opened("saved-template-017.xml");
    assert_eq!(property(&wb, "r", Field::Definition), "1 / 2");
    assert_eq!(property(&reopened(&wb), "r", Field::Definition), "1 / 2");
    for change in ["r = 0.7", "SetValue(r, 0.7)"] {
        let mut wb = opened("saved-template-017.xml");
        wb.run_line(change).unwrap();
        assert_eq!(property(&wb, "r", Field::Definition), "0.7", "{change}");
        assert!(wb.undo());
        assert_eq!(property(&wb, "r", Field::Definition), "1 / 2", "{change}");
        assert!(wb.redo());
        assert_eq!(property(&wb, "r", Field::Definition), "0.7", "{change}");
        let wb = reopened(&wb);
        let r = wb.construction.id("r").unwrap();
        assert_eq!(wb.construction.value(r), Value::Number(0.7), "{change}");
        assert_eq!(property(&wb, "r", Field::Definition), "0.7", "{change}");
    }
}

#[test]
fn update_scripts_change_the_definition_before_the_next_save() {
    // The pinned template has SetValue(n,n+1) on A and
    // SetValue(n,10n) on B = A+(1,1).
    let mut wb = opened("saved-template-021.xml");
    wb.set_scripts_allowed(true);
    let definition = |w: &Workbench| property(w, "n", Field::Definition);
    assert_eq!(definition(&wb), "10");
    let a = wb.construction.id("A").unwrap();
    assert!(wb.move_point(a, 3., 4.));
    assert_eq!(definition(&wb), "110");
    assert_eq!(definition(&reopened(&wb)), "110");
    assert!(wb.undo());
    assert_eq!(definition(&wb), "10");
    assert!(wb.redo());
    assert_eq!(definition(&wb), "110");
}

#[test]
fn setting_a_scalar_uses_the_edit_precision_without_changing_the_number() {
    use crate::options::Opt;
    let mut wb = Workbench::from_script("a = 1+2").unwrap();
    let definition = |w: &Workbench| property(w, "a", Field::Definition);
    assert_eq!(definition(&wb), "1 + 2");
    wb.run_line("SetValue(a, 1/3)").unwrap();
    assert_eq!(definition(&wb), "0.33333");
    assert_eq!(wb.construction.numeric_value("a"), Some(1. / 3.));
    assert_eq!(definition(&reopened(&wb)), "0.33333");
    wb.set_option(Opt::Rounding, "6").unwrap();
    assert_eq!(definition(&wb), "0.3333333333");
    assert_eq!(definition(&reopened(&wb)), "0.3333333333");
    assert!(wb.undo() && wb.undo());
    assert_eq!(definition(&wb), "1 + 2");
    assert!(wb.redo());
    assert_eq!(definition(&wb), "0.33333");
    wb.run_line("a = 2/7").unwrap();
    assert_eq!(definition(&wb), "2 / 7");
    assert_eq!(definition(&reopened(&wb)), "2 / 7");
}

#[test]
fn even_an_equal_set_value_can_discard_a_definition() {
    for (formula, original, new) in [
        ("15°+15°", "15° + 15°", "30°"),
        ("0.10", "0.10", "0.1"),
        ("1.234567890123", "1.234567890123", "1.23457"),
        ("1.234567890123°", "1.234567890123°", "1.23457°"),
        ("1E-8", "1*10^(-8)", "0"),
        ("2^3", "2³", "8"),
        ("2*pi", "2π", "6.28319"),
        ("3.14 rad", "3.14 rad", "179.90875°"),
    ] {
        let mut wb = Workbench::from_script(&format!("a = {formula}")).unwrap();
        let definition = |w: &Workbench| property(w, "a", Field::Definition);
        assert_eq!(definition(&wb), original, "{formula}");
        let depth = wb.undo_depth().0;
        wb.run_line("SetValue(a,a)").unwrap();
        assert_eq!(wb.undo_depth(), (depth + 1, 0), "{formula}");
        assert_eq!(definition(&wb), new, "{formula}");
        assert_eq!(definition(&reopened(&wb)), new, "{formula}");
        assert!(wb.undo());
        assert_eq!(definition(&wb), original, "{formula}");
        assert!(wb.redo());
        assert_eq!(definition(&wb), new, "{formula}");
    }
}

#[test]
fn a_new_name_follows_the_set_number_and_its_replacement_has_its_own_formula() {
    let mut wb = Workbench::from_script("k = 2\na = 2*k\nb = 1+2").unwrap();
    wb.run_line("SetValue(a, 5)").unwrap();
    assert_eq!(property(&wb, "a", Field::Definition), "2k");
    wb.run_line("SetValue(b, 5)").unwrap();
    wb.run_line("Rename(b, \"t\")").unwrap();
    wb.run_line("b = 2/3").unwrap();
    for w in [&wb, &reopened(&wb)] {
        assert_eq!(property(w, "t", Field::Definition), "5");
        assert_eq!(property(w, "b", Field::Definition), "2 / 3");
        assert_eq!(property(w, "a", Field::Definition), "2k");
        assert_eq!(w.construction.numeric_value("a"), Some(4.));
    }
}

#[test]
fn setting_an_undefined_number_consumes_one_random_draw() {
    // Desktop 112919f with SetSeed(7). The first two draws are 237,165.
    for initial in ["?", "0/0", "sqrt(-1)", "1", "2/3"] {
        let mut wb = Workbench::default();
        wb.run_line(&format!("a={initial}")).unwrap();
        for line in [
            "b=RandomBetween(1,a)",
            "SetSeed(7)",
            "SetValue(a,1000)",
            "u=RandomBetween(1,1000)",
        ] {
            wb.run_line(line).unwrap();
        }
        let c = wb.construction();
        assert_eq!(c.numeric_value("b"), Some(237.), "{initial}");
        assert_eq!(c.numeric_value("u"), Some(165.), "{initial}");
    }
}

#[test]
fn a_double_from_set_value_is_not_a_typed_decimal_after_replay() {
    // At the reference revision 3 * 0.1 is exactly 0.3 for a typed
    // decimal. With the same double from SetValue it is one ulp higher.
    for initial in ["?", "0.1", "1/3", "0/0", "Slider(0,5)"] {
        let mut wb = Workbench::from_script(&format!("a = {initial}\nd = 3a")).unwrap();
        let depth = wb.undo_depth().0;
        let check = |w: &Workbench| {
            assert_eq!(property(w, "a", Field::Definition), "0.1", "{initial}");
            assert_eq!(
                w.construction.numeric_value("d"),
                Some(0.30000000000000004),
                "{initial}"
            );
        };
        wb.run_line("SetValue(a,0.1)").unwrap();
        assert_eq!(wb.undo_depth(), (depth + 1, 0), "{initial}");
        check(&wb);
        check(&reopened(&wb));
        assert!(wb.undo());
        if initial == "0.1" {
            assert_eq!(wb.construction.numeric_value("d"), Some(0.3));
        }
        assert!(wb.redo());
        check(&wb);
        check(&reopened(&wb));
    }
}

#[test]
fn a_cell_keeps_all_typed_digits_until_it_is_set() {
    for source in ["1.50", "0.1000000000000000055", "0.10"] {
        let wb = Workbench::from_script(&format!("A1 = {source}")).unwrap();
        let mut wb = reopened(&reopened(&wb));
        let definition = |w: &Workbench| property(w, "A1", Field::Definition);
        assert_eq!(definition(&wb), source);
        wb.run_line("SetValue(A1,0.1)").unwrap();
        assert_eq!(definition(&reopened(&wb)), "0.1");
        assert!(wb.undo());
        assert_eq!(definition(&reopened(&wb)), source);
    }
}

#[test]
fn numeric_drawing_follows_the_definition_replacing_a_formula() {
    // Desktop 112919f. A hidden number writes its own style again
    // after a set, even if the previous definition replaced a formula.
    let tags = |wb: &Workbench| {
        let bytes = wb.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        let el = xml
            .split_once(r#"<element type="numeric" label="a">"#)
            .unwrap()
            .1
            .split_once("</element>")
            .unwrap()
            .0;
        [
            "<show ",
            "<layer ",
            "<labelMode ",
            "<slider ",
            "<lineStyle ",
            "<animation ",
        ]
        .map(|tag| el.contains(tag))
    };
    for formula in ["?", "infinity"] {
        let mut wb = reopened(&Workbench::from_script(&format!("a={formula}")).unwrap());
        wb.run_line("SetValue(a,2)").unwrap();
        assert_eq!(
            tags(&wb),
            [true, true, true, false, false, true],
            "{formula}"
        );
    }
    for (formula, simple) in [("1+1", false), ("2", true), ("pi", false), ("1.50", true)] {
        let mut wb = Workbench::from_script("k=2\na=2k").unwrap();
        wb.run_line(&format!("a={formula}")).unwrap();
        assert_eq!(
            tags(&wb),
            [simple, false, false, false, false, false],
            "{formula}"
        );
        wb.run_line("SetValue(a,2)").unwrap();
        assert_eq!(tags(&wb), [true, true, true, false, false, true]);
    }
    let mut wb = Workbench::from_script("a=Slider(0,5)").unwrap();
    wb.run_line("a=1+1").unwrap();
    let mut wb = reopened(&wb);
    assert_eq!(tags(&wb), [true, false, false, true, true, true]);
    wb.run_line("SetValue(a,2)").unwrap();
    assert_eq!(tags(&wb), [true; 6]);
    assert_eq!(tags(&reopened(&wb)), [true; 6]);
}

#[test]
fn a_reopened_constant_uses_the_layout_of_its_new_numeric_class() {
    for (first, second, kind) in [
        ("30°", "1.50", Kind::Number),
        ("1+2", "30°", Kind::Angle),
        ("3", "15°+15°", Kind::Angle),
    ] {
        let mut wb = Workbench::from_script(&format!("a={first}")).unwrap();
        wb.run_line(&format!("a={second}")).unwrap();
        let mut wb = reopened(&wb);
        for stage in 0..3 {
            let c = wb.construction();
            assert_eq!(c.kind(c.id("a").unwrap()), kind);
            let bytes = wb.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&bytes).unwrap();
            let el = xml
                .split_once(r#" label="a">"#)
                .unwrap()
                .1
                .split_once("</element>")
                .unwrap()
                .0;
            assert!(el.contains("<show "), "{first} {second} {stage} {el}");
            for tag in ["<lineStyle ", "<slider "] {
                assert_eq!(
                    el.contains(tag),
                    kind == Kind::Angle,
                    "{first} {second} {stage} {el}"
                );
            }
            if stage == 0 {
                wb.run_line("SetValue(a,2)").unwrap();
            } else {
                wb = reopened(&wb);
            }
        }
    }
}

#[test]
fn a_literal_keeps_its_expression_only_up_to_the_numeric_set() {
    // Desktop 112919f. A typed 2 has a definition. Even setting it
    // to the same value changes the XML and is an undo step.
    for set in ["SetValue(a,2)", "SetValue(a,4)"] {
        let mut wb = reopened(&Workbench::from_script("a = 2").unwrap());
        let check = |wb: &Workbench, literal: bool| {
            assert_eq!(
                wb.export_presentation(None).object_styles["a"].literal_expression,
                literal
            );
            let bytes = wb.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&bytes).unwrap();
            assert_eq!(xml.contains(r#"<expression label="a""#), literal);
            let element = xml
                .split_once(r#"<element type="numeric" label="a">"#)
                .unwrap()
                .1
                .split_once("</element>")
                .unwrap()
                .0;
            assert!(element.contains(r#"<show object="false""#), "{element}");
            assert_eq!(
                element.contains(r#"<labelMode val="1"/>"#),
                !literal,
                "{element}"
            );
            assert_eq!(element.contains("<layer "), !literal, "{element}");
        };
        check(&wb, true);
        wb.run_line(set).unwrap();
        check(&wb, false);
        check(&reopened(&wb), false);
        assert!(wb.undo());
        check(&wb, true);
        assert!(wb.redo());
        check(&wb, false);
    }
}

#[test]
fn a_new_set_writes_the_simple_numeric_style_instead_of_the_previous_expression() {
    // Desktop 112919f. A decimal can already be drawable, unlike an
    // expression that needs a computation. Neither is a visible slider.
    for (source, simple) in [
        ("-3", true),
        ("(1)", true),
        ("2+5", false),
        ("3.141592653589793", false),
        ("0/0", false),
        ("?", false),
        ("2/3", false),
    ] {
        let mut wb = Workbench::default();
        wb.run_line(&format!("a={source}")).unwrap();
        let check = |w: &Workbench, set: bool| {
            let bytes = w.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&bytes).unwrap();
            let el = xml
                .split_once(r#"<element type="numeric" label="a">"#)
                .unwrap()
                .1
                .split_once("</element>")
                .unwrap()
                .0;
            assert_eq!(
                xml.contains(r#"<expression label="a""#),
                !set,
                "{source} {el}"
            );
            assert_eq!(
                el.contains(r#"<show object="false""#),
                set || simple,
                "{source} {el}"
            );
            for tag in ["<layer ", "<labelMode ", "<animation "] {
                assert_eq!(el.contains(tag), set, "{source} {tag} {el}");
            }
            assert!(
                !el.contains("<lineStyle ") && !el.contains("<slider "),
                "{source} {el}"
            );
        };
        check(&wb, false);
        wb.run_line("SetValue(a,2)").unwrap();
        check(&wb, true);
        check(&reopened(&wb), true);
    }
}

#[test]
fn assigning_a_slider_its_current_value_keeps_the_previous_undo_step() {
    // Desktop 112919f (compiled FileAppState, whose equalsTo is always
    // false): the typed SetValue(a,a) is a checkpoint of its own although
    // nothing changes, so the step that made the slider stays below it.
    for line in ["a=Slider(0,5)", "a=Slider(0°,90°)"] {
        let mut wb = Workbench::default();
        wb.run_line(line).unwrap();
        let steps = wb.undo_depth().0;
        let a = wb.construction.id("a").unwrap();
        let value = wb.construction.value(a);
        wb.run_line("SetValue(a,a)").unwrap();
        assert_eq!(wb.undo_depth(), (steps + 1, 0), "{line}");
        assert!(wb.undo());
        assert_eq!(wb.undo_depth(), (steps, 1), "{line}");
        let a = wb.construction.id("a").expect("the slider stays");
        assert_eq!(wb.construction.value(a), value, "{line}");
        assert!(wb.undo());
        assert!(wb.construction.id("a").is_none());
        assert!(wb.redo());
        assert!(wb.construction.id("a").is_some());
        assert!(wb.redo());
        assert_eq!(wb.undo_depth(), (steps + 1, 0), "{line}");
        let a = wb.construction.id("a").unwrap();
        assert_eq!(wb.construction.value(a), value, "{line}");
    }
}

/// The `exp` of the `<expression>` the saved file has for the Boolean
/// `label`, which stands before its element.
fn saved_boolean_literal(wb: &Workbench, label: &str) -> Option<String> {
    let bytes = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let element = xml
        .find(&format!(r#"<element type="boolean" label="{label}">"#))
        .unwrap_or_else(|| panic!("no boolean element `{label}`: {xml}"));
    let tag = format!(r#"<expression label="{label}" exp=""#);
    let at = xml.find(&tag)?;
    assert!(at < element, "{xml}");
    let rest = &xml[at + tag.len()..];
    Some(rest[..rest.find('"').unwrap()].to_owned())
}

/// The value of the Boolean `label` and whether it still has its literal:
/// in the document, in its file and in the file read again.
fn check_boolean(wb: &Workbench, label: &str, value: bool, literal: bool, at: &str) {
    let saved = literal.then(|| value.to_string());
    let again = reopened(wb);
    for (w, read) in [(wb, ""), (&again, " (read again)")] {
        let c = w.construction();
        let id = c
            .id(label)
            .unwrap_or_else(|| panic!("{at}{read}: no {label}"));
        assert_eq!(c.kind(id), Kind::Boolean, "{at}{read}");
        assert_eq!(c.value(id), Value::Bool(value), "{at}{read}");
        assert_eq!(w.has_boolean_literal(id), literal, "{at}{read}");
        assert_eq!(saved_boolean_literal(w, label), saved, "{at}{read}");
    }
}

/// The same through the text snapshot of a document typed here.
fn check_boolean_snapshot(wb: &Workbench, label: &str, value: bool, literal: bool, at: &str) {
    let mut journal = Workbench::default();
    journal.restore_text(&wb.snapshot_text()).unwrap();
    check_boolean(&journal, label, value, literal, &format!("{at}: snapshot"));
}

#[test]
fn a_boolean_literal_keeps_its_expression_only_up_to_the_first_set() {
    // Desktop 112919f: k=false is saved as <expression label="k"
    // exp="false"/> and its element. GeoBoolean.setValue starts with
    // setDefinition(null), so the first SetValue removes the expression
    // and is an undo step, also when the value stays (false, 0 and 7 are
    // all false; 1 is true). A second one changes nothing of the file,
    // and is a checkpoint all the same: the typed line stores one
    // (AlgebraInputD, storeUndo = true) and FileAppState.equalsTo never
    // drops it.
    for (start, set, value) in [
        (false, "SetValue(k,false)", false),
        (false, "SetValue(k,7)", false),
        (false, "SetValue(k,0)", false),
        (false, "SetValue(k,t)", false),
        (false, "SetValue(k,true)", true),
        (true, "SetValue(k,1)", true),
        (true, "SetValue(k,true)", true),
        (true, "SetValue(k,t)", false),
    ] {
        let mut wb = Workbench::default();
        for line in ["t=false", &format!("k={start}"), "P=(2,2)"] {
            wb.run_line(line).unwrap();
        }
        check_boolean(&wb, "k", start, true, set);
        check_boolean_snapshot(&wb, "k", start, true, set);
        let steps = wb.undo_depth().0;
        wb.run_line(set).unwrap();
        assert_eq!(wb.undo_depth().0, steps + 1, "{set}");
        check_boolean(&wb, "k", value, false, set);
        check_boolean_snapshot(&wb, "k", value, false, set);
        // the Boolean the value was read from keeps its own literal
        check_boolean(&wb, "t", false, true, set);
        // the same set again: no definition is left to remove, and the
        // file is the same, but the checkpoint is stored
        wb.run_line(set).unwrap();
        assert_eq!(wb.undo_depth(), (steps + 2, 0), "{set} twice");
        check_boolean(&wb, "k", value, false, set);
        // the undo of the second set leaves the document of the first
        assert!(wb.undo(), "{set}");
        assert_eq!(wb.undo_depth(), (steps + 1, 1), "{set}");
        assert!(wb.construction.id("P").is_some(), "{set}");
        check_boolean(&wb, "k", value, false, set);
        // the next undo keeps P and brings the expression back
        assert!(wb.undo(), "{set}");
        assert_eq!(wb.undo_depth(), (steps, 2), "{set}");
        assert!(wb.construction.id("P").is_some(), "{set}");
        check_boolean(&wb, "k", start, true, set);
        assert!(wb.redo(), "{set}");
        check_boolean(&wb, "k", value, false, set);
        assert!(wb.redo(), "{set}");
        assert_eq!(wb.undo_depth(), (steps + 2, 0), "{set}");
        check_boolean(&wb, "k", value, false, set);
        assert!(wb.undo(), "{set}");
        assert!(wb.undo(), "{set}");
        assert!(wb.construction.id("P").is_some(), "{set}");
        check_boolean(&wb, "k", start, true, set);
        assert!(wb.undo(), "{set}");
        assert!(wb.construction.id("P").is_none(), "{set}");
        check_boolean(&wb, "k", start, true, set);
    }
}

#[test]
fn a_set_boolean_literal_is_a_step_beside_a_slider_that_reads_it() {
    // Desktop 112919f: k=false, w=Slider(k,10), SetValue(k,false) twice
    // is two new steps (the second with the same XML); their undos keep w,
    // and only the first set took the expression away.
    let mut wb = Workbench::default();
    for line in ["k=false", "w=Slider(k,10)"] {
        wb.run_line(line).unwrap();
    }
    let steps = wb.undo_depth().0;
    wb.run_line("SetValue(k,false)").unwrap();
    assert_eq!(wb.undo_depth(), (steps + 1, 0));
    wb.run_line("SetValue(k,false)").unwrap();
    assert_eq!(wb.undo_depth(), (steps + 2, 0));
    check_boolean(&wb, "k", false, false, "slider");
    assert!(wb.undo());
    assert!(wb.construction.id("w").is_some());
    check_boolean(&wb, "k", false, false, "slider: undo of the second set");
    assert!(wb.undo());
    assert!(wb.construction.id("w").is_some());
    check_boolean(&wb, "k", false, true, "slider: undo");
    assert!(wb.undo());
    assert!(wb.construction.id("w").is_none());
    check_boolean(&wb, "k", false, true, "slider: third undo");
    assert!(wb.redo());
    assert!(wb.construction.id("w").is_some());
    check_boolean(&wb, "k", false, true, "slider: redo");
    assert!(wb.redo());
    check_boolean(&wb, "k", false, false, "slider: redo of the first set");
    assert!(wb.redo());
    assert_eq!(wb.undo_depth(), (steps + 2, 0));
    check_boolean(&wb, "k", false, false, "slider: redo of the second set");

    // k=2, w=Slider(k,10), k=false, SetValue(k,7): the undo takes the set
    // back, not the line k=false, and k is false after the redo too.
    let mut wb = Workbench::default();
    for line in ["k=2", "w=Slider(k,10)", "k=false", "SetValue(k,7)"] {
        wb.run_line(line).unwrap();
    }
    let frozen = |wb: &Workbench, at: &str| {
        let c = wb.construction();
        let w = c.id("w").unwrap_or_else(|| panic!("{at}: no w"));
        assert!(
            matches!(c.value(w), Value::Number(v) if (v - 2.0).abs() < 1e-9),
            "{at}: {:?}",
            c.value(w)
        );
        assert!(
            c.slider_bounds(w)[0].is_some_and(|min| (min - 2.0).abs() < 1e-9),
            "{at}: {:?}",
            c.slider_bounds(w)
        );
    };
    check_boolean(&wb, "k", false, false, "redefined");
    frozen(&wb, "redefined");
    assert!(wb.undo());
    check_boolean(&wb, "k", false, true, "redefined: undo");
    frozen(&wb, "redefined: undo");
    assert!(wb.redo());
    check_boolean(&wb, "k", false, false, "redefined: redo");
    frozen(&wb, "redefined: redo");
}

#[test]
fn only_a_boolean_with_a_literal_changes_its_file_by_a_set_to_its_value() {
    // Typing the literal again after the set gives the definition back
    // (AlgebraProcessor: replaceable.setDefinition(ret[0].getDefinition())).
    let mut wb = Workbench::default();
    wb.run_line("k=false").unwrap();
    wb.run_line("SetValue(k,false)").unwrap();
    check_boolean(&wb, "k", false, false, "set");
    wb.run_line("k=false").unwrap();
    check_boolean(&wb, "k", false, true, "typed again");
    check_boolean_snapshot(&wb, "k", false, true, "typed again");
    assert!(wb.undo());
    check_boolean(&wb, "k", false, false, "typed again: undo");

    // A file with the expression: the first set is a step and changes
    // nothing of the saved style but the literal.
    let mut wb = reopened(&Workbench::from_script("k = false").unwrap());
    let before = wb.saved_style("k").cloned().expect("a saved style");
    assert!(before.literal_expression);
    let steps = wb.undo_depth().0;
    wb.run_line("SetValue(k,7)").unwrap();
    assert_eq!(wb.undo_depth().0, steps + 1);
    check_boolean(&wb, "k", false, false, "file");
    let mut after = wb.saved_style("k").cloned().expect("a saved style");
    assert!(!after.literal_expression);
    after.literal_expression = true;
    assert_eq!(after, before);
    assert!(wb.undo());
    assert_eq!(wb.saved_style("k"), Some(&before));
    check_boolean(&wb, "k", false, true, "file: undo");
    assert!(wb.redo());
    check_boolean(&wb, "k", false, false, "file: redo");

    // A file without the expression: the same value is no change of the
    // file, and the style that was read is not touched. The typed line is
    // a checkpoint all the same (FileAppState.equalsTo is always false).
    let mut wb = reopened(&wb);
    let before = wb.saved_style("k").cloned();
    let steps = wb.undo_depth().0;
    wb.run_line("SetValue(k,false)").unwrap();
    assert_eq!(wb.undo_depth(), (steps + 1, 0));
    assert_eq!(wb.saved_style("k").cloned(), before);
    check_boolean(&wb, "k", false, false, "bare file");
    assert!(wb.undo());
    assert_eq!(wb.undo_depth(), (steps, 1));
    assert_eq!(wb.saved_style("k").cloned(), before);
    check_boolean(&wb, "k", false, false, "bare file: undo");
    assert!(wb.redo());
    assert_eq!(wb.saved_style("k").cloned(), before);
    check_boolean(&wb, "k", false, false, "bare file: redo");
    // another value is the step it always was
    wb.run_line("SetValue(k,1)").unwrap();
    assert_eq!(wb.undo_depth(), (steps + 2, 0));
    check_boolean(&wb, "k", true, false, "bare file: set");
    assert!(wb.undo());
    check_boolean(&wb, "k", false, false, "bare file: undo of the set");

    // A dependent Boolean is left alone (setValue2: neither independent
    // nor moveable). The command succeeds, so its checkpoint is stored.
    let mut wb = Workbench::default();
    for line in ["a=1", "d=a<2"] {
        wb.run_line(line).unwrap();
    }
    let steps = wb.undo_depth().0;
    wb.run_line("SetValue(d,false)").unwrap();
    assert_eq!(wb.undo_depth(), (steps + 1, 0));
    let d = wb.construction.id("d").unwrap();
    assert_eq!(wb.construction.value(d), Value::Bool(true));
    assert!(!wb.has_boolean_literal(d));
    assert!(wb.undo());
    assert_eq!(wb.undo_depth(), (steps, 1));
    let d = wb.construction.id("d").expect("d stays");
    assert_eq!(wb.construction.value(d), Value::Bool(true));
}

/// Types `line` and returns whether it stored an undo step (never more
/// than one). A line that stores none leaves the journal as it was.
fn typed_stores_a_step(wb: &mut Workbench, line: &str) -> bool {
    let (steps, text) = (wb.undo_depth().0, wb.snapshot_text());
    wb.run_line(line).unwrap();
    let stored = wb.undo_depth().0 - steps;
    assert!(stored <= 1, "{line}: {stored} steps");
    if stored == 0 {
        assert_eq!(wb.snapshot_text(), text, "{line}");
    }
    stored == 1
}

#[test]
fn a_boolean_literal_of_a_file_typed_again_stores_a_step() {
    // Desktop 112919f, compiled FileAppState: k=false (or true), save,
    // open, P=(2,2), k=false; the first undo keeps P, the second removes
    // it. The reader gives the GeoBoolean the definition of <expression
    // label="k" exp="false"/>, so processReplace with the same literal
    // leaves the XML as it is, but AlgebraInputD stores the checkpoint
    // (storeUndo = true) and FileAppState.equalsTo never drops it;
    // w=Slider(k,10) before the save changes nothing of that. Here the
    // Boolean of a file is the journal line k = $checkBox(false, _) with
    // literal_expression in its style.
    for value in [false, true] {
        for slider in [false, true] {
            let at = format!("{value}, slider {slider}");
            let mut typed = Workbench::default();
            typed.run_line(&format!("k={value}")).unwrap();
            if slider {
                typed.run_line("w=Slider(k,10)").unwrap();
            }
            let mut wb = reopened(&typed);
            let literal = Some(value.to_string());
            assert_eq!(saved_boolean_literal(&wb, "k"), literal, "{at}");
            assert!(wb.saved_style("k").unwrap().literal_expression, "{at}");
            wb.run_line("P=(2,2)").unwrap();
            let steps = wb.undo_depth().0;
            // k has its value and the expression the saved file shows
            let is = |wb: &Workbench, at: &str| {
                let k = wb
                    .construction
                    .id("k")
                    .unwrap_or_else(|| panic!("{at}: no k"));
                assert_eq!(wb.construction.value(k), Value::Bool(value), "{at}");
                assert!(wb.has_boolean_literal(k), "{at}");
                assert_eq!(saved_boolean_literal(wb, "k"), literal, "{at}");
                assert_eq!(wb.construction.id("w").is_some(), slider, "{at}");
            };
            for typed in 1..=2 {
                assert!(typed_stores_a_step(&mut wb, &format!("k={value}")), "{at}");
                assert_eq!(wb.undo_depth(), (steps + typed, 0), "{at}");
                is(&wb, &at);
            }
            // each literal is taken back alone, and P stays
            assert!(wb.undo(), "{at}");
            assert_eq!(wb.undo_depth(), (steps + 1, 1), "{at}");
            assert!(wb.construction.id("P").is_some(), "{at}: first undo");
            is(&wb, &at);
            assert!(wb.undo(), "{at}");
            assert_eq!(wb.undo_depth(), (steps, 2), "{at}");
            assert!(wb.construction.id("P").is_some(), "{at}: second undo");
            is(&wb, &at);
            assert!(wb.undo(), "{at}");
            assert_eq!(wb.undo_depth(), (steps - 1, 3), "{at}");
            assert!(wb.construction.id("P").is_none(), "{at}: third undo");
            is(&wb, &at);
            assert!(wb.redo(), "{at}");
            assert!(wb.construction.id("P").is_some(), "{at}: first redo");
            is(&wb, &at);
            assert!(wb.redo(), "{at}");
            assert_eq!(wb.undo_depth(), (steps + 1, 1), "{at}");
            assert!(wb.construction.id("P").is_some(), "{at}: second redo");
            is(&wb, &at);
            if !slider {
                // another value is the step it always was, and its undo
                // brings the literal of the file back
                assert!(
                    typed_stores_a_step(&mut wb, &format!("k={}", !value)),
                    "{at}"
                );
                assert!(wb.undo(), "{at}");
                assert!(wb.construction.id("P").is_some(), "{at}");
                is(&wb, &at);
                assert!(typed_stores_a_step(&mut wb, &format!("k={value}")), "{at}");
                is(&wb, &at);
            }
        }
    }
}

#[test]
fn a_numeric_literal_of_a_file_typed_again_stores_a_step() {
    // Desktop 112919f, compiled FileAppState: k=2, save, open, P=(2,2),
    // k=2 twice; two undos keep P, the third removes it.
    let mut wb = reopened(&Workbench::from_script("k = 2").unwrap());
    assert!(wb.saved_style("k").unwrap().literal_expression);
    wb.run_line("P=(2,2)").unwrap();
    let steps = wb.undo_depth().0;
    let is_two = |wb: &Workbench, at: &str| {
        let k = wb
            .construction
            .id("k")
            .unwrap_or_else(|| panic!("{at}: no k"));
        assert!(
            matches!(wb.construction.value(k), Value::Number(v) if (v - 2.0).abs() < 1e-9),
            "{at}"
        );
    };
    for typed in 1..=2 {
        assert!(typed_stores_a_step(&mut wb, "k=2"));
        assert_eq!(wb.undo_depth(), (steps + typed, 0));
    }
    is_two(&wb, "typed");
    assert!(wb.undo());
    assert!(wb.construction.id("P").is_some(), "first undo");
    is_two(&wb, "first undo");
    assert!(wb.undo());
    assert_eq!(wb.undo_depth(), (steps, 2));
    assert!(wb.construction.id("P").is_some(), "second undo");
    is_two(&wb, "second undo");
    assert!(wb.undo());
    assert!(wb.construction.id("P").is_none());
    is_two(&wb, "third undo");
    assert!(wb.redo());
    assert!(wb.construction.id("P").is_some(), "first redo");
    assert!(wb.redo());
    assert!(wb.redo());
    assert_eq!(wb.undo_depth(), (steps + 2, 0));
    is_two(&wb, "third redo");
}

#[test]
fn a_set_consumes_the_boolean_literal_of_a_file_for_the_next_assignment() {
    // Desktop 112919f: GeoBoolean.setValue clears the definition the file
    // gave, so the first SetValue(k,false) changes the XML; the second
    // does not, and k=false typed after it gives the definition back.
    // Every one of these typed lines is a checkpoint, with or without a
    // change of the XML (FileAppState.equalsTo is always false).
    let mut wb = reopened(&Workbench::from_script("k = false").unwrap());
    wb.run_line("P=(2,2)").unwrap();
    let before = wb.saved_style("k").cloned().expect("a saved style");
    let steps = wb.undo_depth().0;
    wb.run_line("SetValue(k,false)").unwrap();
    assert_eq!(wb.undo_depth(), (steps + 1, 0));
    check_boolean(&wb, "k", false, false, "file: set");
    wb.run_line("SetValue(k,false)").unwrap();
    assert_eq!(wb.undo_depth(), (steps + 2, 0));
    check_boolean(&wb, "k", false, false, "file: set again");
    assert!(typed_stores_a_step(&mut wb, "k=false"));
    check_boolean(&wb, "k", false, true, "file: typed after the set");
    assert!(typed_stores_a_step(&mut wb, "k=false"));
    assert_eq!(wb.undo_depth(), (steps + 4, 0));
    check_boolean(&wb, "k", false, true, "file: typed twice");
    // the undo of the second line leaves the literal of the first
    assert!(wb.undo());
    check_boolean(&wb, "k", false, true, "file: undo of the second line");
    // the undo of the first line leaves the set, without a literal
    assert!(wb.undo());
    check_boolean(&wb, "k", false, false, "file: undo of the line");
    // the undo of the second set changes nothing
    assert!(wb.undo());
    assert_eq!(wb.undo_depth(), (steps + 1, 3));
    check_boolean(&wb, "k", false, false, "file: undo of the second set");
    // the undo of the first set brings the literal of the file back
    assert!(wb.undo());
    assert_eq!(wb.undo_depth(), (steps, 4));
    assert!(wb.construction.id("P").is_some());
    assert_eq!(wb.saved_style("k"), Some(&before));
    check_boolean(&wb, "k", false, true, "file: undo of the set");
    assert!(wb.redo());
    check_boolean(&wb, "k", false, false, "file: redo of the set");
    assert!(wb.undo());
    check_boolean(&wb, "k", false, true, "file: undo of the set again");
    // the literal typed again is a step and does not consume the one of
    // the file: the set after it still has an expression to take away
    assert!(typed_stores_a_step(&mut wb, "k=false"));
    assert_eq!(wb.undo_depth(), (steps + 1, 0));
    check_boolean(&wb, "k", false, true, "file: the literal again");
    wb.run_line("SetValue(k,false)").unwrap();
    assert_eq!(wb.undo_depth(), (steps + 2, 0));
    check_boolean(&wb, "k", false, false, "file: set after the literal");
    assert!(wb.undo());
    check_boolean(&wb, "k", false, true, "file: undo of that set");
    assert!(wb.undo());
    assert!(wb.construction.id("P").is_some());
    check_boolean(&wb, "k", false, true, "file: undo of that literal");
    assert!(wb.undo());
    assert!(wb.construction.id("P").is_none());
}

#[test]
fn an_object_of_a_file_without_its_expression_records_the_same_literal() {
    // The element alone: no definition to keep, so the literal changes the
    // XML (it adds the expression) and is a step although the value stays.
    for value in [false, true] {
        let mut typed = Workbench::default();
        typed.run_line(&format!("k={value}")).unwrap();
        typed.run_line(&format!("SetValue(k,{value})")).unwrap();
        let mut wb = reopened(&typed);
        assert_eq!(saved_boolean_literal(&wb, "k"), None, "{value}");
        wb.run_line("P=(2,2)").unwrap();
        assert!(
            typed_stores_a_step(&mut wb, &format!("k={value}")),
            "{value}"
        );
        check_boolean(&wb, "k", value, true, "bare file: typed");
        // the expression is there now; the same literal is a checkpoint
        // all the same (FileAppState.equalsTo is always false)
        assert!(
            typed_stores_a_step(&mut wb, &format!("k={value}")),
            "{value}"
        );
        check_boolean(&wb, "k", value, true, "bare file: typed again");
        assert!(wb.undo(), "{value}");
        assert!(wb.construction.id("P").is_some(), "{value}");
        check_boolean(&wb, "k", value, true, "bare file: undo of the second");
        assert!(wb.undo(), "{value}");
        assert!(wb.construction.id("P").is_some(), "{value}");
        check_boolean(&wb, "k", value, false, "bare file: undo");
        assert!(wb.redo(), "{value}");
        check_boolean(&wb, "k", value, true, "bare file: redo");
    }

    let mut typed = Workbench::default();
    typed.run_line("k=2").unwrap();
    typed.run_line("SetValue(k,2)").unwrap();
    let mut wb = reopened(&typed);
    assert!(!wb.saved_style("k").unwrap().literal_expression);
    wb.run_line("P=(2,2)").unwrap();
    assert!(typed_stores_a_step(&mut wb, "k=2"));
    assert!(wb.undo());
    assert!(wb.construction.id("P").is_some());
}

#[test]
fn a_new_typed_decimal_replaces_the_value_only_record() {
    let mut wb = Workbench::from_script("a = 1+2").unwrap();
    wb.run_line("SetValue(a,0.1)").unwrap();
    let mut wb = reopened(&wb);
    wb.run_line("a = 2.500").unwrap();
    wb.run_line("Rename(a, \"b\")").unwrap();
    for w in [&wb, &reopened(&wb)] {
        assert_eq!(property(w, "b", Field::Definition), "2.500");
    }
    assert!(wb.undo() && wb.undo());
    assert_eq!(property(&wb, "a", Field::Definition), "0.1");
    assert!(wb.redo());
    assert_eq!(property(&wb, "a", Field::Definition), "2.500");
}

#[test]
fn a_slider_redefinition_supersedes_a_set_and_keeps_its_digits() {
    // The active ends consume the exact decimal when the XML reader
    // restores them, while the expression spelling stays. A former
    // angle without active ends takes the exact decimal upon reading.
    let double = 3.0 * 1.2;
    for (initial, live, after_read) in [
        ("Slider(0,5)", 3.6, double),
        ("Slider(0°,90°)", double, double),
        ("30°", double, 3.6),
    ] {
        let mut wb = Workbench::from_script(&format!("a = {initial}\nd = 3a")).unwrap();
        wb.run_line("SetValue(a,0.1)").unwrap();
        wb.run_line("a = 1.200").unwrap();
        assert_eq!(wb.construction.numeric_value("d"), Some(live), "{initial}");
        wb.run_line("u = 1").unwrap();
        assert!(wb.undo() && wb.redo());
        for w in [&wb, &reopened(&wb)] {
            assert_eq!(property(w, "a", Field::Definition), "1.200", "{initial}");
            assert_eq!(
                w.construction.numeric_value("d"),
                Some(after_read),
                "{initial}"
            );
        }
    }
}

#[test]
fn the_properties_window_shows_the_caption_of_a_control_from_a_file() {
    let wb = opened("saved-styles-007.xml");
    assert_eq!(property(&wb, "run", Field::Caption), "Go");
    assert_eq!(property(&wb, "field", Field::Caption), "Value");
    let wb = opened("saved-styles-003.xml");
    assert_eq!(property(&wb, "check", Field::Caption), "Caption 19");
}

#[test]
fn a_new_animation_mode_keeps_a_speed_without_a_value() {
    let mut wb = opened("saved-styles-012.xml");
    let speed = property(&wb, "n", Field::AnimationSpeed);
    assert_eq!(speed, "x(Q) + 1");
    wb.edit_property(&["n".into()], Field::AnimationMode, "3", None)
        .unwrap();
    assert_eq!(property(&wb, "n", Field::AnimationSpeed), speed);
    assert_eq!(property(&reopened(&wb), "n", Field::AnimationSpeed), speed);
}

/// The definition of a cell was the whole saved line after opening, which the
/// next save refused.
#[test]
fn a_cell_with_a_formula_can_be_saved_again_after_opening() {
    for formula in ["1 / 2", "2^3", "(1 / 2, 3)", "(2; 45°)", "2 + 3ί"] {
        let typed = Workbench::from_script(&format!("B1 = {formula}")).unwrap();
        let once = reopened(&typed);
        let twice = reopened(&once);
        let cell = |wb: &Workbench| {
            let id = wb.construction.id("B1").unwrap();
            let definition = property(wb, "B1", Field::Definition);
            (wb.construction.value(id), definition)
        };
        assert_eq!(cell(&once), cell(&typed), "{formula}");
        assert_eq!(cell(&twice), cell(&typed), "{formula}");
    }
}

const LATE_ROOTS: &str = "P = (1, 1)\nb = 10\nf(x) = sin(x)\n{A, B, C} = Roots(f, 1, b)";
const LATE_EXTREMA: &str = "P = (1, 1)\nb = 10\nf(x) = sin(x)\n{A, B, C} = Extremum(f, 1, b)";

/// The file of `wb` with `saved` as the number in the element `label`.
fn with_saved_number(wb: &Workbench, label: &str, saved: &str) -> String {
    const TAG: &str = "<value val=\"";
    let bytes = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes)
        .unwrap()
        .into_owned();
    let element = xml.find(&format!("label=\"{label}\">")).unwrap();
    let end = element + xml[element..].find("</element>").unwrap();
    let open = element + xml[element..end].find(TAG).unwrap() + TAG.len();
    let close = open + xml[open..].find('"').unwrap();
    format!("{}{saved}{}", &xml[..open], &xml[close..])
}

/// The document of `script`, read from its file with `saved` as the number
/// of `label`: the losses of the read and the number that `label` has then.
fn read_with_saved_number(script: &str, label: &str, saved: &str) -> ((usize, usize), f64) {
    let wb = Workbench::from_script(script).unwrap();
    let xml = with_saved_number(&wb, label, saved);
    let mut read = Workbench::default();
    read.load_bytes(xml.as_bytes(), "construction.xml").unwrap();
    let id = read.construction.id(label).unwrap();
    let number = match read.construction.value(id) {
        Value::Number(number) => number,
        _ => f64::NAN,
    };
    (read.file_import_losses(), number)
}

/// Desktop 112919f saves the number that reads a later point of a root
/// command as it was when the file before had that point without its root:
/// undefined beside a root that returned, a number beside one that is lost.
/// The read of that file computes the number and reports nothing
/// (`output_slot_tests` has the recordings).
#[test]
fn a_number_saved_beside_a_late_root_that_did_not_update_it_is_no_mismatch() {
    for (start, lines, label, expected) in [
        (LATE_ROOTS, "n = x(C)", "n", 9.424778007025832),
        (LATE_ROOTS, "A1 = x(B)", "A1", 6.28318530725133),
        // `k` follows no input of the command.
        (LATE_ROOTS, "k = 2\nn = x(C) + k", "n", 11.424778007025832),
        (LATE_ROOTS, "n = x(C)\nm = n + 1", "m", 10.424778007025832),
        (LATE_EXTREMA, "n = x(C)", "n", 7.853981633964592),
    ] {
        let script = format!("{start}\n{lines}");
        let (losses, number) = read_with_saved_number(&script, label, "NaN");
        assert_eq!(losses, (0, 0), "{lines}");
        assert!((number - expected).abs() < 1e-9, "{lines}: {number}");
    }
    let mut wb = Workbench::from_script(&format!("{LATE_ROOTS}\nn = x(C)")).unwrap();
    let b = wb.construction.id("b").unwrap();
    assert!(wb.set_number(b, 4.));
    let xml = with_saved_number(&wb, "n", "9.424778007025832");
    let mut read = Workbench::default();
    read.load_bytes(xml.as_bytes(), "construction.xml").unwrap();
    assert_eq!(read.file_import_losses(), (0, 0));
    let n = read.construction.id("n").unwrap();
    assert!(!read.construction.value(n).is_defined());
}

/// Every other difference is still a mismatch: the reader that the cascade
/// of `b` reaches (the first root, the bound), what reads no root, and a
/// number that is wrong while the root is there.
#[test]
fn other_saved_numbers_beside_a_late_root_are_still_mismatches() {
    for (lines, label, saved) in [
        ("n = x(C)", "n", "5"),
        ("n = x(C)", "n", "9.5"),
        ("n = x(A)", "n", "NaN"),
        ("n = x(C) + b", "n", "NaN"),
        ("n = x(A) + x(C)", "n", "NaN"),
        ("n = x(P)", "n", "NaN"),
        ("k = 2\nn = k + 1", "n", "NaN"),
    ] {
        let script = format!("{LATE_ROOTS}\n{lines}");
        let (losses, _) = read_with_saved_number(&script, label, saved);
        assert_eq!(losses, (0, 1), "{lines}, saved {saved}");
    }
}
