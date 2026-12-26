use super::*;
use crate::geom::ToEgui;
use geo_app_core::defaults;
use geo_app_core::options::{Dialog, Opt, Page};
use geo_app_core::preferences::{Preferences, Store};
use geo_app_core::properties::Field;

fn open(h: &mut Harness<'_, App>, page: Page) {
    h.state_mut().options = Some(Dialog {
        page,
        ..Dialog::default()
    });
    h.run();
}

fn choose(h: &mut Harness<'_, App>, label: &str, choice: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, label)
        .click();
    h.run();
    super::property_window::click_label(h, choice);
}

fn write(h: &mut Harness<'_, App>, label: &str, text: &str) {
    let field = h.get_by_role_and_label(egui::accesskit::Role::TextInput, label);
    field.focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, label)
        .type_text(text);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
}

fn canvas_texts(h: &Harness<'_, App>) -> Vec<String> {
    h.output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_options_open_from_the_menu_and_close_with_escape() {
    let mut h = harness("A = (1, 1)");
    h.get_by_label("Menu").click();
    h.run();
    h.get_by_label("Opcje…").click();
    h.run();
    assert!(h.state().options.is_some());
    for page in Page::ALL {
        h.get_by_label(page.label()).click();
        // the dialog takes a while to find its height
        h.run_steps(24);
        assert_eq!(h.state().options.as_ref().unwrap().page, page);
    }
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().options.is_none());
}

#[test]
fn rounding_and_the_coordinate_style_change_the_rows_in_undo_steps() {
    let mut h = harness("A = (1 / 3, 2)\nB = A + (1, 0)\nb = 2 / 3\na = 33.69°\nc = 2 * a / 2\n");
    let head = |h: &Harness<'_, App>| h.state().wb.current_rows()[0].head.clone();
    assert_eq!(head(&h), "A = (0.33, 2)");
    open(&mut h, Page::Document);
    choose(&mut h, "Zaokrąglanie", "4 miejsca po przecinku");
    assert_eq!(head(&h), "A = (0.3333, 2)");
    choose(&mut h, "Współrzędne", "A(x | y)");
    assert_eq!(head(&h), "A(0.3333 | 2)");
    for (unit, shown) in [
        ("Radiany", "0.588 rad"),
        ("Stopnie, minuty, sekundy", "33°41'24″"),
    ] {
        choose(&mut h, "Jednostka kąta", unit);
        let row = h.state().wb.current_rows().last().unwrap();
        assert_eq!(row.value.as_deref(), Some(shown));
        h.get_by_label("Cofnij zmianę").click();
        h.run();
    }
    h.get_by_label("Cofnij zmianę").click();
    h.run();
    assert_eq!(head(&h), "A = (0.3333, 2)");
    h.get_by_label("Cofnij zmianę").click();
    h.run();
    assert_eq!(head(&h), "A = (0.33, 2)");
    assert!(!h.state().wb.can_undo());
    h.get_by_label("Ponów zmianę").click();
    h.run();
    assert_eq!(head(&h), "A = (0.3333, 2)");
}

#[test]
fn path_options_control_points_when_their_carriers_change_after_reopening() {
    let script =
        "A = (0, 0)\nB = (4, 0)\ns = Segment(A, B)\nc = Circle(A, B)\nP = Point(s)\nQ = PointIn(c)";
    let place_points = |wb: &mut Workbench| {
        for (label, y) in [("P", 0.0), ("Q", 1.0)] {
            let id = wb.construction().id(label).unwrap();
            assert!(wb.move_point(id, 1.0, y));
        }
    };
    let stretch = |wb: &mut Workbench, scale: f64| {
        let b = wb.construction().id("B").unwrap();
        assert!(wb.move_point(b, 8.0, 0.0));
        for (label, y) in [("P", 0.0), ("Q", scale)] {
            let c = wb.construction();
            let Value::Point {
                x: actual_x,
                y: actual_y,
            } = c.value(c.id(label).unwrap())
            else {
                panic!("{label} must remain a point");
            };
            assert!((actual_x - scale).abs() < 1e-10, "{label}: x = {actual_x}");
            assert!((actual_y - y).abs() < 1e-10, "{label}: y = {actual_y}");
        }
    };
    let mut h = harness(script);
    place_points(&mut h.state_mut().wb);
    let mut on = Workbench::default();
    on.load_bytes(&h.state().wb.export_ggb(None).unwrap(), "on.ggb")
        .unwrap();
    stretch(&mut on, 2.0);

    open(&mut h, Page::Document);
    super::property_window::click_label(&mut h, Opt::PathParameters.label());
    let wb = &h.state().wb;
    assert_eq!(wb.option_value(Opt::PathParameters), "false");
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "off.ggb")
        .unwrap();
    assert_eq!(reopened.option_value(Opt::PathParameters), "false");
    stretch(&mut reopened, 1.0);

    let directory =
        std::env::temp_dir().join(format!("geokernel-options-path-{}", std::process::id()));
    let store = Store::new(&directory);
    store.save(&wb.preferences()).unwrap();
    let mut fresh = Workbench::default();
    fresh.set_preferences(store.load());
    fresh.load_script(script).unwrap();
    assert_eq!(fresh.option_value(Opt::PathParameters), "false");
    place_points(&mut fresh);
    stretch(&mut fresh, 1.0);
    std::fs::remove_dir_all(directory).unwrap();
    stretch(&mut h.state_mut().wb, 1.0);
}

