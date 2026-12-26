//! The animation of a file: what a saved `.ggb` says about a playing
//! slider or point, a speed expression and a random slider, and what the
//! export says again.

use super::*;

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
