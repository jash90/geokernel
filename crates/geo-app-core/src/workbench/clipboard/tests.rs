use super::*;

mod pictures;
mod scripts;

/// CopyPasteD (Desktop 112919f) includes a free numeric input of
/// an animation step only when selected in its own right.
#[test]
fn a_copied_slider_uses_the_edited_step_in_its_destination() {
    use crate::properties::Field;
    for selected in [false, true] {
        let mut w = wb("k=2\na=Slider(0,5)");
        w.edit_property(&["a".into()], Field::SliderStep, "k/4", None)
            .unwrap();
        let selection = if selected {
            &["a", "k"][..]
        } else {
            &["a"][..]
        };
        let check = |w: &Workbench, label: &str, value: f64, field: &str| {
            let c = w.construction();
            let id = c.id(label).unwrap();
            assert_eq!(
                w.property_value(id, Field::SliderStep),
                field,
                "{selected} {label}"
            );
            assert_eq!(c.slider_step_value(id), value);
        };
        let mut inside = copy(&w, selection);
        let mut outside = copy(&w, selection);
        let mut collision = copy(&w, selection);
        paste(&mut w, &mut inside);
        w.run_line("SetValue(k,4)").unwrap();
        check(&w, "a", 1., "k / 4");
        if selected {
            check(&w, "a_{1}", 0.5, "k_{1} / 4");
            w.run_line("SetValue(k_{1},8)").unwrap();
            check(&w, "a_{1}", 2., "k_{1} / 4");
        } else {
            check(&w, "a_{1}", 1., "k / 4");
        }
        let mut target = wb("k=9");
        paste(&mut target, &mut collision);
        if selected {
            check(&target, "a", 0.5, "k_{1} / 4");
            assert!(!target.is_visible(target.construction().id("k_{1}").unwrap()));
        } else {
            check(&target, "a", 2.25, "k / 4");
        }
        let mut other = wb("D=(8,0)");
        paste(&mut other, &mut outside);
        if selected {
            check(&other, "a", 0.5, "k / 4");
        } else {
            assert!(other.construction().id("k").is_none());
            check(&other, "a", 0.1, "");
        }
    }
}

#[test]
fn a_slider_copy_resolves_speed_and_increment_after_label_conflicts() {
    use crate::properties::Field;
    for edit in [false, true] {
        for opened in [false, true] {
            for selected in [false, true] {
                let mut src = if edit {
                    let mut w = wb("k=2\na=Slider(0,5)");
                    w.edit_property(&["a".into()], Field::SliderStep, "k/4", None)
                        .unwrap();
                    w.edit_property(&["a".into()], Field::AnimationSpeed, "k/4", None)
                        .unwrap();
                    w
                } else {
                    wb("k=2\na=Slider(0,5,k/4,k/4)")
                };
                if opened {
                    src = reopened(&src);
                }
                let select = if selected {
                    &["a", "k"][..]
                } else {
                    &["a"][..]
                };
                let at = format!("{edit} {opened} {selected}");
                for (mut w, has_k) in [(wb("D=(8,0)"), false), (wb("k=9"), true)] {
                    let mut copied = copy(&src, select);
                    let check = |w: &Workbench, n: f64| {
                        let c = w.construction();
                        let id = c.id("a").unwrap();
                        let (step, speed) = if selected || has_k {
                            (n / 4., n / 4.)
                        } else {
                            (0.1, 1.)
                        };
                        assert_eq!(c.slider_step_value(id), step, "step {at} {has_k}");
                        assert_eq!(c.slider_speed_value(id), speed, "speed {at} {has_k}");
                    };
                    w.paste_objects(&mut copied)
                        .unwrap_or_else(|e| panic!("{at} {has_k}: {e}"));
                    let initial = if selected { 2. } else { 9. };
                    check(&w, initial);
                    assert!(w.undo());
                    assert!(w.redo());
                    check(&w, initial);
                    w = reopened(&w);
                    check(&w, initial);
                    if selected || has_k {
                        let name = if selected && has_k { "k_{1}" } else { "k" };
                        w.run_line(&format!("SetValue({name},6)")).unwrap();
                        check(&w, 6.);
                    } else {
                        w.run_line("k=6").unwrap();
                        check(&w, 6.);
                    }
                }
            }
        }
    }
}

/// CopyPasteD (Desktop 112919f) reads the step once to decide if
/// it is automatic. A valid but undefined speed keeps its inputs.
#[test]
fn pasting_an_increment_over_a_missing_or_undefined_input() {
    for source in ["k/4", "k"] {
        let w = wb(&format!("k=2\na=Slider(0,5,{source},{source})"));
        for (target, speed) in [("P=(1,0)", 1.), ("k=?", 0.), ("k=(8,0)", 0.)] {
            let mut other = wb(target);
            let mut clipboard = copy(&w, &["a"]);
            other.paste_objects(&mut clipboard).unwrap();
            let check = |w: &Workbench, speed: f64| {
                let c = w.construction();
                let id = c.id("a").unwrap();
                assert_eq!(c.slider_step_value(id), 0.1, "{source} {target}");
                assert_eq!(c.slider_speed_value(id), speed, "{source} {target}");
            };
            check(&other, speed);
            assert!(other.undo());
            assert!(other.redo());
            check(&other, speed);
            other = reopened(&other);
            check(&other, speed);
            if target == "k=?" {
                other.run_line("SetValue(k,4)").unwrap();
                check(&other, if source == "k" { 4. } else { 1. });
            }
        }
    }
}

#[test]
fn copying_a_selection_skips_a_locked_angle_slider() {
    let source = wb("k=2\na=Slider(0,720°,1°)");
    let clipboard = copy(&source, &["a", "k"]);
    assert_eq!(clipboard.labels(), &["k"]);
    assert!(source.copy_objects(&["a".into()]).unwrap().is_none());
    assert!(source
        .copy_for_insert()
        .unwrap()
        .unwrap()
        .labels()
        .contains(&"a".to_owned()));
}

/// CopyPasteD reads its XML before assigning the final labels. A
/// copied slider cannot capture its own new name as an input.
#[test]
fn a_new_label_does_not_capture_an_unselected_animation_input() {
    for name in ["a_{1}", "a_1"] {
        let w = wb(&format!("a_{{1}}=2\na=Slider(0,5,{name}/4,{name}/4)"));
        for selected in [true, false] {
            let labels = if selected {
                &["a", "a_{1}"][..]
            } else {
                &["a"][..]
            };
            let mut other = wb("a=7");
            let mut clipboard = copy(&w, labels);
            other.paste_objects(&mut clipboard).unwrap();
            let check = |w: &Workbench| {
                let c = w.construction();
                let id = c.id("a_{1}").unwrap();
                let (step, speed) = if selected { (0.5, 0.5) } else { (0.1, 1.) };
                assert_eq!(
                    c.slider_step_value(id),
                    step,
                    "step {name} selected={selected}"
                );
                assert_eq!(
                    c.slider_speed_value(id),
                    speed,
                    "speed {name} selected={selected}"
                );
            };
            check(&other);
            other.run_line("SetValue(a_{1},4)").unwrap();
            check(&other);
            check(&reopened(&other));
        }
    }
}

#[test]
fn pasted_slider_listeners_follow_the_destination_even_after_a_save() {
    let source = wb("k=2\nm=4\nw=Slider(k,m,k/10,k/2)\nd=2w");
    for selected in [true, false] {
        let selection = if selected {
            &["w", "k"][..]
        } else {
            &["w"][..]
        };
        let mut clipboard = copy(&source, selection);
        let mut target = wb("k=3\nm=10");
        paste(&mut target, &mut clipboard);
        let input = if selected { "k_{1}" } else { "k" };
        let check = |w: &Workbench, lo: f64| {
            let c = w.construction();
            let id = c.id("w").unwrap();
            assert_eq!(
                c.slider_bound_sources(id),
                [Some(input.into()), Some("m".into())]
            );
            assert_eq!(c.slider_bounds(id), [Some(lo), Some(10.)]);
            assert_eq!(c.slider_step_value(id), lo / 10.);
            assert_eq!(c.slider_speed_value(id), lo / 2.);
            assert_eq!(c.value(id), geo_kernel::Value::Number(lo));
            assert_eq!(
                c.value(c.id("d").unwrap()),
                geo_kernel::Value::Number(2. * lo)
            );
        };
        let lo = if selected { 2. } else { 3. };
        check(&target, lo);
        let mut target = reopened(&target);
        check(&target, lo);
        target.run_line(&format!("SetValue({input},6)")).unwrap();
        check(&target, 6.);
        check(&reopened(&target), 6.);
    }
}

#[test]
fn a_wrong_type_is_an_undefined_endpoint_and_a_missing_name_gets_the_default_on_read() {
    let source = wb("k=2\nm=4\nw=Slider(k,m)");
    for (script, name, after) in [
        ("k=(1,2)\nm=10", Some("NaN"), None),
        ("m=10", None, Some(-5.)),
    ] {
        let mut clip = copy(&source, &["w"]);
        let mut target = wb(script);
        target.paste_objects(&mut clip).unwrap();
        let c = target.construction();
        let id = c.id("w").unwrap();
        assert_eq!(c.slider_bound_sources(id)[0].as_deref(), name);
        assert_eq!(c.slider_bounds(id), [None, Some(10.)]);
        let check = |w: &Workbench| {
            let c = w.construction();
            assert_eq!(c.slider_bounds(c.id("w").unwrap()), [after, Some(10.)]);
        };
        check(&reopened(&target));
        assert!(target.undo());
        assert!(target.redo());
        check(&target);
        check(&reopened(&target));
    }
}

/// The value and one active end (0 the minimum, 1 the maximum) of sliders.
fn check_sliders(w: &Workbench, labels: &[String], value: f64, end: usize, bound: f64, at: &str) {
    let c = w.construction();
    for label in labels {
        let id = c.id(label).unwrap_or_else(|| panic!("{at}: no {label}"));
        match c.value(id) {
            geo_kernel::Value::Number(v) => {
                assert!((v - value).abs() < 1e-9, "{at}: {label} = {v}")
            }
            other => panic!("{at}: {label} is {other:?}"),
        }
        let bounds = c.slider_bounds(id);
        assert!(
            bounds[end].is_some_and(|b| (b - bound).abs() < 1e-9),
            "{at}: {label} {bounds:?}"
        );
    }
}

