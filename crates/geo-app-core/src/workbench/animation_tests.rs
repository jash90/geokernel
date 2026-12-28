//! The animation of a file: what a saved `.ggb` says about a playing
//! slider or point, a speed expression and a random slider, and what the
//! export says again.

use super::*;

/// Desktop 112919f. The drag uses UpdateActionStore, in contrast to
/// the XML snapshot that follows a zoom. A frame itself creates no step.
#[test]
fn a_drag_during_animation_keeps_the_last_snapshot_before_the_drag() {
    for add_z in [false, true] {
        let mut w = Workbench::from_script("A=(0,0)\na=Slider(0,10,0.1)").unwrap();
        w.run_line("StartAnimation(a)").unwrap();
        let state = |w: &Workbench, x: f64, value: f64| {
            let c = w.construction();
            assert_eq!(c.value(c.id("A").unwrap()), Value::Point { x, y: x });
            assert_eq!(c.value(c.id("a").unwrap()), Value::Number(value));
        };
        w.animate(10.);
        let id = w.construction().id("A").unwrap();
        w.begin_drag(Some(id));
        w.drag_point(id, 1., 1.);
        for _ in 0..3 {
            w.animate(10.);
        }
        w.drag_point(id, 2., 2.);
        w.end_drag(Some(id), true);
        state(&w, 2., 0.4);
        w.animate(10.);
        w.animate(10.);
        state(&w, 2., 0.6);
        if add_z {
            w.run_line("Z=(-4,3)").unwrap();
            assert!(w.undo());
            state(&w, 0., 0.);
        }
        assert!(w.undo());
        state(&w, 0., if add_z { 0. } else { 0.6 });
        if !add_z {
            assert!(w.undo());
            state(&w, 0., 0.);
            assert!(w.redo());
            state(&w, 0., 0.);
        }
        assert!(w.redo());
        state(&w, 2., 0.);
        if add_z {
            assert!(w.redo());
            state(&w, 2., 0.6);
        }
    }
}

#[test]
fn a_view_step_during_animation_restores_the_saved_frame() {
    use crate::view::Camera;
    let mut w = Workbench::from_script("a=Slider(0,10,0.1)").unwrap();
    let camera = |scale| Camera::uniform(0., 0., scale);
    w.set_camera(camera(50.));
    w.run_line("StartAnimation(a)").unwrap();
    let check = |w: &Workbench, scale: f64, value: f64| {
        let c = w.construction();
        let id = c.id("a").unwrap();
        assert_eq!(w.camera(), Some(camera(scale)));
        assert_eq!(c.value(id), Value::Number(value));
        assert!(c.animation(id).unwrap().playing);
    };
    for _ in 0..3 {
        w.animate(10.);
    }
    w.set_camera(camera(100.));
    w.record_view_step(camera(50.));
    check(&w, 100., 0.3);
    w.animate(10.);
    w.animate(10.);
    check(&w, 100., 0.5);
    assert!(w.undo());
    check(&w, 50., 0.);
    assert!(w.redo());
    check(&w, 100., 0.3);
    w.animate(10.);
    w.run_line("Z=(-4,3)").unwrap();
    check(&w, 100., 0.4);
    assert!(w.undo());
    check(&w, 100., 0.3);
    assert!(w.undo());
    check(&w, 50., 0.);
    assert!(w.redo());
    check(&w, 100., 0.3);
    assert!(w.redo());
    check(&w, 100., 0.4);
}

/// Changing two GeoNumerics in reverse start order, followed by
/// GeoElement.updateCascade over the batch, at ten frames per second.
fn two_running_sliders(decreasing: bool) {
    use crate::properties::Field;
    let (script, mode, frames) = if decreasing {
        ("a=Slider(0,10,1,10)\nb=Slider(0,a,1,10)", "2", 6)
    } else {
        ("a=Slider(0,5,0.1,10)\nb=Slider(0,10,0.1)", "3", 12)
    };
    let mut w = Workbench::from_script(script).unwrap();
    if decreasing {
        w.run_line("SetValue(a,10)").unwrap();
    }
    w.edit_property(&["a".into()], Field::AnimationMode, mode, None)
        .unwrap();
    w.run_line("StartAnimation(a,b)").unwrap();
    let check = |w: &Workbench, offset: usize| {
        let c = w.construction();
        let a = c.id("a").unwrap();
        let b = c.id("b").unwrap();
        let (av, bv) = if decreasing {
            [(10., 0.), (4., 4.), (2., 2.), (1., 1.)][offset]
        } else {
            [(0., 0.), (5., 1.2), (5., 1.4), (5., 1.5)][offset]
        };
        assert_eq!(c.value(a), Value::Number(av), "a at {offset}");
        assert_eq!(c.value(b), Value::Number(bv), "b at {offset}");
        assert_eq!(
            c.animation(a).unwrap().playing,
            decreasing || offset == 0,
            "a at {offset}"
        );
        assert!(c.animation(b).unwrap().playing);
        assert_eq!(c.id("Z").is_some(), offset > 0);
        assert_eq!(c.id("U").is_some(), offset > 1);
    };
    check(&w, 0);
    for i in 1..=frames {
        w.animate(10.);
        if decreasing {
            let c = w.construction();
            assert_eq!(
                c.value(c.id("b").unwrap()),
                Value::Number(f64::from(i.min(10 - i))),
                "frame {i}"
            );
        }
    }
    w.run_line("Z=(-4,3)").unwrap();
    check(&w, 1);
    w.animate(10.);
    w.animate(10.);
    w.run_line("U=(1,1)").unwrap();
    check(&w, 2);
    w.animate(10.);
    check(&w, 3);
    assert!(w.undo());
    check(&w, 1);
    assert!(w.undo());
    check(&w, 0);
    assert!(w.redo());
    check(&w, 1);
    assert!(w.redo());
    check(&w, 2);
}

#[test]
fn slider_undo_when_another_slider_stops_on_its_own() {
    two_running_sliders(false);
}

#[test]
fn slider_undo_after_a_simultaneous_change_of_its_bound() {
    two_running_sliders(true);
}

/// Desktop 112919f. AnimatingModel.applyChanges with three then
/// two doAnimationStep calls at 10 fps. Undo reads the file that
/// started the second run, including its initial position.
#[test]
fn undoing_the_stop_of_a_second_animation_restores_its_start() {
    use crate::properties::Field;
    for (label, script) in [
        ("a", "a=Slider(0,10,0.1)"),
        ("a", "a=Slider(0,720°,1°)"),
        ("a", "k=2\na=Slider(0,10,0.1,k)"),
        ("P", "c=Circle((0,0),2)\nP=Point(c)"),
        ("P", "d=Segment((0,0),(10,0))\nP=Point(d)"),
    ] {
        let mut w = Workbench::from_script(script).unwrap();
        let state = |w: &Workbench| {
            let c = w.construction();
            let id = c.id(label).unwrap();
            (c.value(id), c.animation(id).is_some_and(|a| a.playing))
        };
        let play = |w: &mut Workbench, playing: bool| {
            w.edit_property(
                &[label.to_owned()],
                Field::Animating,
                if playing { "true" } else { "false" },
                None,
            )
            .unwrap();
            if playing {
                w.set_animation_running(true);
            }
        };
        let from = state(&w).0;
        play(&mut w, true);
        for _ in 0..3 {
            w.animate(10.);
        }
        play(&mut w, false);
        let middle = state(&w).0;
        play(&mut w, true);
        for _ in 0..2 {
            w.animate(10.);
        }
        play(&mut w, false);
        let end = state(&w).0;
        assert_ne!(from, middle, "{script}");
        assert_ne!(middle, end, "{script}");
        for _ in 0..2 {
            for target in [(middle, true), (middle, false), (from, true)] {
                assert!(w.undo(), "{script}");
                assert_eq!(state(&w), target, "{script} undo");
            }
            for target in [(middle, false), (middle, true), (end, false)] {
                assert!(w.redo(), "{script}");
                assert_eq!(state(&w), target, "{script} redo");
            }
        }
        assert!(w.undo());
        w.set_animation_running(true);
        for _ in 0..2 {
            w.animate(10.);
        }
        assert_eq!(state(&w), (end, true), "{script} continue");
    }
}

