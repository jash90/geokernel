//! Desktop reuses existing numbers and angles in CmdSlider and processReplace.
use geo_app_core::view::Camera;
use geo_app_core::workbench::Workbench;
use geo_kernel::{Kind, Value};

fn document(lines: &[&str]) -> Workbench {
    let mut w = Workbench::default();
    for line in lines {
        w.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    w
}

fn reopened(w: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    again
        .load_bytes(&w.export_ggb(None).unwrap(), "slider.ggb")
        .unwrap();
    again
}

fn values(w: &Workbench, a: f64, d: f64) {
    let c = w.construction();
    for (name, value) in [("a", a), ("d", d)] {
        assert_eq!(c.value(c.id(name).unwrap()), Value::Number(value), "{name}");
    }
}

#[test]
fn a_slider_of_the_other_kind_only_assigns_its_starting_value() {
    for (start, line, kind, value) in [
        ("a = 1", "a = Slider(0°,90°)", Kind::Number, 0.),
        ("a = 45°", "a = Slider(9,12,0.2)", Kind::Angle, 9.),
    ] {
        let mut w = document(&[start, "d = 2 a", "k = 2", line]);
        for w in [&w, &reopened(&w)] {
            let c = w.construction();
            let id = c.id("a").unwrap();
            assert_eq!(c.kind(id), kind);
            assert!(!c.has_slider_track(id));
            assert!(!w.is_visible(id));
            values(w, value, 2. * value);
        }
        w.run_line("u = 1").unwrap();
        assert!(w.undo());
        values(&w, value, 2. * value);
    }
}

#[test]
fn a_slider_of_the_other_kind_keeps_the_old_interval_and_step() {
    let mut w = document(&[
        "k = 2",
        "a = Slider(0,k,0.2)",
        "d = 2 a",
        "n = 180°",
        "a = Slider(n,540°,1°,3)",
    ]);
    for w in [&w, &reopened(&w)] {
        let c = w.construction();
        let id = c.id("a").unwrap();
        assert_eq!(c.kind(id), Kind::Number);
        assert!(w.is_visible(id));
        assert_eq!(c.slider_bounds(id), [Some(0.), Some(2.)]);
        assert_eq!(c.slider_step_value(id), 0.2);
        assert_eq!(c.slider_speed_value(id), 1.);
        values(w, 2., 4.);
    }
    w.run_line("SetValue(n,30°)").unwrap();
    values(&w, 2., 4.);
    w.run_line("SetValue(k,1)").unwrap();
    values(&w, 1., 2.);
}

#[test]
fn a_slider_applied_to_a_formula_clamps_it_until_reload() {
    let mut w = document(&["k = 2", "a = 2 k", "d = 2 a", "a = Slider(0,5,0.1)"]);
    values(&w, 4., 8.);
    let c = w.construction();
    assert!(!c.is_free_scalar(c.id("a").unwrap()));
    w.run_line("SetValue(k,4)").unwrap();
    values(&w, 5., 10.);
    w.run_line("SetValue(a,1)").unwrap();
    values(&w, 5., 10.);
    values(&reopened(&w), 8., 16.);
    w.run_line("u = 1").unwrap();
    assert!(w.undo());
    values(&w, 8., 16.);
}
#[test]
fn the_two_input_paths_expose_different_exact_values() {
    let mut w = document(&["k=2", "a=Slider(0,k,0.1)", "d=2a", "a=9"]);
    values(&w, 2., 18.);
    values(&reopened(&w), 2., 4.);
    w.run_line("u=1").unwrap();
    assert!(w.undo());
    values(&w, 2., 4.);
    w.run_line("a=9").unwrap();
    values(&w, 2., 18.);
    w.run_line("SetValue(a,9)").unwrap();
    values(&w, 2., 4.);
}

#[test]
fn a_new_endpoint_limits_the_current_value_without_recomputing_the_formula() {
    let mut w = document(&["k=2", "b=4", "a=2b", "d=2a", "a=Slider(0,k,0.2,2)"]);
    values(&w, 2., 4.);
    w.run_line("k=1").unwrap();
    values(&w, 1., 2.);
    w.run_line("k=5").unwrap();
    values(&w, 1., 2.);
    w.run_line("b=4").unwrap();
    values(&w, 5., 16.);
    w.run_line("b=1.65").unwrap();
    values(&w, 3.3, 6.6);
}

#[test]
fn typing_a_constant_over_an_angle_slider_extends_it_in_half_turns() {
    for (line, lo, hi) in [
        ("a=7°", 0., std::f64::consts::PI),
        ("a=-9°", -std::f64::consts::PI, 2.0_f64.to_radians()),
        ("a=180°", 0., std::f64::consts::PI),
    ] {
        let w = document(&["a=Slider(0°,2°,1°)", line]);
        for w in [&w, &reopened(&w)] {
            let c = w.construction();
            let id = c.id("a").unwrap();
            assert_eq!(c.kind(id), Kind::Angle);
            assert_eq!(c.slider_bounds(id), [Some(lo), Some(hi)]);
        }
    }
}

#[test]
fn replacing_a_live_end_releases_only_the_old_end() {
    let mut w = document(&[
        "k=2",
        "m=5",
        "b=4",
        "a=2b",
        "d=2a",
        "a=Slider(0,k,0.2)",
        "a=Slider(0,m,0.2)",
    ]);
    for (line, a) in [("b=2", 4.), ("k=1", 4.), ("m=3", 3.)] {
        w.run_line(line).unwrap();
        values(&w, a, 2. * a);
    }
    // A stale k -> a edge would make this circular.
    for line in ["m=5", "k=a+1", "b=1"] {
        w.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    values(&w, 2., 4.);
    let c = w.construction();
    assert_eq!(c.value(c.id("k").unwrap()), Value::Number(3.));

    // The old end is also a formula input: that edge must survive.
    let mut w = document(&[
        "k=1",
        "m=9",
        "a=2k",
        "d=2a",
        "a=Slider(0,k,0.2)",
        "a=Slider(0,m,0.2)",
    ]);
    w.run_line("k=3").unwrap();
    values(&w, 6., 12.);
}

#[test]
fn a_rejected_slider_of_the_other_kind_leaves_no_trace() {
    let mut w = document(&["n=30°", "A=(1,2)", "a=1", "d=2a", "v=1"]);
    assert!(w.run_line("a=Slider(n+1°,A)").is_err());
    let c = w.construction();
    let id = c.id("a").unwrap();
    assert_eq!(c.kind(id), Kind::Number);
    assert!(c.is_free_scalar(id) && !c.has_slider_track(id));

    w.run_line("u=5").unwrap();
    w.run_line("n=60°").unwrap();
    let c = w.construction();
    assert_eq!(c.value(c.id("u").unwrap()), Value::Number(5.));
    values(&w, 1., 2.);

    // Undo n, u and v. The rejected line added no step.
    for _ in 0..3 {
        assert!(w.undo());
    }
    assert!(w.construction().id("v").is_none());
    values(&w, 1., 2.);
}

#[test]
fn reload_and_undo_agree_on_a_typed_definition() {
    for (line, a) in [("a=9", 2.), ("a=9/2", 2.), ("a=3/2", 1.5)] {
        let mut w = document(&["k=2", "a=Slider(0,k,0.5)", "d=2a", line]);
        let mut again = reopened(&w);
        w.run_line("u=1").unwrap();
        assert!(w.undo());
        for w in [&mut w, &mut again] {
            values(w, a, 2. * a);
            values(&reopened(w), a, 2. * a);
            w.run_line("k=1").unwrap();
            values(&reopened(w), 1., 2.);
        }
    }
}

fn a_element(w: &Workbench) -> String {
    let file = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&file).unwrap();
    xml.split_once(r#"label="a">"#)
        .unwrap()
        .1
        .split_once("</element>")
        .unwrap()
        .0
        .to_owned()
}

#[test]
fn the_next_read_of_an_unbounded_formula_loses_its_show_flag() {
    for (definition, command) in [
        ("a=2b", "a=Slider(0,k,0.2,2)"),
        ("a=2n", "a=Slider(0°,k,5°,3)"),
    ] {
        let w = document(&["k=2", "b=4", "n=90°", definition, "d=2a", command]);
        let id = w.construction().id("a").unwrap();
        assert!(w.is_euclidian_visible(id));
        let element = a_element(&w);
        assert!(element.contains(r#"<show object="true""#));
        assert!(!element.contains("<slider ") && !element.contains("<animation "));
        let mut read = reopened(&w);
        let id = read.construction().id("a").unwrap();
        assert!(read.show_flag(id));
        assert!(!read.is_euclidian_visible(id));
        assert!(!a_element(&read).contains("<show "));
        let twice = reopened(&read);
        assert!(!twice.show_flag(twice.construction().id("a").unwrap()));
        read.run_line("u=1").unwrap();
        assert!(read.undo());
        assert!(!read.show_flag(read.construction().id("a").unwrap()));
    }
}

#[test]
fn a_formula_of_the_other_class_passes_its_style_to_the_new_slider() {
    for (definition, command, kind, speed) in [
        ("a=2b", "a=Slider(0°,k,5°,3)", Kind::Angle, 3.),
        ("a=2n", "a=Slider(0,k,0.2,2)", Kind::Number, 2.),
        ("a=Distance(A,B)", "a=Slider(0°,k,5°,3)", Kind::Angle, 3.),
    ] {
        let mut w = document(&[
            "k=2", "b=4", "n=90°", "A=(9,0)", "B=(0,0)", definition, "d=2a", command,
        ]);
        for round in [&w, &reopened(&w)] {
            values(round, 0., 0.);
            let c = round.construction();
            let id = c.id("a").unwrap();
            assert!(c.is_free_scalar(id));
            assert_eq!(c.kind(id), kind);
            assert_eq!(c.kind(c.id("d").unwrap()), kind);
            assert!(!round.is_visible(id));
            assert_eq!(c.slider_interval(id), Some((0., 2.)));
            assert_eq!(c.slider_step_value(id), 1_f64.to_radians());
            assert_eq!(c.slider_speed_value(id), speed);
        }
        w.run_line("k=4").unwrap();
        assert_eq!(
            w.construction()
                .slider_interval(w.construction().id("a").unwrap()),
            Some((0., 4.))
        );
    }
}

#[test]
fn a_constant_replacing_a_shown_formula_takes_the_default_interval() {
    for has_reader in [true, false] {
        let mut w = document(&["k=2", "b=4", "a=2b"]);
        if has_reader {
            w.run_line("d=2a").unwrap();
        }
        w.run_line("a=Slider(0,k,0.2,2)").unwrap();
        w.run_line("a=9").unwrap();
        let c = w.construction();
        let id = c.id("a").unwrap();
        assert_eq!(c.slider_interval(id), Some((-5., 10.)));
        assert_eq!(c.slider_speed_value(id), 1.);
        assert_eq!(c.fixed_slider_step(id), (!has_reader).then_some(0.2));
        if !has_reader {
            w.run_line("d=2a").unwrap();
        }
        values(&w, 9., 18.);
        values(&reopened(&w), 9., 18.);
    }
}

#[test]
fn a_deleted_end_loses_its_undefined_value_when_the_slider_is_shown_again() {
    for (line, min, max) in [
        ("a=Slider(0,k,0.1)", -10., 5.),
        ("a=Slider(0°,k,5°)", -3. * std::f64::consts::PI, 5.),
        ("a=Slider(5,k,0.1)", -10., 9.),
    ] {
        let mut w = document(&["k=2", line, "k=?", "Delete(k)", "a=9", "a=-9"]);
        let xml = a_element(&w);
        if max == 5. {
            assert!(
                !xml.contains("max=") && !xml.contains("<animation "),
                "{xml}"
            );
        } else {
            assert!(xml.contains(r#"max="9""#), "{xml}");
        }
        let read = reopened(&w);
        w.run_line("u=1").unwrap();
        assert!(w.undo());
        for round in [&read, &w] {
            let c = round.construction();
            let id = c.id("a").unwrap();
            assert_eq!(c.kind(id), Kind::Number);
            assert_eq!(c.value(id), Value::Number(-9.));
            assert_eq!(c.slider_interval(id), Some((min, max)));
            assert_eq!(c.slider_step_value(id), 0.1);
        }
    }
}

#[test]
fn the_assigned_constant_survives_the_removal_of_a_reversed_endpoint() {
    let mut w = document(&[
        "k=2",
        "a=Slider(0°,k)",
        "SetValue(a,1)",
        "k=-1",
        "a=3",
        "Delete(k)",
    ]);
    let c = w.construction();
    let id = c.id("a").unwrap();
    assert_eq!(c.kind(id), Kind::Angle);
    assert_eq!(c.value(id), Value::Number(-1.));
    assert_eq!(c.typed_slider_source(id), Some("3"));
    assert!(!a_element(&w).contains("<animation "));
    let read = reopened(&w);
    assert!(w.undo());
    assert!(w.redo());
    for round in [&read, &w] {
        let c = round.construction();
        let id = c.id("a").unwrap();
        assert_eq!(c.kind(id), Kind::Number);
        assert_eq!(c.value(id), Value::Undefined);
        assert_eq!(c.slider_step_value(id), 1.);
    }
}

#[test]
fn an_infinite_limit_is_inactive_but_the_automatic_increment_can_read_it() {
    let w = document(&["a=Slider(0,10)", "a=infinity"]);
    for round in [&w, &reopened(&w)] {
        let c = round.construction();
        let id = c.id("a").unwrap();
        assert_eq!(c.slider_bounds(id), [Some(0.), None]);
        assert_eq!(c.slider_bound_values(id), [Some(0.), Some(f64::INFINITY)]);
        assert_eq!(c.slider_step_value(id), f64::INFINITY);
        assert!(!a_element(round).contains("max="));
    }
}

#[test]
fn an_endpoint_created_after_the_algorithm_resolves_against_the_current_value() {
    // When k moves, 2k runs first with the old interval. The later
    // endpoint clamps this intermediate value and not a fresh 2k.
    for (line, intervals) in [
        (
            "a=Slider(0,m,0.2)",
            [(5., 3., 0., 6.), (1., 2., 0., 2.), (4., 2., 0., 5.)],
        ),
        (
            "a=Slider(0,k+1,0.2)",
            [(5., 3., 0., 6.), (1., 2., 0., 2.), (4., 2., 0., 5.)],
        ),
        (
            "a=Slider(k-1,k+1,0.2)",
            [(5., 4., 4., 6.), (1., 2., 0., 2.), (4., 3., 3., 5.)],
        ),
    ] {
        let mut w = document(&["k=2", "a=2k", "d=2a", "m=k+1", line]);
        values(&w, 3., 6.);
        for (next, expected, lo, hi) in intervals {
            w.run_line(&format!("SetValue(k,{next})")).unwrap();
            values(&w, expected, 2. * expected);
            let c = w.construction();
            assert_eq!(c.slider_interval(c.id("a").unwrap()), Some((lo, hi)));
        }
        values(&reopened(&w), 8., 16.);
    }
}

#[test]
fn the_formula_can_still_hear_a_late_endpoint_after_it_becomes_free() {
    let mut w = document(&[
        "k=2",
        "a=2k",
        "d=2a",
        "m=k+1",
        "a=Slider(0,m,0.2)",
        "SetValue(k,5)",
    ]);
    values(&w, 3., 6.);
    w.run_line("m=1").unwrap();
    values(&w, 1., 2.);
    w.run_line("SetValue(m,2)").unwrap();
    values(&w, 1., 2.);
    w.run_line("SetValue(k,1)").unwrap();
    values(&w, 2., 4.);
}

#[test]
fn the_same_endpoint_expression_does_not_accumulate_private_objects() {
    for command in [
        "a=Slider(0,k+1,0.2)",
        "a=Slider(0°,k+1,0.2)",
        "a=Slider(0,Distance(A,B),0.2)",
    ] {
        let mut w = document(&["k=2", "A=(0,0)", "B=(1,3)", "a=2k", command]);
        let before = w.construction().len();
        for _ in 0..100 {
            w.run_line(command).unwrap();
        }
        assert_eq!(w.construction().len(), before, "{command}");
        assert!(w.undo());
        assert!(w.redo());
    }
}

#[test]
fn a_new_anonymous_endpoint_notifies_the_original_formula_in_order() {
    let mut w = document(&[
        "k=2",
        "a=2k",
        "a=Slider(0,k+1,0.2)",
        "a=Slider(0,k+2,0.5)",
        "SetValue(k,9)",
    ]);
    let c = w.construction();
    let a = c.id("a").unwrap();
    assert_eq!(c.value(a), Value::Number(4.));
    assert_eq!(c.slider_interval(a), Some((0., 11.)));
    for (undo, expected) in [(true, 4.), (false, 18.)] {
        assert!(if undo { w.undo() } else { w.redo() });
        let c = w.construction();
        let a = c.id("a").unwrap();
        assert_eq!(c.value(a), Value::Number(expected));
        assert!(!c.has_slider_track(a));
    }
}

#[test]
fn locus_reads_the_actual_slider_class_and_active_interval() {
    for (line, kind, live, ends) in [
        ("a=9°", Kind::Angle, true, (0., 10.)),
        ("a=7", Kind::Number, true, (0., 10.)),
        ("a=infinity", Kind::Number, false, (0., 5.)),
        ("a=-infinity", Kind::Number, false, (-5., 10.)),
        ("a=?", Kind::Number, false, (0., 10.)),
        ("a=0/0", Kind::Number, false, (0., 10.)),
    ] {
        let initial = document(&["a=Slider(0,10)", "Q=(a,a/2)", "L=Locus(Q,a)", line]);
        let report = geo_import::import(&initial.export_ggb(None).unwrap()).unwrap();
        assert!(
            report.skipped.is_empty() && report.mismatched.is_empty(),
            "{line}: {:?} {:?}",
            report.skipped,
            report.mismatched
        );
        let mut w = reopened(&initial);
        for next in [false, true] {
            if next {
                w.run_line("SetValue(a,4)").unwrap();
            }
            let c = w.construction();
            let a = c.id("a").unwrap();
            assert_eq!(c.kind(a), kind, "{line}");
            assert_eq!(
                c.value(c.id("L").unwrap()).is_defined(),
                live,
                "{line}, edited={next}"
            );
            if next {
                assert_eq!(c.slider_interval(a), Some(ends), "{line}");
            }
        }
        let w = reopened(&w);
        let c = w.construction();
        assert_eq!(
            c.value(c.id("L").unwrap()).is_defined(),
            live,
            "{line} on the second read"
        );
    }
}

#[test]
fn longer_slider_commands_keep_the_requested_class_and_orientation() {
    for (command, kind, horizontal, step) in [
        ("a=Slider(0,k,0.2,2,130,true)", Kind::Angle, true, 0.2),
        (
            "a=Slider(0°,k,5°,2,130,false,false)",
            Kind::Angle,
            false,
            5f64.to_radians(),
        ),
        (
            "a=Slider(0,k,0.2,2,130,false,false,false,false)",
            Kind::Number,
            false,
            0.2,
        ),
    ] {
        let w = document(&["k=2", command, "SetValue(k,4)"]);
        for w in [&w, &reopened(&w)] {
            let c = w.construction();
            let a = c.id("a").unwrap();
            assert_eq!(c.kind(a), kind, "{command}");
            assert_eq!(c.slider_style(a).width, 130.);
            assert_eq!(c.slider_style(a).horizontal, horizontal);
            assert_eq!(c.slider_interval(a), Some((0., 4.)));
            assert_eq!(c.slider_step_value(a), step);
            assert_eq!(c.slider_speed_value(a), 2.);
        }
    }
}

#[test]
fn replacing_a_shown_number_copies_its_drawing_flag_until_the_next_read() {
    for linked in [false, true] {
        let mut w = document(&["k=2", "a=Slider(0,5,0.2)"]);
        if linked {
            w.run_line("d=2a").unwrap();
        }
        w.run_line("a=k+1").unwrap();
        let c = w.construction();
        let a = c.id("a").unwrap();
        assert_eq!(c.value(a), Value::Number(3.));
        assert!(w.is_visible(a));
        assert_eq!(w.is_euclidian_visible(a), !linked);
        assert!(!c.has_slider_track(a));
        let step = if linked { 0.1 } else { 0.2 };
        assert_eq!(c.slider_step_value(a), step);
        let read = reopened(&w);
        let id = read.construction().id("a").unwrap();
        assert_eq!(read.is_visible(id), !linked);
        assert!(!read.is_euclidian_visible(id));
        assert_eq!(read.construction().slider_step_value(id), 0.1);
        w.run_line("a=1").unwrap();
        for w in [&w, &reopened(&w)] {
            let c = w.construction();
            let id = c.id("a").unwrap();
            assert!(w.is_euclidian_visible(id));
            assert_eq!(c.slider_interval(id), Some((-5., 5.)));
            assert_eq!(c.slider_step_value(id), step);
        }
    }
}

#[test]
fn an_angle_slider_copies_its_step_without_the_numeric_drawing_flag() {
    for linked in [false, true] {
        let mut w = document(&["k=2", "a=Slider(0°,k,5°)"]);
        if linked {
            w.run_line("d=2a").unwrap();
        }
        w.run_line("a=k+1").unwrap();
        w.run_line("SetValue(k,5)").unwrap();
        let c = w.construction();
        let id = c.id("a").unwrap();
        assert_eq!(c.value(id), Value::Number(6.));
        assert_eq!(w.is_visible(id), !linked);
        assert!(!w.is_euclidian_visible(id));
        assert_eq!(
            c.slider_step_value(id),
            if linked { 0.1 } else { 5f64.to_radians() }
        );
        w.run_line("a=1").unwrap();
        let c = w.construction();
        let id = c.id("a").unwrap();
        assert!(!c.has_slider_track(id));
        assert!(!w.is_euclidian_visible(id));
        w.run_line("u=1").unwrap();
        assert!(w.undo());
        for w in [&w, &reopened(&w)] {
            let c = w.construction();
            let id = c.id("a").unwrap();
            assert_eq!(c.slider_interval(id), (!linked).then_some((-5., 5.)));
            assert_eq!(c.slider_step_value(id), 0.1);
        }
    }
}

#[test]
fn a_new_angle_keeps_the_automatic_increment_of_the_numeric_formula() {
    let w = document(&["k=2", "a=Slider(0,5)", "a=k+1", "a=45°"]);
    let c = w.construction();
    let a = c.id("a").unwrap();
    assert_eq!(c.kind(a), Kind::Angle);
    assert_eq!(c.slider_interval(a), Some((0., std::f64::consts::TAU)));
    assert!(c.automatic_option(a));
    let bytes = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let element = xml
        .split_once(r#"label="a">"#)
        .unwrap()
        .1
        .split_once("</element>")
        .unwrap()
        .0;
    assert!(!element.contains("step=\""), "{element}");
    let w = reopened(&w);
    let c = w.construction();
    assert_eq!(
        c.fixed_slider_step(c.id("a").unwrap()),
        Some(1f64.to_radians())
    );
}
#[test]
fn alternating_endpoints_keep_private_objects_bounded() {
    let first = "a=Slider(0,k+1,0.2)";
    let second = "a=Slider(0,k+2,0.2)";
    let mut w = document(&["k=2", "a=2k", first, second, first]);
    let before = w.construction().len();
    for _ in 0..20 {
        w.run_line(second).unwrap();
        w.run_line(first).unwrap();
    }
    assert_eq!(w.construction().len(), before);
    w.run_line("SetValue(k,9)").unwrap();
    let c = w.construction();
    let a = c.id("a").unwrap();
    assert_eq!(c.slider_interval(a), Some((0., 10.)));
    assert_eq!(c.value(a), Value::Number(3.));
}

#[test]
fn inline_geometry_endpoint_does_not_accumulate_private_objects() {
    let command = "a=Slider(0,Distance(A,(0,0)),0.2)";
    let mut w = document(&["k=2", "A=(3,4)", "a=2k", command]);
    let before = w.construction().len();
    for _ in 0..20 {
        w.run_line(command).unwrap();
    }
    assert_eq!(w.construction().len(), before);
    w.run_line("SetValue(A,(0,2))").unwrap();
    let c = w.construction();
    let a = c.id("a").unwrap();
    assert_eq!(c.slider_interval(a), Some((0., 2.)));
    assert_eq!(c.value(a), Value::Number(2.));
}

#[test]
fn an_infinite_endpoint_is_replaced_only_after_xml_omits_it() {
    for (line, index, ends) in [("a=infinity", 1, (0., 5.)), ("a=-infinity", 0, (-5., 10.))] {
        let mut w = document(&["a=Slider(0,10)", line, "SetValue(a,4)"]);
        let c = w.construction();
        let a = c.id("a").unwrap();
        assert_eq!(c.value(a), Value::Number(4.));
        assert!(c.slider_literal_bounds(a)[index].unwrap().is_infinite());
        assert!(!a_element(&w).contains(["min=\"", "max=\""][index]));
        let loaded = reopened(&w);
        assert!(w.undo());
        assert!(w.redo());
        for w in [&w, &loaded] {
            let c = w.construction();
            assert_eq!(c.slider_interval(c.id("a").unwrap()), Some(ends));
        }
    }
}

#[test]
fn a_distance_endpoint_writes_the_xml_definition_of_its_point_inputs() {
    for (source, xml, hi) in [
        ("Distance(A,B)", "Distance[A, B]", 13f64.sqrt()),
        ("Distance((1,2),A)", "Distance[(1, 2), A]", 8f64.sqrt()),
        ("Distance(A,(k,0))", "Distance[A, (k, 0)]", 4.),
    ] {
        let w = document(&[
            "A=(3,4)",
            "B=(1,1)",
            "k=2",
            &format!("a=Slider(0,{source},0.2)"),
            "SetValue(k,3)",
        ]);
        for w in [&w, &reopened(&w)] {
            assert!(a_element(w).contains(&format!("max=\"{xml}\"")), "{source}");
            let c = w.construction();
            let max = c.slider_interval(c.id("a").unwrap()).unwrap().1;
            assert!((max - hi).abs() < 1e-12, "{source}: {max}");
        }
    }
}

#[test]
fn undo_revisits_the_formula_after_a_slider_end_is_deleted() {
    for (end, source, slider, unit) in [
        ("k=2", "a=2b", "a=Slider(0,k,0.1)", 2.),
        ("k=2", "a=2b", "a=Slider(0,k+1,0.1)", 2.),
        ("k=2", "a=2b", "a=Slider(k,10,0.1)", 2.),
        ("k=2", "a=2b", "a=Slider(0,k,0.1,2)", 2.),
        ("k=90°", "a=30° b", "a=Slider(0°,k,1°)", 30f64.to_radians()),
    ] {
        for edit in ["b=1", "SetValue(b,1)"] {
            let mut w = document(&[end, "b=4", source, slider, "Delete(k)", edit, "u=1"]);
            let check = |w: &Workbench, b: f64, shown: bool| {
                let c = w.construction();
                let id = c.id("a").unwrap();
                assert!(
                    (c.numeric_value("a").unwrap() - b * unit).abs() < 1e-12,
                    "{slider} {edit}"
                );
                assert_eq!(c.slider_bounds(id), [None, None]);
                assert!(c.appearance(id).detached_slider.is_none());
                assert_eq!(w.show_flag(id), shown);
                assert!(!w.is_euclidian_visible(id));
            };
            assert!(w.undo());
            check(&w, 1., true);
            for _ in 0..2 {
                assert!(w.undo());
                check(&w, 4., true);
                assert!(w.redo());
                check(&w, 1., true);
            }
            assert!(w.redo());
            check(&w, 1., true);
            check(&reopened(&w), 1., false);
            // Branching writes a fresh file for the new step only.
            assert!(w.undo());
            w.run_line("v=2").unwrap();
            assert!(w.undo());
            check(&w, 1., true);
            assert!(w.redo());
            check(&w, 1., false);
        }
    }
}

#[test]
fn view_and_cas_history_read_the_formula_show_flag_from_their_own_checkpoint() {
    for cas in [false, true] {
        let other_step = |w: &mut Workbench| {
            if cas {
                assert!(w.submit_cas(0, "1+1"));
            } else {
                w.run_line("Pan(10,20)").unwrap();
            }
        };
        let check = |w: &Workbench, show: bool| {
            let c = w.construction();
            let id = c.id("a").unwrap();
            assert_eq!(w.show_flag(id), show);
            assert!(!w.is_euclidian_visible(id));
            assert_eq!(c.slider_bounds(id), [None, None]);
            assert_eq!(c.fixed_slider_step(id), None);
            assert_eq!(c.slider_speed_value(id), 1.);
            assert_eq!(c.value(id), Value::Number(8.));
        };
        for slider in [
            "a=Slider(m,k,0.1)",
            "a=Slider(0,10,k/10)",
            "a=Slider(m,10,0.1,k)",
        ] {
            let mut w = document(&["m=1", "k=2", "b=4", "a=2b", slider, "Delete(k)"]);
            other_step(&mut w);
            w.run_line("u=1").unwrap();
            for _ in 0..3 {
                assert!(w.undo());
                check(&w, true);
            }
            assert!(w.construction().id("k").is_some());
            for _ in 0..3 {
                assert!(w.redo());
                check(&w, true);
            }
            // A new view or CAS edit saves the already reread formula
            // without a show tag. Going back still visits the old file.
            assert!(w.undo() && w.undo());
            check(&w, true);
            other_step(&mut w);
            assert!(w.undo());
            check(&w, true);
            assert!(w.redo());
            check(&w, false);
            assert!(w.undo());
            check(&w, true);
            check(&reopened(&w), false);
        }
    }
}

/// Desktop 112919f: a typed zoom writes two undo files. The one of the line
/// has no show tag of a formula that an undo has read again, and the way to
/// the standard view (`ZoomIn()`) is in neither of them.
#[test]
fn both_steps_of_a_typed_zoom_save_the_formula_show_flag() {
    let walk = |w: &mut Workbench, steps: &str, flags: &str| {
        for (at, (step, flag)) in steps.chars().zip(flags.chars()).enumerate() {
            assert!(if step == 'u' { w.undo() } else { w.redo() });
            let id = w.construction().id("a").unwrap();
            assert_eq!(w.show_flag(id), flag == 'T', "{steps} {at}");
        }
    };
    for line in ["SetAxesRatio(1,2)", "ZoomIn()"] {
        for slider in [
            "a=Slider(m,k,0.1)",
            "a=Slider(0,10,k/10)",
            "a=Slider(m,10,0.1,k)",
        ] {
            let mut w = document(&["m=1", "k=2", "b=4", "a=2b", slider, "Delete(k)"]);
            w.set_camera(Camera::uniform(1., 1., 50.));
            w.run_line(line).unwrap();
            w.run_line("u=1").unwrap();
            walk(&mut w, "uuuu", "TTTT");
            assert!(w.construction().id("k").is_some(), "{line}");
            walk(&mut w, "rrrr", "TTTT");
            walk(&mut w, "uuu", "TTT");
            w.run_line(line).unwrap();
            walk(&mut w, "uuu", "FTT");
            assert!(w.construction().id("k").is_some(), "{line}");
            walk(&mut w, "rrr", "TFF");
        }
    }
}
