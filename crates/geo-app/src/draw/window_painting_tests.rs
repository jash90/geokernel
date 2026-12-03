//! What the properties window edits and the canvas paints: the values a
//! saved file gives and the window then changes.

use super::painting_tests::{frame, load, near, paths, screen, texts, transform};
use super::*;
use geo_app_core::properties::Field;

fn edit(wb: &mut crate::workbench::Workbench, label: &str, field: Field, raw: &str) {
    wb.edit_property(&[label.to_owned()], field, raw, None)
        .unwrap_or_else(|e| panic!("{label} {field:?} = {raw:?}: {e:?}"));
}

/// `Drawable.drawLabel` takes the content of the text the window chose
/// (`DynamicCaptionModel`), over the one the file saved; an empty choice
/// shows the label again.
#[test]
fn the_label_shows_the_text_the_window_chose() {
    // the line `l` saves the hidden text `note` ("Dynamic") as its caption,
    // its label hidden
    let mut wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-styles-001.xml"
    ));
    // a text shown on the canvas, so painted once by itself
    wb.run_line("other = \"Edited\"").unwrap();
    let count = |wb: &crate::workbench::Workbench, text: &str| {
        texts(&frame(wb)).iter().filter(|(t, _)| t == text).count()
    };
    assert_eq!(count(&wb, "Dynamic"), 0);
    edit(&mut wb, "l", Field::ShowLabel, "true");
    assert_eq!(count(&wb, "Dynamic"), 1);
    edit(&mut wb, "l", Field::DynamicCaption, "other");
    assert_eq!((count(&wb, "Dynamic"), count(&wb, "Edited")), (0, 2));
    edit(&mut wb, "l", Field::DynamicCaption, "");
    assert_eq!((count(&wb, "Dynamic"), count(&wb, "Edited")), (0, 1));
}

/// The tip of every filled vector head one frame paints.
fn vector_tips(wb: &crate::workbench::Workbench) -> Vec<Pos2> {
    paths(&frame(wb))
        .iter()
        .filter(|p| p.closed && p.points.len() == 3)
        .map(|p| p.points[0])
        .collect()
}

/// `DrawVector.updateStartPoint`: a vector given a start point is drawn
/// and hit from it, whether the file or the window gave it.
#[test]
fn a_vector_is_drawn_from_its_start_point() {
    use geo_app_core::hit::{self, Reach};
    // `v = (2, 1)` saved with `<startPoint exp="A"/>`, `A = (1, 2)`
    let wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-element-properties-003.xml"
    ));
    let tips = vector_tips(&wb);
    assert!(
        tips.iter().any(|&tip| near(tip, screen(3.0, 3.0))),
        "{tips:?}"
    );
    let c = wb.construction();
    let v = c.id("v").unwrap();
    let middle = screen(2.0, 2.5);
    let at = (f64::from(middle.x), f64::from(middle.y));
    assert!(hit::hit(c, v, &transform(), at, 4.0, &Reach::square(4.0)).is_some());

    let mut wb = crate::workbench::Workbench::from_script("A = (1, 2)\nv = (2, 1)").unwrap();
    assert!(vector_tips(&wb)
        .iter()
        .any(|&tip| near(tip, screen(2.0, 1.0))));
    edit(&mut wb, "v", Field::StartPoint, "A");
    assert!(vector_tips(&wb)
        .iter()
        .any(|&tip| near(tip, screen(3.0, 3.0))));
    edit(&mut wb, "v", Field::StartPoint, "");
    assert!(vector_tips(&wb)
        .iter()
        .any(|&tip| near(tip, screen(2.0, 1.0))));
}

/// `DrawDropDownList` places the box at `GeoList.getAbsoluteScreenLocX`:
/// the coordinates of its start point as whole pixels, before the label
/// offset.
#[test]
fn a_drop_down_list_is_drawn_at_its_start_point() {
    // `L` is a drop-down list at the label offset (40, 60)
    let mut wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-painting-003.xml"
    ));
    let label_at = |wb: &crate::workbench::Workbench| {
        texts(&frame(wb))
            .into_iter()
            .find(|(text, _)| text == "L")
            .map(|(_, pos)| pos)
            .unwrap()
    };
    assert!((label_at(&wb).x - 40.0).abs() < 0.5);
    wb.run_line("P = (300.8, 200)").unwrap();
    edit(&mut wb, "L", Field::StartPoint, "P");
    let at = label_at(&wb);
    assert!((at.x - 300.0).abs() < 0.5, "{at:?}");
}

/// `DrawText.update`: a text at a start point is drawn its label offset
/// away from it (`xLabel += labelOffsetX`), as the window sets it.
#[test]
fn a_text_at_a_start_point_moves_by_its_label_offset() {
    let mut wb =
        crate::workbench::Workbench::from_script("P = (2, 1)\nboxed = \"Framed\"").unwrap();
    edit(&mut wb, "boxed", Field::Anchor, "P");
    let at = |wb: &crate::workbench::Workbench| {
        texts(&frame(wb))
            .into_iter()
            .find(|(text, _)| text == "Framed")
            .map(|(_, pos)| pos)
            .unwrap()
    };
    let anchored = at(&wb);
    edit(&mut wb, "boxed", Field::LabelX, "16");
    edit(&mut wb, "boxed", Field::LabelY, "-4");
    assert_eq!(at(&wb) - anchored, vec2(16.0, -4.0));
}

/// `GeoVector.removeStartPoint`: a vector whose start point is deleted is
/// drawn from its own start again, and from the point once undo brings
/// it back.
#[test]
fn a_vector_keeps_being_drawn_when_its_start_point_goes() {
    // `v = (2, 1)` saved with `<startPoint exp="A"/>`, `A = (1, 2)`
    let mut wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-element-properties-003.xml"
    ));
    let a = wb.construction().id("A").unwrap();
    assert!(wb.delete(a));
    let tips = vector_tips(&wb);
    assert!(
        tips.iter().any(|&tip| near(tip, screen(2.0, 1.0))),
        "deleted: {tips:?}"
    );
    assert!(wb.undo());
    let tips = vector_tips(&wb);
    assert!(
        tips.iter().any(|&tip| near(tip, screen(3.0, 3.0))),
        "undone: {tips:?}"
    );
}
