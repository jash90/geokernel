//! The bars of the window and the options of its layout.

use super::*;
use crate::geom::ToEgui;
use geo_app_core::dock;
use geo_app_core::options::{Dialog, Opt, Page};
use geo_app_core::window::Bar;

fn set(h: &mut Harness<'_, App>, bar: Bar, value: &str) {
    h.state_mut().wb.set_bar(bar, value).unwrap();
    h.run_steps(2);
}

fn option(h: &mut Harness<'_, App>, option: Opt, value: &str) {
    h.state_mut().wb.set_option(option, value).unwrap();
    h.run();
}

/// Where the input row is.
fn input(h: &Harness<'_, App>) -> Option<egui::Rect> {
    let id = egui::Id::unique("algebra_input");
    h.ctx.read_response(id).map(|response| response.rect)
}

/// Types into the focused input row and submits it.
fn submit(h: &mut Harness<'_, App>, text: &str) {
    h.event(Event::Text(text.to_owned()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
}

#[test]
fn the_dialog_moves_the_toolbar_and_hides_it() {
    let mut h = harness("A = (1, 1)");
    h.state_mut().options = Some(Dialog {
        page: Page::Layout,
        ..Dialog::default()
    });
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, Bar::ToolbarSide.label())
        .click();
    h.run();
    h.get_by_label("Po lewej").click();
    h.run();
    let toolbar = h.state().regions.toolbar;
    assert_eq!(toolbar.width(), TOOLBAR_HEIGHT);
    assert_eq!(toolbar.height(), SIZE.1);
    assert_eq!(h.state().regions.algebra.left(), toolbar.right());
    h.get_by_label(Bar::Toolbar.label()).click();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().wb.bars().toolbar);
    let regions = h.state().regions;
    assert_eq!(regions.algebra.left(), regions.toolbar.left());
    assert!(h.query_by_label(Tool::Point.caption()).is_none());
    // the main menu is still there, and no undo step was made
    h.get_by_label("Menu").click();
    h.run();
    assert!(h.query_by_label("Opcje…").is_some());
    assert!(!h.state().wb.can_undo());
}

#[test]
fn a_toolbar_at_every_side_selects_tools() {
    for (side, name) in ["0", "1", "2", "3"].into_iter().zip(["t", "r", "b", "l"]) {
        let mut h = harness("A = (1, 1)");
        set(&mut h, Bar::ToolbarSide, side);
        let button = h.get_by_label(Tool::Point.caption()).rect();
        assert!(
            h.state().regions.toolbar.egui().contains_rect(button),
            "{name}"
        );
        click(&mut h, button.center());
        assert_eq!(h.state().tool.tool(), Tool::Point, "{name}");
        let (rect, _) = h.state().view.unwrap();
        click(&mut h, rect.egui().center());
        assert_eq!(labels(&h), ["A", "B"], "{name}");
        let menu = h.get_by_label("Menu").rect();
        assert!(
            h.state().regions.toolbar.egui().contains_rect(menu),
            "{name}"
        );
    }
}

#[test]
fn a_low_window_scrolls_a_toolbar_at_the_side() {
    let mut h = harness("A = (1, 1)");
    h.set_size(egui::vec2(800.0, 400.0));
    set(&mut h, Bar::ToolbarSide, "3");
    let menu = h.get_by_label("Cofnij").rect();
    for group in GROUPS.iter().take(4) {
        let button = h.get_by_label(group[0].caption()).rect();
        assert!(button.bottom() <= menu.top(), "{:?}", group[0]);
    }
}

#[test]
fn the_help_names_the_active_tool() {
    let mut h = harness("A = (1, 1)");
    assert_eq!(h.state().regions.help, None);
    set(&mut h, Bar::ToolbarHelp, "true");
    h.state_mut().tool.set_tool(Tool::Point);
    h.run();
    let text = format!("{}: {}", Tool::Point.caption(), h.state().tool.help());
    assert!(h.query_by_label(&text).is_some());
    // a hidden toolbar has no help
    set(&mut h, Bar::Toolbar, "false");
    assert_eq!(h.state().regions.help, None);
}

