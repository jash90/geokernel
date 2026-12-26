//! The saved presentation the canvas paints, read from files the reference
//! wrote (`tools/ggb-harness/saved/make_saved.py`, topic `painting`).

use super::*;
use crate::view::Camera;
use eframe::egui::epaint::PathShape;
use eframe::egui::{Context, TextureId};

/// A workbench with a file of `golden/ggb/saved`.
pub(super) fn load(bytes: &[u8]) -> crate::workbench::Workbench {
    let mut wb = crate::workbench::Workbench::default();
    wb.load_bytes(bytes, "saved").unwrap();
    wb
}

pub(super) fn transform() -> ViewTransform {
    Camera::STANDARD.transform(800.0, 600.0)
}

/// Where a world point lands on the 800 by 600 canvas of [`frame`].
pub(super) fn screen(x: f64, y: f64) -> Pos2 {
    let (sx, sy) = transform().world_to_screen(x, y);
    Pos2::new(sx as f32, sy as f32)
}

#[test]
fn a_shade_only_integral_and_trapezoidal_sum_paint_their_regions() {
    let wb = crate::workbench::Workbench::from_script(
        "f(x) = x + 1\na = Integral(f, 0, 2, false)\nb = TrapezoidalSum(f, -2, 0, 2)",
    )
    .unwrap();
    let c = wb.construction();
    let outline = frame(&wb);
    for (name, inside) in [("a", (1.0, 0.5)), ("b", (-0.5, 0.2))] {
        let id = c.id(name).unwrap();
        assert!(geo_app_core::fill::is_fillable(c, id));
        let point = screen(inside.0, inside.1);
        assert!(
            outline.iter().any(|shape| {
                matches!(shape, Shape::Mesh(mesh) if mesh.calc_bounds().contains(point))
            }),
            "{name} did not paint a fill"
        );
        assert_eq!(
            geo_app_core::hit::hit(
                c,
                id,
                &transform(),
                (f64::from(point.x), f64::from(point.y)),
                3.0,
                &geo_app_core::hit::Reach::square(3.0),
            ),
            Some(geo_app_core::hit::HitType::Filling),
        );
    }
}

/// The shapes one frame of `wb` paints on an 800 by 600 canvas.
pub(super) fn frame(wb: &crate::workbench::Workbench) -> Vec<Shape> {
    frame_at(wb, &transform(), None)
}

fn frame_at(
    wb: &crate::workbench::Workbench,
    t: &ViewTransform,
    selected: Option<Id>,
) -> Vec<Shape> {
    let c = wb.construction();
    let ctx = Context::default();
    ctx.set_fonts(theme::fonts());
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let scene = Scene {
            visible: &|id| wb.is_drawn(id),
            ghost: &|_| false,
            selected,
            also_selected: &[],
            hovered: None,
            palette: wb.palette(),
            cull: true,
            generation: wb.rebuilds(),
            label_offset: &|id| wb.label_offset(id),
            label_rects: None,
            text_rects: None,
            input_box_rects: None,
        };
        paint(ui.painter(), rect, c, t, &scene);
    });
    out.textures_delta.clear();
    out.shapes.into_iter().map(|shape| shape.shape).collect()
}

/// With the scales apart a selected circle glows along the ellipse that is
/// drawn for it.
#[test]
fn a_selected_circle_glows_along_its_drawn_ellipse() {
    let wb = crate::workbench::Workbench::from_script("k = Circle((1, 1), 2)").unwrap();
    let k = wb.construction().id("k");
    let t = geo_app_core::view::Camera {
        cx: 0.0,
        cy: 0.0,
        xscale: 50.0,
        yscale: 25.0,
    }
    .transform(800.0, 600.0);
    let ellipses: Vec<_> = frame_at(&wb, &t, k)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Ellipse(e) => Some((e.center, e.radius, e.stroke.width)),
            Shape::Circle(e) => Some((e.center, vec2(e.radius, e.radius), e.stroke.width)),
            _ => None,
        })
        .collect();
    let (center, radius) = (Pos2::new(450.0, 275.0), vec2(100.0, 50.0));
    assert_eq!(ellipses, [(center, radius, 8.0), (center, radius, 2.5)]);
}

pub(super) fn paths(shapes: &[Shape]) -> Vec<&PathShape> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Path(path) => Some(path),
            _ => None,
        })
        .collect()
}

pub(super) fn near(a: Pos2, b: Pos2) -> bool {
    a.distance(b) < 0.01
}

