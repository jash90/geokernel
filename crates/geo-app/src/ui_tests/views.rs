//! The second graphics view and the panels of the window.

use super::*;
use geo_app_core::dock;
use geo_app_core::views::ViewId;

/// Where the world point is drawn in the view.
fn place(h: &mut Harness<'_, App>, view: ViewId, x: f64, y: f64) -> Pos2 {
    let app = h.state_mut();
    let before = app.turn_to(view);
    let (rect, t) = app.view.unwrap();
    app.turn_to(before);
    let (sx, sy) = t.world_to_screen(x, y);
    Pos2::new(rect.left() + sx as f32, rect.top() + sy as f32)
}

fn camera(h: &mut Harness<'_, App>, view: ViewId) -> geo_app_core::view::Camera {
    let app = h.state_mut();
    let before = app.turn_to(view);
    let camera = app.camera.unwrap();
    app.turn_to(before);
    camera
}

fn two_views(script: &str) -> Harness<'static, App> {
    let mut h = harness(script);
    h.state_mut().show_panel(dock::GRAPHICS_2, true);
    h.run();
    h
}

fn member(h: &Harness<'_, App>, label: &str) -> [bool; 2] {
    let wb = &h.state().wb;
    let id = wb.construction().id(label).unwrap();
    ViewId::ALL.map(|view| wb.in_view(id, view))
}

fn point(h: &Harness<'_, App>, label: &str) -> (f64, f64) {
    let c = h.state().wb.construction();
    match c.value(c.id(label).unwrap()) {
        Value::Point { x, y } => (x, y),
        other => panic!("{label} is {other:?}"),
    }
}

#[test]
fn corner_six_tracks_the_window_and_updates_its_dependents() {
    let mut h = harness("P = Corner(6)\na = x(P)\nQ = Corner(2, 6)");
    let value = |h: &Harness<'_, App>, label| {
        let c = h.state().wb.construction();
        c.value(c.id(label).unwrap())
    };
    h.set_size(egui::vec2(900.0 + 2.0 * MARGIN, 700.0 + 2.0 * MARGIN));
    h.run();
    assert_eq!(point(&h, "P"), (900.0, 700.0));
    assert_eq!(value(&h, "a"), Value::Number(900.0));
    assert_eq!(value(&h, "Q"), Value::Undefined);

    h.state_mut().show_panel(dock::GRAPHICS_2, true);
    h.set_size(egui::vec2(1000.0 + 2.0 * MARGIN, 800.0 + 2.0 * MARGIN));
    h.run();
    assert_eq!(point(&h, "P"), (1000.0, 800.0));
    assert_eq!(point(&h, "Q"), (1000.0, 800.0));
    assert_eq!(value(&h, "a"), Value::Number(1000.0));
}

#[test]
fn a_new_object_goes_to_the_view_it_is_made_in() {
    let mut h = two_views("A = (1, 1)\n");
    assert_eq!(h.state().wb.active_view(), ViewId::First);
    h.state_mut().tool.set_tool(Tool::Point);
    let at = place(&mut h, ViewId::Second, -1.0, 2.0);
    click(&mut h, at);
    assert_eq!(h.state().wb.active_view(), ViewId::Second);
    assert_eq!(labels(&h), ["A", "B"]);
    let (x, y) = point(&h, "B");
    assert!((x + 1.0).abs() < 0.05 && (y - 2.0).abs() < 0.05, "{x} {y}");
    assert_eq!(member(&h, "A"), [true, false]);
    assert_eq!(member(&h, "B"), [false, true]);
    // A is not in the second view: a click at its place makes a new point.
    let at = place(&mut h, ViewId::Second, 1.0, 1.0);
    click(&mut h, at);
    assert_eq!(labels(&h), ["A", "B", "C"]);
    let at = place(&mut h, ViewId::First, 1.0, 1.0);
    click(&mut h, at);
    assert_eq!(labels(&h), ["A", "B", "C"]);
    assert_eq!(h.state().wb.active_view(), ViewId::First);
    h.state_mut().undo();
    h.state_mut().undo();
    h.run();
    assert_eq!(labels(&h), ["A"]);
    h.state_mut().redo();
    h.run();
    assert_eq!(member(&h, "B"), [false, true]);
}

