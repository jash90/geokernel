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
/// (`DynamicCaptionModel`), over the one the file saved.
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
    edit(&mut wb, "l", Field::UseDynamicCaption, "false");
    assert_eq!((count(&wb, "Dynamic"), count(&wb, "Edited")), (0, 1));
}

#[test]
fn trimmed_intersection_paths_are_drawn_only_near_the_point_after_reopening() {
    let mut wb = crate::workbench::Workbench::from_script(
        "k = Circle((0, 0), 2)\nl: y = 0\nA = Intersect(l, k, 1)",
    )
    .unwrap();
    let c = wb.construction();
    let (x, y) = c.point(c.id("A").unwrap()).unwrap();
    let center = screen(x, y);
    let assert_trimmed = |wb: &crate::workbench::Workbench| {
        let c = wb.construction();
        for label in ["l", "k"] {
            assert!(!wb.is_drawn(c.id(label).unwrap()), "{label}");
        }
        let shapes = frame(wb);
        let lines: Vec<[Pos2; 2]> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::LineSegment { points, .. } => Some(*points),
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 1);
        assert!(lines[0]
            .iter()
            .all(|p| (p.distance(center) - 30.0).abs() < 0.01));
        let arcs = paths(&shapes);
        assert!(!arcs.is_empty());
        assert!(arcs
            .iter()
            .flat_map(|p| &p.points)
            .all(|p| p.distance(center) <= 30.01));
    };

    edit(&mut wb, "A", Field::TrimmedLines, "true");
    assert_trimmed(&wb);
    let mut snapshot = crate::workbench::Workbench::default();
    assert!(snapshot
        .restore_text(&wb.snapshot_text())
        .unwrap()
        .is_empty());
    let archive = load(&wb.export_ggb(None).unwrap());
    for mut reopened in [snapshot, archive] {
        assert_trimmed(&reopened);
        edit(&mut reopened, "A", Field::TrimmedLines, "false");
        let c = reopened.construction();
        for label in ["l", "k"] {
            assert!(reopened.is_drawn(c.id(label).unwrap()), "{label}");
        }
    }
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

#[test]
fn a_locus_label_is_clamped_from_a_distant_anchor() {
    let mut wb = crate::workbench::Workbench::from_script(
        "A = (-20, 1)\nB = (4, 1)\ns = Segment(A, B)\nP = Point(s)\nQ = (x(P), y(P) + 1)\npath = Locus(Q, P)",
    )
    .unwrap();
    edit(&mut wb, "path", Field::ShowLabel, "true");
    let at = texts(&frame(&wb))
        .into_iter()
        .find_map(|(text, at)| (text == "path").then_some(at))
        .expect("locus label");
    assert_eq!(at.x, 3.0);
    assert!((0.0..600.0).contains(&at.y));
}

#[test]
fn a_visible_point_keeps_its_label_after_a_large_offset() {
    let mut wb = crate::workbench::Workbench::from_script("A = (0, 0)").unwrap();
    let id = wb.construction().id("A").unwrap();
    wb.set_label_offset(id, (1500.0, -1500.0));
    let at = texts(&frame(&wb))
        .into_iter()
        .find_map(|(text, at)| (text == "A").then_some(at))
        .expect("point label");
    assert!((750.0..800.0).contains(&at.x));
    assert_eq!(at.y, 0.0);
}

/// A saved list uses the selected size but keeps plain text in the box
/// (CanvasDrawable.setLabelFont). Segment end styles remain visible.
#[test]
fn the_canvas_draws_the_drop_down_size_and_segment_ends_the_window_sets() {
    // `L` is a bold drop-down list
    let mut wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-painting-003.xml"
    ));
    wb.run_line("A = (1, 1)").unwrap();
    wb.run_line("B = (4, 2)").unwrap();
    wb.run_line("s = Segment(A, B)").unwrap();
    let shapes = |wb: &crate::workbench::Workbench| format!("{:?}", frame(wb));
    let plain = shapes(&wb);
    for (field, value) in [(Field::TextBold, "false"), (Field::TextItalic, "true")] {
        edit(&mut wb, "L", field, value);
        assert!(shapes(&wb) == plain, "{field:?} = {value}");
    }
    for (label, field, value) in [
        ("L", Field::TextSize, "200"),
        ("s", Field::SegmentStart, "8"),
        ("s", Field::SegmentEnd, "11"),
    ] {
        let before = shapes(&wb);
        edit(&mut wb, label, field, value);
        assert_ne!(shapes(&wb), before, "{label} {field:?} = {value}");
    }
}

