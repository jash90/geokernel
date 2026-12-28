//! Controls of the properties window that the reference has and the
//! earlier tabs lacked: each is changed in the window, saved, read back,
//! and compared with the file GeoGebra saved for the same value.

use super::property_window::{
    click_tab, harness_of, offered, open, reopened, round_trip, set, settle, type_into, witness,
};
use super::*;
use geo_app_core::properties::Field;

const CAPTIONED: &str = "note = \"Dynamic\"\nA = (1, 2)\nB = (3, 1)\nl = Line(A, B)\n\
    s = Segment(A, B)\nh = Ray(A, B)\nv = Vector(A, B)\ntitle = \"Styled title\"\n\
    run = Button(\"Apply\")";

#[test]
fn renaming_a_vertex_keeps_the_polygon_side_labels_and_their_dependents() {
    let mut h =
        harness("A = (0, 0)\nB = (4, 0)\nC = (0, 3)\np = Polygon(A, B, C)\nM = Midpoint(b)");
    let assert_renamed = |wb: &Workbench| {
        let c = wb.construction();
        let [renamed, corner, side, midpoint] =
            ["P", "C", "b", "M"].map(|label| c.id(label).unwrap());
        assert!(c.id("A").is_none());
        assert!(c.id("a").is_some());
        assert!(c.id("p_1").is_none());
        assert_eq!(c.segment_endpoints(side), Some((corner, renamed)));
        assert_eq!(c.value(midpoint), Value::Point { x: 0.0, y: 1.5 });
    };

    open(&mut h, "A");
    set(&mut h, Field::Name, "P");
    assert_eq!(h.state().properties.as_ref().unwrap().primary(), "P");
    assert_renamed(&h.state().wb);
    for wb in reopened(&h.state().wb) {
        assert_renamed(&wb);
    }

    let wb = &mut h.state_mut().wb;
    assert!(wb.undo());
    assert!(wb.construction().id("A").is_some());
    assert!(wb.redo());
    assert_renamed(wb);
}

/// Empties the text field of `field` in the window and confirms it.
fn clear(h: &mut Harness<'_, App>, field: Field) {
    let primary = h.state().properties.as_ref().unwrap().primary().to_owned();
    let id = h.state().wb.construction().id(&primary).unwrap();
    let label = field.label_for(h.state().wb.construction(), id);
    let tab = field.tab_for(h.state().wb.construction(), id);
    click_tab(h, tab);
    settle(h);
    h.get_by_label(label).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.key_press(egui::Key::Backspace);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
}

#[test]
fn any_object_takes_a_text_as_its_caption() {
    use Field::*;
    let mut h = harness(CAPTIONED);
    round_trip(
        &mut h,
        &witness("saved-styles-001"),
        &["A", "l", "s", "h", "v"].map(|label| (label, DynamicCaption, "note")),
    );
    round_trip(
        &mut h,
        &witness("saved-styles-006"),
        &[("title", DynamicCaption, "note")],
    );
    round_trip(
        &mut h,
        &witness("saved-styles-007"),
        &[("run", DynamicCaption, "note")],
    );
    let a = h.state().wb.construction().id("A").unwrap();
    assert_eq!(h.state().wb.palette().dynamic_caption(a), Some("Dynamic"));
    // The checkbox restores the static caption and removes the text link.
    open(&mut h, "A");
    let before = h.state().wb.undo_depth().0;
    assert!(h
        .state_mut()
        .wb
        .edit_property(&["A".to_owned()], DynamicCaption, "B", None)
        .is_err());
    assert_eq!(h.state().wb.undo_depth().0, before);
    set(&mut h, UseDynamicCaption, "false");
    let a = h.state().wb.construction().id("A").unwrap();
    assert_eq!(h.state().wb.property_value(a, DynamicCaption), "");
    assert_eq!(h.state().wb.undo_depth().0, before + 1);
    for restored in reopened(&h.state().wb) {
        let a = restored.construction().id("A").unwrap();
        assert_eq!(restored.property_value(a, DynamicCaption), "");
        assert_eq!(restored.exported_style("A").unwrap().dynamic_caption, None);
        let l = restored.construction().id("l").unwrap();
        assert_eq!(restored.property_value(l, DynamicCaption), "note");
        assert_eq!(restored.property_value(l, UseDynamicCaption), "true");
    }
}

