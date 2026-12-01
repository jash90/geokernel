//! Controls of the properties window that the reference has and the
//! earlier tabs lacked: each is changed in the window, saved, read back,
//! and compared with the file GeoGebra saved for the same value.

use super::property_window::{
    click_label, harness_of, offered, open, reopened, round_trip, set, settle, witness,
};
use super::*;
use geo_app_core::properties::Field;

const CAPTIONED: &str = "note = \"Dynamic\"\nA = (1, 2)\nB = (3, 1)\nl = Line(A, B)\n\
    s = Segment(A, B)\nh = Ray(A, B)\nv = Vector(A, B)\ntitle = \"Styled title\"\n\
    run = Button(\"Apply\")";

/// Empties the text field of `field` in the window and confirms it.
fn clear(h: &mut Harness<'_, App>, field: Field) {
    let primary = h.state().properties.as_ref().unwrap().primary().to_owned();
    let id = h.state().wb.construction().id(&primary).unwrap();
    let label = field.label_for(h.state().wb.construction(), id);
    click_label(h, crate::properties::tab_label(field.tab()));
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
    // a name that is no text is refused; an empty one takes the caption again
    open(&mut h, "A");
    let before = h.state().wb.undo_depth().0;
    assert!(h
        .state_mut()
        .wb
        .edit_property(&["A".to_owned()], DynamicCaption, "B", None)
        .is_err());
    assert_eq!(h.state().wb.undo_depth().0, before);
    clear(&mut h, DynamicCaption);
    let a = h.state().wb.construction().id("A").unwrap();
    assert_eq!(h.state().wb.property_value(a, DynamicCaption), "");
    assert_eq!(h.state().wb.undo_depth().0, before + 1);
    for restored in reopened(&h.state().wb) {
        let a = restored.construction().id("A").unwrap();
        assert_eq!(restored.property_value(a, DynamicCaption), "");
        assert_eq!(restored.exported_style("A").unwrap().dynamic_caption, None);
        let l = restored.construction().id("l").unwrap();
        assert_eq!(restored.property_value(l, DynamicCaption), "note");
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
    round_trip(
        &mut h,
        &witness("saved-property-final-002"),
        &[("A", VerticalIncrement, "0.25")],
    );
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
    assert!(!offered(&h, Definition) && !offered(&h, DecimalPlaces));
    open(&mut h, "tally");
    assert!(!offered(&h, TextContent));
    round_trip(
        &mut h,
        &witness("saved-styles-006"),
        &[
            ("tally", DecimalPlaces, "4"),
            ("total", SignificantFigures, "3"),
        ],
    );
    kept(&mut h, &[("plain", TextContent, "Edited text")]);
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