#[test]
fn the_axes_and_the_background_follow_the_options() {
    let mut h = harness("A = (1, 1)");
    open(&mut h, Page::AxisX);
    write(&mut h, "Etykieta", "czas");
    write(&mut h, "Jednostka", "s");
    write(&mut h, "Odległość (puste: automatycznie)", "2");
    let wb = &h.state().wb;
    assert_eq!(wb.option_value(Opt::XLabel), "czas");
    let texts = canvas_texts(&h);
    for text in ["czas", "2s", "4s"] {
        assert!(texts.iter().any(|t| t == text), "{text} in {texts:?}");
    }
    assert!(!texts.iter().any(|t| t == "1s"));
    h.get_by_label("Pokaż oś X").click();
    h.run();
    assert!(!canvas_texts(&h).iter().any(|t| t == "2s"));
    h.get_by_label(Page::Graphics.label()).click();
    h.run_steps(8);
    write(&mut h, "Kolor tła", "#102030");
    let color = egui::Color32::from_rgb(0x10, 0x20, 0x30);
    let painted = |h: &Harness<'_, App>| {
        h.output()
            .shapes
            .iter()
            .any(|clipped| matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == color))
    };
    assert!(painted(&h));
    write(&mut h, "Kolor tła", "#1020");
    assert!(h.query_by_label("Nieprawidłowa wartość.").is_some());
    assert!(painted(&h));
}

#[test]
fn disallowing_axis_selection_turns_an_axis_drag_into_a_pan() {
    let mut h = harness("A = (1, 2)");
    open(&mut h, Page::AxisX);
    super::property_window::click_label(&mut h, Opt::XSelectable.label());
    h.key_press(egui::Key::Escape);
    h.run();
    let drag_axis = |h: &mut Harness<'_, App>| {
        h.state_mut().select_tool(Tool::MoveView);
        let before = h.state().camera.unwrap();
        let (rect, transform) = h.state().view.unwrap();
        let [from, to] = [3.0, 4.0].map(|x| {
            let (x, y) = transform.world_to_screen(x, 0.0);
            rect.min.egui() + egui::vec2(x as f32, y as f32)
        });
        drag(h, from, to);
        let after = h.state().camera.unwrap();
        assert_eq!(after.xscale, before.xscale);
        assert_eq!(after.yscale, before.yscale);
        assert_ne!(after.cx, before.cx);
    };
    drag_axis(&mut h);

    let wb = &h.state().wb;
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "axes.ggb")
        .unwrap();
    assert_eq!(reopened.option_value(Opt::XSelectable), "false");
    let directory =
        std::env::temp_dir().join(format!("geokernel-options-axes-{}", std::process::id()));
    let store = Store::new(&directory);
    store.save(&wb.preferences()).unwrap();
    let mut fresh = Workbench::default();
    fresh.set_preferences(store.load());
    fresh.take_preferred_options();
    assert_eq!(fresh.option_value(Opt::XSelectable), "false");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn both_axis_checkboxes_can_hide_the_axes_and_keep_them_hidden_after_reopening() {
    let mut h = harness("A = (1, 1)");
    open(&mut h, Page::AxisX);
    write(&mut h, "Etykieta", "czas");
    open(&mut h, Page::AxisY);
    write(&mut h, "Etykieta", "odległość");

    let labels = |h: &Harness<'_, App>| {
        let texts = canvas_texts(h);
        ["czas", "odległość"].map(|name| texts.iter().any(|text| text == name))
    };
    // The dialog also paints the axis name inside its text field.
    let close = |h: &mut Harness<'_, App>| {
        h.key_press(egui::Key::Escape);
        h.run();
        assert!(h.state().options.is_none());
    };
    close(&mut h);
    assert_eq!(labels(&h), [true; 2]);
    open(&mut h, Page::AxisY);
    super::property_window::click_label(&mut h, Opt::YShow.label());
    assert_eq!(h.state().wb.option_value(Opt::YShow), "false");
    close(&mut h);
    assert_eq!(labels(&h), [true, false]);
    open(&mut h, Page::AxisX);
    super::property_window::click_label(&mut h, Opt::XShow.label());
    close(&mut h);
    assert_eq!(labels(&h), [false; 2]);
    assert!(!h.state().decor.axes);

    let mut wb = Workbench::default();
    wb.load_bytes(&crate::app::file_bytes(h.state()).unwrap(), "axes")
        .unwrap();
    assert_eq!(wb.option_value(Opt::XShow), "false");
    assert_eq!(wb.option_value(Opt::YShow), "false");
    let reopened = super::property_window::harness_of(wb);
    assert_eq!(labels(&reopened), [false; 2]);

    open(&mut h, Page::Graphics);
    super::property_window::click_label(&mut h, "Pokaż osie");
    close(&mut h);
    assert_eq!(labels(&h), [true; 2]);
}

/// The option is drawn: the canvas is another one with the value, and the
/// same one again without it.
#[test]
fn the_options_of_the_plane_are_drawn() {
    let mut h = harness("al = Angle((1, 0), (0, 0), (0, 1))");
    let painted = |h: &mut Harness<'_, App>| {
        h.run_steps(8);
        let shapes: Vec<_> = h.output().shapes.iter().map(|s| &s.shape).collect();
        format!("{shapes:?}")
    };
    // what is undone is on the screen too
    let wb = &mut h.state_mut().wb;
    wb.set_option(Opt::XLabel, "t").unwrap();
    wb.set_option(Opt::XLabel, "").unwrap();
    // the grid stands for the marks of the axes
    for (grid, kind, options) in [
        (
            false,
            "3",
            &[
                (Opt::AxesLine, "0"),
                (Opt::AxesLine, "2"),
                (Opt::AxesLine, "3"),
                (Opt::AxesLine, "4"),
                (Opt::AxesBold, "true"),
                (Opt::AxesColor, "#102030"),
                (Opt::Background, "#102030"),
                (Opt::XShow, "false"),
                (Opt::XNumbers, "false"),
                (Opt::XPositive, "true"),
                (Opt::XTicks, "0"),
                (Opt::XTicks, "2"),
                (Opt::XDistance, "2.5"),
                (Opt::XLabel, "t"),
                (Opt::XUnit, "cm"),
                (Opt::XCross, "1"),
                (Opt::XStick, "true"),
                (Opt::YShow, "false"),
                (Opt::YNumbers, "false"),
                (Opt::YPositive, "true"),
                (Opt::YTicks, "2"),
                (Opt::YDistance, "2.5"),
                (Opt::YLabel, "t"),
                (Opt::YUnit, "cm"),
                (Opt::YCross, "1"),
                (Opt::YStick, "true"),
                (Opt::RightAngle, "0"),
                (Opt::RightAngle, "2"),
                (Opt::RightAngle, "3"),
            ][..],
        ),
        (
            true,
            "3",
            &[
                (Opt::GridType, "0"),
                (Opt::GridType, "1"),
                (Opt::GridType, "2"),
                (Opt::GridType, "4"),
                (Opt::GridX, "2.5"),
                (Opt::GridY, "2.5"),
                (Opt::GridLine, "1"),
                (Opt::GridLine, "2"),
                (Opt::GridLine, "3"),
                (Opt::GridLine, "4"),
                (Opt::GridColor, "#102030"),
                (Opt::GridBold, "true"),
            ][..],
        ),
        (true, "2", &[(Opt::GridAngle, "45")][..]),
    ] {
        h.state_mut().decor.grid = grid;
        h.state_mut().wb.set_option(Opt::GridType, kind).unwrap();
        let plain = painted(&mut h);
        for &(option, value) in options {
            let before = h.state().wb.option_value(option);
            let wb = &mut h.state_mut().wb;
            wb.set_option(option, value).unwrap();
            assert_ne!(painted(&mut h), plain, "{option:?} {value}");
            let wb = &mut h.state_mut().wb;
            wb.set_option(option, &before).unwrap();
            assert_eq!(painted(&mut h), plain, "{option:?} {value}");
        }
    }
}