#[test]
fn an_imported_dynamic_caption_follows_a_renamed_text_and_survives_both_formats() {
    let mut h = harness_of(witness("saved-styles-001"));
    open(&mut h, "note");
    set(&mut h, Field::Name, "myNote");

    let assert_caption = |wb: &Workbench| {
        let a = wb.construction().id("A").unwrap();
        assert_eq!(wb.property_value(a, Field::UseDynamicCaption), "true");
        assert_eq!(wb.property_value(a, Field::DynamicCaption), "myNote");
        assert_eq!(wb.palette().dynamic_caption(a), Some("Dynamic"));
    };
    assert_caption(&h.state().wb);
    for wb in reopened(&h.state().wb) {
        assert_caption(&wb);
    }
}

#[test]
fn a_text_at_a_start_point_takes_a_label_offset() {
    use Field::*;
    let mut h = harness("P = (2, 1)\nboxed = \"Framed\"");
    open(&mut h, "boxed");
    // a text placed by its own position has no label offset
    assert!(!offered(&h, LabelX));
    set(&mut h, Anchor, "P");
    round_trip(
        &mut h,
        &witness("saved-styles-006"),
        &[("boxed", LabelX, "6"), ("boxed", LabelY, "-4")],
    );
}

#[test]
fn a_typed_slider_has_the_style_of_the_slider_command() {
    use Field::*;
    let mut wb = Workbench::default();
    wb.run_line("Slider(0, 5)").unwrap();
    let a = wb.construction().id("a").unwrap();
    // `CmdSlider`: the name and value, a track 10 thick at an opacity of 100
    for (field, value) in [(LabelMode, "1"), (Thickness, "5"), (LineOpacity, "39")] {
        assert_eq!(wb.property_value(a, field), value, "{field:?}");
    }
    let style = wb.exported_style("a").unwrap();
    let line = style.line.unwrap();
    assert_eq!(
        (style.label_mode, line.thickness, line.opacity),
        (Some(1), Some(10), Some(100))
    );
}

#[test]
fn slider_size_and_animation_accept_numeric_expressions_in_the_slider_tab() {
    use Field::*;
    let mut h = harness("n = 2\na = Slider(0, 10)");
    open(&mut h, "a");
    click_tab(&mut h, geo_app_core::properties::Tab::Slider);
    let edits = [
        (SliderWidth, "60 n", "120"),
        (SliderKnob, "3 n", "6"),
        (Thickness, "n + 0.5", "2.5"),
        (SliderStep, "n / 4", "n / 4"),
        // AnimationSpeedModel shows the number object's label.
        (AnimationSpeed, "3 n", "3n"),
    ];
    let slider = h.state().wb.construction().id("a").unwrap();
    for (field, expression, expected) in edits {
        let label = field.label_for(h.state().wb.construction(), slider);
        type_into(&mut h, label, expression);
        assert_eq!(h.state().wb.property_value(slider, field), expected);
    }
    for mut restored in reopened(&h.state().wb) {
        let c = restored.construction();
        let slider = c.id("a").unwrap();
        let source = c.id("n").unwrap();
        for (field, _, expected) in edits {
            assert_eq!(
                restored.property_value(slider, field),
                expected,
                "{field:?}"
            );
        }
        assert_eq!(c.animation_speed(slider), Some(6.0));
        assert_eq!(c.slider_step_value(slider), 0.5);
        restored.set_number(source, 3.0);
        assert_eq!(restored.construction().animation_speed(slider), Some(9.0));
        assert_eq!(restored.construction().slider_step_value(slider), 0.75);
    }
}

