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

#[test]
fn dragging_a_button_keeps_its_pointer_offset_and_has_one_undo_step() {
    let mut h = harness_of(witness("saved-element-properties-001"));
    let top_left = h.state().view.unwrap().0.min;
    let from = Pos2::new(top_left.x + 30.0, top_left.y + 52.0);
    drag(&mut h, from, from + egui::vec2(60.0, 35.0));
    let wb = &mut h.state_mut().wb;
    let button = wb.construction().id("b").unwrap();
    assert_eq!(wb.label_offset(button), Some((84.0, 80.0)));
    assert!(wb.undo());
    let button = wb.construction().id("b").unwrap();
    assert_eq!(wb.label_offset(button), Some((24.0, 45.0)));
}

/// `DrawDropDownList.onMouseDown` opens the options under the box, and
/// `DrawOptions.chooseItem` selects one (`setSelectedIndexUpdate`) as one
/// undo step, the list the window turned into a drop-down list included.
#[test]
fn a_click_on_a_drop_down_list_opens_its_options_and_one_selects_it() {
    let mut h = harness("L = {7, 8, 9}");
    h.state_mut()
        .wb
        .edit_property(
            &["L".to_owned()],
            geo_app_core::properties::Field::ListAsCombo,
            "true",
            None,
        )
        .unwrap();
    h.run();
    let list = h.state().wb.construction().id("L").unwrap();
    let rect = h
        .state()
        .input_box_rects
        .iter()
        .find(|(id, _)| *id == list)
        .map(|&(_, rect)| rect)
        .expect("the box is painted");
    let centre = Pos2::new(
        (rect.min.x + rect.max.x) / 2.0,
        (rect.min.y + rect.max.y) / 2.0,
    );
    click(&mut h, centre);
    h.run();
    assert_eq!(h.state().open_drop_down, Some(list));
    let (steps, _) = h.state().wb.undo_depth();
    h.get_by_label("9").click();
    h.run();
    let c = h.state().wb.construction();
    assert_eq!(c.appearance(list).selected_index, Some(2));
    assert_eq!(h.state().open_drop_down, None);
    assert_eq!(h.state().wb.undo_depth().0, steps + 1);
}

/// `wrapMousePressed` hands a press on the box of a drop-down list to the
/// list in every tool (`getComboBoxHit`): the point tool opens the options
/// and places no point.
#[test]
fn a_drop_down_list_opens_in_any_tool() {
    let mut h = harness("L = {7, 8, 9}");
    h.state_mut()
        .wb
        .edit_property(
            &["L".to_owned()],
            geo_app_core::properties::Field::ListAsCombo,
            "true",
            None,
        )
        .unwrap();
    h.state_mut().tool.set_tool(Tool::Point);
    h.run();
    let list = h.state().wb.construction().id("L").unwrap();
    let rect = h
        .state()
        .input_box_rects
        .iter()
        .find(|(id, _)| *id == list)
        .map(|&(_, rect)| rect)
        .expect("the box is painted in the point tool");
    let centre = Pos2::new(
        (rect.min.x + rect.max.x) / 2.0,
        (rect.min.y + rect.max.y) / 2.0,
    );
    click(&mut h, centre);
    h.run();
    assert_eq!(h.state().open_drop_down, Some(list));
    assert_eq!(labels(&h), ["L"], "no point is placed");
    assert_eq!(h.state().selected_labels(), ["L"]);
    click(&mut h, centre);
    h.run();
    assert_eq!(h.state().open_drop_down, None);
    assert_eq!(labels(&h), ["L"]);
    // an option the pointer chooses over the canvas places no point either
    click(&mut h, centre);
    h.run();
    let (steps, _) = h.state().wb.undo_depth();
    let option = h.get_by_label("9").rect().center();
    click(&mut h, option);
    h.run();
    let c = h.state().wb.construction();
    assert_eq!(c.appearance(list).selected_index, Some(2));
    assert_eq!(h.state().open_drop_down, None);
    assert_eq!(labels(&h), ["L"]);
    assert_eq!(h.state().wb.undo_depth().0, steps + 1);
}
