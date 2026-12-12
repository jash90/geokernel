//! The slider tab of an angle slider (`SliderPropertiesPanelD` for a
//! `GeoAngle`): each control is changed in the window, saved, read back and
//! compared with the file GeoGebra saved for the same change. The interval
//! and the increment show in degrees (`SliderModel`, `AnimationStepModel`:
//! `formatAngle`) and are saved as typed.

use super::property_window::{offered, open, reopened, round_trip, set, type_into, witness};
use super::*;
use geo_app_core::properties::Field;

#[test]
fn the_slider_tab_edits_an_angle_slider_as_the_reference_saves_it() {
    use Field::*;
    let mut h = harness("α = Slider(-10°, 10°, 2°)\nβ = 2α");
    open(&mut h, "α");
    for field in [
        Animating,
        SliderMin,
        SliderMax,
        SliderWidth,
        SliderFixed,
        SliderHorizontal,
        SliderKnob,
        SliderStep,
        AnimationSpeed,
        AnimationMode,
        Absolute,
    ] {
        assert!(offered(&h, field), "{field:?}");
    }
    assert_eq!(h.state().wb.property_value(id(&h, "α"), SliderMin), "-10°");
    assert_eq!(h.state().wb.property_value(id(&h, "α"), SliderStep), "2°");
    // as in the reference case: the width of 150 px is reset when the track leaves the screen
    set(&mut h, SliderWidth, "150");
    round_trip(
        &mut h,
        &witness("saved-angle-slider-001"),
        &[
            ("α", SliderMin, "0°"),
            ("α", SliderMax, "360°"),
            ("α", SliderStep, "5°"),
            ("α", AnimationSpeed, "2"),
            ("α", AnimationMode, "1"),
            ("α", SliderHorizontal, "false"),
            ("α", SliderKnob, "7"),
            ("α", Absolute, "false"),
            ("α", PositionX, "2"),
            ("α", PositionY, "-3"),
        ],
    );
    // a track put in the world is 4 units long, as the reference makes it
    let alpha = witness("saved-angle-slider-001");
    let alpha_id = alpha.construction().id("α").unwrap();
    assert_eq!(alpha.property_value(alpha_id, SliderWidth), "4");
    assert_eq!(h.state().wb.property_value(id(&h, "α"), SliderWidth), "4");
    // the angle stays an angle, its file keeps the degrees as typed
    let c = h.state().wb.construction();
    assert_eq!(c.kind(id(&h, "α")), geo_kernel::kernel::Kind::Angle);
    let [_, archive] = reopened(&h.state().wb);
    let c = archive.construction();
    let alpha = c.id("α").unwrap();
    assert_eq!(c.kind(alpha), geo_kernel::kernel::Kind::Angle);
    assert_eq!(
        c.slider_bound_sources(alpha),
        [Some("0°".into()), Some("360°".into())]
    );
    assert_eq!(c.slider_style(alpha).step, Some(5f64.to_radians()));
}

/// `GeoNumeric.setAbsoluteScreenLocActive`: the track takes the default
/// length of where it goes, 4 units in the world and on the screen 180 px for
/// an angle and 200 px for a number (from the source; the recording covers
/// the way into the world of an angle).
#[test]
fn the_absolute_position_puts_the_track_back_to_its_default_length() {
    use Field::*;
    for (label, script, on_screen) in [
        ("α", "α = Slider(0°, 90°)", "180"),
        ("a", "a = Slider(0, 5)", "200"),
    ] {
        let mut h = harness(script);
        open(&mut h, label);
        set(&mut h, SliderWidth, "150");
        set(&mut h, Absolute, "false");
        assert_eq!(h.state().wb.property_value(id(&h, label), SliderWidth), "4");
        set(&mut h, SliderWidth, "6");
        set(&mut h, Absolute, "true");
        assert_eq!(
            h.state().wb.property_value(id(&h, label), SliderWidth),
            on_screen,
            "{label}"
        );
    }
}

#[test]
fn an_angle_slider_keeps_both_screen_coordinates_after_reopening() {
    use Field::*;
    let mut h = harness("α = Slider(0°, 180°, 15°)");
    open(&mut h, "α");
    set(&mut h, PositionX, "101");
    set(&mut h, PositionY, "202");
    round_trip(
        &mut h,
        &witness("saved-angle-slider-002"),
        &[("α", PositionX, "38"), ("α", PositionY, "58")],
    );
    for restored in reopened(&h.state().wb) {
        let c = restored.construction();
        let style = c.slider_style(c.id("α").unwrap());
        assert!(style.absolute);
        assert_eq!(style.position, Some((38.0, 58.0)));
    }
}

#[test]
fn an_angle_slider_plays_from_the_basic_tab_and_takes_a_named_end() {
    use Field::*;
    let mut h = harness("α = Slider(0°, 180°, 15°)\na = 3");
    round_trip(
        &mut h,
        &witness("saved-angle-slider-002"),
        &[
            ("α", SliderMin, "-90°"),
            ("α", SliderMax, "a"),
            ("α", AnimationMode, "2"),
            ("α", Animating, "true"),
        ],
    );
    assert!(h.state().wb.is_animating());
    // the track takes a colour of its own and keeps it
    open(&mut h, "α");
    assert!(offered(&h, SliderTrackColor));
    set(&mut h, SliderTrackColor, "#0A0B0C");
    for restored in reopened(&h.state().wb) {
        let alpha = restored.construction().id("α").unwrap();
        assert_eq!(restored.property_value(alpha, SliderTrackColor), "#0A0B0C");
    }
    // a decreasing angle steps down by its increment of 15°
    let before = angle(&h, "α");
    h.state_mut().wb.set_animation_running(true);
    let mut frames = 0;
    while !h.state_mut().wb.animate(30.0) {
        frames += 1;
        assert!(frames < 100, "the angle does not move");
    }
    let step = before - angle(&h, "α");
    assert!((step - 15f64.to_radians()).abs() < 1e-9, "{step}");
    for restored in reopened(&h.state().wb) {
        assert!(restored.is_animating());
    }
}