#[test]
fn wide_slider_tracks_and_clamped_text_percentages_survive_saves() {
    let mut h = harness("a = Slider(0, 10)\nT = \"text\"");
    kept(
        &mut h,
        &[
            ("a", Field::Thickness, "150.5"),
            ("T", Field::TextSize, "10000"),
        ],
    );
    type_into(&mut h, Field::TextSize.label(), "15000");
    let wb = &h.state().wb;
    let text = wb.construction().id("T").unwrap();
    assert_eq!(wb.property_value(text, Field::TextSize), "10000");
}

#[test]
fn wide_position_and_slider_values_survive_saves() {
    let mut h = harness("a = Slider(0, 10)\nT = \"text\"");
    kept(
        &mut h,
        &[
            ("a", Field::SliderWidth, "-20000"),
            ("a", Field::SliderKnob, "120"),
            ("a", Field::SliderStep, "2000000000"),
            ("T", Field::PositionX, "3000000000"),
        ],
    );
    let c = h.state().wb.construction();
    let a = c.id("a").unwrap();
    let slider = c.slider_geometry(a, (1.0, 1.0), |p| p).unwrap();
    assert_eq!(slider.radius, 120.5);
    assert_eq!(slider.pointer(slider.end), (20000.0, 20000.0));
}

#[test]
fn the_fix_control_blocks_a_free_point_and_survives_two_saves() {
    use Field::Fixed;
    let mut h = harness("A = (1, 2)");
    open(&mut h, "A");
    set(&mut h, Fixed, "true");
    let [native, archive] = reopened(&h.state().wb);
    let [native_after_import, archive_after_import] = reopened(&archive);
    for wb in [native, archive, native_after_import, archive_after_import] {
        let c = wb.construction();
        let a = c.id("A").unwrap();
        assert_eq!(wb.property_value(a, Fixed), "true");
        assert!(geo_app_core::interact::selection_points(c, &[a]).is_empty());
    }
}

const MOVING: &str = "c = Circle((0, 0), 2)\nP = Point(c)\nA = (1, 2)\nv = (2, 1)";

/// Sets every edit in the window and checks it after saving and reopening.
fn kept(h: &mut Harness<'_, App>, edits: &[(&str, Field, &str)]) {
    for &(label, field, value) in edits {
        open(h, label);
        set(h, field, value);
    }
    for restored in reopened(&h.state().wb) {
        for &(label, field, value) in edits {
            let id = restored.construction().id(label).unwrap();
            assert_eq!(
                restored.property_value(id, field),
                value,
                "{label} {field:?}"
            );
        }
    }
}

#[test]
fn a_vertical_increment_formula_follows_n_and_survives_reopening() {
    fn y_of_a(wb: &Workbench) -> f64 {
        let c = wb.construction();
        let Value::Point { y, .. } = c.value(c.id("A").unwrap()) else {
            panic!("A is not a point");
        };
        y
    }

    /// Presses Up with A selected and returns how far A moved.
    fn up_step(h: &mut Harness<'_, App>) -> f64 {
        let id = h.state().wb.construction().id("A").unwrap();
        h.state_mut().select_objects(&[id]);
        h.run();
        let before = y_of_a(&h.state().wb);
        h.key_press(egui::Key::ArrowUp);
        h.run();
        y_of_a(&h.state().wb) - before
    }

    fn set_n(h: &mut Harness<'_, App>, value: f64) {
        let n = h.state().wb.construction().id("n").unwrap();
        assert!(h.state_mut().wb.set_number(n, value));
        h.run();
    }
    let mut h = harness("n = 2\nL = {2, n, 8}\nf(x) = x^2 + n\nA = (0, 0)");
    open(&mut h, "A");
    set(&mut h, Field::VerticalIncrement, "Sum[f(L)]");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().properties.is_none());
    assert_eq!(up_step(&mut h), 78.0);
    assert!(h.get_by_label("Widok graficzny").is_focused());
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert_eq!(y_of_a(&h.state().wb), 0.0);

    set_n(&mut h, 3.0);
    assert_eq!(up_step(&mut h), 86.0);

    for wb in reopened(&h.state().wb) {
        let a = wb.construction().id("A").unwrap();
        let saved = wb.property_value(a, Field::VerticalIncrement);
        assert_eq!(saved, "Sum[f(L)]");

        let mut h = harness_of(wb);
        assert_eq!(up_step(&mut h), 86.0);
        // A frozen number would still give 86 here.
        set_n(&mut h, 4.0);
        assert_eq!(up_step(&mut h), 96.0);
    }
}