#[test]
fn every_grid_is_painted_within_bounds() {
    let mut h = harness("A = (1, 1)");
    open(&mut h, Page::Grid);
    for (kind, name) in [
        (1, "Izometryczna"),
        (2, "Biegunowa"),
        (4, "Kropki"),
        (0, "Główna"),
        (3, "Główna i pośrednia"),
    ] {
        choose(&mut h, "Rodzaj siatki", name);
        assert_eq!(h.state().wb.option_value(Opt::GridType), kind.to_string());
        let shapes = h.output().shapes.len();
        assert!((20..8000).contains(&shapes), "{name}: {shapes}");
    }
    let wb = &mut h.state_mut().wb;
    wb.set_option(Opt::GridX, "0.000001").unwrap();
    wb.set_option(Opt::GridY, "0.000001").unwrap();
    for kind in ["0", "1", "2", "3", "4"] {
        let wb = &mut h.state_mut().wb;
        wb.set_option(Opt::GridType, kind).unwrap();
        wb.set_option(Opt::GridAngle, "0.5").unwrap();
        wb.set_option(Opt::GridLine, "3").unwrap();
        h.run();
        assert!(h.output().shapes.len() < 120_000);
    }
}

#[test]
fn the_borders_of_the_view_and_the_ratio_move_the_camera() {
    let mut h = harness("A = (1, 1)");
    open(&mut h, Page::Graphics);
    write(&mut h, "x min", "-2");
    write(&mut h, "x maks", "2");
    let borders = h.state().view_borders().unwrap();
    assert!((borders[0] + 2.0).abs() < 1e-9 && (borders[1] - 2.0).abs() < 1e-9);
    write(&mut h, "x min", "3");
    assert!(h.query_by_label("Nieprawidłowa wartość.").is_some());
    write(&mut h, "Stosunek osi (x : y)", "3");
    let camera = h.state().camera.unwrap();
    assert!(
        (camera.yscale / camera.xscale - 3.0).abs() < 1e-9,
        "{camera:?}"
    );
    write(&mut h, "Zablokowany stosunek osi (x : y)", "1 : 2");
    let camera = h.state().camera.unwrap();
    assert!(
        (camera.yscale / camera.xscale - 0.5).abs() < 1e-9,
        "{camera:?}"
    );
    // the locked ratio disables its field and keeps a border edit
    assert!(h.state().axes_ratio_locked());
    assert!(h.state_mut().set_axes_ratio("3").is_err());
    assert!(h.state().view_request.is_none());
    write(&mut h, "x min", "-6");
    let camera = h.state().camera.unwrap();
    assert!(
        (camera.yscale / camera.xscale - 0.5).abs() < 1e-9,
        "{camera:?}"
    );
}

#[test]
fn a_border_that_names_an_object_is_saved_and_a_number_is_not() {
    let mut h = harness("A = (1, 1)\nb = Slider(-2, 2)");
    open(&mut h, Page::Graphics);
    write(&mut h, "x min", "b");
    let bounds = h.state().wb.view_bounds().unwrap();
    assert_eq!(bounds[0], "b");
    assert!(
        bounds[1..].iter().all(|value| value.parse::<f64>().is_ok()),
        "{bounds:?}"
    );
    // A plain number leaves the view zoomable, as the reference's free
    // number object does: the bounds are not saved.
    write(&mut h, "x min", "-3");
    assert!(h.state().wb.view_bounds().is_none());
}

#[test]
fn a_file_with_view_bounds_opens_at_them_and_keeps_them() {
    let xml = r#"<geogebra format="5.0"><euclidianView>
        <size width="600" height="400"/>
        <coordSystem xMin="-2" yMin="-1" xMax="4" yMax="3"/>
        </euclidianView><construction/></geogebra>"#;
    let mut h = harness("A = (1, 1)");
    h.state_mut()
        .wb
        .load_bytes(xml.as_bytes(), "bounds.ggb")
        .unwrap();
    h.run();
    let [xmin, xmax, ymin, ymax] = h.state().view_borders().unwrap();
    let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(close(xmin, -2.0) && close(xmax, 4.0), "{xmin} {xmax}");
    assert!(close(ymin, -1.0) && close(ymax, 3.0), "{ymin} {ymax}");
    // The view no longer zooms while it follows the bounds.
    let before = h.state().camera.unwrap();
    h.state_mut().tool.set_tool(crate::tools::Tool::ZoomIn);
    let at = h.state().view.unwrap().0.egui().center();
    click(&mut h, at);
    assert_eq!(h.state().camera.unwrap(), before);
    h.state_mut().tool.set_tool(crate::tools::Tool::Move);
    // The file keeps them instead of an origin and a scale.
    let bytes = crate::app::file_bytes(h.state()).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "again.ggb").unwrap();
    assert_eq!(
        reopened
            .view_bounds()
            .map(|bounds| bounds.map(str::to_owned)),
        Some(["-2", "-1", "4", "3"].map(str::to_owned))
    );
}

