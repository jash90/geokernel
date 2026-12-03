//! What the canvas paints and hits for the values a saved file gives and
//! the properties window changes.

use super::property_window::{harness_of, reopened, witness};
use super::*;

/// `DrawButtonWidget` draws a button at `getAbsoluteScreenLocX`, its label
/// offset: a button a file placed is drawn, hit and exported there, not at
/// the corner of the view.
#[test]
fn a_saved_button_is_drawn_and_hit_at_its_place() {
    use geo_app_core::hit::{self, HitType, Reach};
    let wb = witness("saved-element-properties-001");
    let [native, archive] = reopened(&wb);
    let t = crate::view::Camera::STANDARD.transform(800.0, 600.0);
    for wb in [&wb, &native, &archive] {
        let c = wb.construction();
        let b = c.id("b").unwrap();
        assert_eq!(c.button_rect(b)[..2], [24.0, 45.0]);
        assert_eq!(wb.label_offset(b), Some((24.0, 45.0)));
        let at = |p| hit::hit(c, b, &t, p, 4.0, &Reach::square(4.0));
        assert_eq!(at((30.0, 50.0)), Some(HitType::Filling));
        assert_eq!(at((5.0, 5.0)), None);
        // the SVG writer, without the offsets of the workbench
        let svg = geo_kernel::svg::render(c, geo_kernel::svg::View::fit(c), 800, 600);
        assert!(svg.contains(r#"<rect x="24.00" y="45.00""#), "{svg}");
    }
    // the canvas draws it there, and where the window moves it
    let mut h = harness_of(witness("saved-element-properties-001"));
    let place = |h: &Harness<'_, App>| {
        h.get_all_by_label("Apply")
            .map(|node| node.rect().min)
            .find(|at| at.x > ALGEBRA_WIDTH)
            .unwrap()
    };
    let saved = place(&h);
    let b = h.state().wb.construction().id("b").unwrap();
    h.state_mut().wb.set_label_offset(b, (124.0, 145.0));
    h.run();
    assert_eq!(place(&h) - saved, egui::vec2(100.0, 100.0));
}