#[test]
fn a_point_on_a_path_animates_with_its_own_step_speed_and_repeat() {
    use Field::*;
    let mut h = harness(MOVING);
    round_trip(
        &mut h,
        &witness("saved-property-window-003"),
        &[
            ("P", AnimationStep, "0.05"),
            ("P", AnimationSpeed, "3"),
            ("P", AnimationMode, "2"),
            ("P", Animating, "true"),
            ("A", AnimationStep, "0.5"),
            ("v", AnimationStep, "0.2"),
        ],
    );
    for mut restored in reopened(&h.state().wb) {
        let c = restored.construction();
        let point = c.id("P").unwrap();
        let before = c.value(point);
        restored.set_animation_running(true);
        assert!(restored.animate(30.0));
        assert_ne!(restored.construction().value(point), before);
    }
    round_trip(
        &mut h,
        &witness("saved-property-final-002"),
        &[("A", VerticalIncrement, "0.25")],
    );
    // The speed field takes any finite number, as the reference's does; the
    // kernel clamps only the speed it animates with (`MAX_ANIMATION_SPEED`).
    open(&mut h, "P");
    set(&mut h, AnimationSpeed, "250");
    for wb in std::iter::once(&h.state().wb).chain(reopened(&h.state().wb).iter()) {
        let point = wb.construction().id("P").unwrap();
        assert_eq!(wb.property_value(point, AnimationSpeed), "250");
    }
    // a free point does not animate; a step must be a positive number
    open(&mut h, "A");
    assert!(!offered(&h, Animating));
    assert!(h
        .state_mut()
        .wb
        .edit_property(&["A".to_owned()], AnimationStep, "-1", None)
        .is_err());
}

#[test]
fn an_image_takes_a_label_offset() {
    use Field::*;
    let reference = witness("saved-property-window-003");
    let art = reference.construction().id("art").unwrap();
    let mut h = harness_of(saved_images());
    open(&mut h, "anchoredImage");
    for field in [LabelX, LabelY] {
        set(&mut h, field, &reference.property_value(art, field));
    }
    for restored in reopened(&h.state().wb) {
        let image = restored.construction().id("anchoredImage").unwrap();
        assert_eq!(
            [LabelX, LabelY].map(|field| restored.property_value(image, field)),
            ["12", "-8"]
        );
    }
}

#[test]
fn a_free_text_takes_its_content_and_a_dependent_one_its_rounding() {
    use Field::*;
    let mut h = harness(
        "count = 4\ntally = \"count: \" + count\ntotal = \"total: \" + 31 count\nplain = \"Plain\"",
    );
    open(&mut h, "plain");
    assert!(!offered(&h, Definition) && !offered(&h, Rounding));
    open(&mut h, "tally");
    assert!(!offered(&h, TextContent));
    round_trip(
        &mut h,
        &witness("saved-styles-006"),
        &[("tally", Rounding, "5"), ("total", Rounding, "10")],
    );
    kept(
        &mut h,
        &[("plain", TextContent, "Edited text\nSecond line")],
    );
    // the content keeps its spaces and is one undo step
    let before = h.state().wb.undo_depth().0;
    h.state_mut()
        .wb
        .edit_property(&["plain".to_owned()], TextContent, "  two  ", None)
        .unwrap();
    let plain = h.state().wb.construction().id("plain").unwrap();
    assert_eq!(h.state().wb.property_value(plain, TextContent), "  two  ");
    assert_eq!(h.state().wb.undo_depth().0, before + 1);
}