#[test]
fn objects_are_dragged_in_both_views() {
    let mut h = two_views("A = (1, 1)\n");
    let a = h.state().wb.construction().id("A").unwrap();
    h.state_mut().wb.set_in_view(&[a], ViewId::Second, true);
    h.run();
    for (view, to) in [(ViewId::Second, (3.0, 2.0)), (ViewId::First, (0.0, -1.0))] {
        let (x, y) = point(&h, "A");
        let from = place(&mut h, view, x, y);
        let target = place(&mut h, view, to.0, to.1);
        drag(&mut h, from, target);
        let (x, y) = point(&h, "A");
        assert!(
            (x - to.0).abs() < 0.05 && (y - to.1).abs() < 0.05,
            "{x} {y}"
        );
        assert_eq!(h.state().wb.active_view(), view);
    }
}

#[test]
fn the_views_have_their_own_cameras() {
    let mut h = two_views("A = (1, 1)\n");
    let first = camera(&mut h, ViewId::First);
    let second = camera(&mut h, ViewId::Second);
    // the wheel zooms the view under the pointer and makes none active
    let at = place(&mut h, ViewId::Second, 0.0, 0.0);
    moved(&mut h, at);
    h.input_mut().events.push(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 1.0),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run();
    assert_eq!(camera(&mut h, ViewId::First), first);
    assert!(camera(&mut h, ViewId::Second).xscale > second.xscale);
    assert_eq!(h.state().wb.active_view(), ViewId::First);
    // The wheel stores no step; the pointer leaving the view does
    // (`wrapMouseExited`).
    assert_eq!(h.state().wb.undo_depth().0, 0);
    let out = place(&mut h, ViewId::First, 1.0, 1.0);
    moved(&mut h, out);
    h.run();
    assert_eq!(h.state().wb.undo_depth().0, 1);
    h.state_mut().undo();
    h.run();
    assert_eq!(camera(&mut h, ViewId::Second), second);
    // the axes of the second view are its own
    h.state_mut().wb.set_active_view(ViewId::Second);
    h.run();
    let shown = h.state().decor.axes;
    h.state_mut().decor.axes = !shown;
    h.run();
    h.state_mut().wb.set_active_view(ViewId::First);
    h.run();
    assert_eq!(h.state().decor.axes, shown);
}

#[test]
fn a_still_window_with_two_views_asks_for_no_frames() {
    let mut h = two_views("A = (1, 1)\nf(x) = x^2 / 3\nc = Circle(A, 2)\n");
    let c = h.state().wb.construction();
    let ids: Vec<_> = c.ids().collect();
    h.state_mut().wb.set_in_view(&ids, ViewId::Second, true);
    // `run` fails when the window goes on asking for frames
    h.run();
    h.run();
}

#[test]
fn the_panels_are_shown_hidden_and_resized() {
    let mut h = two_views("A = (1, 1)\n");
    assert!(h.query_by_label("Zamknij: Grafika 2").is_some());
    let width = |h: &Harness<'_, App>| h.state().regions.graphics.width();
    let before = width(&h);
    // the bar between the two views
    let divider = h
        .query_all_by_label("Granica paneli")
        .last()
        .unwrap()
        .rect()
        .center();
    drag(&mut h, divider, divider - egui::vec2(60.0, 0.0));
    assert!((width(&h) - before + 60.0).abs() < 4.0, "{before}");
    h.get_by_label("Zamknij: Widok algebry").click();
    h.run();
    assert!(!h.state().shows_panel(dock::ALGEBRA));
    h.get_by_label("Zamknij: Grafika").click();
    h.run();
    // the last panel has no title bar, and stays
    assert_eq!(h.state().wb.active_view(), ViewId::Second);
    assert!(h.query_by_label("Zamknij: Grafika 2").is_none());
    h.state_mut().show_panel(dock::GRAPHICS_2, false);
    h.run();
    assert!(h.state().shows_panel(dock::GRAPHICS_2));
    for (key, panel) in [
        (egui::Key::A, dock::ALGEBRA),
        (egui::Key::K, dock::CAS),
        (egui::Key::L, dock::PROTOCOL),
        (egui::Key::Num1, dock::GRAPHICS),
        (egui::Key::Num2, dock::GRAPHICS_2),
    ] {
        let was = h.state().shows_panel(panel);
        h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, key);
        h.run();
        assert_eq!(h.state().shows_panel(panel), !was, "{key:?}");
    }
    assert!(h.state().show_cas && h.state().protocol_open());
}

