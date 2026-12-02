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

/// `DrawLocus.update` draws the label of a locus at its lowest left point,
/// with the caption or the text the window chose; a pen stroke draws none
/// (`GeoLocusStroke.isLabelVisible`). The file keeps both.
#[test]
fn a_locus_draws_its_label_and_a_pen_stroke_none() {
    let mut wb = crate::workbench::Workbench::from_script(
        "A = (1, 1)\nB = (4, 1)\ns = Segment(A, B)\nP = Point(s)\nQ = (x(P), y(P) + 1)\n\
         path = Locus(Q, P)\nink = PenStroke((0, 0), (1, 2), (2, 1))\nnote = \"Dynamic\"",
    )
    .unwrap();
    let painted = |wb: &crate::workbench::Workbench, text: &str| {
        texts(&frame(wb))
            .into_iter()
            .filter(|(t, _)| t == text)
            .map(|(_, at)| at)
            .collect::<Vec<_>>()
    };
    // a locus starts with its label hidden
    assert!(painted(&wb, "path").is_empty());
    edit(&mut wb, "path", Field::ShowLabel, "true");
    // its points run from (1, 2) to (4, 2): 5 pixels right of the first
    let at = painted(&wb, "path");
    let corner = screen(1.0, 2.0);
    assert!(
        at.len() == 1 && (at[0].x - (corner.x.trunc() + 5.0)).abs() <= 1.0 && at[0].y > corner.y,
        "{at:?}"
    );
    edit(&mut wb, "path", Field::Caption, "Path one");
    edit(&mut wb, "path", Field::LabelMode, "3");
    assert_eq!(painted(&wb, "Path one").len(), 1);
    edit(&mut wb, "path", Field::DynamicCaption, "note");
    assert_eq!(painted(&wb, "Dynamic").len(), 2);
    for (field, value) in [
        (Field::ShowLabel, "true"),
        (Field::Caption, "Ink"),
        (Field::LabelMode, "3"),
    ] {
        edit(&mut wb, "ink", field, value);
    }
    assert!(painted(&wb, "Ink").is_empty() && painted(&wb, "ink").is_empty());
    let bytes = wb.export_ggb(None).unwrap();
    let reopened = load(&bytes);
    assert_eq!(painted(&reopened, "Dynamic").len(), 2);
    assert!(painted(&reopened, "Ink").is_empty());
    let ink = reopened.construction().id("ink").unwrap();
    assert_eq!(reopened.property_value(ink, Field::Caption), "Ink");
    assert_eq!(reopened.property_value(ink, Field::ShowLabel), "true");
}

/// What the window sets and the canvas draws as it draws a saved file: the
/// size, bold and italic face of a drop-down list and the square and
/// diamond ends of a segment.
#[test]
fn the_canvas_draws_the_drop_down_face_and_segment_ends_the_window_sets() {
    // `L` is a bold drop-down list
    let mut wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-painting-003.xml"
    ));
    wb.run_line("A = (1, 1)").unwrap();
    wb.run_line("B = (4, 2)").unwrap();
    wb.run_line("s = Segment(A, B)").unwrap();
    let shapes = |wb: &crate::workbench::Workbench| format!("{:?}", frame(wb));
    for (label, field, value) in [
        ("L", Field::TextSize, "200"),
        ("L", Field::TextBold, "false"),
        ("L", Field::TextItalic, "true"),
        ("s", Field::SegmentStart, "8"),
        ("s", Field::SegmentEnd, "11"),
    ] {
        let before = shapes(&wb);
        edit(&mut wb, label, field, value);
        assert_ne!(shapes(&wb), before, "{label} {field:?} = {value}");
    }
}

/// `DrawSlope` takes the size the window sets (`SlopeTriangleSizeModel`),
/// over the one the file saved.
#[test]
fn a_slope_draws_its_triangle_of_the_size_the_window_sets() {
    // `m = 0.5` at (1, 1) with a triangle of size 2
    let mut wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-painting-002.xml"
    ));
    edit(&mut wb, "m", Field::SlopeTriangleSize, "4");
    let corners = [screen(1.0, 1.0), screen(5.0, 1.0), screen(5.0, 3.0)];
    let shapes = frame(&wb);
    assert!(
        paths(&shapes)
            .iter()
            .any(|p| p.closed && p.points == corners),
        "no triangle {corners:?}"
    );
}

/// `ListAsComboModel`: the window turns a list into a drop-down list and
/// the canvas draws its box with the selected element.
#[test]
fn a_list_the_window_shows_as_a_drop_down_list_is_drawn_as_one() {
    let mut wb = crate::workbench::Workbench::default();
    wb.run_line("L = {7, 8, 9}").unwrap();
    let has = |wb: &crate::workbench::Workbench, text: &str| {
        texts(&frame(wb)).iter().any(|(t, _)| t == text)
    };
    assert!(!has(&wb, "7"));
    edit(&mut wb, "L", Field::ListAsCombo, "true");
    assert!(has(&wb, "7"), "{:?}", texts(&frame(&wb)));
    assert!(geo_app_core::widget::is_drop_down(
        wb.construction(),
        wb.construction().id("L").unwrap()
    ));
}

/// `GeoElement.rename` renames the object itself, so a vector keeps its
/// start point under the new name (`<startPoint exp=>` writes the current
/// label): the window shows it, the canvas draws from it, and a saved and
/// reopened file keeps it, whether the window or the file gave it.
#[test]
fn a_start_point_keeps_its_vector_after_a_rename() {
    let mut edited = crate::workbench::Workbench::from_script("A = (1, 2)\nv = (2, 1)").unwrap();
    edit(&mut edited, "v", Field::StartPoint, "A");
    // a file that saved `<startPoint exp="A"/>`
    let mut loaded = crate::workbench::Workbench::default();
    loaded
        .load_bytes(&edited.export_ggb(None).unwrap(), "start point")
        .unwrap();
    for (case, mut wb) in [("edited", edited), ("loaded", loaded)] {
        wb.run_line("Rename(A, \"Q\")").unwrap();
        let mut native = crate::workbench::Workbench::default();
        assert!(native.restore_text(&wb.snapshot_text()).unwrap().is_empty());
        let mut archive = crate::workbench::Workbench::default();
        archive
            .load_bytes(&wb.export_ggb(None).unwrap(), "renamed")
            .unwrap();
        for (form, wb) in [("live", &wb), ("native", &native), ("archive", &archive)] {
            let v = wb.construction().id("v").unwrap();
            assert_eq!(
                wb.property_value(v, Field::StartPoint),
                "Q",
                "{case} {form}"
            );
            let tips = vector_tips(wb);
            assert!(
                tips.iter().any(|&tip| near(tip, screen(3.0, 3.0))),
                "{case} {form}: {tips:?}"
            );
        }
        wb.undo();
        let v = wb.construction().id("v").unwrap();
        assert_eq!(
            wb.property_value(v, Field::StartPoint),
            "A",
            "{case} undone"
        );
    }
}