#[test]
fn the_pointer_shows_its_coordinates_when_asked() {
    let mut h = harness("A = (1, 1)");
    let wb = &mut h.state_mut().wb;
    wb.set_option(Opt::MouseCoordinates, "true").unwrap();
    assert!(!wb.can_undo());
    h.event(Event::PointerMoved(world(2.0, 3.0)));
    h.run();
    assert!(canvas_texts(&h).iter().any(|t| t == "(2, 3)"));
}

#[test]
fn the_default_styles_are_edited_and_given_to_the_selected_objects() {
    let mut h = harness("A = (1, 1)\nB = (3, 1)\n");
    open(&mut h, Page::Defaults);
    write(&mut h, "Kolor obiektu", "#FF8800");
    assert!(!h.state().wb.can_undo());
    let color = |h: &Harness<'_, App>, name: &str| {
        let wb = &h.state().wb;
        wb.property_value(wb.construction().id(name).unwrap(), Field::Color)
    };
    h.state_mut().wb.run_line("C = (4, 2)").unwrap();
    h.run();
    assert_eq!(color(&h, "C"), "#FF8800");
    assert_ne!(color(&h, "A"), "#FF8800");
    let a = h.state().wb.construction().id("A");
    h.state_mut().wb.selected = a;
    h.run();
    h.get_by_label("Zastosuj do wybranych obiektów").click();
    h.run();
    assert_eq!(color(&h, "A"), "#FF8800");
    h.get_by_label("Cofnij zmianę").click();
    h.run();
    assert_ne!(color(&h, "A"), "#FF8800");
    h.get_by_label("Przywróć style domyślne").click();
    h.run();
    assert!(h.state().wb.defaults().is_factory());
    choose(&mut h, "Rodzaj obiektu", "Punkt zależny");
    let dialog = h.state_mut().options.as_mut().unwrap();
    assert_eq!(dialog.kind, defaults::POINT_DEPENDENT);
    dialog.kind = defaults::FUNCTION;
    h.run_steps(8);
    h.get_by_label("Kolejne kolory").click();
    h.run();
    let wb = &h.state().wb;
    assert_eq!(wb.default_auto_color(defaults::FUNCTION), Some(false));
}

#[test]
fn automatic_color_of_free_points_survives_saving_the_default_style() {
    let mut h = harness("A = (1, 1)");
    open(&mut h, Page::Defaults);
    assert_eq!(
        h.state().options.as_ref().unwrap().kind,
        defaults::POINT_FREE
    );
    super::property_window::click_label(&mut h, "Kolejne kolory");
    assert!(h.query_by_label("Kolor obiektu").is_none());
    let wb = &mut h.state_mut().wb;
    wb.run_line("B = (2, 1)").unwrap();
    wb.run_line("C = (3, 1)").unwrap();
    let color = |wb: &Workbench, label| {
        wb.property_value(wb.construction().id(label).unwrap(), Field::Color)
    };
    assert_eq!(color(wb, "A"), "#4D4DFF");
    assert_eq!(color(wb, "B"), defaults::AUTO_COLORS[0]);
    assert_eq!(color(wb, "C"), defaults::AUTO_COLORS[1]);

    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "automatic point color")
        .unwrap();
    assert_eq!(
        reopened.default_auto_color(defaults::POINT_FREE),
        Some(true)
    );
    assert_eq!(color(&reopened, "B"), defaults::AUTO_COLORS[0]);
    assert_eq!(color(&reopened, "C"), defaults::AUTO_COLORS[1]);
    reopened.run_line("D = (4, 1)").unwrap();
    assert_eq!(color(&reopened, "D"), defaults::AUTO_COLORS[0]);
}

#[test]
fn newly_created_text_uses_the_serif_default_from_the_reopened_document() {
    let mut h = harness("before = \"First text\"");
    open(&mut h, Page::Defaults);
    choose(&mut h, "Rodzaj obiektu", "Tekst");
    super::property_window::click_label(&mut h, Field::TextSerif.label());

    let wb = &mut h.state_mut().wb;
    wb.run_line("after = \"Second text\"").unwrap();
    let serif = |wb: &Workbench, label| {
        let c = wb.construction();
        c.text_presentation(c.id(label).unwrap()).unwrap().serif
    };
    assert!(!serif(wb, "before"));
    assert!(serif(wb, "after"));

    let bytes = wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "default text style").unwrap();
    assert!(serif(&reopened, "after"));
    reopened.run_line("later = \"Third text\"").unwrap();
    assert!(serif(&reopened, "later"));

    let directory =
        std::env::temp_dir().join(format!("geokernel-options-text-{}", std::process::id()));
    let store = Store::new(&directory);
    store.save(&wb.preferences()).unwrap();
    let mut fresh = Workbench::default();
    fresh.set_preferences(store.load());
    fresh.take_preferred_options();
    fresh.run_line("note = \"Saved preferences\"").unwrap();
    assert!(serif(&fresh, "note"));
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn newly_inserted_images_use_the_opacity_from_the_default_style() {
    let mut h = harness("A = (0, 0)");
    open(&mut h, Page::Defaults);
    choose(&mut h, "Rodzaj obiektu", "Obraz");
    write(&mut h, Field::FillOpacity.label(), "40");
    h.key_press(egui::Key::Escape);
    h.run();
    let paste = |h: &mut Harness<'_, App>, label| {
        let image = egui::ColorImage::filled([2, 2], egui::Color32::RED);
        crate::files::paste_image(h.state_mut(), &image);
        h.run();
        let c = h.state().wb.construction();
        assert!((c.image(c.id(label).unwrap()).unwrap().style.alpha - 0.4).abs() < 1e-6);
    };
    paste(&mut h, "pic1");
    let wb = &h.state().wb;
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "images.ggb")
        .unwrap();
    paste(&mut super::property_window::harness_of(reopened), "pic2");

    let directory =
        std::env::temp_dir().join(format!("geokernel-options-images-{}", std::process::id()));
    let store = Store::new(&directory);
    store.save(&wb.preferences()).unwrap();
    let mut fresh = Workbench::default();
    fresh.set_preferences(store.load());
    fresh.take_preferred_options();
    paste(&mut super::property_window::harness_of(fresh), "pic1");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn default_boolean_colors_reach_dependent_objects_after_reopening() {
    let mut h = harness("a = 2");
    open(&mut h, Page::Defaults);
    choose(&mut h, "Rodzaj obiektu", "Wartość logiczna");
    write(&mut h, Field::Color.label(), "#123456");
    let apply = |wb: &mut Workbench, label| {
        wb.run_line(&format!("{label} = a > 0")).unwrap();
        let id = wb.construction().id(label).unwrap();
        assert_eq!(wb.property_value(id, Field::Color), "#123456");
    };
    let wb = &mut h.state_mut().wb;
    apply(wb, "q");
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "booleans.ggb")
        .unwrap();
    apply(&mut reopened, "r");

    let directory =
        std::env::temp_dir().join(format!("geokernel-options-booleans-{}", std::process::id()));
    let store = Store::new(&directory);
    store.save(&wb.preferences()).unwrap();
    let mut fresh = Workbench::default();
    fresh.set_preferences(store.load());
    fresh.load_script("a = 2").unwrap();
    apply(&mut fresh, "q");
    std::fs::remove_dir_all(directory).unwrap();
}

