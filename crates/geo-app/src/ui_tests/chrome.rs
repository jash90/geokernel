//! The window chrome: toolbar, drop-downs, menus, style bar and keyboard.

use super::*;

#[test]
fn a_toolbar_button_selects_the_tool_its_group_shows() {
    let mut h = harness("A = (0, 0)\n");
    // The first button is "move", the second "point".
    click(&mut h, group_button(1));
    assert_eq!(h.state().tool.tool(), Tool::Point);
    // The drop-down opened by the click is closed by the click in the view.
    click(&mut h, world(3.0, 3.0));
    assert_eq!(labels(&h), ["A", "B"]);
    click(&mut h, group_button(0));
    assert_eq!(h.state().tool.tool(), Tool::Move);
}

#[test]
fn a_group_drop_down_picks_a_tool_and_the_button_shows_it_after() {
    let mut h = harness("A = (0, 0)\n");
    click(&mut h, group_button(2));
    assert_eq!(h.state().tool.tool(), Tool::Line);
    h.get_by_label("Półprosta").click();
    h.run();
    assert_eq!(h.state().tool.tool(), Tool::Ray);
    assert_eq!(h.state().toolbar.groups[2].shown, Item::Tool(Tool::Ray));
    assert!(h.query_by_label("Odcinek").is_none(), "the list closed");
    // Every group's list names every tool of the group.
    let groups: Vec<Vec<Tool>> = h
        .state()
        .toolbar
        .groups
        .iter()
        .map(|group| {
            let tools = group.items().filter_map(|item| match item {
                Item::Tool(tool) => Some(tool),
                _ => None,
            });
            tools.collect()
        })
        .collect();
    for (i, group) in groups.iter().enumerate().filter(|(_, g)| g.len() > 1) {
        h.state_mut().select_tool(Tool::Move);
        click(&mut h, group_button(i));
        for tool in group.iter().skip(1) {
            assert!(
                h.query_all_by_label(tool.caption()).next().is_some(),
                "{tool:?} is missing in group {i}"
            );
        }
        h.key_press(egui::Key::Escape);
        h.run();
    }
}

#[test]
fn the_input_row_brings_up_the_keyboard_and_its_keys_type() {
    let mut h = harness("A = (0, 0)\n");
    assert!(!h.state().keyboard.open);
    click(&mut h, row_body(ROW));
    assert!(h.state().keyboard.open, "focus on the input row opens it");
    h.get_by_label("ABC").click();
    h.run();
    assert_eq!(h.state().keyboard.tab, crate::keyboard::Tab::Letters);
    h.get_by_label("123").click();
    h.run();
    for key in ["(", "1", ",", "2", ")"] {
        h.get_by_label(key).click();
        h.run();
    }
    assert_eq!(h.state().input, "(1,2)");
    h.get_by_label("Zatwierdź").click();
    h.run();
    assert_eq!(labels(&h), ["A", "B"]);
    assert!(h.state().input.is_empty());
    // Escape leaves the field and puts the keyboard away.
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().keyboard.open);
}

#[test]
fn algebra_escape_dismisses_completion_without_leaving_the_field() {
    let mut h = harness("A = (0, 0)\nB = (4, 2)");
    click(&mut h, row_body(2.0 * ROW));
    h.event(Event::Text("M = Midp".into()));
    h.run();
    h.get_by_label("Midpoint( <Point>, <Point> )");
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().input, "M = Midp");
    assert!(h.query_by_label("Midpoint( <Point>, <Point> )").is_none());
    h.event(Event::Text("oint".into()));
    h.run();
    for _ in 0..3 {
        h.key_press(egui::Key::ArrowDown);
        h.run();
    }
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().input, "M = Midpoint( <Point>, <Point> )");
    h.event(Event::Text("A".into()));
    h.run();
    h.key_press(egui::Key::Tab);
    h.run();
    h.event(Event::Text("B".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let c = h.state().wb.construction();
    assert_eq!(c.value(c.id("M").unwrap()), Value::Point { x: 2.0, y: 1.0 });
}

#[test]
fn the_keyboard_uses_its_saved_size() {
    use geo_app_core::options::{Dialog, Opt, Page};
    use geo_app_core::preferences::Store;
    let mut h = harness("A = (0, 0)\n");
    h.state_mut().options = Some(Dialog {
        page: Page::Program,
        ..Dialog::default()
    });
    h.run_steps(8);
    for (option, value) in [(Opt::KeyboardWidth, "420"), (Opt::KeyboardHeight, "180")] {
        super::property_window::type_into(&mut h, option.label(), value);
        assert_eq!(h.state().wb.option_value(option), value);
    }
    let directory =
        std::env::temp_dir().join(format!("geokernel-keyboard-size-{}", std::process::id()));
    let store = Store::new(&directory);
    store.save(&h.state().wb.preferences()).unwrap();
    let mut wb = Workbench::from_script("A = (0, 0)").unwrap();
    wb.set_preferences(store.load());
    wb.take_preferred_options();
    std::fs::remove_dir_all(directory).unwrap();
    let mut h = super::property_window::harness_of(wb);
    click(&mut h, row_body(ROW));
    let rect = h.state().regions.keyboard.unwrap();
    assert_eq!((rect.width(), rect.height()), (420.0, 180.0));
    h.get_by_label("2").click();
    h.run();
    assert_eq!(h.state().input, "2");
}

#[test]
fn the_style_bar_switches_grid_and_axes() {
    let mut h = harness("A = (0, 0)\n");
    h.get_by_label("Pasek stylu").click();
    h.run();
    assert!(h.state().style_bar);
    h.get_by_label("Siatka").click();
    h.run();
    assert!(!h.state().decor.grid && h.state().decor.axes);
    h.get_by_label("Osie").click();
    h.run();
    assert!(!h.state().decor.grid && !h.state().decor.axes);
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().style_bar);
    assert_eq!(labels(&h), ["A"]);
}