/// Desktop 112919f. A change in the middle of playback stores the
/// values of that frame. Later frames do not move that undo point.
#[test]
fn an_edit_during_animation_saves_the_last_completed_frame() {
    use crate::properties::Field;
    for edit in ["p=6", "step", "SetValue(a,2)"] {
        let mut w = Workbench::from_script("a=Slider(0,10,0.1)").unwrap();
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id("a").unwrap())
        };
        let play = |w: &mut Workbench, flag: &str| {
            w.edit_property(&["a".to_owned()], Field::Animating, flag, None)
                .unwrap();
            w.set_animation_running(flag == "true");
        };
        play(&mut w, "true");
        for _ in 0..3 {
            w.animate(10.);
        }
        assert_eq!(value(&w), geo_kernel::Value::Number(0.3));
        if edit == "step" {
            w.edit_property(&["a".to_owned()], Field::SliderStep, "0.2", None)
                .unwrap();
        } else {
            w.run_line(edit).unwrap();
        }
        let middle = value(&w);
        for _ in 0..2 {
            w.animate(10.);
        }
        play(&mut w, "false");
        let end = value(&w);
        assert_ne!(middle, end, "{edit}");
        assert!(w.undo());
        assert_eq!(value(&w), middle, "{edit} before stop");
        assert!(w.undo());
        assert_eq!(
            value(&w),
            geo_kernel::Value::Number(0.),
            "{edit} first start"
        );
        assert!(w.redo());
        assert_eq!(value(&w), middle, "{edit} middle");
        assert!(w.redo());
        assert_eq!(value(&w), end, "{edit} end");
    }
}

/// AnimationStepModel.applyChanges and getText in Desktop 112919f.
/// The object behind an empty field may still have dependent inputs.
#[test]
fn edited_slider_increments_follow_renamed_inputs_and_moved_cells() {
    use crate::properties::Field;
    use crate::spreadsheet::{Insert, Selection};
    use geo_kernel::spreadsheet::Address;
    for (name, renamed) in [("k", "u"), ("A1", "B1")] {
        for from_file in [false, true] {
            for edited in [false, true] {
                let mut w = if edited {
                    let mut w =
                        Workbench::from_script(&format!("{name}=2\na=Slider(0,5)")).unwrap();
                    for field in [Field::SliderStep, Field::AnimationSpeed] {
                        w.edit_property(&["a".into()], field, &format!("{name}/4"), None)
                            .unwrap();
                    }
                    w
                } else {
                    Workbench::from_script(&format!("{name}=2\na=Slider(0,5,{name}/4,{name}/4)"))
                        .unwrap()
                };
                let read = |w: &mut Workbench| {
                    let bytes = w.export_ggb(None).unwrap();
                    w.load_bytes(&bytes, "step.ggb").unwrap();
                };
                if from_file {
                    read(&mut w);
                }
                let check = |w: &Workbench, label: &str, value: f64| {
                    let c = w.construction();
                    let id = c.id("a").unwrap();
                    assert_eq!(
                        w.property_value(id, Field::SliderStep),
                        format!("{label} / 4"),
                        "{name} {from_file}"
                    );
                    assert_eq!(c.slider_step_value(id), value);
                    assert_eq!(
                        c.slider_speed_value(id),
                        value,
                        "{name} edited={edited} file={from_file} {label}"
                    );
                };
                check(&w, name, 0.5);
                if name == "A1" {
                    let cell = Address::parse(name).unwrap();
                    w.insert_cells(Selection::cells(cell, cell), Insert::Left)
                        .unwrap();
                } else {
                    w.rename_object(name, renamed).unwrap();
                }
                check(&w, renamed, 0.5);
                w.run_line(&format!("SetValue({renamed},4)")).unwrap();
                check(&w, renamed, 1.);
                assert!(w.undo());
                check(&w, renamed, 0.5);
                assert!(w.redo());
                check(&w, renamed, 1.);
                read(&mut w);
                w.run_line(&format!("SetValue({renamed},8)")).unwrap();
                check(&w, renamed, 2.);
            }
        }
    }
}

#[test]
fn slider_step_edits_keep_their_expression_and_signed_values() {
    use crate::properties::Field;
    for end in ["10", "720°"] {
        let angle = end == "720°";
        let mut w = Workbench::from_script(&format!("k=2\na=Slider(0,{end},1)")).unwrap();
        let change = |w: &mut Workbench, text: &str| {
            w.edit_property(&["a".to_owned()], Field::SliderStep, text, None)
                .unwrap_or_else(|e| panic!("{end} {text:?} {e:?}"));
        };
        let check = |w: &Workbench, n: f64, field: &str, attr: Option<&str>| {
            let c = w.construction();
            let a = c.id("a").unwrap();
            let at = format!("{end} {n} {field:?} {attr:?}");
            let value = c.slider_step_value(a);
            assert!(value == n || (value - n).abs() < 1e-12, "{at} got {value}");
            assert_eq!(w.property_value(a, Field::SliderStep), field, "{at}");
            let bytes = w.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&bytes).unwrap();
            let el = xml
                .split_once(r#"label="a">"#)
                .unwrap()
                .1
                .split_once("</element>")
                .unwrap()
                .0;
            let stored = el
                .split_once(" step=\"")
                .map(|(_, r)| r.split('"').next().unwrap());
            assert_eq!(stored, attr, "{at}");
        };
        let reload = |w: &mut Workbench| {
            let bytes = w.export_ggb(None).unwrap();
            w.load_bytes(&bytes, "step.ggb").unwrap();
        };
        let auto = if angle { 2f64.to_radians() } else { 0.1 };
        change(&mut w, "2*k");
        check(&w, 4., "2k", Some("(2 * k)"));
        w.run_line("SetValue(k,4)").unwrap();
        check(&w, 8., "2k", Some("(2 * k)"));
        change(&mut w, "");
        check(&w, auto, "", None);
        reload(&mut w);
        if angle {
            check(&w, 1f64.to_radians(), "1°", Some("0.017453292519943295"));
        } else {
            check(&w, auto, "", None);
        }
        for (src, n, label, degree) in [
            ("-1", -1., "-1", "-57.29577951°"),
            ("0", 0., "0", "0°"),
            ("1.00", 1., "1", "57.29577951°"),
            ("1", 1., "1", "57.29577951°"),
            ("1°", 1f64.to_radians(), "1°", "1°"),
            ("-1°", (-1f64).to_radians(), "-1°", "-1°"),
        ] {
            change(&mut w, src);
            check(&w, n, if angle { degree } else { label }, Some(src));
            reload(&mut w);
            check(&w, n, if angle { degree } else { label }, Some(src));
        }
        // AnimationStepModel distinguishes the scientific literal E
        // from the factor Euler's number written with a lower-case e.
        for (src, n, label, degree, attr) in [
            ("1E-9", 1e-9, "1*10^(-9)", "0.00000006°", "1E-9"),
            ("1E-9*k", 4e-9, "1*10^(-9)k", "1*10^(-9)k", "(1E-9 * k)"),
            ("2E+2", 200., "2*10^(2)", "11459.15590262°", "2E+2"),
            ("-0", -0., "-0", "0°", "-0"),
            ("-0.0", -0., "0", "0°", "-0.0"),
            ("+0", 0., "0", "0°", "0"),
            (
                "1e-9",
                std::f64::consts::E - 9.,
                "1ℯ - 9",
                "-359.91593932°",
                "(1 * ℯ) - 9",
            ),
        ] {
            change(&mut w, src);
            check(&w, n, if angle { degree } else { label }, Some(attr));
            reload(&mut w);
            check(&w, n, if angle { degree } else { label }, Some(attr));
        }
        change(&mut w, "?");
        check(&w, auto, if angle { "2°" } else { "" }, None);
        change(&mut w, "1/k");
        check(&w, 0.25, "1 / k", Some("1 / k"));
        w.run_line("SetValue(k,0)").unwrap();
        check(&w, f64::INFINITY, "1 / k", Some("1 / k"));
        reload(&mut w);
        w.run_line("SetValue(k,2)").unwrap();
        check(&w, 0.5, "1 / k", Some("1 / k"));
        change(&mut w, "k/k");
        w.run_line("SetValue(k,0)").unwrap();
        assert!(w
            .construction()
            .slider_step_value(w.construction().id("a").unwrap())
            .is_nan());
        change(&mut w, "k/k");
        w.run_line("SetValue(k,3)").unwrap();
        check(&w, auto, "", None);
        change(&mut w, "1/0");
        check(
            &w,
            f64::INFINITY,
            if angle { "∞°" } else { "1 / 0" },
            Some("1 / 0"),
        );
    }
}