/// A default style keeps the length of a slider, but the command does not take
/// it, as recorded (`saved-new-look-001`).
#[test]
fn a_slider_command_has_its_own_track_beside_the_saved_defaults() {
    let mut h = harness("A = (0, 0)");
    h.state_mut()
        .wb
        .set_bar(geo_app_core::window::Bar::Toolbar, "false")
        .unwrap();
    open(&mut h, Page::Defaults);
    choose(&mut h, "Rodzaj obiektu", "Suwak");
    write(&mut h, Field::SliderWidth.label(), "135");
    write(&mut h, Field::Thickness.label(), "7");
    let apply = |wb: &mut Workbench, label| {
        wb.run_line(&format!("{label} = Slider(-1, 1)")).unwrap();
        let c = wb.construction();
        let id = c.id(label).unwrap();
        assert_eq!(wb.property_value(id, Field::SliderWidth), "200");
        let style = wb.defaults().style(defaults::NUMBER).unwrap();
        let width = defaults::value(style, Field::SliderWidth);
        assert_eq!(width.as_deref(), Some("135"));
        assert_eq!(c.drawing_style(id).line_thickness, 10);
        assert_eq!(c.appearance(id).line_opacity, Some(100));
    };
    let wb = &mut h.state_mut().wb;
    apply(wb, "a");
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "sliders.ggb")
        .unwrap();
    apply(&mut reopened, "b");

    let directory =
        std::env::temp_dir().join(format!("geokernel-options-sliders-{}", std::process::id()));
    let store = Store::new(&directory);
    store.save(&wb.preferences()).unwrap();
    let mut fresh = Workbench::default();
    fresh.set_preferences(store.load());
    fresh.take_preferred_options();
    apply(&mut fresh, "c");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_preferences_are_saved_and_restored() {
    let directory = std::env::temp_dir().join(format!("geokernel-options-{}", std::process::id()));
    let mut h = harness("A = (1, 1)");
    open(&mut h, Page::Program);
    h.get_by_label("Zapisz ustawienia").click();
    h.run();
    assert!(h.state().options.as_ref().unwrap().notice.is_none());
    let store = Store::new(&directory);
    h.state_mut().preferences = Some(store.clone());
    let wb = &mut h.state_mut().wb;
    wb.set_option(Opt::MouseCoordinates, "true").unwrap();
    wb.set_option(Opt::Rounding, "5").unwrap();
    wb.set_default(defaults::POINT_FREE, Field::PointSize, "9")
        .unwrap();
    h.run();
    h.get_by_label("Zapisz ustawienia").click();
    h.run();
    assert!(h.query_by_label("Ustawienia zapisane.").is_some());
    let saved = store.load();
    assert_eq!(
        saved.window.graphics[0],
        h.state().wb.preferences().window.graphics[0]
    );
    assert!(Opt::MouseCoordinates.is_on(&saved.program));
    assert!(!Opt::MouseCoordinates.is_set(&saved.document));
    assert_eq!(Opt::Rounding.value(&saved.document), "5");
    let style = saved.defaults.style(defaults::POINT_FREE).unwrap();
    assert_eq!(
        defaults::value(style, Field::PointSize).as_deref(),
        Some("9")
    );
    let wb = &mut h.state_mut().wb;
    wb.load_script("B = (2, 2)\n").unwrap();
    assert_eq!(wb.option_value(Opt::Rounding), "5");
    h.get_by_label("Przywróć ustawienia domyślne").click();
    h.run();
    assert_eq!(h.state().wb.option_value(Opt::Rounding), "2");
    assert_eq!(h.state().wb.option_value(Opt::MouseCoordinates), "false");
    assert_eq!(store.load(), Preferences::default());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn saving_settings_restores_the_second_graphics_view_in_a_new_window() {
    use geo_app_core::views::ViewId;

    let directory =
        std::env::temp_dir().join(format!("geokernel-options-graphics-{}", std::process::id()));
    let store = Store::new(&directory);
    let mut h = harness("A = (1, 1)");
    h.state_mut().preferences = Some(store.clone());
    h.state_mut().wb.set_perspective("GD").unwrap();
    h.run_steps(4);
    assert!(h.state_mut().activate_view(ViewId::Second));
    h.state_mut().set_decor_as_step(geo_app_core::app::Decor {
        axes: true,
        grid: false,
    });
    h.state_mut().wb.set_option(Opt::YShow, "false").unwrap();
    h.run_steps(4);

    let graphics = h.state().wb.preferences().window.graphics;
    let second = graphics[1].unwrap();
    assert!(!second.grid);
    assert_eq!(second.axes, [true, false]);
    open(&mut h, Page::Program);
    h.get_by_label("Zapisz ustawienia").click();
    h.run();
    let saved = store.load();
    assert_eq!(saved.window.graphics, graphics);

    let mut next = Workbench::default();
    next.set_preferences(saved);
    next.take_preferred_options();
    assert!(next.shows_view(ViewId::Second));
    next.turn_to(ViewId::Second);
    assert_eq!(next.file_view(), Some(second));
    assert!(!next.decor().grid);
    assert_eq!(next.option_value(Opt::YShow), "false");
    next.load_script("").unwrap();
    next.turn_to(ViewId::Second);
    assert_eq!(next.file_view(), Some(second));
    h.state_mut().wb.set_perspective("G").unwrap();
    assert!(!h.state().wb.shows_view(ViewId::Second));
    h.state_mut().files.due = Some(geo_app_core::files::Next::New);
    h.run();
    assert!(h.state().wb.shows_view(ViewId::Second));
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn algebra_headings_collapse_their_rows() {
    let mut h = harness("A = (0, 0)\nB = (4, 0)\nf = Segment(A, B)");
    h.state_mut().wb.set_option(Opt::AlgebraSort, "0").unwrap();
    h.run();
    let has_point = |h: &Harness<'_, App>| {
        canvas_texts(h)
            .iter()
            .any(|text| text.contains("A = (0, 0)"))
    };
    assert!(has_point(&h));
    h.get_by_label("Obiekty swobodne").click();
    h.run();
    assert_eq!(h.state().wb.collapsed_groups(), [0]);
    assert!(!has_point(&h));
    h.get_by_label("Obiekty swobodne").click();
    h.run();
    assert!(has_point(&h));
}

#[test]
fn spreadsheet_layout_edits_reach_the_grid_and_survive_reopening() {
    let mut h = harness("A1 = 2");
    h.state_mut().show_spreadsheet = true;
    h.run();
    open(&mut h, Page::Spreadsheet);
    for option in [
        Opt::SheetGrid,
        Opt::SheetColumns,
        Opt::SheetRows,
        Opt::SheetSpecialEditor,
        Opt::SheetTooltips,
        Opt::SheetEquals,
    ] {
        super::property_window::click_label(&mut h, option.label());
        assert_ne!(h.state().wb.option_value(option), option.default());
    }
    let assert_layout = |wb: &Workbench| {
        let grid = wb.spreadsheet_grid();
        let layout = grid.layout;
        assert!(!grid.show_lines);
        assert!(!layout.column_header && !layout.row_header);
        assert!(layout.horizontal_bar && layout.vertical_bar);
        assert!(!layout.tooltips && layout.special_editor && layout.equals_required);
    };
    assert_layout(&h.state().wb);
    assert!(h.query_by_label("Kolumna A").is_none());
    assert!(h.query_by_label("Wiersz 1").is_none());
    let bytes = h.state().wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "Arkusz.ggb").unwrap();
    assert_layout(&reopened);
    for (cell, input, display) in [
        ("B1", "a1", "a1"),
        ("B2", "=A1 + 3", "5"),
        ("B3", "Use \"=\" for formulas", "Use \"=\" for formulas"),
    ] {
        let cell = geo_kernel::spreadsheet::Address::parse(cell).unwrap();
        reopened.edit_spreadsheet_cell(cell, input).unwrap();
        assert_eq!(reopened.spreadsheet_display(cell), display);
    }
    let directory =
        std::env::temp_dir().join(format!("geokernel-sheet-options-{}", std::process::id()));
    let store = Store::new(&directory);
    store.save(&h.state().wb.preferences()).unwrap();
    let mut fresh = Workbench::default();
    fresh.set_preferences(store.load());
    fresh.take_preferred_options();
    assert_layout(&fresh);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn each_spreadsheet_scrollbar_has_its_own_saved_switch() {
    let mut h = harness("A1 = 2");
    h.state_mut().show_spreadsheet = true;
    h.run();
    open(&mut h, Page::Spreadsheet);
    super::property_window::click_label(&mut h, Opt::SheetVerticalBar.label());
    h.key_press(egui::Key::Escape);
    h.run();
    let horizontal = "Poziome przewijanie arkusza";
    let vertical = "Pionowe przewijanie arkusza";
    assert!(h.query_by_label(vertical).is_none());
    let bar = h.get_by_label(horizontal).rect();
    drag(
        &mut h,
        bar.left_center() + egui::vec2(4.0, 0.0),
        bar.center(),
    );
    assert!(h
        .query_by_role_and_label(egui::accesskit::Role::Button, "A1")
        .is_none());
    assert!(h.query_by_label("Wiersz 1").is_some());

    open(&mut h, Page::Spreadsheet);
    super::property_window::click_label(&mut h, Opt::SheetVerticalBar.label());
    super::property_window::click_label(&mut h, Opt::SheetHorizontalBar.label());
    h.key_press(egui::Key::Escape);
    h.run();
    let check = |h: &mut Harness<'_, App>| {
        h.state_mut().show_spreadsheet = true;
        h.run();
        assert!(h.query_by_label(horizontal).is_none());
        assert!(h.query_by_label(vertical).is_some());
        let layout = h.state().wb.spreadsheet_grid().layout;
        assert!(!layout.horizontal_bar && layout.vertical_bar);
    };
    check(&mut h);
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&crate::app::file_bytes(h.state()).unwrap(), "scrollbar.ggb")
        .unwrap();
    check(&mut super::property_window::harness_of(reopened));
    let directory = std::env::temp_dir().join(format!(
        "geokernel-options-scrollbar-{}",
        std::process::id()
    ));
    let store = Store::new(&directory);
    store.save(&h.state().wb.preferences()).unwrap();
    let mut fresh = Workbench::default();
    fresh.set_preferences(store.load());
    fresh.take_preferred_options();
    check(&mut super::property_window::harness_of(fresh));
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn descriptions_and_definitions_are_distinct_in_a_reopened_spreadsheet() {
    let mut h = harness("A1 = (0, 0)\nB1 = (4, 0)\nC1 = Segment(A1, B1)");
    open(&mut h, Page::Spreadsheet);
    let cell = geo_kernel::spreadsheet::Address::parse("C1").unwrap();
    for (style, expected) in [("Opis", "Odcinek A1, B1"), ("Definicja", "Segment(A1, B1)")] {
        choose(&mut h, Opt::SpreadsheetStyle.label(), style);
        let wb = &h.state().wb;
        assert_eq!(wb.spreadsheet_cell_text(cell), expected);
        let mut reopened = Workbench::default();
        reopened
            .load_bytes(&wb.export_ggb(None).unwrap(), "Arkusz.ggb")
            .unwrap();
        assert_eq!(reopened.spreadsheet_cell_text(cell), expected);
    }
}