#[test]
fn hiding_the_toolbar_leaves_a_separate_menu_bar() {
    let mut h = harness("A = (0, 0)\n");
    h.state_mut()
        .wb
        .set_bar(geo_app_core::window::Bar::Toolbar, "false")
        .unwrap();
    h.run();
    let regions = h.state().regions;
    assert_eq!(regions.toolbar, geo_app_core::geom::Rect::ZERO);
    let menu = regions.menu_bar.unwrap();
    assert_eq!(regions.graphics.top(), menu.bottom());
    h.get_by_label("Widok").click();
    h.run();
    h.get_by_label("Siatka").click();
    h.run();
    assert!(!h.state().decor.grid);
}

#[test]
fn the_main_menu_switches_grid_and_axes() {
    let mut h = harness("A = (0, 0)\n");
    h.get_by_label("Menu").click();
    h.run();
    h.get_by_label("Siatka").click();
    h.run();
    assert!(!h.state().decor.grid && h.state().decor.axes);
    // The menu closes after a choice; open it again.
    h.get_by_label("Menu").click();
    h.run();
    h.get_by_label("Osie").click();
    h.run();
    assert!(!h.state().decor.grid && !h.state().decor.axes);
    assert_eq!(labels(&h), ["A"]);
}

#[test]
fn the_toolbar_undo_and_redo_buttons_work() {
    let mut h = harness("A = (0, 0)\n");
    h.state_mut().tool.set_tool(Tool::Point);
    click(&mut h, world(2.0, 2.0));
    assert_eq!(labels(&h), ["A", "B"]);
    h.get_by_label("Cofnij").click();
    h.run();
    assert_eq!(labels(&h), ["A"]);
    h.get_by_label("Ponów").click();
    h.run();
    assert_eq!(labels(&h), ["A", "B"]);
}

#[test]
fn a_click_on_a_round_view_button_does_not_place_a_point() {
    let mut h = harness("A = (0, 0)\n");
    h.state_mut().tool.set_tool(Tool::Point);
    let scale = h.state().camera.unwrap().xscale;
    // The zoom-in button sits in the lower right corner of the view.
    click(&mut h, at(SIZE.0 - 35.0, SIZE.1 - 33.0 - 88.0));
    assert_eq!(labels(&h), ["A"]);
    assert!(h.state().camera.unwrap().xscale > scale);
}

#[test]
fn the_close_button_of_the_tool_hint_leaves_the_tool_like_escape() {
    let mut h = harness("A = (0, 0)\nB = (1, 1)\n");
    h.state_mut().select_tool(Tool::Segment);
    h.state_mut().style_bar = true;
    // One pick, then the close button: back to the move tool, nothing new.
    click(&mut h, world(0.0, 0.0));
    assert_eq!(h.state().tool.picks().len(), 1);
    h.state_mut().wb.selected = h.state().wb.construction().id("B");
    h.get_by_label("Zakończ").click();
    h.run();
    let app = h.state();
    assert_eq!(app.tool.tool(), Tool::Move);
    assert!(app.tool.picks().is_empty());
    assert_eq!(app.wb.selected, None);
    assert!(!app.style_bar);
    assert_eq!(labels(&h), ["A", "B"]);
    // The move tool's hint has no close button with a mouse.
    assert!(h.query_by_label("Zakończ").is_none());
}