#[test]
fn radian_ends_and_increments_show_in_degrees_and_are_saved_as_typed() {
    use Field::*;
    let mut h = harness("α = Slider(0°, 90°)");
    let reference = witness("saved-angle-slider-003");
    open(&mut h, "α");
    for (field, typed, shown) in [
        (SliderMin, "0.5", "28.64788976°"),
        (SliderMax, "pi", "180°"),
        (SliderStep, "0.1", "5.72957795°"),
    ] {
        let depth = h.state().wb.undo_depth().0;
        super::property_window::click_tab(&mut h, field.tab());
        let label = field.label_for(h.state().wb.construction(), id(&h, "α"));
        type_into(&mut h, label, typed);
        assert_eq!(h.state().wb.undo_depth().0, depth + 1, "{field:?}");
        assert_eq!(h.state().wb.property_value(id(&h, "α"), field), shown);
        let alpha = reference.construction().id("α").unwrap();
        assert_eq!(reference.property_value(alpha, field), shown, "reference");
    }
    set(&mut h, SliderWidth, "220");
    // a slider of angles is fixed, as the reference's default angle is
    let alpha = reference.construction().id("α").unwrap();
    assert_eq!(reference.property_value(alpha, SliderFixed), "true");
    assert_eq!(
        h.state().wb.property_value(id(&h, "α"), SliderFixed),
        "true"
    );
    set(&mut h, SliderFixed, "false");
    for restored in reopened(&h.state().wb) {
        let c = restored.construction();
        let alpha = c.id("α").unwrap();
        assert_eq!(restored.property_value(alpha, SliderMin), "28.64788976°");
        assert_eq!(restored.property_value(alpha, SliderMax), "180°");
        assert_eq!(restored.property_value(alpha, SliderStep), "5.72957795°");
        assert_eq!(restored.property_value(alpha, SliderWidth), "220");
        assert_eq!(restored.property_value(alpha, SliderFixed), "false");
    }
    let [_, archive] = reopened(&h.state().wb);
    let c = archive.construction();
    let alpha = c.id("α").unwrap();
    assert_eq!(
        c.slider_bound_sources(alpha),
        [Some("0.5".into()), Some("pi".into())]
    );
    assert_eq!(c.slider_style(alpha).step, Some(0.1));
}

#[test]
fn the_slider_dialog_angle_shows_its_interval_in_degrees() {
    use Field::*;
    let mut h = harness("");
    h.state_mut().select_tool(Tool::Slider);
    let canvas = |x, y| at(ALGEBRA_WIDTH + SPLITTER + x, TOOLBAR_HEIGHT + y);
    click(&mut h, canvas(100.0, 100.0));
    h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Kąt")
        .click();
    h.run();
    h.get_by_label("OK").click();
    h.run();
    open(&mut h, "α");
    let alpha = id(&h, "α");
    let wb = &h.state().wb;
    assert_eq!(wb.property_value(alpha, SliderMin), "0°");
    assert_eq!(wb.property_value(alpha, SliderMax), "360°");
    assert_eq!(wb.property_value(alpha, SliderStep), "1°");
    assert_eq!(wb.property_value(alpha, SliderWidth), "180");
    set(&mut h, SliderMax, "90°");
    assert!((angle(&h, "α") - std::f64::consts::FRAC_PI_4).abs() < 1e-12);
    set(&mut h, SliderMax, "30°");
    // the interval moves the value; the slider stays an angle
    assert!((angle(&h, "α") - std::f64::consts::FRAC_PI_6).abs() < 1e-12);
    let c = h.state().wb.construction();
    assert!(matches!(c.def(id(&h, "α")), geo_kernel::Def::Angle(_)));
}

fn id(h: &Harness<'_, App>, label: &str) -> geo_kernel::kernel::Id {
    h.state().wb.construction().id(label).unwrap()
}

fn angle(h: &Harness<'_, App>, label: &str) -> f64 {
    match h.state().wb.construction().value(id(h, label)) {
        Value::Number(v) => v,
        other => panic!("{label} is {other:?}"),
    }
}

#[test]
fn a_typed_angle_slider_has_the_track_of_the_slider_command() {
    use Field::*;
    // `CmdSlider`: the name and value, a track 10 thick at an opacity of 100,
    // as the reference saved them
    let mut wb = geo_app_core::workbench::Workbench::default();
    wb.run_line("α = Slider(0°, 180°, 15°)").unwrap();
    let alpha = wb.construction().id("α").unwrap();
    let reference = witness("saved-angle-slider-002");
    let saved = reference.construction().id("α").unwrap();
    for (field, value) in [(LabelMode, "1"), (Thickness, "5"), (LineOpacity, "39")] {
        assert_eq!(reference.property_value(saved, field), value, "{field:?}");
        assert_eq!(wb.property_value(alpha, field), value, "{field:?}");
    }
}