/// ClipboardProbe (Desktop 112919f): k=false, w=Slider(k,10), d=2w, copy
/// and paste w, SetValue(k,true). A GeoBoolean end registers no min/max
/// listener (GeoNumeric.setIntervalMin does so for a GeoNumeric only), so
/// both sliders stay 0 above the new minimum 1. Undo reads 0 and minimum 0
/// again. Redo reads the XML with k=true, where setIntervalMin resolves
/// the interval: 1 and minimum 1.
#[test]
fn a_boolean_slider_end_cuts_the_value_only_when_its_file_is_read() {
    let mut w = wb("k=false\nw=Slider(k,10)\nd=2w");
    let mut clipboard = copy(&w, &["w"]);
    let pasted = w.paste_objects(&mut clipboard).unwrap();
    let copy_label = pasted
        .iter()
        .find(|label| label.starts_with('w'))
        .expect("a pasted slider")
        .clone();
    assert_ne!(copy_label, "w");
    // the unselected boolean is not copied: both sliders name `k`
    assert!(w.construction().id("k_{1}").is_none());
    let sliders = ["w".to_owned(), copy_label];
    for label in &sliders {
        let c = w.construction();
        let id = c.id(label).unwrap();
        assert_eq!(
            c.slider_bound_sources(id)[0].as_deref(),
            Some("k"),
            "{label}"
        );
        assert_eq!(c.slider_boolean_inputs(id)[0], c.id("k"), "{label}");
    }
    check_sliders(&w, &sliders, 0., 0, 0., "pasted");
    w.run_line("SetValue(k,true)").unwrap();
    check_sliders(&w, &sliders, 0., 0, 1., "set");
    assert!(w.undo());
    check_sliders(&w, &sliders, 0., 0, 0., "undo");
    assert!(w.redo());
    check_sliders(&w, &sliders, 1., 0, 1., "redo");
    let c = w.construction();
    assert_eq!(c.value(c.id("d").unwrap()), geo_kernel::Value::Number(2.));
    // the same steps again give the same values
    assert!(w.undo());
    check_sliders(&w, &sliders, 0., 0, 0., "second undo");
    assert!(w.redo());
    check_sliders(&w, &sliders, 1., 0, 1., "second redo");
    let mut again = reopened(&w);
    check_sliders(&again, &sliders, 1., 0, 1., "reopened");
    // still no listener after the file read
    again.run_line("SetValue(k,false)").unwrap();
    check_sliders(&again, &sliders, 1., 0, 0., "reopened and set");
}

/// ClipboardProbe (Desktop 112919f): the source has the number k=-1, the
/// destination the boolean k=false. The pasted minimum names the boolean
/// of the destination and behaves as one made there.
#[test]
fn a_pasted_numeric_end_that_names_a_boolean_follows_the_same_steps() {
    let source = wb("k=-1\nw=Slider(k,10)\nd=2w");
    let mut clipboard = copy(&source, &["w"]);
    let mut target = wb("k=false");
    target.paste_objects(&mut clipboard).unwrap();
    let sliders = ["w".to_owned()];
    let c = target.construction();
    let id = c.id("w").unwrap();
    assert_eq!(c.slider_boolean_inputs(id)[0], c.id("k"));
    check_sliders(&target, &sliders, 0., 0, 0., "pasted");
    target.run_line("SetValue(k,true)").unwrap();
    check_sliders(&target, &sliders, 0., 0, 1., "set");
    assert!(target.undo());
    check_sliders(&target, &sliders, 0., 0, 0., "undo");
    assert!(target.redo());
    check_sliders(&target, &sliders, 1., 0, 1., "redo");
    check_sliders(&reopened(&target), &sliders, 1., 0, 1., "reopened");
}

/// The file read alone (no undo step in between) and the maximum:
/// ConsElementXMLHandler.processMinMaxList calls setIntervalMin and
/// setIntervalMax, each of which runs GeoNumeric.resolveMinMax.
#[test]
fn reading_a_file_resolves_a_boolean_minimum_or_maximum() {
    let mut low = wb("k=false\nw=Slider(k,10)\nd=2w");
    let sliders = ["w".to_owned()];
    low.run_line("SetValue(k,true)").unwrap();
    check_sliders(&low, &sliders, 0., 0, 1., "minimum set");
    check_sliders(&reopened(&low), &sliders, 1., 0, 1., "minimum read");

    let mut high = wb("k=true\nw=Slider(-2,k)\nd=2w");
    high.run_line("SetValue(w,1)").unwrap();
    check_sliders(&high, &sliders, 1., 1, 1., "maximum");
    high.run_line("SetValue(k,false)").unwrap();
    check_sliders(&high, &sliders, 1., 1, 0., "maximum set");
    assert!(high.undo());
    check_sliders(&high, &sliders, 1., 1, 1., "maximum undo");
    assert!(high.redo());
    check_sliders(&high, &sliders, 0., 1, 0., "maximum redo");
    let c = high.construction();
    assert_eq!(c.value(c.id("d").unwrap()), geo_kernel::Value::Number(0.));
    check_sliders(&reopened(&high), &sliders, 0., 1, 0., "maximum read");
}

/// A slider is no dependent of the boolean at its end (there is no
/// algorithm between them), so it outlives the boolean with the 0 or 1 the
/// removed GeoBoolean still gives.
#[test]
fn deleting_a_boolean_end_leaves_the_slider_with_its_interval() {
    let mut w = wb("k=true\nw=Slider(k,10)\nd=2w");
    let sliders = ["w".to_owned()];
    check_sliders(&w, &sliders, 1., 0, 1., "made");
    assert!(w.delete_objects(&["k".to_owned()], false));
    assert!(w.construction().id("k").is_none());
    check_sliders(&w, &sliders, 1., 0, 1., "deleted");
    check_sliders(&w, &sliders, 1., 1, 10., "deleted");
    let c = w.construction();
    assert_eq!(c.value(c.id("d").unwrap()), geo_kernel::Value::Number(2.));
    assert!(w.undo());
    let c = w.construction();
    let id = c.id("w").unwrap();
    assert_eq!(c.slider_boolean_inputs(id)[0], c.id("k"));
    check_sliders(&w, &sliders, 1., 0, 1., "restored");
}

/// The value, the minimum and the minimum's source of the slider `w`, which
/// does not listen to `k`.
fn check_frozen(w: &Workbench, value: f64, min: f64, source: &str, at: &str) {
    check_sliders(w, &["w".to_owned()], value, 0, min, at);
    let c = w.construction();
    let id = c.id("w").unwrap();
    assert_eq!(
        c.slider_bound_sources(id)[0].as_deref(),
        Some(source),
        "{at}"
    );
    assert!(!c.reads(id).contains(&c.id("k").unwrap()), "{at}");
}

/// AlgebraProcessor probe (Desktop 112919f): k=false, w=Slider(k,10), k=3,
/// SetValue(k,5), undo, redo, reload, SetValue(k,7). Construction.replace
/// builds w without the GeoBoolean it named: its XML has min="false" from
/// the redefinition on (min="true" for k=true), no listener is registered,
/// and the minimum and the value never follow the number k.
#[test]
fn a_boolean_end_is_a_constant_once_its_object_is_a_number() {
    for (start, end) in [("false", 0.), ("true", 1.)] {
        let mut w = wb(&format!("k={start}\nw=Slider(k,10)\nd=2w"));
        w.run_line("k=3").unwrap();
        check_frozen(&w, end, end, start, "redefined");
        w.run_line("SetValue(k,5)").unwrap();
        check_frozen(&w, end, end, start, "set");
        assert!(w.undo());
        check_frozen(&w, end, end, start, "undo");
        assert!(w.redo());
        check_frozen(&w, end, end, start, "redo");
        let mut again = reopened(&w);
        check_frozen(&again, end, end, start, "reopened");
        again.run_line("SetValue(k,7)").unwrap();
        check_frozen(&again, end, end, start, "reopened and set");
    }
}

/// A pasted slider also has a saved SliderBounds entry. Like the
/// original it writes the constant, even while k still names a number.
#[test]
fn the_pasted_slider_keeps_the_detached_end_when_saved() {
    for (start, end) in [("false", 0.), ("true", 1.)] {
        let mut w = wb(&format!(
            "k={start}
w=Slider(k,10)"
        ));
        let mut clipboard = copy(&w, &["w"]);
        let pasted = w.paste_objects(&mut clipboard).unwrap();
        let [copy_label] = pasted.as_slice() else {
            panic!("expected just the slider, got {pasted:?}");
        };
        assert_ne!(copy_label, "w");
        w.run_line("k=3").unwrap();
        w.run_line("SetValue(k,7)").unwrap();
        let sliders = ["w".to_owned(), copy_label.clone()];
        check_sliders(&w, &sliders, end, 0, end, "redefined");
        let mut loaded = reopened(&w);
        check_sliders(&loaded, &sliders, end, 0, end, "reopened");
        loaded.run_line("SetValue(k,9)").unwrap();
        check_sliders(&loaded, &sliders, end, 0, end, "changed again");
    }
}

/// The same probe with SetValue(k,true) before k=3: the constant is `true`
/// and the value stays 0 below it (no resolveMinMax) until an undo step or
/// a file is read, where setIntervalMin cuts it to 1.
#[test]
fn a_frozen_boolean_end_cuts_the_value_only_when_its_file_is_read() {
    let mut w = wb("k=false\nw=Slider(k,10)\nd=2w");
    w.run_line("SetValue(k,true)").unwrap();
    w.run_line("k=3").unwrap();
    check_frozen(&w, 0., 1., "true", "redefined");
    w.run_line("SetValue(k,5)").unwrap();
    check_frozen(&w, 0., 1., "true", "set");
    check_frozen(&reopened(&w), 1., 1., "true", "reopened");
    assert!(w.undo());
    check_frozen(&w, 1., 1., "true", "undo");
    assert!(w.redo());
    check_frozen(&w, 1., 1., "true", "redo");
}