#[test]
fn the_switches_of_the_panels_move_the_layout() {
    let mut h = two_views("A = (1, 1)\n");
    h.state_mut().show_cas = true;
    h.run();
    assert!(h.state().shows_panel(dock::CAS));
    h.state_mut().show_protocol(true);
    h.run();
    assert!(h.state().shows_panel(dock::PROTOCOL));
    h.state_mut().wb.set_perspective("G").unwrap();
    h.run();
    let app = h.state();
    assert!(!app.show_cas && !app.protocol_open());
    assert!(app.shows_panel(dock::GRAPHICS) && !app.shows_panel(dock::ALGEBRA));
}

#[test]
fn both_views_are_saved_and_opened() {
    let mut h = two_views("A = (1, 1)\n");
    h.state_mut().tool.set_tool(Tool::Point);
    let at = place(&mut h, ViewId::Second, -1.0, 2.0);
    click(&mut h, at);
    h.state_mut().tool.set_tool(Tool::Move);
    let from = place(&mut h, ViewId::Second, 1.0, -2.0);
    drag(&mut h, from, from + egui::vec2(40.0, 30.0));
    let cameras = ViewId::ALL.map(|view| camera(&mut h, view));
    assert_ne!(cameras[0], cameras[1]);
    let dir = std::env::temp_dir().join(format!("geo-two-views-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("two.ggb");
    let _ = std::fs::remove_file(&path);
    crate::app::save_to(h.state_mut(), &path).unwrap();
    let mut app = App::new(Workbench::default(), None);
    crate::app::open(&mut app, &egui::Context::default(), &path);
    assert_eq!(app.load_error, None);
    std::fs::remove_dir_all(&dir).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(SIZE.0 + 2.0 * MARGIN, SIZE.1 + 2.0 * MARGIN))
        .with_pixels_per_point(1.0)
        .build_ui_state(|ui, app: &mut App| crate::app::show(app, ui), app);
    h.run();
    assert!(h.state().shows_panel(dock::GRAPHICS_2));
    assert_eq!(member(&h, "A"), [true, false]);
    assert_eq!(member(&h, "B"), [false, true]);
    for view in ViewId::ALL {
        let (now, then) = (camera(&mut h, view), cameras[view.index()]);
        for (a, b) in [
            (now.cx, then.cx),
            (now.cy, then.cy),
            (now.xscale, then.xscale),
        ] {
            assert!((a - b).abs() < 0.05, "{now:?} {then:?}");
        }
    }
}

#[test]
fn the_dialog_moves_an_object_to_the_other_view() {
    let mut h = two_views("A = (1, 1)\n");
    let a = h.state().wb.construction().id("A").unwrap();
    h.state_mut().open_properties(a);
    h.run_steps(12);
    h.get_by_label("Zaawansowane").click();
    h.run_steps(12);
    h.get_by_label("Położenie: Grafika 2").click();
    h.run_steps(12);
    h.get_by_label("Położenie: Grafika").click();
    h.run_steps(12);
    assert_eq!(member(&h, "A"), [false, true]);
    assert_eq!(h.state().wb.undo_depth().0, 2);
    for wb in super::property_window::reopened(&h.state().wb) {
        let a = wb.construction().id("A").unwrap();
        assert_eq!(ViewId::ALL.map(|view| wb.in_view(a, view)), [false, true]);
    }
    h.state_mut().undo();
    h.run_steps(12);
    assert_eq!(member(&h, "A"), [true, true]);
}

#[test]
fn the_options_of_each_view_are_its_own() {
    let mut h = two_views("A = (1, 1)\n");
    h.state_mut().options = Some(Default::default());
    h.state_mut().options.as_mut().unwrap().page = geo_app_core::options::Page::Grid;
    h.run();
    let grids = |h: &mut Harness<'_, App>| {
        ViewId::ALL.map(|view| {
            let app = h.state_mut();
            let before = app.turn_to(view);
            let grid = app.decor.grid;
            app.turn_to(before);
            grid
        })
    };
    let before = grids(&mut h);
    let choice = h.get_all_by_label("Grafika 2").last().unwrap();
    choice.click();
    h.run();
    h.get_by_label("Pokaż siatkę").click();
    h.run();
    assert_eq!(grids(&mut h), [before[0], !before[1]]);
    assert_eq!(h.state().view_at(), ViewId::First);
}

