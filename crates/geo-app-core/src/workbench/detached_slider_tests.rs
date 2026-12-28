//! CmdSlider and GeoNumeric.getStyleXML, Desktop 112919f. Removing
//! a label freezes its readers. XML still writes their expressions.

use super::Workbench;
use crate::properties::Field;
use geo_import::archive::extract_xml;

fn reload(w: &mut Workbench) {
    let bytes = w.export_ggb(None).unwrap();
    w.load_bytes(&bytes, "slider.ggb").unwrap();
}

fn slider(w: &Workbench) -> String {
    let file = w.export_ggb(None).unwrap();
    let xml = extract_xml(&file).unwrap();
    xml.split_once(r#"label="a">"#)
        .unwrap()
        .1
        .split_once("</element>")
        .unwrap()
        .0
        .to_owned()
}

fn values(w: &Workbench) -> [f64; 4] {
    let c = w.construction();
    let a = c.id("a").unwrap();
    let [min, max] = c.slider_bounds(a);
    [
        min.unwrap(),
        max.unwrap(),
        c.slider_step_value(a),
        c.slider_speed_value(a),
    ]
}

#[test]
fn a_slider_keeps_the_speed_and_step_of_an_input_deleted_after_opening() {
    for restart in [true, false] {
        let mut w = Workbench::from_script("s=0.5\na=Slider(0,5,s,6*s)").unwrap();
        if restart {
            reload(&mut w);
        }
        w.run_line("SetValue(a,1)").unwrap();
        w.run_line("Delete(s)").unwrap();
        for action in ["", "s=4", "reload", "SetValue(s,6)", "reload"] {
            match action {
                "" => {}
                "reload" => reload(&mut w),
                _ => {
                    w.run_line(action).unwrap();
                }
            }
            assert_eq!(values(&w), [0., 5., 0.5, 3.], "{restart} {action}");
            let xml = slider(&w);
            for tag in [r#"step="0.5""#, r#"speed="(6 * 0.5)""#] {
                assert!(xml.contains(tag), "{restart} {action} {tag}: {xml}");
            }
        }
    }
}

#[test]
fn a_slider_keeps_its_detached_inputs_until_their_first_xml_read() {
    for restart in [false, true] {
        for undo in [false, true] {
            let mut w = Workbench::from_script("k=2\nb=2*k\na=Slider(0,b,b/2,3*b)").unwrap();
            if restart {
                reload(&mut w);
            }
            w.run_line("SetValue(a,3)").unwrap();
            w.run_line("Delete(b)").unwrap();
            let check = |w: &Workbench, k: f64, read: bool| {
                let key = format!("restart={restart} undo={undo} k={k} read={read}");
                assert_eq!(values(w), [0., 2. * k, k, 6. * k], "{key}");
                let xml = slider(w);
                let step = if read { "((2 * k)) / 2" } else { "(2 * k) / 2" };
                for (field, val) in [
                    ("max", "(2 * k)"),
                    ("step", step),
                    ("speed", "(3 * (2 * k))"),
                ] {
                    assert!(
                        xml.contains(&format!(r#"{field}="{val}""#)),
                        "{key} {field}={val} {xml}"
                    );
                }
                let a = w.construction().id("a").unwrap();
                assert_eq!(
                    w.property_value(a, Field::SliderStep),
                    if read { "(2k) / 2" } else { "2k / 2" },
                    "{key}"
                );
            };
            check(&w, 2., false);
            w.run_line("SetValue(k,3)").unwrap();
            check(&w, 2., false);
            if undo {
                assert!(w.undo());
                check(&w, 2., true);
                assert!(w.redo());
            } else {
                w.run_line("b=4").unwrap();
                check(&w, 2., false);
                reload(&mut w);
            }
            check(&w, 3., true);
            w.run_line("SetValue(k,5)").unwrap();
            check(&w, 5., true);
            reload(&mut w);
            check(&w, 5., true);
        }
    }
}

#[test]
fn a_second_deletion_prints_the_latest_input_without_refreshing_the_slider() {
    for rename in [false, true] {
        let mut w = Workbench::from_script("k=2\nb=2*k\na=Slider(0,b,b/2,3*b)").unwrap();
        w.run_line("Delete(b)").unwrap();
        w.run_line("SetValue(k,3)").unwrap();
        if rename {
            w.rename_object("k", "u").unwrap();
            w.run_line("SetValue(u,4)").unwrap();
        } else {
            w.run_line("Delete(k)").unwrap();
        }
        w.run_line("k=5").unwrap();
        let xml = slider(&w);
        let term = if rename { "u" } else { "3" };
        assert!(
            xml.contains(&format!(r#"step="(2 * {term}) / 2""#)),
            "{xml}"
        );
        let a = w.construction().id("a").unwrap();
        assert_eq!(
            w.property_value(a, Field::SliderStep),
            if rename { "2u / 2" } else { "2 * 3 / 2" }
        );
        assert_eq!(values(&w), [0., 4., 2., 12.]);
        reload(&mut w);
        assert_eq!(
            values(&w),
            if rename {
                [0., 8., 4., 24.]
            } else {
                [0., 6., 3., 18.]
            }
        );
    }
}

#[test]
fn editing_the_detached_step_or_speed_leaves_the_other_inputs_alone() {
    let mut w = Workbench::from_script("k=2\nb=2*k\na=Slider(0,b,b/2,3*b)").unwrap();
    w.run_line("Delete(b)").unwrap();
    w.run_line("SetValue(k,3)").unwrap();
    w.edit_property(&["a".to_owned()], Field::SliderStep, "k/2", None)
        .unwrap();
    w.run_line("SetValue(k,4)").unwrap();
    assert_eq!(values(&w), [0., 4., 2., 12.]);
    let xml = slider(&w);
    assert!(xml.contains(r#"step="k / 2""#), "{xml}");
    assert!(xml.contains(r#"speed="(3 * (2 * k))""#), "{xml}");
    w.edit_property(&["a".to_owned()], Field::AnimationSpeed, "k/2", None)
        .unwrap();
    w.run_line("SetValue(k,5)").unwrap();
    assert_eq!(values(&w), [0., 4., 2.5, 2.5]);
    reload(&mut w);
    assert_eq!(values(&w), [0., 10., 2.5, 2.5]);
}

#[test]
fn a_literal_equal_to_the_detached_endpoint_is_still_an_edit() {
    let mut w = Workbench::from_script("k=2\nb=2*k\na=Slider(0,b,b/2,3*b)").unwrap();
    w.run_line("Delete(b)").unwrap();
    w.run_line("SetValue(k,3)").unwrap();
    w.edit_property(&["a".to_owned()], Field::SliderMax, "4", None)
        .unwrap();
    let xml = slider(&w);
    assert!(xml.contains(r#"max="4""#), "{xml}");
    w.run_line("SetValue(k,5)").unwrap();
    assert_eq!(values(&w), [0., 4., 2., 12.]);
    reload(&mut w);
    assert_eq!(values(&w), [0., 4., 5., 30.]);
}

#[test]
fn a_detached_speed_of_one_is_still_a_definition() {
    let mut w = Workbench::from_script("k=2\nb=k/2\na=Slider(0,5,1,b)").unwrap();
    reload(&mut w);
    w.run_line("Delete(b)").unwrap();
    w.run_line("SetValue(k,6)").unwrap();
    w.run_line("z=1").unwrap();
    w.run_line("Delete(z)").unwrap();
    assert_eq!(values(&w), [0., 5., 1., 1.]);
    let xml = slider(&w);
    assert!(xml.contains(r#"speed="k / 2""#), "{xml}");
    reload(&mut w);
    assert_eq!(values(&w), [0., 5., 1., 3.]);
}

#[test]
fn each_occurrence_of_a_lost_number_has_its_own_multiplication_sign() {
    for (definition, expected) in [("k + 2*k", "3 + 2 * 3"), ("2*k + k", "2 * 3 + 3")] {
        let mut w =
            Workbench::from_script(&format!("k=2\nb={definition}\na=Slider(0,b,b,b)")).unwrap();
        for action in ["Delete(b)", "SetValue(k,3)", "Delete(k)"] {
            w.run_line(action).unwrap();
        }
        let a = w.construction().id("a").unwrap();
        assert_eq!(w.property_value(a, Field::SliderStep), expected);
        assert_eq!(values(&w), [0., 6., 6., 6.]);
        reload(&mut w);
        assert_eq!(values(&w), [0., 9., 9., 9.]);
    }
}

#[test]
fn the_label_of_a_lost_exponent_and_a_negated_negative_survive_reload() {
    for (definition, text, step) in [("2^s", "2⁻³", "2^(-3)"), ("-s", "-(-3)", "(-(-3))")] {
        let mut w =
            Workbench::from_script(&format!("s=-3\na=Slider(0,5,{definition},{definition})"))
                .unwrap();
        w.run_line("Delete(s)").unwrap();
        for reopen in [false, true] {
            if reopen {
                reload(&mut w);
            }
            let a = w.construction().id("a").unwrap();
            assert_eq!(
                w.property_value(a, Field::SliderStep),
                text,
                "{definition} {reopen}"
            );
            let xml = slider(&w);
            for name in ["step", "speed"] {
                assert!(xml.contains(&format!(r#"{name}="{step}""#)), "{xml}");
            }
        }
    }
}

#[test]
fn the_slider_preserves_the_spelling_and_sign_of_a_letter_constant() {
    // Desktop 112919f. The first file puts a pair of parentheses
    // around -pi. On its next read this is now a bracketed product.
    for (input, field, xml, field2, xml2) in [
        ("-π/2", "-π / 2", "(-pi) / 2", "(-π) / 2", "((-pi)) / 2"),
        ("-ℯ/2", "(-ℯ) / 2", "((-ℯ)) / 2", "(-ℯ) / 2", "((-ℯ)) / 2"),
        (
            "-(3.141592653589793)",
            "-π",
            "(-3.141592653589793)",
            "-3.14159265",
            "-3.141592653589793",
        ),
        (
            "2.718281828459045",
            "2.71828183",
            "2.718281828459045",
            "2.71828183",
            "2.718281828459045",
        ),
    ] {
        let mut w = Workbench::from_script(&format!("a=Slider(0,5,{input},{input})")).unwrap();
        for (text, expected) in [(field, xml), (field2, xml2)] {
            let a = w.construction().id("a").unwrap();
            assert_eq!(w.property_value(a, Field::SliderStep), text, "{input}");
            let xml = slider(&w);
            for name in ["step", "speed"] {
                assert!(xml.contains(&format!(r#"{name}="{expected}""#)), "{xml}");
            }
            reload(&mut w);
        }
    }
}

#[test]
fn pasting_a_slider_with_a_deleted_input_reads_the_destination() {
    fn check(w: &Workbench, label: &str, k: Option<f64>) {
        let c = w.construction();
        let a = c.id(label).unwrap();
        assert_eq!(
            c.slider_bounds(a),
            [Some(0.), k.map(|n| 2. * n)],
            "bounds {label} {k:?}"
        );
        assert_eq!(
            c.slider_step_value(a),
            k.unwrap_or(0.1),
            "step {label} {k:?}"
        );
        assert_eq!(
            c.slider_speed_value(a),
            k.map_or(1., |n| 6. * n),
            "speed {label} {k:?}"
        );
    }
    for opened in [false, true] {
        let mut src = Workbench::from_script("k=2\nb=2*k\na=Slider(0,b,b/2,3*b)").unwrap();
        if opened {
            reload(&mut src);
        }
        src.run_line("Delete(b)").unwrap();
        src.run_line("SetValue(k,3)").unwrap();
        for selected in [true, false] {
            let mut labels = vec!["a".to_owned()];
            if selected {
                labels.push("k".to_owned());
            }
            for (script, initial) in [("k=9", Some(9.)), ("D=(8,0)", None)] {
                let mut clip = src.copy_objects(&labels).unwrap().unwrap();
                let mut w = Workbench::from_script(script).unwrap();
                w.paste_objects(&mut clip).unwrap();
                let k = if selected { Some(3.) } else { initial };
                check(&w, "a", k);
                if k.is_some() {
                    let name = if selected && initial.is_some() {
                        "k_{1}"
                    } else {
                        "k"
                    };
                    w.run_line(&format!("SetValue({name},4)")).unwrap();
                    check(&w, "a", Some(4.));
                    reload(&mut w);
                    check(&w, "a", Some(4.));
                } else {
                    w.run_line("k=4").unwrap();
                    check(&w, "a", None);
                }
            }
        }
        let mut clip = src.copy_objects(&["a".to_owned()]).unwrap().unwrap();
        src.paste_objects(&mut clip).unwrap();
        check(&src, "a", Some(2.));
        check(&src, "a_{1}", Some(3.));
        src.run_line("SetValue(k,4)").unwrap();
        check(&src, "a", Some(2.));
        check(&src, "a_{1}", Some(4.));
    }
}

#[test]
fn the_endpoint_missing_from_a_paste_returns_to_default_on_the_next_xml_read() {
    // Desktop 112919f. A paste resolves temporary slider inputs after
    // drawing the number. The next XML read shows the slider again.
    for (definition, bounds) in [
        ("a=Slider(0,b,b/2,b)", [Some(0.), None]),
        ("a=Slider(b,20,1,b)", [None, Some(20.)]),
        ("a=Slider(b,2*b,b/2,b)", [None, None]),
    ] {
        let mut src = Workbench::from_script(&format!("k=2\nb=2*k\n{definition}")).unwrap();
        src.run_line("Delete(b)").unwrap();
        src.run_line("SetValue(k,3)").unwrap();
        for redo in [false, true] {
            let mut clip = src.copy_objects(&["a".to_owned()]).unwrap().unwrap();
            let mut w = Workbench::from_script("D=(8,0)").unwrap();
            w.paste_objects(&mut clip).unwrap();
            let c = w.construction();
            assert_eq!(c.slider_bounds(c.id("a").unwrap()), bounds, "{definition}");
            let xml = slider(&w);
            let line = xml
                .split_once("<slider ")
                .unwrap_or_else(|| panic!("{xml}"))
                .1
                .split_once("/>")
                .unwrap()
                .0;
            assert_eq!(line.contains("min="), bounds[0].is_some(), "{xml}");
            assert_eq!(line.contains("max="), bounds[1].is_some(), "{xml}");
            assert!(xml.contains(r#"<show object="true""#), "{xml}");
            if redo {
                assert!(w.undo());
                assert!(w.redo());
            } else {
                reload(&mut w);
            }
            let c = w.construction();
            assert_eq!(
                c.slider_bounds(c.id("a").unwrap()),
                [bounds[0].or(Some(-5.)), bounds[1].or(Some(5.))],
                "{definition} {redo}"
            );
        }
    }
}

#[test]
fn a_deleted_step_that_became_undefined_only_becomes_automatic_on_read() {
    for restart in [false, true] {
        for min in ["0", "0°"] {
            let mut w = Workbench::from_script(&format!("k=2\nb=sqrt(k)\na=Slider({min},5,b,3*b)"))
                .unwrap();
            if restart {
                reload(&mut w);
            }
            w.run_line("SetValue(k,-1)").unwrap();
            let a = w.construction().id("a").unwrap();
            assert!(w.construction().slider_step_value(a).is_nan());
            w.run_line("Delete(b)").unwrap();
            w.run_line("u=1").unwrap();
            let a = w.construction().id("a").unwrap();
            assert!(values(&w)[2].is_nan(), "{min} {restart}");
            assert_eq!(values(&w)[3], 0.);
            assert_eq!(w.property_value(a, Field::SliderStep), "");
            assert!(slider(&w).contains(r#"step="sqrt(k)""#));
            assert!(w.undo());
            assert!(!slider(&w).contains("step="));
            w.run_line("SetValue(k,4)").unwrap();
            let a = w.construction().id("a").unwrap();
            assert_eq!(w.property_value(a, Field::SliderStep), "");
            assert_eq!(values(&w)[3], 6.);
            assert_eq!(
                values(&w)[2],
                if min == "0" { 0.1 } else { 5f64.to_radians() }
            );
        }
    }
}

#[test]
fn the_sign_of_an_infinite_step_and_speed_survives_deletion() {
    for (source, sign) in [("1 / k", 1.0), ("-1 / k", -1.0)] {
        let mut w =
            Workbench::from_script(&format!("k=2\nb={source}\na=Slider(0°,5,b,3*b)")).unwrap();
        w.run_line("SetValue(k,0)").unwrap();
        w.run_line("Delete(b)").unwrap();
        assert_eq!(values(&w)[2], sign * f64::INFINITY);
        assert_eq!(values(&w)[3], sign * 100.);
        let xml = slider(&w);
        assert!(xml.contains(&format!(r#"step="{source}""#)), "{xml}");
        let speed = if sign > 0.0 {
            "(3 * 1 / k)"
        } else {
            "(3 * (-1 / k))"
        };
        assert!(xml.contains(&format!(r#"speed="{speed}""#)), "{xml}");
        w.run_line("SetValue(k,4)").unwrap();
        assert_eq!(values(&w)[2], sign * f64::INFINITY);
        reload(&mut w);
        assert_eq!(values(&w)[2], sign * 0.25);
        assert_eq!(values(&w)[3], sign * 0.75);
    }
}

#[test]
fn deletion_after_reopening_snapshots_the_live_speed_not_the_last_frame() {
    for speed in ["3*b", "b"] {
        let factor = if speed == "b" { 1.0 } else { 3.0 };
        let mut w = Workbench::from_script(&format!("k=2\nb=2k\na=Slider(0,5,b,{speed})")).unwrap();
        reload(&mut w);
        w.run_line("SetValue(k,3)").unwrap();
        assert_eq!(values(&w), [0., 5., 6., 6. * factor]);
        for line in ["Delete(b)", "u=1", "SetValue(k,4)", "Delete(u)"] {
            w.run_line(line).unwrap();
            assert_eq!(values(&w), [0., 5., 6., 6. * factor], "{line}");
        }
        reload(&mut w);
        assert_eq!(values(&w), [0., 5., 8., 8. * factor]);
        w.run_line("SetValue(k,5)").unwrap();
        assert_eq!(values(&w), [0., 5., 10., 10. * factor]);
    }
}

#[test]
fn a_pasted_slider_keeps_the_inputs_it_loses_before_its_ends_return() {
    // Desktop 112919f, CopyPasteD. A missing source for an endpoint
    // should not prevent the independently pasted step and speed from
    // returning to live expressions when the undo file is read.
    for (definition, ends, factor, speed) in [
        ("a=Slider(p,t,b,b)", [None, None], 1., 1.),
        ("a=Slider(0,t,b,b)", [Some(0.), None], 1., 1.),
        ("a=Slider(p,20,b/2,3*b)", [None, Some(20.)], 0.5, 3.),
    ] {
        for hidden in [false, true] {
            let mut src = Workbench::from_script(&format!(
                "k=2\nb=2*k\nm=1\nn=10\np=2*m\nt=2*n\n{definition}"
            ))
            .unwrap();
            src.run_line("Delete(p)").unwrap();
            src.run_line("Delete(t)").unwrap();
            let mut clip = src
                .copy_objects(&["a".to_owned(), "b".to_owned()])
                .unwrap()
                .unwrap();
            let mut w = Workbench::from_script("D=(8,0)").unwrap();
            w.paste_objects(&mut clip).unwrap();
            if hidden {
                w.toggle_visible(w.construction().id("a").unwrap());
            }
            let check = |w: &Workbench, ends, base: f64| {
                let c = w.construction();
                let a = c.id("a").unwrap();
                assert_eq!(c.slider_bounds(a), ends, "{definition} {hidden}");
                assert_eq!(
                    c.slider_step_value(a),
                    factor * base,
                    "{definition} {hidden}"
                );
                assert_eq!(
                    c.slider_speed_value(a),
                    speed * base,
                    "{definition} {hidden}"
                );
            };
            check(&w, ends, 4.);
            w.run_line("Delete(b)").unwrap();
            check(&w, ends, 4.);
            let xml = slider(&w);
            assert!(
                xml.contains(r#"step="(2 * k)"#) && xml.contains("speed="),
                "{xml}"
            );
            w.run_line("u=1").unwrap();
            assert!(w.undo());
            let expected = if hidden {
                ends
            } else {
                [ends[0].or(Some(-5.)), ends[1].or(Some(5.))]
            };
            check(&w, expected, 4.);
            w.run_line("SetValue(k,5)").unwrap();
            check(&w, expected, 10.);
        }
    }
}

#[test]
fn the_reused_name_of_a_second_deleted_input_cannot_revive_a_slider() {
    for source in ["sqrt(k)", "1 / k"] {
        let mut w = Workbench::from_script(&format!("k=4\nb={source}\na=Slider(0,b,b,b)")).unwrap();
        w.run_line("Delete(b)").unwrap();
        let finite = values(&w);
        let pole = source == "1 / k";
        w.run_line(if pole {
            "SetValue(k,0)"
        } else {
            "SetValue(k,-1)"
        })
        .unwrap();
        w.run_line("Delete(k)").unwrap();
        w.run_line("k=9").unwrap();
        assert_eq!(values(&w), finite);
        let raw = if pole { "1 / 0" } else { "sqrt(-1)" };
        let xml = slider(&w);
        for attr in ["max", "step", "speed"] {
            assert!(xml.contains(&format!(r#"{attr}="{raw}""#)), "{xml}");
        }
        w.run_line("u=1").unwrap();
        assert!(w.undo());
        for again in [false, true] {
            if again {
                reload(&mut w);
            }
            let c = w.construction();
            let a = c.id("a").unwrap();
            assert_eq!(c.slider_bounds(a), [Some(0.), None]);
            let upper = c.slider_bound_sources(a)[1].clone().unwrap();
            let end = c.numeric_value(&upper).unwrap();
            if pole {
                assert_eq!(end, f64::INFINITY);
                assert_eq!(c.slider_step_value(a), f64::INFINITY);
                assert_eq!(c.slider_speed_value(a), 100.);
            } else {
                assert!(end.is_nan());
                assert_eq!(c.slider_step_value(a), 0.1);
                assert_eq!(c.slider_speed_value(a), 0.);
            }
        }
    }
}

#[test]
fn replacing_a_number_in_a_detached_expression_does_not_break_undo() {
    for line in ["k=(1,2)", r#"k="text""#, "k=true", "k=m+1", "k=5"] {
        let mut w = Workbench::from_script("k=2\nm=7\nb=2*k\na=Slider(0,b,b/2,3*b)").unwrap();
        w.run_line("Delete(b)").unwrap();
        w.run_line("SetValue(k,3)").unwrap();
        w.run_line(line).unwrap();
        let same = line == "k=5";
        let input = if same { "k" } else { "3" };
        let expected = if same {
            [0., 10., 5., 30.]
        } else {
            [0., 6., 3., 18.]
        };
        assert_eq!(values(&w), [0., 4., 2., 12.], "{line}");
        let xml = slider(&w);
        for attr in [
            format!("max=\"(2 * {input})\""),
            format!("step=\"(2 * {input}) / 2\""),
            format!("speed=\"(3 * (2 * {input}))\""),
        ] {
            assert!(xml.contains(&attr), "{line} {attr} {xml}");
        }
        let mut opened = Workbench::default();
        opened
            .load_bytes(&w.export_ggb(None).unwrap(), "detached.ggb")
            .unwrap();
        assert_eq!(values(&opened), expected, "open {line}");
        w.run_line("u=1").unwrap();
        assert!(w.undo(), "{line}");
        assert!(w.construction().id("u").is_none());
        assert_eq!(values(&w), expected, "undo {line}");
        assert!(w.redo(), "{line}");
        assert!(w.construction().id("u").is_some());
        assert_eq!(values(&w), expected, "redo {line}");
        assert!(w.undo() && w.undo());
        assert_eq!(values(&w), [0., 6., 3., 18.], "before {line}");
    }
}

#[test]
fn old_unreadable_slider_expressions_keep_only_their_own_frozen_value() {
    use geo_kernel::kernel::appearance::DetachedSlider;
    use geo_kernel::script::saved::Property;
    for unreadable in ["max", "step", "speed"] {
        let mut w = Workbench::from_script("k=(1,2)\nm=3\na=Slider(0,4,2,12)").unwrap();
        let a = w.construction.id("a").unwrap();
        let mut style = w.construction.appearance(a).clone();
        let source =
            |key, expr: &str| Some(if key == unreadable { "2*k" } else { expr }.to_owned());
        style.detached_slider = Some(Box::new(DetachedSlider {
            bounds: [None, source("max", "2*m")],
            step: source("step", "m"),
            speed: source("speed", "6*m"),
            ..Default::default()
        }));
        let edit = Property::Appearance {
            label: "a".into(),
            style: Box::new(style),
        };
        edit.apply(&mut w.construction).unwrap();
        w.log.record_saved_property(edit);
        w.run_line("u=1").unwrap();
        assert!(w.undo(), "{unreadable}");
        assert!(w.construction.id("u").is_none());
        let expected = match unreadable {
            "max" => [0., 4., 3., 18.],
            "step" => [0., 6., 2., 18.],
            _ => [0., 6., 3., 12.],
        };
        assert_eq!(values(&w), expected, "{unreadable}");
        assert!(w.redo());
        assert_eq!(values(&w), expected, "{unreadable}");
    }
}
