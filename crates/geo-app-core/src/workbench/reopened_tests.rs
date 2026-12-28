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
    for line in ["a=Slider(0,5)", "a=Slider(0°,90°)"] {
        let mut wb = Workbench::default();
        wb.run_line(line).unwrap();
        wb.run_line("SetValue(a,a)").unwrap();
        assert!(wb.undo());
        assert!(wb.construction.id("a").is_none());
        assert!(wb.redo());
        assert!(wb.construction.id("a").is_some());
    }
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