/// A picture is of the view that was active when its export started.
#[test]
fn a_picture_is_of_the_active_view() {
    use crate::gif_export::{export, CommandLine};
    let mut h = two_views("a = Slider(0, 1, 0.5)\nA = (a, 1)\n");
    let dir = std::env::temp_dir().join(format!("geo-view-gif-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut sizes = Vec::new();
    for view in ViewId::ALL {
        h.state_mut().wb.set_active_view(view);
        h.run();
        h.state_mut().show_panel(view.other().panel(), false);
        h.run();
        let path = dir.join(format!("{}.ggb", view.index()));
        let _ = std::fs::remove_file(&path);
        crate::app::save_to(h.state_mut(), &path).unwrap();
        let app = h.state_mut();
        let size = app.view.unwrap().0;
        let mut wb = Workbench::default();
        wb.load_bytes(&std::fs::read(&path).unwrap(), "view.ggb")
            .unwrap();
        assert_eq!(wb.active_view(), view);
        let target = path.with_extension("gif");
        let command = CommandLine {
            target: target.clone(),
            slider: "a".into(),
            delay: 20,
            repeat: true,
        };
        export(wb, &command).unwrap();
        let bytes = std::fs::read(&target).unwrap();
        let side = |i: usize| f32::from(u16::from_le_bytes([bytes[i], bytes[i + 1]]));
        assert!((side(6) - size.width()).abs() <= 1.0, "{}", side(6));
        sizes.push(size.width());
        h.state_mut().show_panel(view.other().panel(), true);
        h.run();
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(sizes.len(), 2);
}

/// The play button is in the active view only, and works in both.
#[test]
fn the_play_button_is_in_the_active_view() {
    let mut h =
        two_views("a = Slider(0, 1, 0.1)\nA = (a, 1)\n$sliderAnimation(_61, 0.1, 1, 0, true)\n");
    h.state_mut().wb.set_animation_running(false);
    for view in ViewId::ALL {
        h.state_mut().wb.set_active_view(view);
        h.run();
        let app = h.state_mut();
        let before = app.turn_to(view);
        let rect = app.view.unwrap().0;
        app.turn_to(before);
        let buttons: Vec<_> = h
            .query_all_by_label("Odtwórz animację")
            .map(|button| button.rect())
            .collect();
        let [button] = buttons[..] else {
            panic!("{buttons:?}");
        };
        assert!((button.left() - rect.left()).abs() < 1.0, "{view:?}");
        assert!((button.bottom() - rect.bottom()).abs() < 1.0, "{view:?}");
    }
}

/// The commands of a script act on the active view, and undo brings each
/// view back.
#[test]
fn scripts_and_undo_act_on_the_view_they_are_for() {
    let mut h = two_views("A = (1, 1)\n");
    h.state_mut().wb.set_scripts_allowed(true);
    let before = ViewId::ALL.map(|view| camera(&mut h, view));
    for line in ["SetActiveView(2)", "ZoomIn(2)", "B = (0, 0)"] {
        let wb = &mut h.state_mut().wb;
        let done = match line.contains('=') {
            true => wb.run_line(line),
            false => wb.run_command(line),
        };
        done.unwrap();
        h.run();
        if line == "ZoomIn(2)" {
            super::zoom::frame_later(&mut h, 0.050, vec![]);
        }
    }
    assert_eq!(h.state().view_at(), ViewId::Second);
    let after = ViewId::ALL.map(|view| camera(&mut h, view));
    assert_eq!(after[0], before[0]);
    assert!((after[1].xscale - 2.0 * before[1].xscale).abs() < 1e-6);
    assert_eq!(member(&h, "B"), [false, true]);
    h.state_mut().undo();
    h.state_mut().undo();
    h.run();
    let undone = ViewId::ALL.map(|view| camera(&mut h, view));
    assert_eq!(undone[0], before[0]);
    assert!((undone[1].xscale - before[1].xscale).abs() < 1e-6);
}

#[test]
fn the_thumbnail_is_of_the_active_view() {
    let mut h = two_views("A = (1, 1)\nc = Circle(A, 2)\n");
    let size = |h: &mut Harness<'_, App>| {
        let png = crate::thumbnail::thumbnail(h.state_mut()).unwrap();
        let reader = png::Decoder::new(std::io::Cursor::new(png.clone()))
            .read_info()
            .unwrap();
        let info = reader.info();
        (png, (info.width, info.height))
    };
    let expected = |h: &mut Harness<'_, App>, view| {
        let app = h.state_mut();
        let before = app.turn_to(view);
        let (rect, _) = app.view.unwrap();
        app.turn_to(before);
        let (w, h) = (rect.width().floor(), rect.height().floor());
        let scale = (512.0 / w).min(512.0 / h);
        ((w * scale).floor() as u32, (h * scale).floor() as u32)
    };
    let (first, first_size) = size(&mut h);
    assert_eq!(first_size, expected(&mut h, ViewId::First));
    assert!(h.state_mut().activate_view(ViewId::Second));
    h.run();
    let (second, second_size) = size(&mut h);
    assert_eq!(second_size, expected(&mut h, ViewId::Second));
    // the circle is in the first view only
    assert_ne!(first, second);
    assert_eq!(h.state().wb.active_view(), ViewId::Second);
}

#[test]
fn a_framed_panel_stays_open_across_archive_reload_and_can_be_docked() {
    let mut h = two_views("A = (0, 0)");
    let app = h.state_mut();
    app.set_panel_in_frame(dock::GRAPHICS_2, true);
    app.set_panel_window(
        dock::GRAPHICS_2,
        [Some(124), Some(57), Some(421), Some(310)],
    );
    let area = geo_app_core::geom::Rect::from_min_max(
        geo_app_core::geom::Point::new(0.0, 0.0),
        geo_app_core::geom::Point::new(900.0, 700.0),
    );
    let places = dock::places(app.wb.arranged().unwrap(), area);
    assert!(places.panel(dock::GRAPHICS_2).is_none());
    assert!(app.shows_panel(dock::GRAPHICS_2));

    let bytes = app.wb.export_ggb(None).unwrap();
    let mut reopened = geo_app_core::workbench::Workbench::default();
    reopened.load_bytes(&bytes, "framed.ggb").unwrap();
    let layout = reopened.arranged().unwrap();
    let panel = layout.panel(dock::GRAPHICS_2).unwrap();
    assert!(panel.visible && panel.in_frame);
    assert_eq!(panel.window, [124, 57, 421, 310]);

    app.set_panel_in_frame(dock::GRAPHICS_2, false);
    let places = dock::places(app.wb.arranged().unwrap(), area);
    assert!(places.panel(dock::GRAPHICS_2).is_some());
}