#[test]
fn review_hidden_checkbox_still_toggles_in_algebra() {
    let mut h = harness("");
    h.state_mut()
        .wb
        .load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-object-scripts-001.xml"),
            "object-scripts.xml",
        )
        .unwrap();
    h.run();
    let check = h.state().wb.construction().id("check").unwrap();
    let point = h.state().wb.construction().id("A").unwrap();
    assert!(!h.state().wb.is_visible(check));
    assert!(!h.state().wb.is_visible(point));
    h.get_by_label("check").click();
    h.run();
    assert_eq!(h.state().wb.construction().value(check), Value::Bool(true));
    assert!(h.state().wb.is_visible(point));
}

#[test]
fn the_toolbar_follows_the_definition_of_the_document() {
    let mut h = harness("A = (0, 0)\n");
    let mut toolbars = h.state().wb.toolbars().clone();
    toolbars.set_general(Some("0 | 9999 | 2 , 9999 , 18 | 1"));
    h.state_mut().wb.set_toolbars(toolbars);
    h.run();
    assert!(h.query_by_label("Okrąg").is_none());
    click(&mut h, group_button(1));
    assert_eq!(h.state().tool.tool(), Tool::Line);
    h.get_by_label("Półprosta").click();
    h.run();
    assert_eq!(h.state().tool.tool(), Tool::Ray);
    click(&mut h, group_button(2));
    assert_eq!(h.state().tool.tool(), Tool::Point);
    // where the fourth group would be
    click(&mut h, group_button(3));
    assert_eq!(h.state().tool.tool(), Tool::Point);
}

#[test]
fn a_definition_of_the_spreadsheet_is_drawn_while_it_has_the_focus() {
    let mut h = harness("A1 = 2\nA2 = 3\n");
    let mut toolbars = h.state().wb.toolbars().clone();
    toolbars.set_panel(
        geo_app_core::dock::SPREADSHEET,
        Some("0 || 2040 , 2041 2042 2043 2044 | 2001 2002 2003 2004 2005"),
    );
    h.state_mut().wb.set_toolbars(toolbars);
    h.state_mut().toggle_spreadsheet_view();
    h.state_mut().spreadsheet_focus = true;
    h.run();
    assert_eq!(h.state().toolbar.groups.len(), 3);
    click(&mut h, group_button(2));
    assert!(h.query_by_label("Łamana").is_some());
    h.key_press(egui::Key::Escape);
    h.run();
    h.state_mut().spreadsheet_editor.as_mut().unwrap().create = None;
    h.run();
    click(&mut h, group_button(1));
    // the button and the entry of its list
    assert_eq!(h.get_all_by_label("Suma").count(), 2);
    h.state_mut().spreadsheet_focus = false;
    h.run();
    assert!(h.state().toolbar.groups.len() > 2);
}

#[test]
fn the_toolbar_follows_panel_presses_in_default_and_split_windows() {
    use crate::geom::ToEgui;
    use geo_app_core::dock;

    let mut h = harness("A1 = 2");
    let mut bars = h.state().wb.toolbars().clone();
    bars.set_general(Some("0"));
    bars.set_panel(dock::CAS, Some("1001 | 2"));
    bars.set_panel(dock::SPREADSHEET, Some("2040"));
    h.state_mut().wb.set_toolbars(bars);
    h.state_mut().toggle_cas_view();
    h.run();
    click(&mut h, at(125., 300.));
    assert_eq!(h.state().toolbar.groups[0].shown, Item::Tool(Tool::Line));
    click(&mut h, world(3., 3.));
    assert_eq!(h.state().toolbar.groups[0].shown, Item::Tool(Tool::Move));

    let regions = h.state().regions;
    let area = regions.algebra.union(regions.graphics);
    h.state_mut().show_panel(dock::SPREADSHEET, true);
    h.state_mut().show_panel(dock::ALGEBRA, true);
    h.run();
    for (panel, expected) in [
        (
            dock::SPREADSHEET,
            Item::Function(geo_app_core::spreadsheet::AutoFunction::Sum),
        ),
        (dock::ALGEBRA, Item::Tool(Tool::Move)),
        (dock::CAS, Item::Tool(Tool::Line)),
        (dock::GRAPHICS, Item::Tool(Tool::Move)),
    ] {
        let wb = &h.state().wb;
        let places = dock::places(wb.arranged().unwrap(), area);
        let at = places.panel(panel).unwrap().egui().center();
        click(&mut h, at);
        assert_eq!(h.state().toolbar.groups[0].shown, expected, "panel {panel}");
        assert_eq!(h.state().spreadsheet_focus, panel == dock::SPREADSHEET);
    }
}
