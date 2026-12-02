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
    h.get_by_label(choice).click();
    h.run();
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
        ("Stopnie, minuty, sekundy", "33°41'24\""),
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
        field_texts(&h).contains("57°17'44.81\""),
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
    assert_eq!(size(&h, "2"), Some(16.0));
    open(&mut h, Page::Document);
    choose(&mut h, "Rozmiar czcionki", "32");
    h.state_mut().options = None;
    h.run();
    assert_eq!(size(&h, "A"), Some(32.0));
    assert_eq!(size(&h, "hello"), Some(32.0));
    assert_eq!(size(&h, "2"), Some(32.0));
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