/// The images the pinned harness saved: one on the screen, one by
/// coordinates, one by three points, one by two corners, a centred one.
fn saved_images() -> Workbench {
    witness("saved-images-001")
}

#[test]
fn an_image_takes_its_corners_its_centre_and_a_place_on_the_screen() {
    use Field::*;
    let reference = saved_images();
    let saved = |label: &str, field: Field| {
        reference.property_value(reference.construction().id(label).unwrap(), field)
    };
    let mut h = harness_of(saved_images());
    // the corners of the image placed by points
    let corners = [ImageCorner1, ImageCorner2, ImageCorner4]
        .map(|field| (field, saved("anchoredImage", field)));
    assert_eq!(
        corners.each_ref().map(|(_, value)| &**value),
        ["A", "B", "D"]
    );
    open(&mut h, "worldImage");
    assert!(!offered(&h, PositionX) && !offered(&h, ImageCenter));
    for (field, value) in &corners {
        set(&mut h, *field, value);
    }
    // the second corner can go, the first one places the image
    set(&mut h, ImageCorner2, "(7, 1)");
    assert!(h
        .state_mut()
        .wb
        .edit_property(&["worldImage".to_owned()], ImageCorner1, "", None)
        .is_err());
    // on the screen and back, an image stays where it was
    open(&mut h, "backImage");
    set(&mut h, Absolute, "true");
    set(&mut h, Absolute, "false");
    let back = h.state().wb.construction().id("backImage").unwrap();
    let corner = h.state().wb.property_value(back, ImageCorner1);
    let [x, y] = corner
        .trim_matches(|c| c == '(' || c == ')')
        .split(", ")
        .map(|v| v.parse::<f64>().unwrap())
        .collect::<Vec<_>>()[..]
    else {
        panic!("{corner}")
    };
    assert!((x + 5.0).abs() < 0.05 && (y - 1.0).abs() < 0.05, "{corner}");
    // an image placed on the screen at the place of the fixed one
    set(&mut h, Absolute, "true");
    assert!(!offered(&h, ImageCorner1) && !offered(&h, CenterImage));
    for field in [PositionX, PositionY] {
        set(&mut h, field, &saved("fixedImage", field));
    }
    // back in the world, the first corner is where it was on the screen
    open(&mut h, "fixedImage");
    set(&mut h, Absolute, "false");
    assert!(offered(&h, ImageCorner1) && !offered(&h, PositionX));
    // the centre is the first corner and back
    let centre = saved("animatedImage", ImageCenter);
    assert_eq!(centre, "(6, 0)");
    open(&mut h, "animatedImage");
    assert!(!offered(&h, Absolute) && !offered(&h, ImageCorner1));
    set(&mut h, CenterImage, "false");
    assert_eq!(
        h.state().wb.property_value(
            h.state().wb.construction().id("animatedImage").unwrap(),
            ImageCorner1
        ),
        centre
    );
    set(&mut h, CenterImage, "true");
    for restored in reopened(&h.state().wb) {
        let value = |label: &str, field| {
            restored.property_value(restored.construction().id(label).unwrap(), field)
        };
        assert_eq!(
            [ImageCorner1, ImageCorner2, ImageCorner4].map(|field| value("worldImage", field)),
            ["A", "(7, 1)", "D"]
        );
        for field in [Absolute, PositionX, PositionY] {
            assert_eq!(
                value("backImage", field),
                saved("fixedImage", field),
                "{field:?}"
            );
        }
        assert_eq!(value("fixedImage", Absolute), "false");
        assert_eq!(value("animatedImage", ImageCenter), centre);
        assert_eq!(value("animatedImage", CenterImage), "true");
    }
}