#[test]
fn the_algebra_view_sorts_and_leaves_out_what_the_options_say() {
    let mut h = harness(
        "B = (1, 1)\ns = Segment(B, (2, 3))\nA_{10} = (0, 1)\nA_2 = (3, 1)\nM = Midpoint(B, A_2)\n",
    );
    let shown = |h: &Harness<'_, App>| -> Vec<String> {
        h.state()
            .wb
            .shown_rows()
            .map(|row| row.label.clone())
            .collect()
    };
    let built = ["B", "s", "A_{10}", "A_2", "M"];
    assert_eq!(shown(&h), built);
    open(&mut h, Page::Algebra);
    choose(&mut h, "Sortuj według", "Zależności");
    assert_eq!(shown(&h), ["A_2", "A_{10}", "B", "M", "s"]);
    choose(&mut h, "Sortuj według", "Rodzaju obiektu");
    assert_eq!(shown(&h), ["s", "A_2", "A_{10}", "B", "M"]);
    let wb = &mut h.state_mut().wb;
    let m = ["M".to_owned()];
    wb.edit_property(&m, Field::Layer, "2", None).unwrap();
    h.run();
    choose(&mut h, "Sortuj według", "Warstwy");
    assert_eq!(shown(&h).last().unwrap(), "M");
    choose(&mut h, "Sortuj według", "Kolejności konstrukcji");
    let wb = &mut h.state_mut().wb;
    wb.edit_property(&["s".to_owned()], Field::Auxiliary, "true", None)
        .unwrap();
    h.run();
    assert_eq!(shown(&h), ["B", "A_{10}", "A_2", "M"]);
    h.get_by_label("Pokaż obiekty pomocnicze").click();
    h.run();
    assert_eq!(shown(&h), built);
    choose(&mut h, "Sortuj według", "Zależności");
    let wb = &h.state().wb;
    let auxiliary = wb.shown_rows().find(|row| row.label == "s").unwrap();
    assert!(matches!(
        wb.row_group(auxiliary),
        Some(geo_app_core::workbench::AlgebraGroup::Dependency(2))
    ));
    h.state_mut().wb.toggle_group(2);
    assert!(h.state().wb.collapsed_groups().contains(&2));
    h.state_mut().wb.toggle_group(2);
    h.run();
    assert!(!h.state().wb.collapsed_groups().contains(&2));
    choose(&mut h, "Sortuj według", "Kolejności konstrukcji");
    let row = |h: &Harness<'_, App>| {
        let row = h.state().wb.current_rows().last().unwrap().clone();
        (row.head, row.value)
    };
    let both = ("M = Midpoint(B, A_2)".to_owned(), Some("(2, 1)".to_owned()));
    assert_eq!(row(&h), both);
    choose(&mut h, "Opisy", "Wartość");
    assert_eq!(row(&h), ("M = (2, 1)".into(), None));
    choose(&mut h, "Opisy", "Definicja");
    assert_eq!(row(&h), (both.0.clone(), None));
    h.get_by_label("Cofnij zmianę").click();
    h.run();
    h.get_by_label("Cofnij zmianę").click();
    h.run();
    assert_eq!(row(&h), both);
}