/// Undo and redo are part of the toolbar (`ToolbarContainer`) and hide
/// with it; the menu stays, as the reference's menu bar does.
#[test]
fn a_hidden_toolbar_takes_undo_and_redo_with_it() {
    use geo_app_core::text::{label, Label};
    let mut h = harness("A = (1, 1)");
    let undo = label(Label::Undo);
    let menu = label(Label::Menu);
    assert!(h.query_by_label(undo).is_some());
    set(&mut h, Bar::Toolbar, "false");
    assert!(h.query_by_label(undo).is_none());
    assert!(h.query_by_label(label(Label::Redo)).is_none());
    assert!(h.query_by_label(menu).is_some());
}

#[test]
fn the_input_bar_moves_and_hides() {
    let mut h = harness("A = (1, 1)");
    let inside = input(&h).unwrap();
    assert!(inside.right() < at(ALGEBRA_WIDTH, 0.0).x);
    for (place, below) in [("1", true), ("2", false)] {
        set(&mut h, Bar::InputPlace, place);
        let field = input(&h).unwrap();
        let graphics = h.state().regions.graphics;
        assert_eq!(field.bottom() < graphics.top(), below);
        assert_eq!(field.top() > graphics.bottom(), !below);
        assert!(field.width() > 1000.0);
    }
    let field = input(&h).unwrap();
    click(&mut h, field.center());
    h.run();
    submit(&mut h, "B = (2, 2)");
    assert_eq!(labels(&h), ["A", "B"]);
    set(&mut h, Bar::Input, "false");
    assert_eq!(input(&h), None);
    set(&mut h, Bar::InputPlace, "0");
    assert_eq!(input(&h), None);
    set(&mut h, Bar::Input, "true");
    assert!(input(&h).is_some());
}

#[test]
fn the_list_puts_a_command_into_the_input_bar() {
    let mut h = harness("A = (1, 1)\nB = (2, 1)");
    set(&mut h, Bar::InputPlace, "2");
    h.get_by_label("Lista poleceń").click();
    h.run();
    let search = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Szukaj");
    search.focus();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Szukaj")
        .type_text("midp");
    h.run();
    h.get_by_label("Midpoint").click();
    h.run();
    assert_eq!(h.state().input.trim(), "Midpoint()");
    submit(&mut h, "A, B");
    assert_eq!(labels(&h), ["A", "B", "C"]);
    set(&mut h, Bar::Commands, "false");
    assert!(h.query_by_label("Lista poleceń").is_none());
}

#[test]
fn the_sidebar_opens_the_perspectives() {
    let mut h = harness("A = (1, 1)");
    assert!(h.query_by_label("Układy okna").is_none());
    set(&mut h, Bar::Sidebar, "true");
    let east = h.state().regions.sidebar.unwrap();
    assert_eq!(east.right(), at(SIZE.0, 0.0).x);
    set(&mut h, Bar::SidebarSide, "1");
    let west = h.state().regions.sidebar.unwrap();
    assert_eq!(west.left(), at(0.0, 0.0).x);
    h.get_by_label("Układy okna").click();
    h.run();
    h.get_by_label("Geometria").click();
    h.run();
    assert!(h.state().wb.arranged().is_some());
    // a perspective leaves the bars as they are
    assert!(h.state().wb.bars().sidebar);
}