/// k=2, w=Slider(k,10), k=false, k=3, SetValue(k,6): the XML has min="2"
/// from k=false on, and the minimum and the value stay 2.
#[test]
fn a_numeric_end_is_a_constant_once_its_object_is_a_boolean() {
    let mut w = wb("k=2\nw=Slider(k,10)\nd=2w");
    w.run_line("k=false").unwrap();
    assert_eq!(
        w.construction().kind(w.construction().id("k").unwrap()),
        Kind::Boolean
    );
    check_frozen(&w, 2., 2., "2", "redefined");
    w.run_line("k=3").unwrap();
    w.run_line("SetValue(k,6)").unwrap();
    check_frozen(&w, 2., 2., "2", "set");
    assert!(w.undo());
    check_frozen(&w, 2., 2., "2", "undo");
    assert!(w.redo());
    check_frozen(&w, 2., 2., "2", "redo");
    let mut again = reopened(&w);
    check_frozen(&again, 2., 2., "2", "reopened");
    again.run_line("SetValue(k,7)").unwrap();
    check_frozen(&again, 2., 2., "2", "reopened and set");
    let c = again.construction();
    assert_eq!(c.value(c.id("d").unwrap()), geo_kernel::Value::Number(4.));
}

/// A redefinition in the same class keeps the end: a number is followed
/// (2, 3, 5), a boolean is read without a listener and without a cut.
#[test]
fn an_end_stays_live_when_its_object_keeps_its_class() {
    let sliders = ["w".to_owned()];
    let mut w = wb("k=2\nw=Slider(k,10)\nd=2w");
    check_sliders(&w, &sliders, 2., 0, 2., "made");
    w.run_line("k=3").unwrap();
    check_sliders(&w, &sliders, 3., 0, 3., "redefined");
    w.run_line("SetValue(k,5)").unwrap();
    check_sliders(&w, &sliders, 5., 0, 5., "set");

    let mut w = wb("k=true\nw=Slider(k,10)\nd=2w");
    w.run_line("k=false").unwrap();
    check_sliders(&w, &sliders, 1., 0, 0., "redefined");
    w.run_line("SetValue(w,0)").unwrap();
    w.run_line("SetValue(k,true)").unwrap();
    check_sliders(&w, &sliders, 0., 0, 1., "set");
    let c = w.construction();
    assert_eq!(c.slider_boolean_inputs(c.id("w").unwrap())[0], c.id("k"));
}

/// The construction order (the protocol), which a file is written in.
fn construction_order(w: &Workbench) -> String {
    let c = w.construction();
    let labels: Vec<&str> = c.protocol_elements().map(|id| c.label(id)).collect();
    labels.join(" ")
}

/// The same order through an undo and its redo, and in the saved file.
fn check_order_everywhere(w: &mut Workbench, order: &str, before: &str, at: &str) {
    assert_eq!(construction_order(w), order, "{at}");
    assert!(w.undo(), "{at}");
    assert_eq!(construction_order(w), before, "{at}: undo");
    assert!(w.redo(), "{at}");
    assert_eq!(construction_order(w), order, "{at}: redo");
    assert_eq!(construction_order(&reopened(w)), order, "{at}: reopened");
}

/// The labels `Workbench::object_ids` gives the clients of the document
/// (the reference's `getGeoSetConstructionOrder()`).
fn live_order(w: &Workbench) -> String {
    let c = w.construction();
    let labels: Vec<&str> = w.object_ids().map(|id| c.label(id)).collect();
    labels.join(" ")
}

/// The live objects are in `order` now, after an undo and its redo, in the
/// saved file and in the journal text; an undo lists them as `before`.
fn check_live_everywhere(w: &mut Workbench, order: &str, before: &str, at: &str) {
    assert_eq!(live_order(w), order, "{at}");
    assert!(w.undo(), "{at}");
    assert_eq!(live_order(w), before, "{at}: undo");
    assert!(w.redo(), "{at}");
    assert_eq!(live_order(w), order, "{at}: redo");
    assert_eq!(live_order(&reopened(w)), order, "{at}: reopened");
    let mut journal = Workbench::default();
    journal.restore_text(&w.snapshot_text()).unwrap();
    assert_eq!(live_order(&journal), order, "{at}: journal");
    // A reader that only looks for the first object finds the same one.
    let c = w.construction();
    let first = w.object_ids().next().map(|id| c.label(id));
    assert_eq!(first, order.split(' ').next(), "{at}");
}

/// Desktop 112919f after k=false, w=Slider(k,10), k=3, SetValue(k,7):
/// getGeoSetConstructionOrder() is w, k. The outputs of a command stay
/// behind the object that opens their element, a helper and a blank cell
/// are still left out, and a later object is listed last.
#[test]
fn the_live_objects_follow_a_changed_construction_order() {
    let mut w = wb("A=(0,0)\nB=(4,0)\nC=(0,3)\nk=false\np=Polygon(A,B,C)\nw=Slider(k,10)");
    let labels = |ids: Vec<Id>| -> Vec<String> {
        let c = w.construction();
        ids.into_iter().map(|id| c.label(id).to_owned()).collect()
    };
    // Every listed object in the order it was made in: k is the fourth.
    let made = labels(crate::scriptlog::object_ids(w.construction()).collect());
    assert_eq!(labels(w.object_ids().collect()), made);
    assert_eq!(made[3], "k");
    assert!(made.len() > 6, "the sides of the polygon: {made:?}");
    w.run_line("k=3").unwrap();
    let mut moved = made.clone();
    moved.remove(3);
    moved.push("k".to_owned());
    assert_eq!(live_order(&w), moved.join(" "));
    // The ids are the ones the objects had: only their order is another.
    let c = w.construction();
    let ids: Vec<Id> = w.object_ids().collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    let by_creation: Vec<Id> = crate::scriptlog::object_ids(c).collect();
    assert_eq!(sorted, by_creation);
    assert_eq!(ids.last(), c.id("k").as_ref());
    w.run_line("SetValue(k,7)").unwrap();
    check_live_everywhere(&mut w, &moved.join(" "), &moved.join(" "), "set");
    w.run_line("m=1").unwrap();
    moved.push("m".to_owned());
    check_live_everywhere(
        &mut w,
        &moved.join(" "),
        &moved[..moved.len() - 1].join(" "),
        "added",
    );
    // A move in the protocol is seen at once, and taken back by its undo.
    let last = moved.len() - 1;
    let from = w
        .construction()
        .protocol_index(w.construction().id("m").unwrap());
    let to = w
        .construction()
        .protocol_index(w.construction().id("k").unwrap());
    assert!(w.move_protocol_element(from.unwrap(), to.unwrap()));
    moved.swap(last - 1, last);
    assert_eq!(live_order(&w), moved.join(" "));
    assert!(w.undo());
    moved.swap(last - 1, last);
    assert_eq!(live_order(&w), moved.join(" "));
}

/// CopyPasteD (Desktop 112919f) reads getGeoSetConstructionOrder(): the
/// copy of a document with a changed order lists its objects in the order
/// of its own construction too.
#[test]
fn a_copy_of_a_changed_construction_order_is_listed_in_order() {
    let mut from = wb("k=false\nw=Slider(k,10)\nd=2w");
    from.run_line("k=3").unwrap();
    assert_eq!(live_order(&from), "w d k");
    let mut clipboard = copy(&from, &["w", "d", "k"]);
    let mut target = wb("m=1");
    target.paste_objects(&mut clipboard).unwrap();
    assert_eq!(live_order(&target), construction_order(&target));
}

/// Construction.replace (Desktop 112919f, Construction.java:1496-1528): k
/// has no algorithm child (a slider end is a listener or, for a GeoBoolean,
/// nothing), so the old k is removed and the new one is added at the end of
/// the construction list. Probe: k=false, w=Slider(k,10), k=3, SetValue(k,5)
/// gives the order w, k with the minimum 0 (1 for k=true).
#[test]
fn a_detached_boolean_end_puts_its_object_last_in_the_construction() {
    for (start, end) in [("false", 0.), ("true", 1.)] {
        let mut w = wb(&format!("k={start}\nw=Slider(k,10)\nd=2w"));
        assert_eq!(construction_order(&w), "k w d", "{start}");
        w.run_line("k=3").unwrap();
        check_order_everywhere(&mut w, "w d k", "k w d", start);
        check_live_everywhere(&mut w, "w d k", "k w d", start);
        w.run_line("SetValue(k,5)").unwrap();
        check_order_everywhere(&mut w, "w d k", "w d k", start);
        check_live_everywhere(&mut w, "w d k", "w d k", start);
        check_frozen(&w, end, end, start, "set");
        let mut again = reopened(&w);
        check_frozen(&again, end, end, start, "reopened");
        again.run_line("SetValue(k,7)").unwrap();
        assert_eq!(construction_order(&again), "w d k", "{start}");
        assert_eq!(live_order(&again), "w d k", "{start}");
        check_frozen(&again, end, end, start, "reopened and set");
    }
}

/// k=2, w=Slider(k,10), k=false, k=3, SetValue(k,6): the listener of w is
/// no algorithm child either, so the order is w, k and the minimum stays 2.
#[test]
fn a_detached_numeric_end_puts_its_object_last_in_the_construction() {
    let mut w = wb("k=2\nw=Slider(k,10)\nd=2w");
    w.run_line("k=false").unwrap();
    check_order_everywhere(&mut w, "w d k", "k w d", "boolean");
    check_live_everywhere(&mut w, "w d k", "k w d", "boolean");
    check_frozen(&w, 2., 2., "2", "boolean");
    w.run_line("k=3").unwrap();
    assert_eq!(construction_order(&w), "w d k");
    assert_eq!(live_order(&w), "w d k");
    w.run_line("SetValue(k,6)").unwrap();
    check_order_everywhere(&mut w, "w d k", "w d k", "set");
    check_live_everywhere(&mut w, "w d k", "w d k", "set");
    check_frozen(&w, 2., 2., "2", "set");
    check_frozen(&reopened(&w), 2., 2., "2", "reopened");
}

/// The maximum of w=Slider(-10,k) is detached the same way.
#[test]
fn a_detached_maximum_puts_its_object_last_in_the_construction() {
    let sliders = ["w".to_owned()];
    for (start, typed, max, source) in [("true", "k=3", 1., "true"), ("2", "k=false", 2., "2")] {
        let mut w = wb(&format!("k={start}\nw=Slider(-10,k)"));
        w.run_line(typed).unwrap();
        check_order_everywhere(&mut w, "w k", "k w", start);
        check_live_everywhere(&mut w, "w k", "k w", start);
        w.run_line("k=3").unwrap();
        w.run_line("SetValue(k,5)").unwrap();
        for again in [&w, &reopened(&w)] {
            assert_eq!(construction_order(again), "w k", "{start}");
            assert_eq!(live_order(again), "w k", "{start}");
            check_sliders(again, &sliders, 0., 1, max, start);
            let c = again.construction();
            let id = c.id("w").unwrap();
            assert_eq!(
                c.slider_bound_sources(id)[1].as_deref(),
                Some(source),
                "{start}"
            );
            assert!(!c.reads(id).contains(&c.id("k").unwrap()), "{start}");
        }
    }
}