#[test]
fn serif_is_painted_for_text_and_symbolic_input_boxes_after_reopening() {
    let mut wb = crate::workbench::Workbench::from_script(
        "t = \"Serif text\"\na = 42\nfield = $inputBox(a, _)",
    )
    .unwrap();
    edit(&mut wb, "field", Field::Symbolic, "true");
    for label in ["t", "field"] {
        edit(&mut wb, label, Field::TextSerif, "true");
    }
    let exported = wb.export_ggb(None).unwrap();
    let reopened = load(&exported);
    for wb in [&wb, &reopened] {
        let shapes = frame(wb);
        for expected in ["Serif text", "42"] {
            let serif = shapes.iter().any(|shape| {
                matches!(shape, Shape::Text(text) if text.galley.text() == expected
                    && text.galley.job.sections[0].format.font_id.family
                        == eframe::egui::FontFamily::Name("DejaVu Serif".into()))
            });
            assert!(serif, "{expected}");
        }
    }
}

#[test]
fn a_symbolic_slider_paints_its_fraction_in_labels_and_captions() {
    let mut wb = crate::workbench::Workbench::default();
    wb.run_line("n = 1 / 3").unwrap();
    let n = wb.construction().id("n").unwrap();
    if !wb.is_visible(n) {
        wb.toggle_visible(n);
    }
    assert!(wb.construction().has_slider_bounds(n));
    edit(&mut wb, "n", Field::ShowLabel, "true");
    edit(&mut wb, "n", Field::Symbolic, "true");
    let expect = |wb: &crate::workbench::Workbench, expected: &str| {
        let labels = texts(&frame(wb));
        assert!(labels.iter().any(|(s, _)| s == expected), "{labels:?}");
    };
    edit(&mut wb, "n", Field::LabelMode, "1");
    expect(&wb, "n = 1 / 3");
    edit(&mut wb, "n", Field::LabelMode, "2");
    expect(&wb, "1 / 3");
    edit(&mut wb, "n", Field::Caption, "Share %v (%v)");
    edit(&mut wb, "n", Field::LabelMode, "3");
    expect(&wb, "Share 1 / 3 (1 / 3)");
    edit(&mut wb, "n", Field::Symbolic, "false");
    expect(&wb, "Share 0.33 (0.33)");
    wb.undo();
    expect(&wb, "Share 1 / 3 (1 / 3)");
}

#[test]
fn a_dependent_text_paints_symbolic_values_only_in_the_enabled_template() {
    let mut wb =
        crate::workbench::Workbench::from_script("n = 1 / 3\n$symbolic(n, true)\nt = Text(n)")
            .unwrap();
    let expect = |wb: &crate::workbench::Workbench, expected: &str| {
        let labels = texts(&frame(wb));
        assert!(labels.iter().any(|(s, _)| s == expected), "{labels:?}");
    };
    expect(&wb, "0.33");
    edit(&mut wb, "t", Field::Symbolic, "true");
    expect(&wb, "1 / 3");
    let mut restored = crate::workbench::Workbench::default();
    assert!(restored
        .restore_text(&wb.snapshot_text())
        .unwrap()
        .is_empty());
    expect(&restored, "1 / 3");
    edit(&mut restored, "t", Field::Symbolic, "false");
    expect(&restored, "0.33");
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

#[test]
fn the_canvas_paints_the_saved_angle_slider_track_and_knob() {
    let wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-angle-slider-002.xml"
    ));
    let shapes = frame(&wb);
    let start = Pos2::new(38.0, 58.0);
    let end = Pos2::new(218.0, 58.0);
    assert!(shapes.iter().any(|s| matches!(s,
        Shape::LineSegment { points, .. } if *points == [start, end]
    )));
    // The saved value is zero on the interval from -90 degrees to 3 radians.
    let half_pi = std::f32::consts::FRAC_PI_2;
    let knob = start.lerp(end, half_pi / (3.0 + half_pi));
    assert!(shapes.iter().any(|s| matches!(s,
        Shape::Circle(circle) if circle.center.distance(knob) < 0.01
    )));
}