/// Where the world point `(x, y)` is drawn now.
fn drawn(h: &Harness<'_, App>, x: f64, y: f64) -> Pos2 {
    let (rect, t) = h.state().view.unwrap();
    let (sx, sy) = t.world_to_screen(x, y);
    rect.min.egui() + egui::vec2(sx as f32, sy as f32)
}

#[test]
fn automatic_labels_follow_the_algebra_view() {
    let mut h = harness("");
    let shown = |h: &Harness<'_, App>, label: &str| {
        let wb = &h.state().wb;
        let id = wb.construction().id(label).unwrap();
        wb.property_value(id, Field::ShowLabel)
    };
    h.state_mut().tool.set_tool(Tool::Point);
    click(&mut h, world(0.0, 0.0));
    assert_eq!(labels(&h), ["A"]);
    assert_eq!(shown(&h, "A"), "true");
    h.state_mut().toggle_panel(geo_app_core::dock::ALGEBRA);
    h.run();
    assert!(!h.state().shows_panel(geo_app_core::dock::ALGEBRA));
    let at = drawn(&h, 1.0, 1.0);
    click(&mut h, at);
    assert_eq!(labels(&h), ["A", "B"]);
    assert_eq!(shown(&h, "B"), "false");
    // a choice other than automatic does not look at the view
    open(&mut h, Page::Document);
    choose(&mut h, "Etykiety nowych obiektów", "Wszystkie nowe obiekty");
    h.state_mut().options = None;
    h.run();
    let at = drawn(&h, 2.0, 1.0);
    click(&mut h, at);
    assert_eq!(shown(&h, "C"), "true");
}

#[test]
fn the_field_of_a_free_angle_is_in_the_unit_of_the_document() {
    let mut h = harness("α = 30°\n");
    let field_texts = |h: &Harness<'_, App>| canvas_texts(h).join("|");
    assert!(field_texts(&h).contains("30°"), "{}", field_texts(&h));
    open(&mut h, Page::Document);
    choose(&mut h, "Jednostka kąta", "Radiany");
    h.state_mut().options = None;
    h.run();
    assert!(field_texts(&h).contains("0.52 rad"), "{}", field_texts(&h));
    let typed = |h: &mut Harness<'_, App>, text: &str| {
        h.get_by_label("Wartość α").click();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
        h.run();
        h.get_by_label("Wartość α").type_text(text);
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        let wb = &h.state().wb;
        match wb.construction().value(wb.construction().id("α").unwrap()) {
            geo_kernel::Value::Number(v) => v,
            other => panic!("{other:?}"),
        }
    };
    assert!((typed(&mut h, "1") - 1.0).abs() < 1e-12);
    open(&mut h, Page::Document);
    choose(&mut h, "Jednostka kąta", "Stopnie, minuty, sekundy");
    h.state_mut().options = None;
    h.run();
    assert!(
        field_texts(&h).contains("57°17'44.81″"),
        "{}",
        field_texts(&h)
    );
    let dms = typed(&mut h, "10°30'");
    assert!((dms - 10.5f64.to_radians()).abs() < 1e-12, "{dms}");
}

