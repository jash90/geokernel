//! The animation of a file: what a saved `.ggb` says about a playing
//! slider or point, a speed expression and a random slider, and what the
//! export says again.

use super::*;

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