/// `DrawSegmentWithEndings`: a square of twice the thickness turned with
/// the segment, and a diamond with its tips on the line; the outlined ones
/// are drawn in the stroke and the line stops at their edge.
#[test]
fn segment_ends_draw_squares_and_diamonds() {
    let wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-painting-001.xml"
    ));
    let shapes = frame(&wb);
    let quads: Vec<&PathShape> = paths(&shapes)
        .into_iter()
        .filter(|p| p.points.len() == 4 && p.closed)
        .collect();
    let [a, b, c, d] = [(0.0, 0.0), (4.0, 0.0), (0.0, 2.0), (4.0, 2.0)].map(|(x, y)| screen(x, y));
    let around = |at: Pos2| -> Vec<&&PathShape> {
        quads
            .iter()
            .filter(|p| {
                near(
                    p.points
                        .iter()
                        .fold(Pos2::ZERO, |s, q| s + q.to_vec2() / 4.0),
                    at,
                )
            })
            .collect()
    };
    // `s`: thickness 5, a filled square at A and an outlined one at B
    let [square] = around(a)[..] else {
        panic!("one square at A: {quads:?}");
    };
    assert_ne!(square.fill, Color32::TRANSPARENT);
    assert_eq!(square.stroke.width, 0.0);
    assert!(square.points.contains(&(a + vec2(5.0, 5.0))));
    let [outlined] = around(b)[..] else {
        panic!("one square at B: {quads:?}");
    };
    assert_eq!(outlined.fill, Color32::TRANSPARENT);
    assert_eq!(outlined.stroke.width, 2.5);
    assert!(outlined.points.contains(&(b + vec2(-5.0, -5.0))));
    // `t`: thickness 9, diamonds with tips 9 px and a quarter of the
    // half-pixel outline out along the line
    let tip = 9.0 + 0.25 * std::f32::consts::SQRT_2;
    let [diamond] = around(c)[..] else {
        panic!("one diamond at C: {quads:?}");
    };
    assert_ne!(diamond.fill, Color32::TRANSPARENT);
    assert!(diamond.points.iter().any(|&q| near(q, c + vec2(tip, 0.0))));
    let [open] = around(d)[..] else {
        panic!("one diamond at D: {quads:?}");
    };
    assert_eq!(open.fill, Color32::TRANSPARENT);
    assert!(open.points.iter().any(|&q| near(q, d + vec2(0.0, tip))));
    // the lines end at the outlined shapes
    let lines: Vec<[Pos2; 2]> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::LineSegment { points, .. } => Some(*points),
            _ => None,
        })
        .collect();
    assert!(lines.contains(&[a, b - vec2(5.0, 0.0)]), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|&[p, q]| p == c && near(q, d - vec2(tip, 0.0))),
        "{lines:?}"
    );
}

/// The texts one frame paints.
pub(super) fn texts(shapes: &[Shape]) -> Vec<(String, Pos2)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos)),
            _ => None,
        })
        .collect()
}

/// `DrawSlope`: the triangle from the start point of the line, `size`
/// units wide and `slope * size` high, filled and outlined, with the size
/// under it and the size before the name and the height in its label.
#[test]
fn a_slope_draws_its_triangle_of_the_saved_size() {
    for (bytes, (x, y), size, height, caption) in [
        (
            &include_bytes!("../../../../golden/ggb/saved/saved-painting-002.xml")[..],
            (1.0, 1.0),
            2.0,
            1.0,
            "2 m = 1",
        ),
        (
            &include_bytes!("../../../../golden/ggb/saved/saved-element-properties-003.xml")[..],
            (1.0, 2.0),
            4.0,
            6.0,
            "4 n = 6",
        ),
    ] {
        let wb = load(bytes);
        let shapes = frame(&wb);
        let corners = [
            screen(x, y),
            screen(x + size, y),
            screen(x + size, y + height),
        ];
        let outline = paths(&shapes)
            .into_iter()
            .find(|p| p.closed && p.points == corners)
            .unwrap_or_else(|| panic!("{caption}: no triangle {corners:?}"));
        assert_eq!(outline.stroke.width, 2.0, "thickness 4");
        // the fill lies inside the triangle
        let bounds = Rect::from_points(&corners).expand(0.5);
        let fills: Vec<&Mesh> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Mesh(mesh) if !mesh.vertices.is_empty() => Some(&**mesh),
                _ => None,
            })
            .filter(|mesh| mesh.vertices.iter().all(|v| bounds.contains(v.pos)))
            .collect();
        assert!(!fills.is_empty(), "{caption}: no fill");
        let texts = texts(&shapes);
        assert!(
            texts.iter().any(|(text, _)| text == caption),
            "{caption}: {texts:?}"
        );
        let middle = ((corners[0].x + corners[1].x) / 2.0).trunc();
        assert!(
            texts.iter().any(|(text, at)| *text == size.to_string()
                && (at.x - middle).abs() < 1.0
                && at.y >= corners[0].y - 1.0),
            "{caption}: no size under the triangle in {texts:?}"
        );
    }
}

