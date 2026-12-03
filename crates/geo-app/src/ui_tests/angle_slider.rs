//! The angle slider: the slider dialog's Angle choice (`SliderDialogD`,
//! `rbAngle`) makes a free angle with an interval, which is drawn, hit and
//! dragged as a slider (`DrawSlider` draws a `GeoAngle` as a `GeoNumeric`).

use super::*;
use geo_kernel::kernel::Kind;
use std::f64::consts::{FRAC_PI_4, PI, TAU};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn angle_value(h: &Harness<'_, App>, label: &str) -> f64 {
    let c = h.state().wb.construction();
    let id = c.id(label).unwrap();
    assert_eq!(c.kind(id), Kind::Angle, "{label} stays an angle");
    match c.value(id) {
        Value::Number(v) => v,
        other => panic!("{label} is {other:?}"),
    }
}

#[test]
fn the_slider_dialog_makes_an_angle_slider_that_drags_in_degrees() {
    let mut h = harness("");
    h.state_mut().select_tool(Tool::Slider);
    let canvas = |x, y| at(ALGEBRA_WIDTH + SPLITTER + x, TOOLBAR_HEIGHT + y);
    click(&mut h, canvas(100.0, 100.0));
    h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Kąt")
        .click();
    h.run();
    assert_eq!(h.state().control_fields, ["0", "360", "1"]);
    assert_eq!(h.state().slider_width, "180");
    h.get_by_label("OK").click();
    h.run();
    let c = h.state().wb.construction();
    let id = c.id("α").expect("an angle slider is named α");
    assert_eq!(c.kind(id), Kind::Angle);
    let (min, max) = c.slider_interval(id).unwrap();
    assert!(close(min, 0.0) && close(max, TAU));
    let style = c.slider_style(id);
    assert!(close(style.step.unwrap(), PI / 180.0));
    assert_eq!((style.width, style.position), (180.0, Some((100.0, 100.0))));
    assert!(close(angle_value(&h, "α"), FRAC_PI_4));
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    assert!(geo_app_core::hit::is_slider(c, id));

    // The knob sits at 45° of 360° along the 180 px track; the drag to
    // its middle snaps to 180°.
    h.state_mut().select_tool(Tool::Move);
    drag(&mut h, canvas(122.5, 100.0), canvas(190.0, 100.0));
    assert!(close(angle_value(&h, "α"), PI));
    assert_eq!(h.state().wb.undo_depth(), (2, 0));
    assert!(h.state_mut().undo());
    assert!(close(angle_value(&h, "α"), FRAC_PI_4));
    assert!(h.state_mut().redo());
    assert!(close(angle_value(&h, "α"), PI));

    // A saved file keeps the angle, its interval and its track.
    let bytes = h.state().wb.export_ggb(None).unwrap();
    let mut wb = Workbench::from_script("").unwrap();
    wb.load_bytes(&bytes, "angle.ggb").unwrap();
    let c = wb.construction();
    let id = c.id("α").unwrap();
    assert_eq!(c.kind(id), Kind::Angle);
    let (min, max) = c.slider_interval(id).unwrap();
    assert!(close(min, 0.0) && close(max, TAU));
    assert_eq!(c.slider_style(id).width, 180.0);
    assert!(geo_app_core::hit::is_slider(c, id));
}

#[test]
fn an_angle_slider_shows_its_value_in_degrees() {
    let bounds = geo_kernel::script::saved::Property::SliderBounds {
        label: "α".into(),
        bounds: [Some("0".into()), Some("6.283185307179586".into())],
    };
    let h = harness(&format!(
        "α = $saved(0.5235987755982988 rad, 30°)\n{bounds}"
    ));
    let c = h.state().wb.construction();
    let id = c.id("α").unwrap();
    assert_eq!(c.slider_label(id, PI / 6.0), "α = 30°");
}