/// AnimationStepModel and getXML after each edit in Desktop 112919f.
/// The field can expand a single exponent token into a product.
#[test]
fn slider_step_labels_group_scientific_operands_in_quotients_and_powers() {
    use crate::properties::Field;
    for end in ["10", "720°"] {
        let mut w = Workbench::from_script(&format!("k=2\na=Slider(0,{end},1)")).unwrap();
        for (src, xml, number, angle) in [
            ("k/1E3", "k / (1E3)", "k / (1*10^(3))", "k / (1*10^(3))"),
            (
                "1E3/2E3",
                "(1E3) / (2E3)",
                "(1*10^(3)) / (2*10^(3))",
                "28.64788976°",
            ),
            ("-1E2/k", "(-1E2) / k", "(-1*10^(2)) / k", "(-1*10^(2)) / k"),
            ("k/1E-2", "k / (1E-2)", "k / (1*10^(-2))", "k / (1*10^(-2))"),
            (
                "k/(-1E2)",
                "k / (-1E2)",
                "k / (-1*10^(2))",
                "k / (-1*10^(2))",
            ),
            (
                "(1E3/k)^2",
                "((1E3) / k)^(2)",
                "((1*10^(3)) / k)²",
                "((1*10^(3)) / k)²",
            ),
            ("1E3^k", "(1E3)^(k)", "(1*10^(3))^k", "(1*10^(3))^k"),
            ("k^1E3", "k^(1E3)", "k^(1*10^(3))", "k^(1*10^(3))"),
            ("k^(-1E3)", "k^(-1E3)", "k^(-1*10^(3))", "k^(-1*10^(3))"),
            (
                "1E2^(1E1)",
                "(1E2)^(1E1)",
                "(1*10^(2))^(1*10^(1))",
                "5.72957795130823 ⋅ 10²¹°",
            ),
            ("1E2°", "1E2°", "1*10^(2)°", "100°"),
            ("1/1E2°", "1 / (1E2°)", "1 / (1*10^(2)°)", "32.8280635°"),
            ("1E13", "1E13", "1*10^(13)", "572957795130823.2°"),
            ("1E14", "1E14", "1*10^(14)", "5729577951308232°"),
            ("1E15", "1E15", "1*10^(15)", "5.72957795130823 ⋅ 10¹⁶°"),
            ("-1E16", "-1E16", "-1*10^(16)", "-5.72957795130823 ⋅ 10¹⁷°"),
            ("1E100", "1E100", "1*10^(100)", "5.72957795130823 ⋅ 10¹⁰¹°"),
            ("1E307", "1E307", "1*10^(307)", "∞°"),
            ("1E-10", "1E-10", "1*10^(-10)", "0°"),
            ("2.345678901", "2.345678901", "2.3456789", "134.39750112°"),
            ("01", "01", "01", "57.29577951°"),
            ("(1E2)", "1E2", "1*10^(2)", "5729.57795131°"),
            ("-1E-3*k", "(-1E-3 * k)", "-1*10^(-3) k", "-1*10^(-3) k"),
            (
                "3E-4*k/2E-3",
                "(3E-4 * k / (2E-3))",
                "3*10^(-4)k / (2*10^(-3))",
                "3*10^(-4)k / (2*10^(-3))",
            ),
            ("1E3^(-1E2)", "(1E3)^(-1E2)", "(1*10^(3))^(-1*10^(2))", "0°"),
            (
                "(k+1)/2.5",
                "(k + 1) / 2.5",
                "(k + 1) / 2.5",
                "(k + 1) / 2.5",
            ),
            ("k/2.5", "k / 2.5", "k / 2.5", "k / 2.5"),
            ("2.5/k", "2.5 / k", "2.5 / k", "2.5 / k"),
            ("(-2.50)*k", "(-2.50 * k)", "-2.5 k", "-2.5 k"),
            (
                "(3E-4*k)/0.5",
                "((3E-4 * k)) / 0.5",
                "(3*10^(-4)k) / 0.5",
                "(3*10^(-4)k) / 0.5",
            ),
            ("(2*k)/3", "((2 * k)) / 3", "(2k) / 3", "(2k) / 3"),
            ("4/(2*k)", "4 / ((2 * k))", "4 / (2k)", "4 / (2k)"),
            (
                "k/1E3*5",
                "(k / (1E3) * 5)",
                "k / (1*10^(3)) * 5",
                "k / (1*10^(3)) * 5",
            ),
        ] {
            w.edit_property(&["a".into()], Field::SliderStep, src, None)
                .unwrap();
            let id = w.construction().id("a").unwrap();
            let field = if end == "10" { number } else { angle };
            assert_eq!(
                w.property_value(id, Field::SliderStep),
                field,
                "{end} {src}"
            );
            let bytes = w.export_ggb(None).unwrap();
            let saved = geo_import::archive::extract_xml(&bytes).unwrap();
            let element = saved
                .split_once(r#"label="a">"#)
                .unwrap()
                .1
                .split_once("</element>")
                .unwrap()
                .0;
            assert!(
                element.contains(&format!(" step=\"{xml}\"")),
                "{end} {src} {element}"
            );
        }
    }
}

/// Desktop 112919f. Both undo and redo read the saved step through
/// processAnimationStepList. A missing angle step and a present
/// expression which evaluates to NaN on read have different results.
#[test]
fn an_automatic_angle_slider_remembers_the_kind_of_its_removed_step() {
    use crate::properties::Field;
    for (step, gone, detached) in [
        ("k", "k", false),
        ("(k)", "k", false),
        ("n", "n", false),
        ("k/2", "k", true),
        ("n/2", "n", true),
        ("b", "b", true),
        ("b", "k", true),
        ("b/2", "b", true),
        ("u", "u", false),
        ("u/2", "u", true),
    ] {
        for edit in [false, true] {
            let at = format!("{step} delete={gone} edit={edit}");
            let init = if edit { "1°" } else { step };
            let mut w =
                Workbench::from_script(&format!("k=2\nn=10°\nb=2*k\nu=?\na=Slider(0,720°,{init})"))
                    .unwrap();
            let change = |w: &mut Workbench, s: &str| {
                w.edit_property(&["a".into()], Field::SliderStep, s, None)
                    .unwrap();
            };
            let check = |w: &Workbench, field: &str, degrees: f64| {
                let c = w.construction();
                let id = c.id("a").unwrap();
                assert_eq!(w.property_value(id, Field::SliderStep), field, "{at}");
                assert_eq!(c.slider_step_value(id), degrees.to_radians(), "{at}");
                if degrees == 2. {
                    assert!(c.slider_step_source(id).is_none());
                }
            };
            if edit {
                change(&mut w, step);
            }
            // An undefined edit leaves the previous literal in place.
            let literal = edit && step.starts_with('u');
            change(&mut w, "");
            check(&w, if literal { "2°" } else { "" }, 2.);
            w.run_line(&format!("Delete({gone})")).unwrap();
            let field = if detached && !literal { "" } else { "2°" };
            check(&w, field, 2.);
            w.run_line(&format!("{gone} = 7")).unwrap();
            check(&w, field, 2.);
            w.rename_object(gone, "m").unwrap();
            check(&w, field, 2.);
            let bytes = w.export_ggb(None).unwrap();
            w.load_bytes(&bytes, "automatic.ggb").unwrap();
            check(&w, "1°", 1.);
        }
    }
}

#[test]
fn an_explicit_checkpoint_records_the_batch_of_frames_once() {
    let mut w = Workbench::from_script("a=Slider(0,10,0.1)").unwrap();
    let a = w.construction().id("a").unwrap();
    w.edit_property(
        &["a".into()],
        crate::properties::Field::Animating,
        "true",
        None,
    )
    .unwrap();
    for _ in 0..3 {
        w.animate(10.);
    }
    assert_eq!(w.undo_depth(), (1, 0));
    w.store_undo_point();
    w.store_undo_point();
    assert_eq!(w.undo_depth(), (2, 0));
    w.run_line("p=4").unwrap();
    assert!(w.undo());
    assert_eq!(w.construction().value(a), Value::Number(0.3));
    assert!(w.undo());
    assert_eq!(w.construction().value(a), Value::Number(0.));
    assert!(w.redo());
    assert_eq!(w.construction().value(a), Value::Number(0.3));
    assert!(w.is_animating());
}

#[test]
fn slider_step_history_reads_the_increment_like_a_reopened_file() {
    use crate::properties::Field;
    for end in ["10", "720°"] {
        let angle = end == "720°";
        let mut w = Workbench::from_script(&format!("k=2\na=Slider(0,{end})")).unwrap();
        let change = |w: &mut Workbench, step: &str| {
            w.edit_property(&["a".into()], Field::SliderStep, step, None)
                .unwrap();
        };
        let check = |w: &Workbench, value: f64, field: &str| {
            let c = w.construction();
            let id = c.id("a").unwrap();
            assert_eq!(w.property_value(id, Field::SliderStep), field, "{end}");
            assert_eq!(c.slider_step_value(id), value, "{end}");
        };
        let automatic = if angle { 2f64.to_radians() } else { 0.1 };
        let default = if angle { 1f64.to_radians() } else { 0.1 };
        let default_field = if angle { "1°" } else { "" };
        change(&mut w, "0");
        change(&mut w, "");
        check(&w, automatic, if angle { "2°" } else { "" });
        assert!(w.undo());
        check(&w, 0., if angle { "0°" } else { "0" });
        assert!(w.redo());
        check(&w, default, default_field);
        change(&mut w, "k/k");
        w.run_line("SetValue(k,0)").unwrap();
        assert!(w
            .construction()
            .slider_step_value(w.construction().id("a").unwrap())
            .is_nan());
        change(&mut w, "k/k");
        w.run_line("SetValue(k,4)").unwrap();
        assert!(w.undo());
        check(&w, default, default_field);
        assert!(w.undo());
        check(&w, automatic, "");
        assert!(w.redo());
        check(&w, default, default_field);
    }
}

#[test]
fn changing_a_slider_step_after_playback_keeps_its_speed_object() {
    use crate::properties::Field;
    for end in ["10", "720°"] {
        let mut w = Workbench::from_script(&format!("k=2\na=Slider(0,{end},2*k,k)")).unwrap();
        let change = |w: &mut Workbench, step: &str| {
            w.edit_property(&["a".into()], Field::SliderStep, step, None)
                .unwrap();
        };
        change(&mut w, "0.1");
        w.run_line("StartAnimation(a,true)").unwrap();
        for _ in 0..7 {
            let _ = w.animate(10.);
        }
        w.run_line("StartAnimation(a,false)").unwrap();
        change(&mut w, "2*k");
        assert!(w.undo());
        assert!(w.redo());
        w.run_line("SetValue(k,4)").unwrap();
        let check = |w: &Workbench| {
            let c = w.construction();
            let id = c.id("a").unwrap();
            assert_eq!(c.slider_speed_value(id), 4., "{end}");
            assert_eq!(c.slider_step_value(id), 8., "{end}");
            assert_eq!(w.property_value(id, Field::AnimationSpeed), "k");
        };
        check(&w);
        let bytes = w.export_ggb(None).unwrap();
        w.load_bytes(&bytes, "speed.ggb").unwrap();
        check(&w);
    }
}

#[test]
fn a_live_step_can_make_a_frame_undefined_without_losing_its_position() {
    // Desktop 112919f. Two frames at 10 fps after each change of k.
    // The animation position advances even when rounding to the current
    // step produces NaN. A later finite step uses that position.
    const NAN: f64 = f64::NAN;
    for (end, step, frames) in [
        ("10", "k", [1., 1., 0., 0., 1.5, 1.6, NAN, NAN, 2., 2.]),
        ("10", "1/k", [2., 2., NAN, NAN, 0., 0., NAN, NAN, 0., 0.]),
        ("10", "k/k", [1., 1., NAN, NAN, 2., 2., NAN, NAN, 2., 2.]),
        (
            "720°",
            "k*1°",
            [
                1.1257373675363425,
                1.2479104151759457,
                0.,
                0.,
                1.6283921921107094,
                1.7540558982543013,
                NAN,
                NAN,
                2.129301687433082,
                2.254965393576674,
            ],
        ),
    ] {
        let mut wb =
            Workbench::from_script(&format!("k=0.5\na=Slider(0,{end},{step})\nd=a+1")).unwrap();
        wb.run_line("SetValue(a,1)").unwrap();
        wb.run_line("StartAnimation(a,true)").unwrap();
        for (next, pair) in ["", "0", "-0.1", "?", "0.2"]
            .into_iter()
            .zip(frames.as_chunks::<2>().0)
        {
            if !next.is_empty() {
                wb.run_line(&format!("SetValue(k,{next})")).unwrap();
            }
            for &want in pair {
                wb.animate(10.);
                let c = wb.construction();
                for (label, expected) in [("a", want), ("d", want + 1.)] {
                    let got = c.value(c.id(label).unwrap());
                    let ok = if expected.is_nan() {
                        !got.is_defined()
                    } else {
                        matches!(got,Value::Number(v) if (v-expected).abs()<1e-9)
                    };
                    assert!(ok, "{step} k={next} {label}: {got:?}, expected {expected}");
                }
            }
        }
    }
}

#[test]
fn replacing_a_slider_freezes_the_current_step_and_keeps_speed_live() {
    // Desktop 112919f. Both fresh and reopened sliders copy the step
    // value through GeoElement.setBasicVisualStyle. Speed still reads k.
    use crate::properties::Field;
    for end in ["10", "720°"] {
        for open in [false, true] {
            for source in ["k", "1/k", "k/k", "2*k"] {
                let mut wb =
                    Workbench::from_script(&format!("k=0.5\na=Slider(0,{end},{source},2*k)"))
                        .unwrap();
                wb.run_line("SetValue(a,1)").unwrap();
                wb.run_line("SetValue(k,0.25)").unwrap();
                if open {
                    let bytes = wb.export_ggb(None).unwrap();
                    wb.load_bytes(&bytes, "step.ggb").unwrap();
                }
                wb.run_line(&format!("a = Slider(0,{end})")).unwrap();
                wb.run_line("SetValue(k,2)").unwrap();
                let (fixed, label) = match source {
                    "k" => (0.25, ["0.25", "14.32394488°"]),
                    "1/k" => (4., ["4", "229.18311805°"]),
                    "k/k" => (1., ["1", "57.29577951°"]),
                    _ => (0.5, ["0.5", "28.64788976°"]),
                };
                for (explicit, value, title, speed) in [
                    (false, fixed, label, 4.),
                    (true, 2., ["2", "114.59155903°"], 12.),
                ] {
                    if explicit {
                        wb.run_line(&format!("a = Slider(0,{end},k,3*k)")).unwrap();
                        wb.run_line("SetValue(k,4)").unwrap();
                    }
                    wb.run_line("StartAnimation(a,true)").unwrap();
                    let at = format!("{source} {open} {end} {explicit}");
                    let c = wb.construction();
                    let id = c.id("a").unwrap();
                    assert_eq!(c.fixed_slider_step(id), Some(value), "{at}");
                    assert_eq!(c.animation_speed(id), Some(speed), "{at}");
                    assert_eq!(
                        wb.property_value(id, Field::SliderStep),
                        title[usize::from(end == "720°")],
                        "{at}"
                    );
                    let bytes = wb.export_ggb(None).unwrap();
                    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
                    assert!(xml.contains(&format!("step=\"{value}\"")), "{at}");
                    wb.animate(10.);
                    wb.run_line("StartAnimation(a,false)").unwrap();
                    let bytes = wb.export_ggb(None).unwrap();
                    wb.load_bytes(&bytes, "step.ggb").unwrap();
                    let c = wb.construction();
                    assert_eq!(c.fixed_slider_step(c.id("a").unwrap()), Some(value), "{at}");
                }
            }
        }
    }
}

#[test]
fn replacing_a_slider_copies_constant_bounds_but_keeps_dependent_ones_live() {
    // Desktop 112919f. The first Slider writes the expression. On
    // replacement an unlabelled independent number is copied by value.
    let mut literal = Workbench::from_script("a=Slider(0,7.0,0.1)").unwrap();
    for _ in 0..3 {
        let data = literal.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&data).unwrap();
        assert!(xml.contains("max=\"7.0\""), "{xml}");
        literal.load_bytes(&data, "bounds.ggb").unwrap();
    }
    for (end, first, next) in [
        ("2+3", "2 + 3", "5"),
        ("720°", "720°", "12.566370614359172"),
        ("2*360°", "(2 * 360°)", "12.566370614359172"),
        ("4*pi", "(4 * pi)", "12.566370614359172"),
        ("π", "pi", "3.141592653589793"),
        ("sqrt(25)", "sqrt(25)", "5"),
        ("pi/2", "pi / 2", "1.5707963267948966"),
        ("n", "n", "n"),
        ("2*n", "(2 * n)", "(2 * n)"),
        ("360°+k", "360° + k", "360° + k"),
        ("k", "k", "k"),
        ("2*k", "(2 * k)", "(2 * k)"),
        ("max(1,n)", "Max[1, n]", "Max[1, n]"),
        ("n+1", "n + 1", "n + 1"),
        ("7.0", "7.0", "7"),
    ] {
        let mut wb = Workbench::from_script("n=2\nk=90°").unwrap();
        let slider = format!("a=Slider(0,{end},0.1,n/2)");
        for (i, expected) in [first, next, next, next].into_iter().enumerate() {
            match i {
                0 | 1 => wb.run_line(&slider).unwrap(),
                2 => {
                    let file = wb.export_ggb(None).unwrap();
                    wb.load_bytes(&file, "bounds.ggb").unwrap();
                }
                _ => {
                    wb.run_line("SetValue(n,5)").unwrap();
                    wb.run_line("SetValue(k,180°)").unwrap();
                }
            }
            let c = wb.construction();
            let id = c.id("a").unwrap();
            let high = c.numeric_value(end).unwrap();
            assert!(
                (c.slider_bounds(id)[1].unwrap() - high).abs() < 1e-9,
                "{end} at {i}"
            );
            let file = wb.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&file).unwrap();
            let el = xml
                .split_once(r#"label="a">"#)
                .unwrap()
                .1
                .split_once("</element>")
                .unwrap()
                .0;
            assert!(
                el.contains(&format!("max=\"{expected}\"")),
                "{end} at {i}: {el}"
            );
            assert!(el.contains("speed=\"n / 2\""), "{end} at {i}: {el}");
        }
    }
}