/// `AlgoSlopeField.drawArrowHead`: every stroke of a field saved with
/// arrows ends in a head a quarter of its length long and as wide.
#[test]
fn a_slope_field_saved_with_arrows_draws_their_heads() {
    let wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-slope-arrows-001.xml"
    ));
    let c = wb.construction();
    let field = c.id("field").unwrap();
    let strokes: Vec<[Pos2; 2]> = c
        .locus(field)
        .unwrap()
        .points
        .windows(2)
        .filter(|pair| !pair[0].line_to && pair[1].line_to)
        .map(|pair| [screen(pair[0].x, pair[0].y), screen(pair[1].x, pair[1].y)])
        .filter(|[a, b]| a != b)
        .collect();
    assert!(!strokes.is_empty());
    let segments = |shapes: &[Shape]| -> Vec<[Pos2; 2]> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::LineSegment { points, .. } => Some(*points),
                _ => None,
            })
            .collect()
    };
    let drawn = segments(&frame(&wb));
    // f(x) = 0: horizontal strokes, heads pointing right, drawn as two
    // strokes from the tip
    for [a, b] in &strokes {
        let length = (b.x - a.x) / 4.0;
        let ends = [vec2(-length, -length / 2.0), vec2(-length, length / 2.0)].map(|v| *b + v);
        assert!(
            ends.iter().all(|&end| drawn
                .iter()
                .any(|&[p, q]| (near(p, end) && near(q, *b)) || (near(p, *b) && near(q, end)))),
            "no head at {b:?}"
        );
    }
    // without the flag there are none
    let mut plain = load(
        &String::from_utf8_lossy(include_bytes!(
            "../../../../golden/ggb/saved/saved-slope-arrows-001.xml"
        ))
        .replace(r#" drawArrow="true""#, "")
        .into_bytes(),
    );
    let none = segments(&frame(&plain));
    let tipped = |drawn: &[[Pos2; 2]]| {
        strokes
            .iter()
            .any(|[_, b]| drawn.iter().any(|&[p, q]| near(p, *b) || near(q, *b)))
    };
    assert!(!tipped(&none));
    // the window's check box draws them and takes them away again
    let edit = |wb: &mut crate::workbench::Workbench, checked: &str| {
        wb.edit_property(
            &["field".into()],
            geo_app_core::properties::Field::DrawArrows,
            checked,
            None,
        )
        .unwrap();
    };
    edit(&mut plain, "true");
    assert!(tipped(&segments(&frame(&plain))));
    let mut saved = wb;
    edit(&mut saved, "false");
    assert!(!tipped(&segments(&frame(&saved))));
}

/// `DrawParametricCurve.updateLabel`: the name-and-value label of a curve
/// or function names its variable, `c(t) = …` and `f(x) = …`.
#[test]
fn a_curve_label_names_its_variable() {
    let wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-painting-005.xml"
    ));
    let texts = texts(&frame(&wb));
    for prefix in ["c(t) = (", "f(x) = "] {
        assert!(
            texts.iter().any(|(text, _)| text.starts_with(prefix)),
            "no {prefix:?} in {texts:?}"
        );
    }
}

/// `DrawInequality`: the region of `x + y < 2` is painted in white at the
/// saved alpha with the saved hatching over it, both inside the region.
#[test]
fn an_inequality_region_takes_its_saved_alpha_and_hatching() {
    let wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-painting-004.xml"
    ));
    let shapes = frame(&wb);
    let inside = |p: Pos2| {
        let (x, y) = transform().screen_to_world(f64::from(p.x), f64::from(p.y));
        // a cell of the grid may reach past the border
        x + y < 2.0 + 0.6
    };
    let meshes: Vec<&Mesh> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Mesh(mesh) if !mesh.vertices.is_empty() => Some(&**mesh),
            _ => None,
        })
        .filter(|mesh| mesh.vertices.iter().all(|v| inside(v.pos)))
        .collect();
    let paper = Color32::WHITE.gamma_multiply(0.4);
    assert!(
        meshes
            .iter()
            .any(|m| m.texture_id == TextureId::default() && m.vertices[0].color == paper),
        "no white paper at alpha 0.4 in {:?}",
        meshes
            .iter()
            .map(|m| (m.texture_id, m.vertices[0].color))
            .collect::<Vec<_>>()
    );
    assert!(
        meshes.iter().any(|m| m.texture_id != TextureId::default()),
        "no hatching"
    );
}