#[test]
fn the_panels_lose_their_title_bars_and_the_style_bars() {
    let mut h = harness("A = (1, 1)");
    h.state_mut().show_panel(dock::GRAPHICS_2, true);
    h.run();
    let close = "Zamknij: Grafika 2";
    let before = h.state().regions.graphics;
    assert!(h.query_by_label(close).is_some());
    option(&mut h, Opt::TitleBar, "false");
    assert!(h.query_by_label(close).is_none());
    let after = h.state().regions.graphics;
    assert_eq!(after.top(), before.top() - crate::views::TITLE);
    // the style bars are open then, without the toggle of the title bar
    assert!(h.query_all_by_label("Widok standardowy").count() >= 2);
    assert_eq!(h.query_all_by_label("Pasek stylu").count(), 0);
    option(&mut h, Opt::StyleBar, "false");
    assert_eq!(h.query_all_by_label("Widok standardowy").count(), 0);
    assert_eq!(h.query_all_by_label("Pasek stylu").count(), 0);
}

#[test]
fn a_document_leaves_the_window_when_its_layout_is_ignored() {
    let dir = std::env::temp_dir().join(format!("geokernel-window-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("layout.ggb");
    let mut wb = Workbench::default();
    wb.set_bar(Bar::ToolbarSide, "2").unwrap();
    wb.set_bar(Bar::Sidebar, "true").unwrap();
    std::fs::write(&path, wb.export_ggb(None).unwrap()).unwrap();
    for ignored in [false, true] {
        let mut h = harness("A = (1, 1)");
        h.state_mut().show_spreadsheet = true;
        option(&mut h, Opt::IgnoreDocument, &ignored.to_string());
        let ctx = h.ctx.clone();
        crate::app::open(h.state_mut(), &ctx, &path);
        h.run();
        let app = h.state();
        assert_eq!(app.load_error, None);
        assert_eq!(app.regions.sidebar.is_some(), !ignored);
        assert_eq!(app.show_spreadsheet, ignored);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The seconds of a step of the harness.
const STEP: f32 = 0.25;

/// Whether the point at the origin has its tooltip after the pointer rested
/// there for `seconds`.
fn tooltip(h: &mut Harness<'_, App>, seconds: f32) -> bool {
    let (rect, t) = h.state().view.unwrap();
    let (x, y) = t.world_to_screen(0.0, 0.0);
    let place = rect.egui().min + egui::vec2(x as f32, y as f32);
    h.event(Event::PointerMoved(place));
    h.run_steps(1);
    h.run_steps((seconds / STEP) as usize);
    h.output()
        .shapes
        .iter()
        .any(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => {
                text.galley.text() == "Punkt A(0, 0)" && place.distance(text.pos) < 100.0
            }
            _ => false,
        })
}

#[test]
fn the_tooltips_follow_the_option_and_the_object() {
    let shown = |option: &str, mode: Option<&str>, algebra: bool| {
        let mut h = harness("A = (0, 0)");
        h.state_mut().wb.set_option(Opt::Tooltips, option).unwrap();
        if let Some(mode) = mode {
            let wb = &mut h.state_mut().wb;
            let field = geo_app_core::properties::Field::Tooltip;
            wb.edit_property(&["A".to_owned()], field, mode, None)
                .unwrap();
        }
        h.state_mut().show_panel(dock::ALGEBRA, algebra);
        h.run();
        tooltip(&mut h, 1.0)
    };
    let (on, automatic, off) = ("0", "1", "2");
    assert!(shown(automatic, None, true));
    assert!(!shown(automatic, None, false));
    assert!(shown(automatic, Some("1"), false));
    assert!(!shown(automatic, Some("2"), true));
    assert!(shown(on, None, false));
    assert!(!shown(on, Some("2"), true));
    assert!(!shown(off, None, true));
    assert!(!shown(off, Some("1"), true));
}

#[test]
fn the_tooltips_go_away_after_the_timeout() {
    let mut h = harness("A = (0, 0)");
    // one second; the first choice
    option(&mut h, Opt::TooltipTimeout, "0");
    assert!(tooltip(&mut h, 0.8));
    assert!(!tooltip(&mut h, 2.0));
    let mut h = harness("A = (0, 0)");
    assert!(tooltip(&mut h, 2.0));
}

#[test]
fn the_texts_of_the_dialogs_take_the_chosen_size() {
    let mut h = harness("A = (1, 1)");
    let size = |h: &Harness<'_, App>| {
        let style = h.ctx.global_style();
        style.text_styles[&egui::TextStyle::Body].size
    };
    let fonts = geo_app_core::options::GUI_FONTS;
    let at = fonts.iter().position(|&size| size == "24").unwrap();
    option(&mut h, Opt::GuiFontSize, &at.to_string());
    assert_eq!(size(&h), 24.0);
    option(&mut h, Opt::GuiFontSize, "0");
    assert_eq!(size(&h), 16.0);
    // without a size of its own the window takes that of the document
    option(&mut h, Opt::FontSize, "5");
    assert_eq!(size(&h), 24.0);
}

#[test]
fn the_tool_buttons_grow_with_the_size_of_the_texts() {
    let mut h = harness("A = (1, 1)");
    let toolbar = |h: &Harness<'_, App>| h.state().regions.toolbar.height();
    assert_eq!(toolbar(&h), 52.0);
    let fonts = geo_app_core::options::GUI_FONTS;
    let at = |size: &str| fonts.iter().position(|&s| s == size).unwrap().to_string();
    // icons of max(32, 2 × 24) = 48 pixels instead of 32
    option(&mut h, Opt::GuiFontSize, &at("24"));
    assert_eq!(toolbar(&h), 52.0 * 1.5);
    // at most 64 pixels
    option(&mut h, Opt::GuiFontSize, &at("48"));
    assert_eq!(toolbar(&h), 52.0 * 2.0);
    // never smaller than 32
    option(&mut h, Opt::GuiFontSize, &at("12"));
    assert_eq!(toolbar(&h), 52.0);
}

#[test]
fn a_plain_f_leaves_the_view_alone() {
    // `GlobalKeyDispatcher` gives a plain letter no command of the view
    let mut h = harness("A = (40, 30)");
    let at = |h: &Harness<'_, App>| h.state().view.unwrap().1.world_to_screen(40.0, 30.0);
    let before = at(&h);
    h.key_press(egui::Key::F);
    h.run();
    assert_eq!(at(&h), before);
}

#[test]
fn the_other_views_have_navigation_bars_of_their_own() {
    let mut h = harness("A = (1, 1)\nB = (2, 2)");
    h.state_mut().show_panel(dock::GRAPHICS_2, true);
    h.run();
    let first = "Pierwszy krok";
    assert_eq!(h.query_all_by_label(first).count(), 0);
    let mut bars = 0;
    for view in [dock::GRAPHICS_2, dock::GRAPHICS] {
        h.state_mut().show_navigation_bar_of(view, true);
        h.run();
        bars += 1;
        assert_eq!(h.query_all_by_label(first).count(), bars);
    }
    h.state_mut().show_panel(dock::GRAPHICS_2, false);
    h.state_mut().show_navigation_bar(false);
    h.state_mut().show_spreadsheet = true;
    h.run();
    assert_eq!(h.query_all_by_label(first).count(), 0);
    h.state_mut().options = Some(Dialog {
        page: Page::Spreadsheet,
        ..Dialog::default()
    });
    h.run();
    h.get_by_label("Pasek nawigacji").click();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().navigation_bar_of(dock::SPREADSHEET));
    assert_eq!(h.query_all_by_label(first).count(), 1);
}

#[test]
fn the_buttons_of_the_navigation_bar_follow_the_settings() {
    let mut h = harness("A = (1, 1)\nB = (2, 2)");
    h.state_mut().show_navigation_bar(true);
    h.run();
    let (play, protocol) = ("Odtwórz kroki", "Pokaż protokół konstrukcji");
    let shown = |h: &Harness<'_, App>, label| h.query_by_label(label).is_some();
    assert!(shown(&h, play) && shown(&h, protocol));
    let set = |h: &mut Harness<'_, App>, play_button, protocol_button| {
        h.state_mut().wb.edit_protocol_settings(|settings| {
            let bar = settings.navigation.get_or_insert_default();
            (bar.play_button, bar.protocol_button) = (play_button, protocol_button);
        });
        h.run();
    };
    set(&mut h, false, true);
    assert!(!shown(&h, play) && shown(&h, protocol));
    set(&mut h, true, false);
    assert!(shown(&h, play) && !shown(&h, protocol));
    set(&mut h, true, true);
    h.get_by_label(protocol).click();
    h.run();
    assert!(h.state().protocol_open());
}