#[test]
fn slider_speed_fields_and_xml_keep_the_number_definition_through_playback() {
    // Desktop 112919f AnimationSpeedModel and getXMLAnimationTags.
    // The label in the field and the label on file can differ, even
    // for a unit speed written with a decimal point.
    use crate::properties::Field;
    for end in ["10", "720°"] {
        for (src, shown, xml_speed) in [
            ("1", "1", None),
            ("1.0", "1", Some("1.0")),
            ("1.00", "1", Some("1.00")),
            ("0", "0", Some("0")),
            ("1/2", "1 / 2", Some("1 / 2")),
            ("2*k", "2k", Some("(2 * k)")),
            ("-2*k", "-2 k", Some("(-2 * k)")),
            ("k/k", "k / k", Some("k / k")),
            ("k", "k", Some("k")),
            ("k*1°", "k°", Some("k°")),
            ("k^2", "k²", Some("k^(2)")),
            ("pi/2", "π / 2", Some("pi / 2")),
            ("1/0", "1 / 0", Some("1 / 0")),
            ("0/0", "0 / 0", Some("0 / 0")),
            ("?", "?", Some("NaN")),
        ] {
            let mut wb =
                Workbench::from_script(&format!("k=1\na=Slider(0,{end},{src},{src})")).unwrap();
            for action in [
                "",
                "SetValue(k,2)",
                "reload",
                "SetValue(k,3)",
                "StartAnimation(a,true)",
                "frame",
                "StartAnimation(a,false)",
                "reload",
            ] {
                match action {
                    "" => {}
                    "reload" => {
                        let data = wb.export_ggb(None).unwrap();
                        wb.load_bytes(&data, "speed.ggb").unwrap();
                    }
                    "frame" => {
                        wb.animate(10.);
                    }
                    line => {
                        wb.run_line(line).unwrap();
                    }
                }
                let c = wb.construction();
                let id = c.id("a").unwrap();
                let at = format!("{src} {end} {action}");
                let value = c.numeric_value(src).unwrap();
                let limited = if value.is_nan() {
                    0.
                } else {
                    value.clamp(-100., 100.)
                };
                assert!((c.slider_speed_value(id) - limited).abs() < 1e-9, "{at}");
                assert_eq!(wb.property_value(id, Field::AnimationSpeed), shown, "{at}");
                let data = wb.export_ggb(None).unwrap();
                let xml = geo_import::archive::extract_xml(&data).unwrap();
                let el = xml
                    .split_once(r#"label="a">"#)
                    .unwrap()
                    .1
                    .split_once("</element>")
                    .unwrap()
                    .0;
                let speed = el
                    .split_once("speed=\"")
                    .and_then(|(_, v)| v.split('"').next());
                assert_eq!(speed, xml_speed, "{at}");
            }
        }
    }
}

#[test]
fn an_edited_slider_speed_replaces_the_original_command_on_file() {
    use crate::properties::Field;
    for initial in ["2*k", "k", "4", "1.0", "1/0"] {
        for opened in [false, true] {
            let mut wb =
                Workbench::from_script(&format!("k=2\na=Slider(0,10,1,{initial})")).unwrap();
            let reopen = |wb: &mut Workbench| {
                let data = wb.export_ggb(None).unwrap();
                wb.load_bytes(&data, "edited.ggb").unwrap();
            };
            if opened {
                reopen(&mut wb);
            }
            for (action, speed, text, saved) in [
                ("3", 3., "3", Some("3")),
                ("SetValue(k,4)", 3., "3", Some("3")),
                ("StartAnimation(a,true)", 3., "3", Some("3")),
                ("StartAnimation(a,false)", 3., "3", Some("3")),
                ("2*k", 8., "2k", Some("(2 * k)")),
                ("SetValue(k,1)", 2., "2k", Some("(2 * k)")),
                ("1.00", 1., "1", Some("1.00")),
                ("reload", 1., "1", Some("1.00")),
                ("SetValue(k,5)", 1., "1", Some("1.00")),
                ("1", 1., "1", None),
                ("reload", 1., "1", None),
            ] {
                if action == "reload" {
                    reopen(&mut wb);
                } else if action.contains('(') {
                    wb.run_line(action).unwrap();
                } else {
                    wb.edit_property(&["a".to_owned()], Field::AnimationSpeed, action, None)
                        .unwrap();
                }
                let c = wb.construction();
                let id = c.id("a").unwrap();
                let at = format!("{initial} {opened} {action}");
                assert_eq!(c.slider_speed_value(id), speed, "{at}");
                assert_eq!(wb.property_value(id, Field::AnimationSpeed), text, "{at}");
                let data = wb.export_ggb(None).unwrap();
                let xml = geo_import::archive::extract_xml(&data).unwrap();
                let el = xml
                    .split_once(r#"label="a">"#)
                    .unwrap()
                    .1
                    .split_once("</element>")
                    .unwrap()
                    .0;
                let attr = el
                    .split_once("speed=\"")
                    .and_then(|(_, v)| v.split('"').next());
                assert_eq!(attr, saved, "{at}");
            }
        }
    }
}

#[test]
fn repeatedly_replacing_a_slider_reuses_its_private_speed_expression() {
    let mut wb = Workbench::from_script("b=1\na=Slider(0,5,1,b+1)").unwrap();
    wb.run_line("StartAnimation(a,true)").unwrap();
    wb.rename_object("b", "c").unwrap();
    wb.run_line("b=7").unwrap();
    wb.run_line("a=Slider(0,5,1,b+1)").unwrap();
    let a = wb.construction().id("a").unwrap();
    let len = wb.construction().len();
    assert_eq!(wb.construction().slider_speed_value(a), 8.);
    // Include a later object, a constant and a named input. Never
    // rewrite the named input or keep the previous expression live.
    for _ in 0..16 {
        for (src, want) in [
            ("a+1", 1.),
            ("a+2", 2.),
            ("1", 1.),
            ("3", 3.),
            ("b", 7.),
            ("b+1", 8.),
        ] {
            wb.run_line(&format!("a=Slider(0,5,1,{src})")).unwrap();
            let c = wb.construction();
            assert_eq!(c.slider_speed_value(a), want, "{src}");
            assert_eq!(c.slider_speed_source(a).as_deref(), Some(src));
            assert_eq!(c.numeric_value("b"), Some(7.));
            assert_eq!(c.len(), len, "{src}");
        }
    }
    assert!(wb.delete(a));
    assert!(wb.undo());
    let c = wb.construction();
    assert_eq!(c.slider_speed_value(c.id("a").unwrap()), 8.);
}

#[test]
fn a_slider_can_take_the_next_frames_speed_from_the_last_value() {
    // Desktop 112919f. Ten frames per second, with each change
    // followed by updateCascade, as in the animation manager.
    use crate::properties::Field;
    for (source, label, add, expected) in [
        ("a+1", "a + 1", 1., [5., 5., 6., 6., 7.]),
        ("d", "d", 1., [5., 5., 6., 6., 7.]),
        ("a", "a", 0., [4., 5., 5., 6., 6.]),
    ] {
        let mut wb = Workbench::from_script("v=3\na=Slider(0,10,1,v)").unwrap();
        for line in [
            "SetValue(a,2)",
            "d=a+1",
            "StartAnimation(a,true)",
            "StartAnimation(a,false)",
        ] {
            wb.run_line(line).unwrap();
        }
        wb.run_line(&format!("a=Slider(0,10,1,{source})")).unwrap();
        let check = |w: &Workbench, value: f64| {
            let c = w.construction();
            let id = c.id("a").unwrap();
            assert_eq!(c.value(id), Value::Number(value), "{source}");
            assert_eq!(c.slider_speed_value(id), value + add, "{source}");
            assert_eq!(
                w.property_value(id, Field::AnimationSpeed),
                label,
                "{source}"
            );
        };
        check(&wb, 2.);
        wb.run_line("SetValue(a,4)").unwrap();
        wb.run_line("StartAnimation(a,true)").unwrap();
        for value in expected {
            wb.animate(10.);
            check(&wb, value);
        }
        wb.run_line("StartAnimation(a,false)").unwrap();
        let data = wb.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&data).unwrap();
        assert!(xml.contains(&format!("speed=\"{label}\"")));
        wb.load_bytes(&data, "self.ggb").unwrap();
        check(&wb, expected[4]);
        wb.run_line("SetValue(a,3)").unwrap();
        wb.run_line("StartAnimation(a,true)").unwrap();
        for value in [3., 4.] {
            wb.animate(10.);
            check(&wb, value);
        }
    }
}

#[test]
fn replacing_an_undefined_speed_reads_the_next_speed_until_it_changes_again() {
    // Desktop 112919f. A stopped playback can contain NaN. Restoring
    // an unrelated property must not reinstall that old playback speed.
    let mut wb = Workbench::from_script("k=2\nn=5\nw=3\nv=2\nu=?\na=Slider(0,10,k,u)").unwrap();
    let data = wb.export_ggb(None).unwrap();
    wb.load_bytes(&data, "speed.ggb").unwrap();
    for line in [
        "a=Slider(0,n+1,1)",
        "SetValue(n,8)",
        "StartAnimation(a,true)",
        "SetValue(v,5)",
    ] {
        wb.run_line(line).unwrap();
    }
    wb.animate(10.);
    wb.run_line("StartAnimation(a,false)").unwrap();
    for (line, speed, source) in [
        ("a=Slider(0,n,1,w)", 3., "w"),
        ("a=Slider(0,n,1,v)", 5., "v"),
        ("StartAnimation(a,true)", 5., "v"),
        ("SetValue(v,3)", 3., "v"),
        ("StartAnimation(a,false)", 3., "v"),
    ] {
        wb.run_line(line).unwrap();
        let c = wb.construction();
        let id = c.id("a").unwrap();
        assert_eq!(c.animation_speed(id), Some(speed), "{line}");
        assert_eq!(
            c.animation_speed_source(id).as_deref(),
            Some(source),
            "{line}"
        );
    }
}

#[test]
fn a_new_speed_expression_survives_starting_an_existing_slider_again() {
    // The animation last read a speed of 6 when k was 3. Starting
    // playback after k has changed takes the current speed of 8.
    let mut wb = Workbench::from_script("k=0.25\na=Slider(0,10,k)").unwrap();
    for line in [
        "SetValue(a,1)",
        "StartAnimation(a,true)",
        "StartAnimation(a,false)",
    ] {
        wb.run_line(line).unwrap();
    }
    let bytes = wb.export_ggb(None).unwrap();
    wb.load_bytes(&bytes, "speed.ggb").unwrap();
    for line in [
        "SetValue(k,3)",
        "a=Slider(0,10,k,2*k)",
        "SetValue(k,4)",
        "StartAnimation(a,true)",
    ] {
        wb.run_line(line).unwrap();
    }
    let id = wb.construction().id("a").unwrap();
    assert_eq!(wb.construction().animation_speed(id), Some(8.));
    wb.animate(10.);
    assert_eq!(wb.construction().value(id), Value::Number(3.));
    wb.run_line("SetValue(k,5)").unwrap();
    assert_eq!(wb.construction().animation_speed(id), Some(10.));
    let bytes = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains("speed=\"(2 * k)\""));
}