/// `DrawDropDownList`: a list saved as a drop-down draws a box at its
/// label offset, after its label, in its saved background, with the
/// selected element in its saved font and the control that opens it.
#[test]
fn a_drop_down_list_draws_its_box_with_the_selected_element() {
    let wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-painting-003.xml"
    ));
    let shapes = frame(&wb);
    let boxes: Vec<&eframe::egui::epaint::RectShape> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) => Some(r),
            _ => None,
        })
        .collect();
    let texts: Vec<&eframe::egui::epaint::TextShape> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    for (name, top, background, size) in [
        ("L", 60.0, Color32::from_rgb(255, 200, 0), 24.0),
        ("M", 160.0, Color32::WHITE, 16.0),
    ] {
        let found = boxes
            .iter()
            .find(|r| r.fill == background && (r.rect.top() - top).abs() < 0.5)
            .unwrap_or_else(|| panic!("no box at {top}"));
        let bounds = found.rect;
        let label = texts
            .iter()
            .find(|t| t.galley.text() == name)
            .unwrap_or_else(|| panic!("no label {name}"));
        assert!(
            (label.pos.x - 40.0).abs() < 0.5,
            "{name} at {:?}",
            label.pos
        );
        assert!(
            bounds.left() >= 40.0 + label.galley.size().x.trunc() + 10.0 - 0.5,
            "the box starts after the label"
        );
        let selected = texts
            .iter()
            .find(|t| t.galley.text() == "2.5" && bounds.contains(t.pos))
            .unwrap_or_else(|| panic!("no selected element in {bounds:?}"));
        assert_eq!(selected.galley.job.sections[0].format.font_id.size, size);
        assert!(
            paths(&shapes).iter().any(|p| p.points.len() == 3
                && p.closed
                && p.points.iter().all(|q| bounds.expand(0.5).contains(*q))),
            "no open control in {bounds:?}"
        );
    }
}

/// `DrawPieChart`: the slices at the saved alpha of the chart
/// (`ChartFilling.fill`), the rays and the rim in its saved line type.
#[test]
fn a_pie_chart_takes_its_saved_alpha_and_line_type() {
    let wb = load(include_bytes!(
        "../../../../golden/ggb/saved/saved-painting-004.xml"
    ));
    let c = wb.construction();
    let pie = c.chart(c.id("pie").unwrap()).unwrap().pie.as_ref().unwrap();
    let ((x, y), r) = (pie.center, pie.radius);
    let center = screen(x, y);
    let rim = screen(x + r, y + r);
    let bounds = Rect::from_two_pos(center - (rim - center), rim).expand(1.5);
    let shapes = frame(&wb);
    let slice_alpha = (255.0_f32 * 0.6 + 0.5) as u8;
    // the slices are a cached mesh in coordinates of the chart
    let alphas: std::collections::BTreeSet<u8> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Mesh(m) => Some(m.vertices.iter().map(|v| v.color.a())),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(
        alphas.contains(&slice_alpha),
        "no slice at alpha 0.6 in {alphas:?}"
    );
    let dashes = paths(&shapes)
        .into_iter()
        .filter(|p| {
            !p.closed && p.stroke.width == 2.0 && p.points.iter().all(|q| bounds.contains(*q))
        })
        .count();
    assert!(dashes > 8, "{dashes} dashes");
}

/// `DrawInequality1Var`: the border is dashed for a strict inequality and
/// full otherwise, whatever line type the object itself has.
#[test]
fn an_inequality_border_is_dashed_by_strictness_not_by_its_line_type() {
    use geo_app_core::properties::Field;
    let border_segments = |script: &str, line_type: &str| {
        let mut wb = crate::workbench::Workbench::from_script(script).unwrap();
        wb.edit_property(&["f".to_owned()], Field::LineType, line_type, None)
            .unwrap();
        let x = screen(2.0, 0.0).x;
        frame(&wb)
            .into_iter()
            .filter(|shape| {
                matches!(shape, Shape::LineSegment { points, .. }
                    if (points[0].x - x).abs() < 0.6 && (points[1].x - x).abs() < 0.6)
            })
            .count()
    };
    // A non-strict border is one solid line, even in a dashed line type.
    assert_eq!(border_segments("f(x) = x >= 2", "0"), 1);
    assert_eq!(border_segments("f(x) = x >= 2", "2"), 1);
    // A strict border is dashed, short dashes in every line type.
    assert!(border_segments("f(x) = x > 2", "0") > 1);
    assert!(border_segments("f(x) = x > 2", "2") > 1);
}