/// Every slider of `sliders` is 2 in the constant interval from 2 to 10,
/// reads nothing, and `k` is an object of `kind`. `replayed`: the document
/// ran the redefinition itself, so the ends are marked as detached (a file
/// has the constant alone).
fn check_detached(w: &Workbench, sliders: &[String], kind: Kind, replayed: bool, at: &str) {
    check_sliders(w, sliders, 2., 0, 2., at);
    check_sliders(w, sliders, 2., 1, 10., at);
    let c = w.construction();
    let k = c.id("k").unwrap_or_else(|| panic!("{at}: no k"));
    assert_eq!(c.kind(k), kind, "{at}");
    for label in sliders {
        let id = c.id(label).unwrap();
        assert_eq!(
            c.slider_bound_sources(id)[0].as_deref(),
            Some("2"),
            "{at}: {label}"
        );
        assert!(!c.reads(id).contains(&k), "{at}: {label}");
        assert_eq!(c.slider_boolean_inputs(id), [None, None], "{at}: {label}");
        if replayed {
            assert_eq!(c.frozen_slider_ends(id), [true, false], "{at}: {label}");
        }
    }
}

/// Desktop 112919f probe: k=2, w=Slider(k,10), then k=(1,2) or k="abc",
/// also after a copy and paste of w. The min/max listener of a slider is no
/// algorithm child (`!oldGeo.hasChildren()`, Construction.java:1496), and
/// GeoNumeric.moveDependencies only hands the listeners to another
/// GeoNumeric: w is first with min 2, max 10 and the value 2, k is last as
/// a vector or a text, through undo, redo, a file and the journal.
#[test]
fn a_numeric_end_detached_by_a_vector_or_a_text_puts_its_object_last() {
    for (typed, kind) in [("k=(1,2)", Kind::Vector), ("k=\"abc\"", Kind::Text)] {
        for pasted in [false, true] {
            let at = format!("{typed}, pasted {pasted}");
            let mut w = wb("k=2\nw=Slider(k,10)");
            if pasted {
                let mut clipboard = copy(&w, &["w"]);
                let made = w.paste_objects(&mut clipboard).unwrap();
                assert!(made.iter().any(|l| l.starts_with('w') && l != "w"), "{at}");
            }
            // every slider that names k at its minimum, the pasted one too
            let sliders: Vec<String> = {
                let c = w.construction();
                c.ids()
                    .filter(|&id| c.slider_bound_sources(id)[0].as_deref() == Some("k"))
                    .map(|id| c.label(id).to_owned())
                    .collect()
            };
            assert!(sliders.iter().any(|l| l == "w"), "{at}: {sliders:?}");
            let last = |order: String| {
                let mut labels: Vec<&str> = order.split(' ').filter(|l| *l != "k").collect();
                labels.push("k");
                labels.join(" ")
            };
            let (made, live) = (construction_order(&w), live_order(&w));
            assert!(made.starts_with("k "), "{at}: {made}");
            let steps = w.undo_depth().0;

            w.run_line(typed).unwrap();
            assert_eq!(w.undo_depth().0, steps + 1, "{at}");
            check_detached(&w, &sliders, kind, true, &format!("{at}: redefined"));
            if kind == Kind::Text {
                let c = w.construction();
                assert_eq!(c.text(c.id("k").unwrap()), Some("abc"), "{at}");
            }
            assert!(construction_order(&w).starts_with("w "), "{at}");
            assert!(construction_order(&w).ends_with(" k"), "{at}");

            // undo: the number k again, in its place, and the ends listen
            assert!(w.undo(), "{at}");
            {
                let c = w.construction();
                let k = c.id("k").unwrap();
                assert_eq!(c.kind(k), Kind::Number, "{at}: undo");
                assert_eq!(c.value(k), geo_kernel::Value::Number(2.), "{at}: undo");
                for label in &sliders {
                    let id = c.id(label).unwrap();
                    assert_eq!(
                        c.slider_bound_sources(id)[0].as_deref(),
                        Some("k"),
                        "{at}: undo {label}"
                    );
                    assert!(c.reads(id).contains(&k), "{at}: undo {label}");
                    assert_eq!(c.frozen_slider_ends(id), [false, false], "{at}: {label}");
                }
            }
            check_sliders(&w, &sliders, 2., 0, 2., &format!("{at}: undo"));
            assert_eq!(construction_order(&w), made, "{at}: undo");
            assert!(w.redo(), "{at}");
            check_detached(&w, &sliders, kind, true, &format!("{at}: redo"));

            check_order_everywhere(&mut w, &last(made.clone()), &made, &at);
            check_live_everywhere(&mut w, &last(live.clone()), &live, &at);
            check_detached(&w, &sliders, kind, true, &format!("{at}: after the steps"));

            // the file and the journal text (the native save)
            let again = reopened(&w);
            check_detached(&again, &sliders, kind, false, &format!("{at}: reopened"));
            assert_eq!(construction_order(&again), last(made.clone()), "{at}");
            let mut journal = Workbench::default();
            journal.restore_text(&w.snapshot_text()).unwrap();
            check_detached(&journal, &sliders, kind, true, &format!("{at}: journal"));
            assert_eq!(construction_order(&journal), last(made), "{at}: journal");
            // a second file round trip gives the same again
            let twice = reopened(&again);
            check_detached(
                &twice,
                &sliders,
                kind,
                false,
                &format!("{at}: reopened twice"),
            );
        }
    }
}

/// `k` is the point `(x, y)` that Construction.replace added under the name
/// of a hidden number or boolean: it keeps that object's visual style, so
/// it is not drawn while its label flag is set, and nothing reads it.
fn check_list_point(w: &Workbench, [x, y]: [f64; 2], at: &str) {
    let c = w.construction();
    let k = c.id("k").unwrap_or_else(|| panic!("{at}: no k"));
    assert_eq!(c.kind(k), Kind::Point, "{at}");
    match c.value(k) {
        geo_kernel::Value::Point { x: px, y: py } => assert!(
            (px - x).abs() < 1e-9 && (py - y).abs() < 1e-9,
            "{at}: k = ({px}, {py})"
        ),
        other => panic!("{at}: k is {other:?}"),
    }
    assert!(!w.is_visible(k), "{at}: k is drawn");
    assert!(c.drawing_style(k).show_label, "{at}: the label flag of k");
    assert!(c.direct_dependents(k).next().is_none(), "{at}");
}

/// Desktop 112919f probe: k=2, w=Slider(k,10), k=Point({1,2}),
/// k=Point({3,4}), undo, redo, save and reopen, also after a copy and paste
/// of w. CmdPoint gives the output of AlgoPointsFromList on the unlabelled
/// list; the listener of w is no algorithm child of k and the first point
/// has no child at all, so Construction.replace takes its
/// `!oldGeo.hasChildren()` branch both times (Construction.java:1496) and
/// GeoNumeric.moveDependencies hands the listener to no GeoPoint. w is
/// first with the value 2, min 2 and max 10; k is last, a hidden point with
/// its label flag set, at (1,2), (3,4), (1,2) and (3,4) again.
#[test]
fn a_numeric_end_detached_by_a_point_of_a_list_survives_undo_and_a_file() {
    for pasted in [false, true] {
        let at = format!("pasted {pasted}");
        // The input bar starts free scalar objects without a slider hidden.
        let mut w = Workbench::default();
        w.run_line("k=2").unwrap();
        w.run_line("w=Slider(k,10)").unwrap();
        assert!(!w.show_flag(w.construction().id("k").unwrap()));
        if pasted {
            let mut clipboard = copy(&w, &["w"]);
            let made = w.paste_objects(&mut clipboard).unwrap();
            assert!(made.iter().any(|l| l.starts_with('w') && l != "w"), "{at}");
        }
        // every slider that names k at its minimum, the pasted one too
        let sliders: Vec<String> = {
            let c = w.construction();
            c.ids()
                .filter(|&id| c.slider_bound_sources(id)[0].as_deref() == Some("k"))
                .map(|id| c.label(id).to_owned())
                .collect()
        };
        assert!(sliders.iter().any(|l| l == "w"), "{at}: {sliders:?}");
        let made = construction_order(&w);
        assert!(made.starts_with("k "), "{at}: {made}");
        let last = {
            let mut labels: Vec<&str> = made.split(' ').filter(|l| *l != "k").collect();
            labels.push("k");
            labels.join(" ")
        };
        let steps = w.undo_depth().0;

        w.run_line("k=Point({1,2})")
            .unwrap_or_else(|e| panic!("{at}: {e}"));
        assert_eq!(w.undo_depth().0, steps + 1, "{at}");
        check_detached(&w, &sliders, Kind::Point, true, &format!("{at}: first"));
        check_list_point(&w, [1., 2.], &format!("{at}: first"));
        assert_eq!(construction_order(&w), last, "{at}: first");

        w.run_line("k=Point({3,4})")
            .unwrap_or_else(|e| panic!("{at}: {e}"));
        assert_eq!(w.undo_depth().0, steps + 2, "{at}");
        check_detached(&w, &sliders, Kind::Point, true, &format!("{at}: second"));
        check_list_point(&w, [3., 4.], &format!("{at}: second"));
        assert_eq!(construction_order(&w), last, "{at}: second");

        // undo and redo of the second definition: the ends stay detached
        assert!(w.undo(), "{at}");
        check_detached(&w, &sliders, Kind::Point, true, &format!("{at}: undo"));
        check_list_point(&w, [1., 2.], &format!("{at}: undo"));
        assert_eq!(construction_order(&w), last, "{at}: undo");
        assert!(w.redo(), "{at}");
        check_detached(&w, &sliders, Kind::Point, true, &format!("{at}: redo"));
        check_list_point(&w, [3., 4.], &format!("{at}: redo"));
        assert_eq!(construction_order(&w), last, "{at}: redo");

        // the file and the journal text (the native save)
        let again = reopened(&w);
        check_detached(&again, &sliders, Kind::Point, false, &format!("{at}: file"));
        check_list_point(&again, [3., 4.], &format!("{at}: file"));
        assert_eq!(construction_order(&again), last, "{at}: file");
        let mut journal = Workbench::default();
        journal.restore_text(&w.snapshot_text()).unwrap();
        check_detached(
            &journal,
            &sliders,
            Kind::Point,
            true,
            &format!("{at}: journal"),
        );
        check_list_point(&journal, [3., 4.], &format!("{at}: journal"));
        assert_eq!(construction_order(&journal), last, "{at}: journal");
        // a second file round trip gives the same again
        let twice = reopened(&again);
        check_detached(
            &twice,
            &sliders,
            Kind::Point,
            false,
            &format!("{at}: twice"),
        );
        check_list_point(&twice, [3., 4.], &format!("{at}: twice"));

        // both steps back: the number k again, in its place, and the ends listen
        assert!(w.undo(), "{at}");
        assert!(w.undo(), "{at}");
        {
            let c = w.construction();
            let k = c.id("k").unwrap();
            assert_eq!(c.kind(k), Kind::Number, "{at}: undone");
            assert_eq!(c.value(k), geo_kernel::Value::Number(2.), "{at}: undone");
            for label in &sliders {
                let id = c.id(label).unwrap();
                assert_eq!(
                    c.slider_bound_sources(id)[0].as_deref(),
                    Some("k"),
                    "{at}: undone {label}"
                );
                assert!(c.reads(id).contains(&k), "{at}: undone {label}");
                assert_eq!(c.frozen_slider_ends(id), [false, false], "{at}: {label}");
            }
        }
        check_sliders(&w, &sliders, 2., 0, 2., &format!("{at}: undone"));
        assert_eq!(construction_order(&w), made, "{at}: undone");
        assert!(w.redo(), "{at}");
        check_list_point(&w, [1., 2.], &format!("{at}: redone once"));
        assert!(w.redo(), "{at}");
        check_detached(&w, &sliders, Kind::Point, true, &format!("{at}: redone"));
        check_list_point(&w, [3., 4.], &format!("{at}: redone"));
        assert_eq!(construction_order(&w), last, "{at}: redone");
    }
}