/// The sizes of the painted texts, by their text.
fn text_sizes(h: &Harness<'_, App>) -> Vec<(String, f32)> {
    h.output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => {
                let size = text.galley.job.sections.first()?.format.font_id.size;
                Some((text.galley.text().to_owned(), size))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn labels_texts_and_axis_numbers_follow_the_font_size() {
    let mut h = harness("A = (1, 1)\ntxt = Text(\"hello\", (2, 2))\n");
    // the drawing is painted after the algebra view
    let size = |h: &Harness<'_, App>, text: &str| {
        text_sizes(h)
            .into_iter()
            .rfind(|(shown, _)| shown == text)
            .map(|(_, size)| size)
    };
    assert_eq!(h.state().wb.option_value(Opt::FontSize), "2");
    assert_eq!(size(&h, "A"), Some(16.0));
    assert_eq!(size(&h, "hello"), Some(16.0));
    // `EuclidianView.initFontCoords`: 0.75 of the font size, at least 10
    assert_eq!(size(&h, "2"), Some(12.0));
    open(&mut h, Page::Document);
    choose(&mut h, "Rozmiar czcionki", "32");
    h.state_mut().options = None;
    h.run();
    assert_eq!(size(&h, "A"), Some(32.0));
    assert_eq!(size(&h, "hello"), Some(32.0));
    assert_eq!(size(&h, "2"), Some(24.0));
    assert_eq!(crate::grid::tick_font_size(12.0), 10.0);
    // the size is written to the file and read back
    let bytes = h.state().wb.export_ggb(None).unwrap();
    let mut wb = Workbench::default();
    wb.load_bytes(&bytes, "font.ggb").unwrap();
    assert_eq!(wb.option_value(Opt::FontSize), "7");
}

/// The widest stroke of a line painted in the last frame.
fn widest_line(h: &Harness<'_, App>) -> f32 {
    h.output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { stroke, .. } => Some(stroke.width),
            egui::Shape::Path(path) => Some(path.stroke.width),
            _ => None,
        })
        .fold(0.0, f32::max)
}

#[test]
fn lines_get_thicker_with_the_zoom_when_the_file_says_so() {
    let mut widths = Vec::new();
    for scaled in ["", r#" lineThicknessScaled="true""#] {
        let mut h = harness("");
        let file = format!(
            r#"<geogebra><euclidianView>
              <size width="800" height="600"/>
              <coordSystem xZero="400" yZero="300" scale="100"/>
              <evSettings axes="false" grid="false"{scaled}/>
            </euclidianView><construction>
              <element type="point" label="A"><coords x="-1" y="0" z="1"/></element>
              <element type="point" label="B"><coords x="1" y="0" z="1"/></element>
              <command name="Segment"><input a0="A" a1="B"/><output a0="s"/></command>
              <element type="segment" label="s"><lineStyle thickness="5" type="0"/></element>
            </construction></geogebra>"#
        );
        h.state_mut()
            .wb
            .load_bytes(file.as_bytes(), "zoomed.ggb")
            .unwrap();
        h.state_mut().view_request = Some(crate::app::ViewRequest::Initial);
        h.run();
        let xscale = h.state().view.unwrap().1.xscale() as f32;
        widths.push((widest_line(&h), xscale));
    }
    let [(plain, _), (scaled, xscale)] = widths[..] else {
        unreachable!()
    };
    assert_eq!(plain, 2.5);
    assert!(
        (scaled - plain * xscale / 50.0).abs() < 1e-3,
        "{scaled} at {xscale}"
    );
    assert!(scaled > plain);
}

/// Showing or hiding the axes or the grid through the menu or the style bar
/// is one undo step (`processAxes`, `showAxesCmd` store undo info), and
/// every undo state carries the flags of its time: hiding the grid in the
/// options dialog, which stores none, comes back on the next undo of an
/// earlier step, as the reference's undo XML holds the view settings.
#[test]
fn axes_and_grid_are_part_of_the_undo_states() {
    let mut h = harness("A = (1, 1)\n");
    let shown = h.state().decor;
    assert!(shown.axes && shown.grid);
    let hidden = geo_app_core::app::Decor {
        axes: false,
        ..shown
    };
    h.state_mut().set_decor_as_step(hidden);
    h.run();
    assert_eq!(h.state().wb.undo_depth().0, 1);
    undo(&mut h);
    assert_eq!(h.state().decor, shown);
    redo(&mut h);
    assert_eq!(h.state().decor, hidden);
    // A point after the step, then the grid hidden with no step of its own.
    h.state_mut().input = "B = (2, 2)".to_owned();
    h.state_mut().submit_input();
    h.run();
    assert!(h.state().wb.construction().id("B").is_some());
    h.state_mut().decor.grid = false;
    h.run();
    h.state_mut().undo();
    h.run();
    assert!(h.state().wb.construction().id("B").is_none());
    assert_eq!(h.state().decor, hidden, "the grid of the stored state");
}

#[test]
fn default_fill_choices_do_not_offer_an_image_without_a_picker() {
    let mut h = harness("A = (1, 1)");
    open(&mut h, Page::Defaults);
    choose(&mut h, "Rodzaj obiektu", "Wycinek krzywej stożkowej");
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, Field::FillType.label())
        .click();
    h.run();
    assert!(h.query_by_label("Symbole").is_some());
    assert!(h
        .query_by_label(geo_app_core::properties::IMAGE_FILL)
        .is_none());
}
