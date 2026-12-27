//! The context menus of the graphics view: a secondary click and Shift+F10.

use super::*;
use egui_kittest::kittest::Queryable;

fn secondary_click(h: &mut Harness<'_, App>, pos: Pos2) {
    moved(h, pos);
    press(h, pos, true, PointerButton::Secondary);
    press(h, pos, false, PointerButton::Secondary);
    h.run();
}

#[test]
fn a_secondary_click_on_a_point_opens_its_menu_and_hides_it() {
    let mut h = harness("A = (1, 1)\nB = (-2, 1)");
    secondary_click(&mut h, world(1.0, 1.0));
    assert_eq!(h.state().selected_labels(), ["A"]);
    h.get_by_label("Punkt A");
    h.get_by_label("Pokaż obiekt").click();
    h.run();
    let app = h.state();
    let a = app.wb.construction().id("A").unwrap();
    assert_eq!(
        app.wb
            .property_value(a, geo_app_core::properties::Field::Visible),
        "false"
    );
    assert!(app.context_menu.is_none());
    assert_eq!(app.wb.undo_depth(), (1, 0));
}

#[test]
fn the_box_plot_menu_hides_the_drawing_and_the_keyboard_menu_brings_it_back() {
    let mut h = harness("box = BoxPlot(1,1,{1,2,3,4,5})");
    let chart = h.state().wb.construction().id("box").unwrap();
    // Hit the median inside the box.
    secondary_click(&mut h, world(3.0, 1.0));
    assert_eq!(h.state().selected_labels(), ["box"]);
    h.get_by_label("Pokaż obiekt").click();
    h.run();
    assert!(!h.state().wb.is_euclidian_visible(chart));
    assert!(h.state().context_menu.is_none());
    assert_eq!(h.state().wb.undo_depth(), (1, 0));
    h.state_mut().select_only(Some(chart));
    h.key_press_modifiers(Modifiers::SHIFT, egui::Key::F10);
    h.run();
    h.get_by_label("Pokaż obiekt").click();
    h.run();
    assert!(h.state().wb.is_euclidian_visible(chart));
    assert_eq!(h.state().wb.undo_depth(), (2, 0));
    assert!(h.state_mut().undo());
    h.run();
    assert!(!h.state().wb.is_euclidian_visible(chart));
}

#[test]
fn hiding_a_box_plot_exposes_the_segment_menu_at_the_same_position() {
    let chart = "box = BoxPlot(1,1,{1,2,3,4,5})";
    let segment = "s = Segment((2,0.5),(4,0.5))";
    for script in [format!("{chart}\n{segment}"), format!("{segment}\n{chart}")] {
        let mut h = harness(&script);
        let at = world(2.5, 0.5);
        secondary_click(&mut h, at);
        assert_eq!(h.state().selected_labels(), ["box"]);
        h.get_by_label("Pokaż obiekt").click();
        h.run();
        secondary_click(&mut h, at);
        assert_eq!(h.state().selected_labels(), ["s"]);
        h.get_by_label("Pokaż obiekt");
        assert_eq!(h.state().wb.undo_depth(), (1, 0));
    }
}

#[test]
fn a_secondary_click_on_the_empty_view_opens_the_view_menu() {
    let mut h = harness("A = (1, 1)");
    secondary_click(&mut h, world(3.0, -3.0));
    h.get_by_label("Grafika");
    let grid = h.state().decor.grid;
    h.get_by_label("Siatka").click();
    h.run();
    assert_eq!(h.state().decor.grid, !grid);
    // a click elsewhere closes a menu without choosing a row
    secondary_click(&mut h, world(3.0, -3.0));
    click(&mut h, world(-4.0, 2.0));
    assert!(h.state().context_menu.is_none());
}

#[test]
fn shift_f10_opens_the_menu_of_the_selection_and_rename_renames() {
    let mut h = harness("A = (1, 1)");
    let a = h.state().wb.construction().id("A").unwrap();
    h.state_mut().select_only(Some(a));
    h.key_press_modifiers(Modifiers::SHIFT, egui::Key::F10);
    h.run();
    h.get_by_label("Zmień nazwę").click();
    h.run();
    h.state_mut().rename.as_mut().unwrap().text = "P".into();
    h.get_by_label("OK").click();
    h.run();
    assert!(h.state().rename.is_none());
    assert!(h.state().wb.construction().id("P").is_some());
}