/// The same probe from a GeoBoolean: k=true, w=Slider(k,10), k=Point({0,1}),
/// k=Point({2,-1}). The end registered no listener; w keeps the minimum 1
/// (min="true" in its XML) and the value 1 through undo, redo and a file.
#[test]
fn a_pasted_boolean_minimum_keeps_its_constant_after_two_point_assignments() {
    let mut w = Workbench::default();
    w.run_line("k=true").unwrap();
    w.run_line("w=Slider(k,10)").unwrap();
    let mut clipboard = copy(&w, &["w"]);
    let mut sliders = w.paste_objects(&mut clipboard).unwrap();
    assert_eq!(sliders.len(), 1);
    sliders.push("w".to_string());
    w.run_line("k=Point({0,1})").unwrap();
    check_sliders(&w, &sliders, 1., 0, 1., "first point");
    w.run_line("k=Point({2,-1})").unwrap();
    check_list_point(&w, [2., -1.], "second point");
    check_sliders(&w, &sliders, 1., 0, 1., "second point");
    assert!(w.undo());
    check_list_point(&w, [0., 1.], "undo");
    assert!(w.redo());
    check_list_point(&w, [2., -1.], "redo");
    let file = reopened(&w);
    check_list_point(&file, [2., -1.], "reopened");
    check_sliders(&file, &sliders, 1., 0, 1., "reopened");
}

#[test]
fn a_boolean_end_detached_by_a_point_of_a_list_keeps_its_minimum() {
    let mut w = wb("k=true\nw=Slider(k,10)");
    check_sliders(&w, &["w".to_owned()], 1., 0, 1., "made");
    w.run_line("k=Point({0,1})").unwrap();
    check_frozen(&w, 1., 1., "true", "first");
    check_list_point(&w, [0., 1.], "first");
    assert_eq!(construction_order(&w), "w k");
    w.run_line("k=Point({2,-1})").unwrap();
    check_frozen(&w, 1., 1., "true", "second");
    check_list_point(&w, [2., -1.], "second");
    assert_eq!(construction_order(&w), "w k");
    assert!(w.undo());
    check_frozen(&w, 1., 1., "true", "undo");
    check_list_point(&w, [0., 1.], "undo");
    assert!(w.redo());
    check_frozen(&w, 1., 1., "true", "redo");
    check_list_point(&w, [2., -1.], "redo");
    let again = reopened(&w);
    check_frozen(&again, 1., 1., "true", "file");
    check_list_point(&again, [2., -1.], "file");
    assert_eq!(construction_order(&again), "w k");
    let mut journal = Workbench::default();
    journal.restore_text(&w.snapshot_text()).unwrap();
    check_frozen(&journal, 1., 1., "true", "journal");
    check_list_point(&journal, [2., -1.], "journal");
}

/// The value and both ends of the slider `w`.
fn check_interval(w: &Workbench, [value, min, max]: [f64; 3], at: &str) {
    let sliders = ["w".to_owned()];
    check_sliders(w, &sliders, value, 0, min, at);
    check_sliders(w, &sliders, value, 1, max, at);
}

/// Desktop 112919f: in k=false, w=Slider(k,k+10) the sum is an algorithm
/// child of k (`oldGeo.hasChildren()`), so k=3 builds the construction again
/// from its XML. k keeps its place before w, the ends name the number, and
/// w follows it: 3/3/13, then 7/7/17 and 8/8/18 after SetValue(k,7) and
/// SetValue(k,8).
#[test]
fn an_end_with_an_algorithm_child_follows_the_rebuilt_object() {
    let mut w = wb("k=false\nw=Slider(k,k+10)");
    check_interval(&w, [0., 0., 10.], "made");
    w.run_line("k=3").unwrap();
    assert_eq!(construction_order(&w), "k w");
    check_interval(&w, [3., 3., 13.], "redefined");
    let c = w.construction();
    let id = c.id("w").unwrap();
    assert_eq!(c.slider_bound_sources(id)[0].as_deref(), Some("k"));
    assert_eq!(c.frozen_slider_ends(id), [false, false]);
    assert!(c.reads(id).contains(&c.id("k").unwrap()));
    w.run_line("SetValue(k,7)").unwrap();
    check_interval(&w, [7., 7., 17.], "seven");
    w.run_line("SetValue(k,8)").unwrap();
    check_interval(&w, [8., 8., 18.], "eight");
    assert!(w.undo());
    check_interval(&w, [7., 7., 17.], "undo");
    assert!(w.redo());
    check_interval(&w, [8., 8., 18.], "redo");
    assert_eq!(construction_order(&w), "k w");
    let mut again = reopened(&w);
    assert_eq!(construction_order(&again), "k w");
    check_interval(&again, [8., 8., 18.], "reopened");
    again.run_line("SetValue(k,9)").unwrap();
    check_interval(&again, [9., 9., 19.], "reopened and set");
}

/// Desktop 112919f: k=2, w=Slider(k,k+10), k=false keeps the order k, w.
/// The XML that is read again has the value 2 of w, which the new interval
/// from 0 to 10 leaves, and the minimum is the boolean k.
#[test]
fn a_numeric_end_with_an_algorithm_child_becomes_a_boolean_end() {
    let mut w = wb("k=2\nw=Slider(k,k+10)");
    check_interval(&w, [2., 2., 12.], "made");
    w.run_line("k=false").unwrap();
    assert_eq!(construction_order(&w), "k w");
    check_interval(&w, [2., 0., 10.], "redefined");
    let c = w.construction();
    let id = c.id("w").unwrap();
    assert_eq!(c.slider_boolean_inputs(id)[0], c.id("k"));
    assert_eq!(c.frozen_slider_ends(id), [false, false]);
    assert!(w.undo());
    assert_eq!(construction_order(&w), "k w");
    check_interval(&w, [2., 2., 12.], "undo");
    assert!(w.redo());
    assert_eq!(construction_order(&w), "k w");
    check_interval(&w, [2., 0., 10.], "redo");
    let again = reopened(&w);
    assert_eq!(construction_order(&again), "k w");
    check_interval(&again, [2., 0., 10.], "reopened");
}

/// CopyPasteD (Desktop 112919f): the copy of w has the constant its detached
/// end kept. Pasted next to another k=6 it does not take that k for its
/// minimum, though the line that made w names `k`.
#[test]
fn a_pasted_slider_keeps_the_constant_of_its_detached_end() {
    let sliders = ["w".to_owned()];
    for (start, typed, end, source) in [("false", "k=3", 0., "false"), ("2", "k=false", 2., "2")] {
        let mut from = wb(&format!("k={start}\nw=Slider(k,10)"));
        from.run_line(typed).unwrap();
        let mut clipboard = copy(&from, &["w"]);
        let mut target = wb("k=6");
        target.paste_objects(&mut clipboard).unwrap();
        target.run_line("SetValue(k,7)").unwrap();
        for again in [&target, &reopened(&target)] {
            check_sliders(again, &sliders, end, 0, end, start);
            let c = again.construction();
            let id = c.id("w").unwrap();
            assert_eq!(
                c.slider_bound_sources(id)[0].as_deref(),
                Some(source),
                "{start}"
            );
            assert!(!c.reads(id).contains(&c.id("k").unwrap()), "{start}");
            assert_ne!(c.slider_boolean_inputs(id)[0], c.id("k"), "{start}");
        }
    }
}

/// Deleting the redefined k leaves the constant too, not the number that
/// the name has now.
#[test]
fn deleting_the_redefined_object_leaves_the_detached_constant() {
    let sliders = ["w".to_owned()];
    let mut w = wb("k=false\nw=Slider(k,10)\nd=2w");
    w.run_line("k=3").unwrap();
    assert!(w.delete_objects(&["k".to_owned()], false));
    assert!(w.construction().id("k").is_none());
    check_sliders(&w, &sliders, 0., 0, 0., "deleted");
    check_sliders(&w, &sliders, 0., 1, 10., "deleted");
    assert_eq!(construction_order(&w), "w d");
    check_sliders(&reopened(&w), &sliders, 0., 0, 0., "reopened");
}

fn wb(script: &str) -> Workbench {
    Workbench::from_script(script).unwrap()
}

fn copy(w: &Workbench, labels: &[&str]) -> Clipboard {
    let labels: Vec<String> = labels.iter().map(|l| (*l).to_owned()).collect();
    w.copy_objects(&labels).unwrap().expect("a copy")
}

/// Every object: its label, whether it is visible, its value.
fn state(w: &Workbench) -> Vec<String> {
    let c = w.construction();
    w.object_ids()
        .map(|id| format!("{} {} {:?}", c.label(id), w.is_visible(id), c.value(id)))
        .collect()
}