#[test]
fn list_fonts_reach_only_anonymous_text_after_reopening() {
    use eframe::egui::FontFamily;
    let mut wb =
        crate::workbench::Workbench::from_script("t = \"Named\"\nL = {\"Member\", t}").unwrap();
    for field in [Field::TextBold, Field::TextItalic, Field::TextSerif] {
        edit(&mut wb, "L", field, "true");
    }
    edit(&mut wb, "L", Field::TextSize, "125");
    let archive = load(&wb.export_ggb(None).unwrap());
    for doc in [&wb, &archive] {
        let shapes = frame(doc);
        let mut members = 0;
        let mut named = 0;
        for shape in &shapes {
            let Shape::Text(text) = shape else { continue };
            let format = &text.galley.job.sections[0].format;
            match text.galley.text() {
                "Member" => {
                    members += 1;
                    assert_eq!(
                        format.font_id.family,
                        FontFamily::Name("DejaVu Serif Bold".into())
                    );
                    assert!(format.italics);
                    assert_eq!(format.font_id.size, (1.25 * label_font()).floor());
                    assert!((text.pos.x - screen(0.0, 0.0).x.trunc()).abs() < 0.01);
                }
                "Named" => {
                    named += 1;
                    assert_eq!(format.font_id.family, FontFamily::Proportional);
                    assert!(!format.italics);
                }
                _ => {}
            }
        }
        assert_eq!((members, named), (1, 1));
    }
}

#[test]
fn list_fonts_use_serif_for_a_drop_down_formula_but_keep_the_plain_label_face() {
    let mut wb = crate::workbench::Workbench::from_script(r#"L = {"$42$", "plain"}"#).unwrap();
    for field in [
        Field::ListAsCombo,
        Field::TextSerif,
        Field::TextBold,
        Field::TextItalic,
    ] {
        edit(&mut wb, "L", field, "true");
    }
    let archive = load(&wb.export_ggb(None).unwrap());
    for doc in [&wb, &archive] {
        let shapes = frame(doc);
        let mut digits = String::new();
        for shape in &shapes {
            let Shape::Text(text) = shape else { continue };
            assert_ne!(text.galley.text(), "$42$");
            if matches!(text.galley.text(), "42" | "4" | "2") {
                let format = &text.galley.job.sections[0].format;
                assert_eq!(
                    format.font_id.family,
                    eframe::egui::FontFamily::Name("DejaVu Serif".into())
                );
                assert!(!format.italics);
                digits.push_str(text.galley.text());
            }
        }
        assert_eq!(digits, "42");
    }
}

#[test]
fn both_views_paint_the_final_implicit_area_and_complement_a_compound() {
    use geo_app_core::views::ViewId;
    for (expression, compound) in [
        ("x^4 + y^4 <= 16", false),
        ("x^4 + y^4 <= 16 && x > 0", true),
    ] {
        let mut wb =
            crate::workbench::Workbench::from_script(&format!("f(x,y) = {expression}")).unwrap();
        wb.set_perspective("GD").unwrap();
        let id = wb.construction().id("f").unwrap();
        wb.set_in_view(&[id], ViewId::Second, true);
        wb.set_in_view(&[id], ViewId::First, true);
        edit(&mut wb, "f", Field::FillInverse, "true");
        for view in ViewId::ALL {
            wb.turn_to(view);
            let shapes = frame(&wb);
            let painted = |p: Pos2| {
                shapes.iter().any(|shape| {
                    let Shape::Mesh(mesh) = shape else {
                        return false;
                    };
                    mesh.indices.as_chunks::<3>().0.iter().any(|indices| {
                        let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[indices[i] as usize].pos);
                        let side = |a: Pos2, b: Pos2| (b - a).rot90().dot(p - a);
                        let signs = [side(a, b), side(b, c), side(c, a)];
                        signs.iter().all(|&s| s > 0.) || signs.iter().all(|&s| s < 0.)
                    })
                })
            };
            assert_eq!(painted(screen(0.73, 0.39)), !compound, "{view:?}");
            assert!(painted(screen(-0.73, 0.39)), "{view:?}");
            assert_eq!(painted(screen(3.43, 0.39)), compound, "{view:?}");
        }
    }
}