#[test]
fn copying_a_step_at_a_pole_preserves_the_original_automatic_flag() {
    use crate::properties::Field;
    for end in ["10", "720°"] {
        for (src, want, text) in [("1/k", f64::INFINITY, "Infinity"), ("k/k", f64::NAN, "NaN")] {
            let mut wb =
                Workbench::from_script(&format!("k=0.5\na=Slider(0,{end},{src})")).unwrap();
            wb.run_line("SetValue(a,1)").unwrap();
            wb.run_line("SetValue(k,0)").unwrap();
            wb.run_line(&format!("a = Slider(0,{end})")).unwrap();
            wb.run_line("SetValue(k,2)").unwrap();
            let id = wb.construction().id("a").unwrap();
            let value = wb
                .construction()
                .fixed_slider_step(id)
                .expect("fixed before the pole");
            assert!(
                value == want || value.is_nan() && want.is_nan(),
                "{src} {end} {value}"
            );
            let label = if want.is_nan() {
                ""
            } else if end == "10" {
                "∞"
            } else {
                "∞°"
            };
            assert_eq!(wb.property_value(id, Field::SliderStep), label);
            let bytes = wb.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&bytes).unwrap();
            assert!(xml.contains(&format!("step=\"{text}\"")));
            wb.run_line("StartAnimation(a,true)").unwrap();
            wb.animate(10.);
            assert!(!wb.construction().value(id).is_defined());
        }
    }
}