fn reopened(w: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    again
        .load_bytes(&w.export_ggb(None).unwrap(), "a.ggb")
        .unwrap();
    again
}

/// Every label with its visibility.
fn visible(w: &Workbench) -> BTreeSet<String> {
    let line = |line: String| line.split(' ').take(2).collect::<Vec<_>>().join(" ");
    state(w).into_iter().map(line).collect()
}

fn paste(w: &mut Workbench, clipboard: &mut Clipboard) -> Vec<String> {
    paste_and_restore(w, clipboard, None)
}

/// Compare the complete state after paste and after undo and redo. An
/// undrawable sequence is hidden on paste but shown by the parent
/// algorithm on reload (clipboard-checkpoint-sequence and -iterator).
fn paste_and_restore(
    w: &mut Workbench,
    clipboard: &mut Clipboard,
    sequence: Option<&str>,
) -> Vec<String> {
    let before = state(w);
    let kept = visible(&reopened(w)) == visible(w);
    let depth = w.undo_depth().0;
    let pasted = w.paste_objects(clipboard).unwrap();
    let mut after = state(w);
    if let Some(label) = sequence {
        let c = w.construction();
        let id = c.id(label).unwrap();
        assert_eq!(c.kind(id), Kind::List);
        assert!(!w.show_flag(id));
        let at = w.object_ids().position(|item| item == id).unwrap();
        assert_eq!(after[at], format!("{label} false {:?}", c.value(id)));
        after[at] = format!("{label} true {:?}", c.value(id));
    }
    assert_eq!(w.undo_depth().0, depth + 1, "one undo step");
    assert!(w.undo());
    assert_eq!(state(w), before);
    assert!(w.redo());
    assert_eq!(state(w), after);
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(state(&restored), after);
    // Where the file format loses an original, it may lose its copy.
    if kept {
        assert_eq!(visible(&reopened(w)), visible(w));
    }
    pasted
}

#[test]
fn a_segment_takes_its_end_points_along() {
    let mut w = wb("A = (1, 2)\nB = (3, 4)\ns = Segment(A, B)\nC = (9, 9)");
    let mut copied = copy(&w, &["s"]);
    assert_eq!(copied.labels(), ["s", "A", "B"]);
    assert_eq!(paste(&mut w, &mut copied), ["s_{1}", "A_{1}", "B_{1}"]);
    assert_eq!(paste(&mut w, &mut copied), ["s_{2}", "A_{2}", "B_{2}"]);
    assert_eq!(w.definition("s_{2}"), Some("Segment(A_{2}, B_{2})"));
    let c = w.construction();
    assert_eq!(c.value(c.id("A_{2}").unwrap()), c.value(c.id("A").unwrap()));
    // The copy moves on its own.
    let id = c.id("A_{1}").unwrap();
    assert!(w.move_point(id, 5.0, 5.0));
    let c = w.construction();
    assert_ne!(c.value(c.id("A_{1}").unwrap()), c.value(c.id("A").unwrap()));
}

/// A paste states every label a line makes: the sides of a polygon and the
/// outputs of a command would otherwise take the next automatic ones.
#[test]
fn every_output_of_a_line_takes_its_copied_label() {
    for (script, selected, expected) in [
        (
            "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\nt1 = Polygon(A, B, C)",
            "t1",
            &["t1_{1}", "A_{1}", "B_{1}", "C_{1}", "a_{1}", "b_{1}", "c_{1}"][..],
        ),
        (
            "A = (0, 0)\nB = (4, 0)\np = Polygon(A, B, 5)",
            "p",
            &["p_{1}", "A_{1}", "B_{1}"][..],
        ),
        (
            "O = (0, 0)\nk = Circle(O, 2)\nP = (5, 1)\nt = Tangent(P, k)",
            "t_{1}",
            &["t_{4}", "O_{1}", "k_{1}", "P_{1}", "t_{2}"][..],
        ),
        (
            "f(x) = x^2 - 4\ng(x) = x\nS = Intersect(f, g)",
            "S_{1}",
            &["S_{4}", "f_{1}", "g_{1}", "S_{2}"][..],
        ),
        (
            "O = (0, 0)\nk = Circle(O, 2)\nl: y = x\nS = Intersect(l, k)",
            "S_{2}",
            &["S_{4}", "O_{1}", "k_{1}", "l_{1}", "S_{1}"][..],
        ),
        (
            "A = (0, 0)\nB = (4, 0)\np = Polygon(A, B, 5)\nV = Vertex(p)",
            "V_{2}",
            &["V_{10}", "p_{1}", "C", "V_{1}", "V_{5}"][..],
        ),
        (
            "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\np = Polygon(A, B, C)\nw = InteriorAngles(p)",
            "w_{2}",
            &["w_{6}", "w_{1}", "w_{3}"][..],
        ),
        (
            "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\np = Polygon(A, B, C)\nq = Mirror(p, C)",
            "q",
            &["q_{1}", "A'_{1}"][..],
        ),
        (
            "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\np = Polygon(A, B, C)\nr = RigidPolygon(p)",
            "r",
            &["r_{1}"][..],
        ),
        ("A = (0, 0)\ns = Segment(A, 3)", "s", &["s_{1}", "A_{1}"][..]),
        ("f(x) = x^3 - 3x\nR = Root(f)\nE = Extremum(f)", "R_{1}", &["R_{6}", "f_{1}", "R_{2}", "R_{3}"][..]),
        ("h: x^2 - y^2 = 1\na = Asymptote(h)\nd = Directrix(h)", "a_{1}", &["a_{4}", "h_{1}", "a_{2}"][..]),
        ("A = (0, 0)\nB = (4, 0)\nl = Line(A, B)\nm: y = x\nb = AngularBisector(l, m)", "b_{1}", &["b_{4}", "b_{2}"][..]),
        ("a = 13\nf(x) = sin(x)\nh(x) = 0\nR = Intersect(f, h, 1, a)", "R_{1}", &["R_{5}", "R_{8}", "f_{1}"][..]),
        ("L = {1, 2}\nP = Point(L)", "P", &["P_{1}", "L_{1}"][..]),
        ("A = (0, 0)\nB = (4, 0)\nv = Vector(A, B)\nn = 3\nL = Sequence(i^2, i, 1, n)", "L", &["L_{1}"][..]),
        ("A = (0, 0)\nB = (4, 1)\ns = Segment(A, B)\nP = Point(s)\nM = Midpoint(A, P)\nl = Locus(M, P)", "l", &["l_{1}", "M_{1}", "P_{1}"][..]),
        (
            "c: x^2 + 2y^2 = 4\nF = Focus(c)",
            "F_{1}",
            &["F_{4}", "c_{1}", "F_{2}"][..],
        ),
    ] {
        let mut w = wb(script);
        let mut copied = copy(&w, &[selected]);
        let sequence = (selected == "L").then_some("L_{1}");
        let pasted = paste_and_restore(&mut w, &mut copied, sequence);
        for label in expected {
            assert!(pasted.iter().any(|l| l == label), "{script}: {label} in {pasted:?}");
        }
    }
}

#[test]
fn a_paste_into_another_document_keeps_free_labels() {
    let w = wb("a = 2\nA = (a, 1)\nB = Midpoint(A, (4, 4))");
    let mut copied = copy(&w, &["B"]);
    let mut other = wb("A = (7, 7)");
    let mut pasted = paste(&mut other, &mut copied);
    pasted.sort();
    assert_eq!(pasted, ["A_{1}", "B", "a"]);
    assert_eq!(other.definition("B"), Some("Midpoint(A_{1}, (4, 4))"));
}

/// `removeFreeNonselectedGeoNumerics`: the copies follow the slider that
/// was not selected while the state is the copied one.
#[test]
fn a_fast_paste_refers_to_the_numbers_that_were_not_selected() {
    let script = "r = 2\nO = (0, 0)\nk = Circle(O, r)";
    let mut w = wb(script);
    let mut copied = copy(&w, &["k"]);
    paste(&mut w, &mut copied);
    assert_eq!(w.definition("k_{1}"), Some("Circle(O_{1}, r)"));
    // Any other change ends it.
    w.run_line("Z = (9, 9)").unwrap();
    paste(&mut w, &mut copied);
    assert_eq!(w.definition("k_{2}"), Some("Circle(O_{2}, r_{1})"));
    // Back at the copied state, as `AppState` objects are compared.
    let mut w = wb(script);
    let mut copied = copy(&w, &["k"]);
    w.run_line("Z = (9, 9)").unwrap();
    assert!(w.undo());
    paste(&mut w, &mut copied);
    assert_eq!(w.definition("k_{1}"), Some("Circle(O_{1}, r)"));
}

#[test]
fn what_is_copied_along_is_hidden() {
    let w = wb("A = (0, 0)\nB = (4, 0)\nM = Midpoint(A, B)\ns = Segment(A, B)");
    let mut copied = copy(&w, &["M"]);
    let mut other = Workbench::default();
    paste(&mut other, &mut copied);
    // The segment reads only copied points, so it comes along.
    assert_eq!(
        state(&other)
            .iter()
            .map(|l| l
                .split(" Po")
                .next()
                .unwrap()
                .split(" Se")
                .next()
                .unwrap()
                .to_owned())
            .collect::<Vec<_>>(),
        ["A false", "B false", "M true", "s false"]
    );
}

#[test]
fn variables_and_texts_keep_their_names() {
    let script = "k = 3\nt = 1\nf(x) = x^2 + k\nl1 = Sequence(k, k, 1, 5)\nT = \"k = \" + k";
    let mut w = wb(script);
    let mut copied = copy(&w, &["f", "l1", "T", "k", "t"]);
    paste_and_restore(&mut w, &mut copied, Some("l1_{1}"));
    assert_eq!(w.definition("T_{1}"), Some("\"k = \" + k_{1}"));
    assert_eq!(w.definition("l1_{1}"), Some("Sequence(k, k, 1, 5)"));
}

#[test]
fn labels_that_exist_in_both_forms_do_not_meet() {
    let mut w = wb("A = (0, 0)\nA_1 = (1, 0)\nA_{2} = (2, 0)\nB = A_1 + A_2");
    let mut copied = copy(&w, &["B", "A", "A_1", "A_{2}"]);
    let pasted = paste(&mut w, &mut copied);
    assert_eq!(pasted, ["B_{1}", "A_{3}", "A_{4}", "A_{5}"]);
    assert_eq!(w.definition("B_{1}"), Some("A_{4} + A_{5}"));
}