#[test]
fn the_cells_show_their_definitions() {
    let mut h = harness("A1 = 2\nB1 = A1 + 1");
    h.state_mut().show_spreadsheet = true;
    h.run();
    let cell = |h: &Harness<'_, App>, name: &str| {
        let address = geo_kernel::spreadsheet::Address::parse(name).unwrap();
        h.state().wb.spreadsheet_cell_text(address)
    };
    assert_eq!((cell(&h, "A1"), cell(&h, "B1")), ("2".into(), "3".into()));
    for style in ["1", "2"] {
        option(&mut h, Opt::SpreadsheetStyle, style);
        assert_eq!(cell(&h, "A1"), "2");
        assert_eq!(cell(&h, "B1"), "A1 + 1");
    }
    h.state_mut().undo();
    h.state_mut().undo();
    h.run();
    assert_eq!(cell(&h, "B1"), "3");
}

#[test]
fn restored_defaults_reach_the_bars_and_the_sliders_in_one_step() {
    use geo_app_core::properties::Field;
    let mut h = harness("a = Slider(-5, 5, 0.1)");
    let width = |h: &Harness<'_, App>| {
        let wb = &h.state().wb;
        wb.property_value(wb.construction().id("a").unwrap(), Field::SliderWidth)
    };
    set(&mut h, Bar::ToolbarSide, "2");
    option(&mut h, Opt::TitleBar, "false");
    option(&mut h, Opt::SpreadsheetStyle, "2");
    let label = ["a".to_owned()];
    let wb = &mut h.state_mut().wb;
    wb.edit_property(&label, Field::SliderWidth, "120", None)
        .unwrap();
    h.state_mut().decor.axes = false;
    h.state_mut().options = Some(Dialog {
        page: Page::Program,
        ..Dialog::default()
    });
    h.run_steps(24);
    h.get_by_label("Przywróć ustawienia domyślne").click();
    h.run_steps(4);
    assert_eq!(width(&h), "200");
    let wb = &h.state().wb;
    assert_eq!(Bar::ToolbarSide.value(&wb.bars()), "0");
    assert_eq!(wb.option_value(Opt::TitleBar), "true");
    assert_eq!(wb.option_value(Opt::SpreadsheetStyle), "0");
    assert!(!h.state().decor.axes);
    // the document comes back in one step
    h.state_mut().undo();
    assert_eq!(width(&h), "120");
    assert_eq!(h.state().wb.option_value(Opt::SpreadsheetStyle), "2");
}

/// The style bar of a graphics view opens with the view when the file's
/// panel says so (`DockPanelData.showStyleBar`).
#[test]
fn the_style_bar_of_a_file_opens_with_its_view() {
    let mut file = Workbench::from_script("A = (1, 1)\n").unwrap();
    file.set_perspective("G").unwrap();
    let open = |style_bar: bool| {
        let mut layout = file.layout().unwrap().clone();
        for panel in &mut layout.panels {
            panel.style_bar = style_bar && panel.id == 1;
        }
        let mut source = Workbench::from_script("A = (1, 1)\n").unwrap();
        source.set_layout(Some(layout));
        let mut wb = Workbench::default();
        wb.load_bytes(&source.export_ggb(None).unwrap(), "a.ggb")
            .unwrap();
        App::new(wb, None).style_bar
    };
    assert!(!open(false));
    assert!(open(true));
}