#[test]
fn a_saved_slider_step_expression_follows_its_number_after_reopening() {
    let xml = r#"<geogebra><kernel><startAnimation val="true"/></kernel><construction>
        <element type="numeric" label="b"><value val="2"/></element>
        <element type="numeric" label="a"><value val="0"/>
          <slider min="0" max="1" width="200" x="40" y="40" horizontal="true"/>
          <animation step="b / 100" speed="1" type="1" playing="true"/>
        </element></construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "step.ggb").unwrap();
    let b = wb.construction().id("b").unwrap();
    assert!(wb.set_number(b, 8.0));
    let archive = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&archive).unwrap();
    assert!(xml.contains(r#"step="b / 100""#));
    let mut reopened = Workbench::default();
    reopened.load_bytes(&archive, "step.ggb").unwrap();
    for (index, mut book) in [wb, reopened].into_iter().enumerate() {
        assert!(book.is_animating());
        let c = book.construction();
        let a = c.id("a").unwrap();
        assert_eq!(c.numeric_value("b / 100"), Some(0.08), "book {index}");
        assert_eq!(
            c.slider_animation_options(a)[0],
            Some("b / 100"),
            "book {index}"
        );
        assert!(!c.animation(a).unwrap().auto_step, "book {index}");
        for _ in 0..30 {
            book.animate(30.0);
        }
        let c = book.construction();
        assert_eq!(c.value(a), Value::Number(0.08), "book {index}");
    }
}

/// A file GeoGebra writes for a playing point on a path, a slider whose
/// speed is an expression and a random slider: all three play again on
/// load, and the export keeps what the file said.
#[test]
fn a_saved_animation_restarts_on_load_and_is_saved_again() {
    let xml = "<geogebra><kernel><startAnimation val=\"true\"/></kernel><construction>\
         <element type=\"numeric\" label=\"b\"><value val=\"2\"/></element>\
         <element type=\"numeric\" label=\"a\"><value val=\"3\" random=\"true\"/>\
         <slider min=\"0\" max=\"10\" width=\"200\" x=\"40\" y=\"40\" horizontal=\"true\"/>\
         <animation step=\"1\" speed=\"b + 1\" type=\"1\" playing=\"true\"/></element>\
         <element type=\"point\" label=\"M\"><coords x=\"1\" y=\"0\" z=\"1\"/></element>\
         <element type=\"point\" label=\"A\"><coords x=\"2\" y=\"0\" z=\"1\"/></element>\
         <command name=\"Circle\"><input a0=\"M\" a1=\"A\"/><output a0=\"c\"/></command>\
         <command name=\"Point\"><input a0=\"c\"/><output a0=\"P\"/></command>\
         <element type=\"point\" label=\"P\"><coords x=\"0\" y=\"0\" z=\"1\"/>\
         <animation step=\"1\" type=\"0\" playing=\"true\"/></element>\
         </construction></geogebra>";
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "animation.ggb").unwrap();
    {
        let c = wb.construction();
        let [a, p] = ["a", "P"].map(|label| c.id(label).unwrap());
        assert!(wb.is_animating());
        assert!(c.is_random_slider(a));
        // the speed expression is read: b + 1
        assert_eq!(c.animation_speed(a), Some(3.0));
        assert!(c.animation(p).unwrap().playing);
        assert_eq!(c.animation(p).unwrap().mode.code(), 0);
        // every animated object has a speed object or none: no button
        assert!(wb.has_animation());
    }
    for _ in 0..75 {
        wb.animate(30.0);
    }
    let c = wb.construction();
    let p = c.id("P").unwrap();
    // The point starts at (0, 0), where the path parameter is 1: the
    // oscillating point turns there at once and went back for 74 frames.
    let angle = (2.0 * (1.0 - 74.0 / 300.0) - 1.0) * std::f64::consts::PI;
    match c.value(p) {
        Value::Point { x, y } => {
            assert!((x - (1.0 + angle.cos())).abs() < 1e-9 && (y - angle.sin()).abs() < 1e-9);
        }
        v => panic!("{v:?}"),
    }
    let bytes = wb.export_ggb(None).unwrap();
    let saved = geo_import::archive::extract_xml(&bytes).unwrap();
    let saved: &str = &saved;
    assert!(saved.contains("<startAnimation val=\"true\"/>"), "{saved}");
    assert!(saved.contains("random=\"true\""), "{saved}");
    assert!(saved.contains("speed=\"b + 1\""), "{saved}");
    assert!(saved.contains("type=\"0\" playing=\"true\""), "{saved}");
    // The journal keeps the speed expression and the random flag (the
    // labels and the expression in their encoded form: `_61` is `a`).
    let text = wb.snapshot_text();
    assert!(text.contains("$sliderRandom(_61, true)"), "{text}");
    assert!(
        text.contains("$sliderAnimation(_61, 1.0, 1.0, 1, true, _62202b2031)"),
        "{text}"
    );
    assert!(
        text.contains("$sliderAnimation(_50, 1.0, 1.0, 0, true)"),
        "{text}"
    );
}