#[test]
fn a_redefined_object_is_copied_as_it_is_now() {
    let mut w = wb("a = 1\nb = a + 1\nc = 4");
    w.run_line("b = 2 * c").unwrap();
    let mut copied = copy(&w, &["b"]);
    assert_eq!(copied.labels(), ["b", "c"]);
    let mut other = Workbench::default();
    assert_eq!(paste(&mut other, &mut copied), ["b", "c"]);
    assert_eq!(other.definition("b"), Some("2 * c"));
}

#[test]
fn a_fixed_segment_is_copied_with_its_redefined_endpoint() {
    let mut w = wb("A = (0, 0)\ns = Segment(A, 2)\nC = (3, 0)");
    w.run_line("B = C + (1, 0)").unwrap();
    let mut copied = copy(&w, &["s"]);
    let mut other = Workbench::default();
    paste(&mut other, &mut copied);
    assert_eq!(
        other.definition("B"),
        Some("C + (1, 0)"),
        "{}",
        other.snapshot_text()
    );
    assert!(other.export_ggb(None).is_ok(), "{}", other.snapshot_text());
    for mut w in [reopened(&other), other] {
        let c = w.construction();
        let (b, s, p) = (c.id("B").unwrap(), c.id("s").unwrap(), c.id("C").unwrap());
        assert_eq!(c.point(b), Some((4.0, 0.0)));
        w.begin_gesture();
        w.move_point(p, 7.0, 0.0);
        w.end_gesture();
        let c = w.construction();
        assert_eq!(c.point(b), Some((8.0, 0.0)));
        assert_eq!(
            c.value(s),
            geo_kernel::Value::Segment {
                x1: 0.0,
                y1: 0.0,
                x2: 8.0,
                y2: 0.0
            }
        );
    }
}

#[test]
fn a_cut_takes_the_labelled_inputs_too() {
    let mut w = wb("A = (0, 0)\nB = (4, 0)\ns = Segment(A, B)\nC = (1, 1)");
    let before = state(&w);
    let labels = ["s".to_owned()];
    assert!(w.delete_objects(&labels, true));
    assert_eq!(state(&w).len(), 1);
    assert_eq!(w.undo_depth().0, 1);
    assert!(w.undo());
    assert_eq!(state(&w), before);
    assert!(w.delete_objects(&labels, false));
    assert_eq!(state(&w).len(), 3);
}

#[test]
fn several_objects_are_one_undo_step() {
    let mut w = wb("A = (0, 0)\nB = (4, 0)\nC = (1, 1)\ns = Segment(A, B)");
    let labels = ["A".to_owned(), "C".to_owned()];
    w.toggle_all_visible(&labels);
    assert_eq!(w.undo_depth().0, 1);
    let visible =
        |w: &Workbench| -> Vec<bool> { w.object_ids().map(|id| w.is_visible(id)).collect() };
    assert_eq!(visible(&w), [false, true, false, true]);
    w.toggle_all_labels(&labels);
    assert_eq!(w.undo_depth().0, 2);
    assert!(w.undo() && w.undo());
    assert_eq!(visible(&w), [true; 4]);
    assert!(w.delete_objects(&labels, false));
    assert_eq!(state(&w).len(), 1);
    assert!(w.undo());
    assert_eq!(state(&w).len(), 4);
}

/// The work of a copy and a paste grows with the document, not with its
/// square: a list of every point, chains and many copies of one label.
#[test]
fn a_large_document_is_copied_and_deleted() {
    let n = if cfg!(debug_assertions) {
        2_000
    } else {
        10_000
    };
    let mut script = String::new();
    for i in 1..=n {
        script.push_str(&format!("A_{{{i}}} = ({i}, 0)\n"));
        if i > 1 {
            script.push_str(&format!(
                "s_{{{i}}} = Segment(A_{{{}}}, A_{{{i}}})\n",
                i - 1
            ));
        }
    }
    let mut w = wb(&script);
    let labels: Vec<String> = w
        .object_ids()
        .map(|id| w.construction().label(id).to_owned())
        .collect();
    let ids: Vec<Id> = w.object_ids().collect();
    let started = std::time::Instant::now();
    assert_eq!(w.with_descendants(&ids).len(), ids.len());
    assert_eq!(w.with_ancestors(&ids).len(), ids.len());
    println!("{n}: descendants and ancestors {:?}", started.elapsed());
    let started = std::time::Instant::now();
    let mut copied = w.copy_objects(&labels).unwrap().unwrap();
    let copy = started.elapsed();
    let pasted = w.paste_objects(&mut copied).unwrap();
    let paste = started.elapsed() - copy;
    assert_eq!(pasted.len(), 2 * n - 1);
    assert!(w.delete_objects(&pasted, false));
    let delete = started.elapsed() - paste - copy;
    println!("{n}: copy {copy:?}, paste {paste:?}, delete {delete:?}");
    assert_eq!(w.object_ids().count(), labels.len());
}

/// Copying a side takes its end points along; the hidden polygon hides every
/// side.
#[test]
fn a_side_takes_its_end_points_along() {
    let hidden = |w: &Workbench| -> Vec<String> {
        let c = w.construction();
        w.object_ids()
            .filter(|&id| !w.is_visible(id))
            .map(|id| c.label(id).to_owned())
            .collect()
    };
    let mut w = wb("A = (0, 0)\nB = (4, 0)\nC = (0, 3)\np = Polygon(A, B, C)");
    let mut copied = copy(&w, &["a"]);
    paste(&mut w, &mut copied);
    assert_eq!(
        hidden(&w),
        ["A_{1}", "p_{1}", "c_{1}", "a_{1}", "b_{1}"],
        "{:?}",
        visible(&w)
    );
    let mut w = wb("A = (0, 0)\nB = (2, 0)\np = Polygon(A, B, 4)");
    let mut copied = copy(&w, &["g"]);
    paste(&mut w, &mut copied);
    // The regular polygon reads a number that is no object, so its other
    // outputs keep their labels and the originals move on.
    let sides = ["f_{1}", "g_{1}", "h", "i"];
    assert_eq!(hidden(&w), [&["A_{1}", "p_{1}"][..], &sides].concat());
    // The other outputs of a selected object's line stay visible.
    let mut w = wb("A = (0, 0)\nk = Circle(A, 2)\nl: y = x\nS = Intersect(l, k)");
    let mut copied = copy(&w, &["S_{2}"]);
    paste(&mut w, &mut copied);
    assert_eq!(hidden(&w), ["A_{1}", "k_{1}", "l_{1}"]);
}

/// `A_1` and `A_{1}` name one object.
#[test]
fn both_spellings_of_an_index_are_taken() {
    let w = wb("A = (0, 0)\nA_1 = (1, 1)\ns = Segment(A, A_1)");
    let mut copied = copy(&w, &["s"]);
    let mut other = wb("A = (5, 5)");
    assert_eq!(paste(&mut other, &mut copied), ["s", "A_{1}", "A_{2}"]);
}

#[test]
fn a_paste_at_an_earlier_step_follows_that_step() {
    let mut w = Workbench::from_script("A = (0, 0)\nB = (1, 0)\nC = (2, 0)\n").unwrap();
    let mut copied = w.copy_objects(&["A".into()]).unwrap().unwrap();
    assert!(w.set_construction_step(1));
    assert_eq!(w.paste_objects(&mut copied).unwrap(), ["A_{1}"]);
    let order = |w: &Workbench| -> Vec<String> {
        let c = w.construction();
        c.protocol_elements()
            .map(|id| c.label(id).to_owned())
            .collect()
    };
    assert_eq!(order(&w), ["A", "B", "A_{1}", "C"]);
    assert_eq!(w.construction_step(), 2);
    let again = Workbench::from_script(&w.snapshot_text()).unwrap();
    assert_eq!(order(&again), order(&w));
}

#[test]
fn a_copy_keeps_the_views_of_its_objects() {
    use crate::views::ViewId;
    let mut w = wb("A = (1, 1)\nB = (2, 2)\ns = Segment(A, B)\n");
    w.set_perspective("GD").unwrap();
    let id = |w: &Workbench, label: &str| w.construction().id(label).unwrap();
    let ids = [id(&w, "A"), id(&w, "s")];
    w.set_in_view(&ids, ViewId::Second, true);
    w.set_in_view(&ids[..1], ViewId::First, false);
    let mut clipboard = copy(&w, &["A", "B", "s"]);
    assert!(w.set_active_view(ViewId::Second));
    let views = |w: &Workbench, label: &str| ViewId::ALL.map(|v| w.in_view(id(w, label), v));
    for _ in 0..2 {
        let pasted = paste(&mut w, &mut clipboard);
        assert_eq!(pasted.len(), 3);
        for (label, old) in pasted.iter().zip(clipboard.labels().to_vec()) {
            assert_eq!(views(&w, label), views(&w, &old), "{label}");
        }
    }
}

/// A copy of the other output of a line takes the label of its original,
/// which moves to the next free index with what reads it
/// (`GeoElement.setLabel`); undo gives the original its label back.
#[test]
fn a_copied_output_takes_the_label_of_its_original() {
    let mut w = wb("A = (0, 0)\nk = Circle(A, 2)\nl: y = x\nS = Intersect(l, k)\nP = S_1 + (1, 0)");
    let x = |w: &Workbench, label: &str| {
        let c = w.construction();
        match c.value(c.id(label).unwrap()) {
            geo_kernel::Value::Point { x, .. } => x,
            other => panic!("{label} is {other:?}"),
        }
    };
    let first = x(&w, "S_{1}");
    let mut copied = copy(&w, &["S_{2}"]);
    let pasted = paste(&mut w, &mut copied);
    assert_eq!(pasted, ["S_{4}", "A_{1}", "k_{1}", "l_{1}", "S_{1}"]);
    assert!((x(&w, "S_{3}") - first).abs() < 1e-9);
    assert!((x(&w, "P") - x(&w, "S_{3}") - 1.0).abs() < 1e-9);
    assert!(w.undo());
    assert!((x(&w, "S_{1}") - first).abs() < 1e-9);
    assert!(w.construction().id("S_{3}").is_none());
    assert_eq!(
        w.construction().len(),
        wb("A = (0, 0)\nk = Circle(A, 2)\nl: y = x\nS = Intersect(l, k)\nP = S_1 + (1, 0)")
            .construction()
            .len()
    );
}