#[test]
fn a_placed_image_keeps_its_dependents_and_its_undo() {
    use Field::*;
    let mut wb = saved_images();
    wb.run_line("K = Corner(worldImage, 1)").unwrap();
    wb.run_line("Z = (9, 9)").unwrap();
    let image = wb.construction().id("worldImage").unwrap();
    let edit = |wb: &mut Workbench, field, value: &str| {
        wb.edit_property(&["worldImage".to_owned()], field, value, None)
    };
    // the corner that is read follows the new first corner
    edit(&mut wb, ImageCorner1, "(3, 4)").unwrap();
    let k = wb.construction().id("K").unwrap();
    assert_eq!(
        wb.construction().value(k),
        geo_kernel::Value::Point { x: 3.0, y: 4.0 }
    );
    // a point made after the image is a corner too, or nothing changes
    let before = wb.property_value(image, ImageCorner2);
    match edit(&mut wb, ImageCorner2, "Z") {
        Ok(()) => assert_eq!(wb.property_value(image, ImageCorner2), "Z"),
        Err(_) => assert_eq!(wb.property_value(image, ImageCorner2), before),
    }
    // each change is one undo step
    let image_value = |wb: &Workbench, field| {
        wb.property_value(wb.construction().id("worldImage").unwrap(), field)
    };
    let placed = image_value(&wb, ImageCorner1);
    edit(&mut wb, CenterImage, "true").unwrap();
    assert_eq!(image_value(&wb, ImageCenter), placed);
    assert!(wb.undo());
    assert_eq!(image_value(&wb, CenterImage), "false");
    assert_eq!(image_value(&wb, ImageCorner1), placed);
    assert!(wb.construction().id("K").is_some());
}

#[test]
fn a_vector_and_a_list_start_at_a_point() {
    use Field::*;
    let mut h = harness(&format!(
        "{MOVING}\nB = (4, 0)\nw = Vector(A, B)\nL = {{1, 2, 3}}"
    ));
    round_trip(
        &mut h,
        &witness("saved-element-properties-003"),
        &[("v", StartPoint, "A")],
    );
    round_trip(
        &mut h,
        &witness("saved-property-window-004"),
        &[("L", StartPoint, "A")],
    );
    let l = h.state().wb.construction().id("L").unwrap();
    assert_eq!(
        h.state().wb.file_tag(l, "startPoint", "absolute"),
        Some("true")
    );
    // `Vector(A, B)` starts at `A`; only a point is a start point
    open(&mut h, "w");
    assert!(!offered(&h, StartPoint));
    let before = h.state().wb.undo_depth().0;
    for refused in ["c", "v", "Q"] {
        assert!(h
            .state_mut()
            .wb
            .edit_property(&["v".to_owned()], StartPoint, refused, None)
            .is_err());
    }
    assert_eq!(h.state().wb.undo_depth().0, before);
    open(&mut h, "v");
    clear(&mut h, StartPoint);
    for restored in reopened(&h.state().wb) {
        let v = restored.construction().id("v").unwrap();
        assert_eq!(restored.property_value(v, StartPoint), "");
    }
}

#[test]
fn a_button_takes_its_place_on_the_screen() {
    use Field::*;
    let mut h = harness("b = Button(\"Go\")");
    round_trip(
        &mut h,
        &witness("saved-element-properties-001"),
        &[("b", PositionX, "24"), ("b", PositionY, "45")],
    );
    let b = h.state().wb.construction().id("b").unwrap();
    let [x, y, ..] = h.state().wb.construction().button_rect(b);
    assert_eq!((x, y), (24.0, 45.0));
    // a button a file placed keeps its other axis where it is drawn
    let mut h = harness_of(witness("saved-element-properties-001"));
    open(&mut h, "b");
    set(&mut h, PositionX, "30");
    let b = h.state().wb.construction().id("b").unwrap();
    let [x, y, ..] = h.state().wb.construction().button_rect(b);
    assert_eq!((x, y), (30.0, 45.0));
}