fn file(extra: &str) -> Workbench {
    let xml = format!(
        "<geogebra><kernel><startAnimation val=\"true\"/></kernel><construction>\
         <element type=\"numeric\" label=\"b\"><value val=\"2\"/></element>\
         <element type=\"numeric\" label=\"a\"><value val=\"3\"/>\
         <slider min=\"0\" max=\"10\" width=\"200\" x=\"40\" y=\"40\" horizontal=\"true\"/>\
         <animation step=\"1\" speed=\"b + 1\" type=\"1\" playing=\"true\"/></element>\
         <element type=\"point\" label=\"M\"><coords x=\"1\" y=\"0\" z=\"1\"/></element>\
         <element type=\"point\" label=\"A\"><coords x=\"2\" y=\"0\" z=\"1\"/></element>\
         <command name=\"Circle\"><input a0=\"M\" a1=\"A\"/><output a0=\"c\"/></command>\
         <command name=\"Point\"><input a0=\"c\"/><output a0=\"P\"/></command>\
         <element type=\"point\" label=\"P\"><coords x=\"0\" y=\"0\" z=\"1\"/>\
         <animation step=\"1\" {extra} type=\"1\" playing=\"true\"/></element>\
         </construction></geogebra>"
    );
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "animation.ggb").unwrap();
    wb
}

fn at(wb: &Workbench, label: &str) -> (f64, f64) {
    let c = wb.construction();
    match c.value(c.id(label).unwrap()) {
        Value::Point { x, y } => (x, y),
        v => panic!("{v:?}"),
    }
}

/// A drag of a point that animates is in the journal: undo takes it back.
#[test]
fn undo_takes_back_the_drag_of_an_animated_point() {
    let mut wb = file("");
    for _ in 0..30 {
        wb.animate(30.0);
    }
    let id = wb.construction().id("P").unwrap();
    wb.set_animation_running(false);
    wb.move_point(id, 1.0, 1.0);
    let dragged = at(&wb, "P");
    assert!((dragged.1 - 1.0).abs() < 1e-9, "{dragged:?}");
    assert!(wb.undo());
    let undone = at(&wb, "P");
    assert!((undone.1 - 1.0).abs() > 1e-3, "{undone:?}");
    assert!(wb.redo());
    let redone = at(&wb, "P");
    assert!((redone.1 - 1.0).abs() < 1e-9, "{redone:?}");
}

/// The object a speed is read from keeps its meaning after a rebuild; one
/// that is deleted leaves a constant speed.
#[test]
fn a_speed_object_survives_rebuilds_and_its_deletion() {
    let mut wb = file("");
    let speed = |wb: &Workbench| {
        let c = wb.construction();
        let a = c.id("a").unwrap();
        (c.animation_speed(a), c.animation_speed_source(a))
    };
    let read = |value: f64| (Some(value), Some("b + 1".to_owned()));
    assert_eq!(speed(&wb), read(3.0));
    wb.run_line("Q = (5, 5)").unwrap();
    assert!(wb.undo());
    assert_eq!(speed(&wb), read(3.0));
    // the numbering of the objects changes
    let m = wb.construction().id("M").unwrap();
    assert!(wb.delete(m));
    assert_eq!(speed(&wb), read(3.0));
    assert!(wb.undo());
    let b = wb.construction().id("b").unwrap();
    assert!(wb.set_number(b, 4.0));
    assert_eq!(speed(&wb), read(5.0));
    assert!(wb.delete(b));
    assert_eq!(speed(&wb).1, None);
    assert!(wb.is_animating());
    assert!(wb.animate(30.0) || wb.animate(30.0));
    wb.run_line("Q = (5, 5)").unwrap();
    assert!(wb.undo());
    assert!(wb.is_animating());
    assert!(wb.undo());
    assert_eq!(speed(&wb), read(5.0));
}