/// Deleting an object a fixed cell depends on leaves it undefined
/// (`removeOrSetUndefinedIfHasFixedDescendent`); the others go, in one undo
/// step.
#[test]
fn a_fixed_cell_keeps_what_it_reads() {
    let mut w = wb("A = (1, 2)\nB1 = x(A)\nC = (3, 4)\nD = C + (1, 1)");
    w.edit_property(
        &["B1".to_owned()],
        crate::properties::Field::Fixed,
        "true",
        None,
    )
    .unwrap();
    let depth = w.undo_depth().0;
    assert!(w.delete_objects(&["A".to_owned(), "C".to_owned()], false));
    let c = w.construction();
    let a = c.id("A").expect("A stays");
    assert!(!c.value(a).is_defined(), "{:?}", c.value(a));
    assert!(c.id("B1").is_some());
    assert!(c.id("C").is_none() && c.id("D").is_none());
    assert_eq!(w.undo_depth().0, depth + 1);
    assert!(w.undo());
    let c = w.construction();
    assert!(c.value(c.id("A").unwrap()).is_defined());
    assert!(c.id("D").is_some());
    // The Delete tool does the same (`ModeDeleteLocus`); the fixed cell
    // itself stays.
    let a = w.construction().id("A").unwrap();
    assert!(w.delete_or_set_undefined(a));
    let c = w.construction();
    assert!(!c.value(c.id("A").unwrap()).is_defined());
    let cell = c.id("B1").unwrap();
    assert!(!w.delete_or_set_undefined(cell));
    assert!(w.construction().id("B1").is_some());
}

#[test]
fn deletion_keeps_the_undefined_value_of_a_line_conic_or_list_in_the_journal() {
    for source in [
        "g: y = 2x\nB1 = Slope(g)",
        "g: x^2 + y^2 = 4\nB1 = Radius(g)",
        "g = {1, 2, 3}\nB1 = Length(g)",
    ] {
        let mut w = wb(source);
        w.edit_property(
            &["B1".to_owned()],
            crate::properties::Field::Fixed,
            "true",
            None,
        )
        .unwrap();
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id("g").unwrap())
        };
        assert!(value(&w).is_defined());
        w.set_scripts_allowed(true);
        w.run_command("Delete(g)").unwrap();
        assert!(!value(&w).is_defined(), "{source}");
        let mut saved = Workbench::default();
        saved.restore_text(&w.snapshot_text()).unwrap();
        assert!(!value(&saved).is_defined(), "{source}");
        assert!(w.undo());
        assert!(value(&w).is_defined());
        assert!(w.redo());
        assert!(!value(&w).is_defined(), "{source}");
    }
}

/// A regular polygon grows through its own output slots, which
/// `restore_boundary_labels` does not read. Its copy therefore takes new
/// labels in braces form and the original keeps its own label; a growing
/// boundary owner, whose line keeps its form, is the other case.
#[test]
fn a_pasted_regular_polygon_takes_new_labels() {
    let mut w = wb("A = (0, 0)\nB = (2, 0)\np = Polygon(A, B, 4)");
    let mut copied = copy(&w, &["p"]);
    let pasted = paste(&mut w, &mut copied);
    assert!(
        pasted.iter().all(|label| label.ends_with("_{1}")),
        "{pasted:?}"
    );
    assert!(pasted.contains(&"p_{1}".to_owned()), "{pasted:?}");
    // The original polygon and its outputs keep their labels.
    let c = w.construction();
    for label in ["p", "C", "D", "f", "g", "h", "i"] {
        assert!(c.id(label).is_some(), "{label}");
    }
}

#[test]
fn inserting_preserves_unused_source_labels_and_rewrites_dependents() {
    let source = wb("A = (1, 2)\nA_1 = (3, 4)\ns = Segment(A, A_1)");
    let mut target = wb("A = (5, 6)");
    let mut file = source.copy_for_insert().unwrap().unwrap();
    target.insert_objects(&mut file, false).unwrap();
    let c = target.construction();
    let points = ["A_{2}", "A_1"].map(|label| c.id(label).unwrap());
    assert_eq!(c.point(points[0]), Some((1.0, 2.0)));
    assert_eq!(c.point(points[1]), Some((3.0, 4.0)));
    assert_eq!(
        c.segment_endpoints(c.id("s").unwrap()),
        Some((points[0], points[1]))
    );
}

#[test]
fn overwriting_removes_old_dependents_and_is_one_undo_step() {
    let source = wb("A = (1, 2)\nB = (1, 3)\ns = Segment(A, B)");
    let mut target = wb("A = (5, 6)\nb = x(A)");
    let original = state(&target);
    let mut file = source.copy_for_insert().unwrap().unwrap();
    target.insert_objects(&mut file, true).unwrap();
    let c = target.construction();
    assert_eq!(c.point(c.id("A").unwrap()), Some((1.0, 2.0)));
    assert!(c.id("b").is_none());
    assert!(c.id("s").is_some());
    assert!(target.undo());
    assert_eq!(state(&target), original);
    assert!(target.redo());
    assert!(target.construction().id("s").is_some());
}

/// What the removal of the old object drops must not be what the new one of
/// its label brings.
#[test]
fn an_object_that_overwrites_another_keeps_its_own_properties() {
    use geo_kernel::script::saved::Property;
    let source = || {
        let mut w = wb("t = 2\nA1 = 3\nf(x) = t x\nB1 = A1 + 1\nC = (1, 1)");
        let mut style = w
            .construction()
            .appearance(w.construction().id("C").unwrap())
            .clone();
        style.caption = Some("new".into());
        let property = Property::Appearance {
            label: "C".into(),
            style: Box::new(style),
        };
        property.apply(&mut w.construction).unwrap();
        w.log.record_saved_property(property);
        w
    };
    let mut target = wb("t = 5\nA1 = 7\nC = (4, 4)\nold = t + A1");
    target.toggle_visible(target.construction().id("C").unwrap());
    let before = state(&target);
    let mut file = source().copy_for_insert().unwrap().unwrap();
    target.insert_objects(&mut file, true).unwrap();
    let after = state(&target);
    let caption = |w: &Workbench| {
        let c = w.construction();
        c.appearance(c.id("C").unwrap()).caption.clone()
    };
    let mut restored = Workbench::default();
    restored.restore_text(&target.snapshot_text()).unwrap();
    for doc in [&target, &restored] {
        assert_eq!(state(doc), state(&source()));
        assert_eq!(caption(doc).as_deref(), Some("new"));
    }
    assert!(target.undo());
    assert_eq!(state(&target), before);
    assert!(target.redo());
    assert_eq!(state(&target), after);
    assert_eq!(caption(&target).as_deref(), Some("new"));
}

/// `CopyPasteD.insertFrom` removes the old object first, so the new one
/// takes no place in the construction protocol from it.
#[test]
fn an_object_that_overwrites_another_comes_after_its_inputs() {
    let source = wb("P = (5, 5)\nQ = (6, 6)\nC = Midpoint(P, Q)");
    let order = protocol_labels;
    let insert = |w: &mut Workbench, overwrite: bool, expected: &[&str]| {
        let before = order(w);
        let mut file = source.copy_for_insert().unwrap().unwrap();
        w.insert_objects(&mut file, overwrite).unwrap();
        assert_eq!(order(w), expected);
        let mut restored = Workbench::default();
        restored.restore_text(&w.snapshot_text()).unwrap();
        assert_eq!(order(&restored), expected);
        assert!(w.undo());
        assert_eq!(order(w), before);
        assert!(w.redo());
        assert_eq!(order(w), expected);
    };
    // The order is written down once an element was moved.
    let mut target = wb("A = (0, 0)\nB = (1, 1)\nC = (2, 2)");
    assert!(target.move_protocol_element(2, 0));
    assert_eq!(order(&target), ["C", "A", "B"]);
    insert(&mut target, true, &["A", "B", "P", "Q", "C"]);
    // Nor from an object that was deleted before.
    assert!(target.undo());
    assert!(target.delete(target.construction().id("C").unwrap()));
    insert(&mut target, false, &["A", "B", "P", "Q", "C"]);
    // The object created last does not take the new ones along to where it
    // was moved.
    let mut target = wb("A = (0, 0)\nB = (1, 1)\nC = (2, 2)\nD = (3, 3)");
    assert!(target.move_protocol_element(3, 0));
    insert(&mut target, true, &["D", "A", "B", "P", "Q", "C"]);
    let mut target = wb("A = (0, 0)\nB = (1, 1)\nD = (3, 3)");
    assert!(target.move_protocol_element(2, 0));
    insert(&mut target, false, &["D", "A", "B", "P", "Q", "C"]);
    // New objects follow the current step.
    let mut target = wb("A = (0, 0)\nC = (2, 2)\nB = (1, 1)");
    assert!(target.set_construction_step(1));
    insert(&mut target, true, &["A", "P", "Q", "C", "B"]);
}

/// The labels in protocol order, each after all it reads.
fn protocol_labels(w: &Workbench) -> Vec<String> {
    let c = w.construction();
    let labels: Vec<_> = c
        .protocol_elements()
        .map(|id| c.label(id).to_owned())
        .collect();
    assert!(c.protocol_can_be_read_in_order(), "{labels:?}");
    labels
}

/// The object created last was moved before the slider that the copy reads.
#[test]
fn a_copy_comes_last_in_a_rearranged_protocol() {
    let mut w = wb("a = 1\nP = (a, 0)\nB = (1, 1)");
    assert!(w.move_protocol_element(2, 0));
    let mut copied = copy(&w, &["P"]);
    assert_eq!(paste(&mut w, &mut copied), ["P_{1}"]);
    assert_eq!(protocol_labels(&w), ["B", "a", "P", "P_{1}"]);
}

/// A paste labels the selected objects first, then what they read.
#[test]
fn copies_at_an_earlier_step_keep_the_order_of_their_creation() {
    let source = wb("P = (0, 0)\nQ = (1, 1)\ns = Segment(P, Q)");
    let mut copied = copy(&source, &["s"]);
    let mut w = wb("A = (5, 5)\nB = (6, 6)");
    assert!(w.set_construction_step(0));
    assert_eq!(w.paste_objects(&mut copied).unwrap(), ["s", "P", "Q"]);
    assert_eq!(protocol_labels(&w), ["A", "P", "Q", "s", "B"]);
    assert_eq!(w.construction_step(), 3);
}