/// A speed that is no number object plays at the default, with a note.
#[test]
fn a_refused_speed_plays_at_the_default() {
    let wb = file("speed=\"nothing(here\"");
    let c = wb.construction();
    let p = c.id("P").unwrap();
    assert_eq!(c.animation_speed(p), Some(1.0));
    assert!(wb.is_animating());
}

/// A constant speed of a point is saved.
#[test]
fn the_speed_of_an_animated_point_is_saved() {
    let wb = file("speed=\"2\"");
    let bytes = wb.export_ggb(None).unwrap();
    let saved = geo_import::archive::extract_xml(&bytes).unwrap();
    let saved: &str = &saved;
    assert!(
        saved.contains("<animation step=\"1\" speed=\"2\" type=\"1\" playing=\"true\"/>"),
        "{saved}"
    );
}

/// GeoGebra keeps a slider and a point where they stopped when another object
/// gets a new name or a step is undone.
#[test]
fn a_stopped_animation_stays_where_it_stopped() {
    for label in ["k", "P"] {
        let shown = |wb: &Workbench| {
            let c = wb.construction();
            c.value(c.id(label).unwrap())
        };
        let mut wb = Workbench::default();
        for line in [
            "A = (0, 0)",
            "k = Slider(0, 5, 0.1)",
            "c = Circle((0, 0), 2)",
            "P = Point(c)",
        ] {
            wb.run_line(line).unwrap();
        }
        let typed = shown(&wb);
        let play = |wb: &mut Workbench, raw| {
            wb.edit_property(&[label.to_owned()], Field::Animating, raw, None)
                .unwrap();
        };
        play(&mut wb, "true");
        wb.set_animation_running(true);
        for _ in 0..60 {
            wb.animate(30.0);
        }
        play(&mut wb, "false");
        let stopped = shown(&wb);
        assert_ne!(stopped, typed, "{label}");

        wb.rename_object("A", "B").unwrap();
        assert_eq!(shown(&wb), stopped, "{label} rename");
        assert!(wb.undo());
        assert_eq!(shown(&wb), stopped, "{label} undone rename");
        assert!(wb.redo());
        assert_eq!(shown(&wb), stopped, "{label} redone rename");
        wb.run_line("Z = (1, 1)").unwrap();
        assert!(wb.undo());
        assert_eq!(shown(&wb), stopped, "{label} undone object");

        // a value given by hand wins
        let line = if label == "k" {
            "SetValue(k, 2)"
        } else {
            "SetValue(P, (0, 2))"
        };
        wb.set_scripts_allowed(true);
        wb.run_command(line).unwrap();
        let set = shown(&wb);
        assert_ne!(set, stopped, "{label}");
        wb.rename_object("B", "A").unwrap();
        assert_eq!(shown(&wb), set, "{label} rename after a new value");
    }
}

/// An undo step has the value where an animation stopped, as the file that the
/// reference reads then: a later value set by hand, a deletion and the stop
/// itself go back to it, and a new name keeps it.
#[test]
fn a_step_has_the_value_where_an_animation_stopped() {
    for (label, line) in [("k", "SetValue(k, 4)"), ("P", "SetValue(P, (0, 2))")] {
        let shown = |wb: &Workbench, label: &str| {
            let c = wb.construction();
            c.id(label).map(|id| c.value(id))
        };
        let mut wb = Workbench::default();
        for line in [
            "k = Slider(0, 5, 0.1)",
            "c = Circle((0, 0), 2)",
            "P = Point(c)",
        ] {
            wb.run_line(line).unwrap();
        }
        let typed = shown(&wb, label);
        let play = |wb: &mut Workbench, raw| {
            wb.edit_property(&[label.to_owned()], Field::Animating, raw, None)
                .unwrap();
        };
        play(&mut wb, "true");
        wb.set_animation_running(true);
        for _ in 0..60 {
            wb.animate(30.0);
        }
        play(&mut wb, "false");
        let stopped = shown(&wb, label);
        assert_ne!(stopped, typed, "{label}");

        assert!(wb.undo());
        assert!(wb.redo());
        assert_eq!(shown(&wb, label), stopped, "{label} redone stop");

        wb.set_scripts_allowed(true);
        wb.run_command(line).unwrap();
        let set = shown(&wb, label);
        assert_ne!(set, stopped, "{label}");
        for _ in 0..2 {
            assert!(wb.undo());
            assert_eq!(shown(&wb, label), stopped, "{label} undone value");
            assert!(wb.redo());
            assert_eq!(shown(&wb, label), set, "{label} redone value");
        }
        assert!(wb.undo());

        assert!(wb.delete(wb.construction().id(label).unwrap()));
        assert_eq!(shown(&wb, label), None, "{label}");
        assert!(wb.undo());
        assert_eq!(shown(&wb, label), stopped, "{label} undone deletion");

        wb.rename_object(label, "Q").unwrap();
        assert_eq!(shown(&wb, "Q"), stopped, "{label} new name");
        assert!(wb.undo());
        assert_eq!(shown(&wb, label), stopped, "{label} old name");
        wb.run_line("Z = (1, 1)").unwrap();
        assert_eq!(shown(&wb, label), stopped, "{label} after them all");
    }
}

/// The end of a slider need not be a multiple of its step: the last step goes
/// beyond it and `GeoNumeric.setValue` keeps the value in the interval.
#[test]
fn a_slider_stopped_at_its_end_stays_there() {
    let mut wb = Workbench::default();
    wb.run_line("A = (0, 0)").unwrap();
    wb.run_line("k = Slider(0, 1, 0.4)").unwrap();
    let k = ["k".to_owned()];
    let shown = |wb: &Workbench| {
        let c = wb.construction();
        c.value(c.id("k").unwrap())
    };
    let end = geo_kernel::Value::Number(1.0);
    wb.edit_property(&k, Field::Animating, "true", None)
        .unwrap();
    wb.set_animation_running(true);
    let frames = (0..600).take_while(|_| {
        wb.animate(30.0);
        shown(&wb) != end
    });
    assert!(frames.count() < 600);
    wb.edit_property(&k, Field::Animating, "false", None)
        .unwrap();
    wb.rename_object("A", "B").unwrap();
    assert_eq!(shown(&wb), end);
}

/// A move by hand is not the place that the last frame gave, also when it goes
/// back to that place.
#[test]
fn a_point_moved_by_hand_goes_back_on_undo() {
    let mut wb = Workbench::default();
    for line in ["s = Segment((0, 0), (4, 0))", "P = Point(s)"] {
        wb.run_line(line).unwrap();
    }
    wb.set_scripts_allowed(true);
    let edit = |wb: &mut Workbench, field, raw: &str| {
        wb.edit_property(&["P".to_owned()], field, raw, None)
            .unwrap();
    };
    let once = geo_kernel::kernel::animation::AnimationMode::IncreasingOnce;
    let once = once.code().to_string();
    edit(&mut wb, Field::AnimationMode, &once);
    edit(&mut wb, Field::Animating, "true");
    wb.set_animation_running(true);
    for _ in 0..900 {
        wb.animate(30.0);
    }
    assert_eq!(at(&wb, "P"), (4.0, 0.0));
    edit(&mut wb, Field::AnimationSpeed, "2");
    wb.run_command("SetValue(P, (2, 0))").unwrap();
    wb.run_command("SetValue(P, (4, 0))").unwrap();
    assert!(wb.undo());
    assert_eq!(at(&wb, "P"), (2.0, 0.0));
}
