//! Interior fills and decorations as the window paints them, without a
//! GPU: the meshes a frame holds, the textures it uploads, and what they
//! cover.

use crate::geom::ToEgui;
use crate::view::Camera;
use crate::workbench::Workbench;
use eframe::egui::{epaint, Event, LayerId, Pos2, Rect, Shape, TextureId};
use geo_app_core::properties::Field;

const CANVAS: Rect = Rect {
    min: Pos2::new(10.0, 20.0),
    max: Pos2::new(810.0, 620.0),
};

/// `count` frames of `script` after the edits, headless.
fn frames(script: &str, edits: &[(&str, Field, &str)], count: usize) -> (Workbench, Vec<Frame>) {
    let mut wb = Workbench::from_script(script).unwrap();
    for (label, field, raw) in edits {
        wb.edit_property(&[(*label).to_string()], *field, raw, None)
            .unwrap_or_else(|e| panic!("{label} {field:?}: {e:?}"));
    }
    let out = frames_of(&wb, count);
    (wb, out)
}

/// `count` frames of a document, headless.
fn frames_of(wb: &Workbench, count: usize) -> Vec<Frame> {
    let ctx = eframe::egui::Context::default();
    let mut out = Vec::new();
    for _ in 0..count {
        let input = crate::headless::raw_input(CANVAS, 0.0, 1.0 / 60.0, Vec::<Event>::new());
        let c = wb.construction();
        let view =
            Camera::STANDARD.transform(f64::from(CANVAS.width()), f64::from(CANVAS.height()));
        let mut frame = ctx.run_ui(input, |ui| {
            let painter = ui
                .ctx()
                .layer_painter(LayerId::background())
                .with_clip_rect(CANVAS);
            crate::draw::paint(
                &painter,
                CANVAS,
                c,
                &view,
                &crate::draw::Scene {
                    visible: &|_| true,
                    ghost: &|_| false,
                    selected: None,
                    also_selected: &[],
                    hovered: None,
                    palette: wb.palette(),
                    cull: true,
                    generation: wb.rebuilds(),
                    label_offset: &|_| None,
                    label_rects: None,
                    text_rects: None,
                    input_box_rects: None,
                },
            );
        });
        let uploads = uploaded(&frame);
        // The output of a frame must not be dropped with uploads pending.
        frame.textures_delta.clear();
        out.push(Frame {
            shapes: frame.shapes,
            uploads,
        });
    }
    out
}

/// What a frame painted, and how many textures it uploaded besides the
/// fonts.
struct Frame {
    shapes: Vec<epaint::ClippedShape>,
    uploads: usize,
}

fn meshes(frame: &Frame) -> Vec<&epaint::Mesh> {
    frame
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Mesh(mesh) => Some(mesh.as_ref()),
            _ => None,
        })
        .collect()
}

fn textured(frame: &Frame) -> Vec<&epaint::Mesh> {
    meshes(frame)
        .into_iter()
        .filter(|mesh| mesh.texture_id != TextureId::default())
        .collect()
}

/// Textures a frame uploads other than the fonts.
fn uploaded(frame: &eframe::egui::FullOutput) -> usize {
    frame
        .textures_delta
        .set
        .keys()
        .filter(|id| **id != TextureId::default())
        .count()
}

fn of_kind(frame: &Frame, kind: fn(&Shape) -> bool) -> usize {
    frame
        .shapes
        .iter()
        .filter(|shape| kind(&shape.shape))
        .count()
}

fn segment(shape: &Shape) -> bool {
    matches!(shape, Shape::LineSegment { .. })
}

/// A filled, closed path.
fn polygon(shape: &Shape) -> bool {
    matches!(shape, Shape::Path(path) if path.closed && path.fill.a() > 0)
}

/// An outline.
fn path(shape: &Shape) -> bool {
    matches!(shape, Shape::Path(path) if !path.closed)
}

/// The area a mesh covers, in square points of the canvas.
fn area(mesh: &epaint::Mesh) -> f64 {
    mesh.indices
        .chunks(3)
        .map(|t| {
            let p = |i: u32| mesh.vertices[i as usize].pos;
            let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
            let (ab, ac) = (b - a, c - a);
            f64::from(ab.x * ac.y - ab.y * ac.x) / 2.0
        })
        .sum::<f64>()
        .abs()
}

/// Whether every vertex lies within the area, `grown` points past it.
fn inside(mesh: &epaint::Mesh, grown: f32) -> bool {
    mesh.vertices
        .iter()
        .all(|v| CANVAS.expand(grown).contains(v.pos))
}

const TRIANGLE: &str = "A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nq = Polygon(A, B, C)\n";

#[test]
fn a_pattern_is_one_mesh_over_the_wash_with_a_texture_kept_between_frames() {
    let (_, plain) = frames(TRIANGLE, &[], 1);
    // The plain fill of the triangle is the only mesh, and no texture.
    assert_eq!(meshes(&plain[0]).len(), 1);
    assert!(textured(&plain[0]).is_empty());
    assert_eq!(plain[0].uploads, 0);

    let (wb, hatched) = frames(
        TRIANGLE,
        &[("q", Field::FillType, "1"), ("q", Field::FillOpacity, "20")],
        2,
    );
    // The first frame uploads the tile once; the next one draws from it.
    assert_eq!(hatched[0].uploads, 1);
    assert_eq!(hatched[1].uploads, 0);
    let c = wb.construction();
    let tint = wb.palette().color(c.id("q").unwrap()).egui();
    for frame in &hatched {
        let meshes = meshes(frame);
        assert_eq!(meshes.len(), 2, "the wash and the pattern");
        // The wash: white at the opacity of the fill, over the triangle.
        assert_eq!(meshes[0].vertices.len(), 3);
        assert!(meshes[0]
            .vertices
            .iter()
            .all(|v| v.color == eframe::egui::Color32::WHITE.gamma_multiply(0.2)));
        // The pattern: tinted with the colour of the object.
        assert_ne!(meshes[1].texture_id, TextureId::default());
        assert!(meshes[1].vertices.iter().all(|v| v.color == tint));
    }
    // The texture coordinates run with the tile, 14 points for a hatch of
    // distance 10 at 45 degrees, from the origin of the area.
    let pattern = textured(&hatched[1])[0];
    assert_eq!(pattern.vertices.len(), 3);
    for v in &pattern.vertices {
        let local = v.pos - CANVAS.min.to_vec2();
        assert!((v.uv.x * 14.0 - local.x).abs() < 0.01, "{v:?}");
        assert!((v.uv.y * 14.0 - local.y).abs() < 0.01, "{v:?}");
    }
    // The outline of the triangle stays.
    assert_eq!(of_kind(&hatched[1], segment), of_kind(&plain[0], segment));
}

#[test]
fn a_hatch_uses_the_objects_background_color() {
    let (mut wb, _) = frames(
        TRIANGLE,
        &[("q", Field::FillType, "1"), ("q", Field::FillOpacity, "40")],
        0,
    );
    wb.run_line("SetBackgroundColor(q, 0, 0, 1)").unwrap();
    let painted = frames_of(&wb, 1);
    let layers = meshes(&painted[0]);
    assert_eq!(layers.len(), 2);
    let background = eframe::egui::Color32::BLUE.gamma_multiply(0.4);
    assert!(layers[0].vertices.iter().all(|v| v.color == background));
}

#[test]
fn circles_arcs_and_sectors_fill_from_their_opacity() {
    let script = "A = (0, 0)\nB = (4, 0)\nC = (0, 4)\nk = Circle(A, B)\n\
                  arc = CircularArc(A, B, C)\nsector = CircularSector(A, B, C)\n";
    let r = 4.0 * Camera::STANDARD.xscale;
    // A sector is filled by default; a circle and an arc are outlines (the
    // meshes of a plain frame are the sector's fill and the strokes).
    let (_, plain) = frames(script, &[], 1);
    let sector = covering(&plain[0], std::f64::consts::FRAC_PI_4 * r * r, r);
    assert_eq!(sector.len(), 1);

    let (_, filled) = frames(
        script,
        &[
            ("k", Field::FillOpacity, "50"),
            ("arc", Field::FillOpacity, "50"),
        ],
        1,
    );
    // The circle: a disc of radius r.
    let disc = covering(&filled[0], std::f64::consts::PI * r * r, 4.0 * r);
    assert_eq!(disc.len(), 1, "{disc:?}");
    assert!(inside(disc[0], 1.0));
    // The arc: the quarter disc less its half square.
    let segment = covering(
        &filled[0],
        (std::f64::consts::FRAC_PI_4 - 0.5) * r * r,
        2.0 * r,
    );
    assert_eq!(segment.len(), 1, "{segment:?}");
    assert!(inside(segment[0], 1.0));
}

#[test]
fn a_fill_cuts_its_opacity_in_the_view_and_in_a_picture() {
    // `GeoElement.setAlphaValue`: half of 255 is 127
    for script in [
        "k = Circle((0, 0), 2)",
        "k = Polygon((0, 0), (2, 0), (1, 2))",
    ] {
        for detail in [false, true] {
            let _detail = crate::draw::raster_detail(detail);
            // a dashed circle in a picture is filled by a path
            let edits = [("k", Field::FillOpacity, "50"), ("k", Field::LineType, "1")];
            let (_, painted) = frames(script, &edits, 1);
            let fills = painted[0]
                .shapes
                .iter()
                .flat_map(|shape| match &shape.shape {
                    Shape::Mesh(mesh) => mesh.vertices.iter().map(|v| v.color.a()).collect(),
                    Shape::Path(path) => vec![path.fill.a()],
                    _ => Vec::new(),
                });
            let mut faded: Vec<u8> = fills.filter(|alpha| (120..135).contains(alpha)).collect();
            faded.dedup();
            assert_eq!(faded, [127], "{script}, in a picture: {detail}");
        }
    }
}

/// The meshes of a frame that cover about `want` square points, within
/// `slack` (the chords of a rim).
fn covering(frame: &Frame, want: f64, slack: f64) -> Vec<&epaint::Mesh> {
    meshes(frame)
        .into_iter()
        .filter(|mesh| (area(mesh) - want).abs() < slack)
        .collect()
}

#[test]
fn a_circle_far_larger_than_the_area_fills_it_from_few_points() {
    let (_, huge) = frames(
        "A = (0, 0)\nk = Circle(A, 5000000)\n",
        &[("k", Field::FillOpacity, "50")],
        1,
    );
    let meshes = meshes(&huge[0]);
    assert_eq!(meshes.len(), 1);
    assert!(inside(meshes[0], 1.0));
    let view = f64::from(CANVAS.width() * CANVAS.height());
    // The whole area, up to the margin the stroke covers.
    assert!(
        (view..=f64::from((CANVAS.width() + 2.0) * (CANVAS.height() + 2.0)))
            .contains(&area(meshes[0])),
        "{}",
        area(meshes[0])
    );
    assert!(
        meshes[0].vertices.len() <= 3 * 12,
        "{}",
        meshes[0].vertices.len()
    );
}

#[test]
fn an_inverse_fill_covers_the_view_outside_the_region() {
    let script = "A = (0, 0)\nB = (2, 0)\nk = Circle(A, B)\n";
    let (wb, frames) = frames(
        script,
        &[
            ("k", Field::FillType, "1"),
            ("k", Field::FillInverse, "true"),
        ],
        1,
    );
    let pattern = textured(&frames[0]);
    assert_eq!(pattern.len(), 1);
    assert!(inside(pattern[0], 1.0));
    let view = f64::from(CANVAS.width() * CANVAS.height());
    let r = 2.0 * Camera::STANDARD.xscale;
    let covered = area(pattern[0]);
    assert!(
        (covered - (view - std::f64::consts::PI * r * r)).abs() < 8.0 * r,
        "{covered}"
    );
    // Inverse filling is offered for the circle, and not for a point.
    let c = wb.construction();
    for (label, offered) in [("k", true), ("A", false)] {
        assert_eq!(
            Field::FillInverse.supports(c, c.id(label).unwrap()),
            offered,
            "{label}"
        );
    }
}

#[test]
fn list_members_take_the_fill_and_the_marks_of_their_list() {
    // A transformed list is drawn through its anonymous members.
    let script = "k1 = Circle((0, 5), 0.4)\nk2 = Circle((2, 5), 0.4)\ndots = Dilate({k1, k2}, 1)\n\
                  u = Segment((0, 5), (0, 7))\nw = Segment((1, 5), (1, 7))\nmarks = Dilate({u, w}, 1)\n";
    let (_, plain) = frames(script, &[], 1);
    assert!(meshes(&plain[0]).is_empty());
    let (_, edited) = frames(
        script,
        &[
            ("dots", Field::FillOpacity, "30"),
            ("marks", Field::SegmentDecoration, "2"),
        ],
        1,
    );
    // Two filled circles, one mesh each.
    assert_eq!(meshes(&edited[0]).len(), 2);
    // Two ticks across each of the two segments.
    assert_eq!(
        of_kind(&edited[0], segment),
        of_kind(&plain[0], segment) + 4
    );
}

#[test]
fn a_list_of_functions_draws_its_graphs() {
    // `GeoList` draws the members that are no objects of their own: a
    // transformed copy of a function is sampled through the list.
    let (_, functions) = frames("f(x) = x^2\nl = Dilate({f}, 2)", &[], 1);
    let (_, numbers) = frames("f(x) = x^2\nl = {1, 2}", &[], 1);
    let graphs = |frame: &Frame| of_kind(frame, path);
    assert!(
        graphs(&functions[0]) > graphs(&numbers[0]),
        "{} against {}",
        graphs(&functions[0]),
        graphs(&numbers[0])
    );
}

#[test]
fn an_angle_shows_its_marks() {
    let script = "A = (2, 0)\nB = (0, 0)\nC = (1, 2)\nα = Angle(A, B, C)\n";
    let (_, plain) = frames(script, &[], 1);
    assert_eq!(of_kind(&plain[0], polygon), 0);
    // One, two and three ticks across the arc.
    for (decoration, ticks) in [("3", 1), ("4", 2), ("5", 3)] {
        let (_, marked) = frames(script, &[("α", Field::AngleDecoration, decoration)], 1);
        assert_eq!(
            of_kind(&marked[0], segment),
            of_kind(&plain[0], segment) + ticks,
            "{decoration}"
        );
        assert_eq!(of_kind(&marked[0], polygon), 0, "{decoration}");
    }
    // The arrows are a filled triangle on the arc.
    for decoration in ["6", "7"] {
        let (_, arrow) = frames(script, &[("α", Field::AngleDecoration, decoration)], 1);
        assert_eq!(
            of_kind(&arrow[0], segment),
            of_kind(&plain[0], segment),
            "{decoration}"
        );
        assert_eq!(of_kind(&arrow[0], polygon), 1, "{decoration}");
    }
    // Two arcs are outlines inside the angle's own.
    let (_, arcs) = frames(script, &[("α", Field::AngleDecoration, "2")], 1);
    assert_eq!(of_kind(&arcs[0], path), of_kind(&plain[0], path) + 2);
    // A right angle shown as a square has no marks (`show90degrees`).
    let right = "A = (1, 0)\nB = (0, 0)\nC = (0, 1)\nβ = Angle(A, B, C)\n";
    let (_, plain) = frames(right, &[], 1);
    let (_, marked) = frames(right, &[("β", Field::AngleDecoration, "4")], 1);
    assert_eq!(of_kind(&marked[0], segment), of_kind(&plain[0], segment));
}

#[test]
fn an_angle_uses_the_dashed_line_type_from_its_file() {
    let paths = |line_type| {
        let source = format!(
            r#"<geogebra format="5.0"><construction>
            <element type="point" label="A"><coords x="2" y="0" z="1"/></element>
            <element type="point" label="B"><coords x="0" y="0" z="1"/></element>
            <element type="point" label="C"><coords x="1" y="2" z="1"/></element>
            <command name="Angle"><input a0="A" a1="B" a2="C"/><output a0="α"/></command>
            <element type="angle" label="α">
                <show object="true" label="false"/><lineStyle thickness="5" type="{line_type}"/>
            </element>
            </construction></geogebra>"#
        );
        let mut saved = Workbench::default();
        saved.load_for_export(source.as_bytes(), "angle").unwrap();
        let archive = saved.export_ggb(None).unwrap();
        saved.load_for_export(&archive, "saved angle").unwrap();
        of_kind(&frames_of(&saved, 1)[0], path)
    };
    assert!(paths(10) > paths(0) + 1);
}

#[test]
fn an_angle_list_draws_the_saved_decoration() {
    let source = |decoration| {
        format!(
            r#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="2" y="0" z="1"/></element>
        <element type="point" label="B"><coords x="0" y="0" z="1"/></element>
        <element type="point" label="C"><coords x="1" y="2" z="1"/></element>
        <command name="Angle"><input a0="A" a1="B" a2="C"/><output a0="α"/></command>
        <element type="angle" label="α"/>
        <command name="Sequence"><input a0="α" a1="i" a2="1" a3="1"/><output a0="L"/></command>
        <element type="list" label="L">
          <objColor r="90" g="0" b="120" alpha="0.2"/>
          <show object="true" label="false"/><decoration type="{decoration}"/>
          <angleStyle val="2"/>
        </element>
        </construction></geogebra>"#
        )
    };
    let segments = |decoration| {
        let mut wb = Workbench::default();
        wb.load_for_export(source(decoration).as_bytes(), "angles")
            .unwrap();
        let data = wb.export_ggb(None).unwrap();
        wb.load_for_export(&data, "reopened angles").unwrap();
        assert_eq!(wb.file_import_losses(), (0, 0));
        of_kind(&frames_of(&wb, 1)[0], segment)
    };
    assert_eq!(segments(3), segments(0) + 1);
}

#[test]
fn a_saved_one_variable_inequality_draws_its_border() {
    let paths = |relation| {
        let mut wb = Workbench::default();
        let file = format!(
            r#"<geogebra format="5.0"><construction>
            <expression label="f" exp="x {relation} 1" type="function"/>
            <element type="function" label="f">
                <show object="true" label="false"/><lineStyle thickness="5" type="0"/>
            </element>
            </construction></geogebra>"#,
        );
        wb.load_for_export(file.as_bytes(), "inequality").unwrap();
        let archive = wb.export_ggb(None).unwrap();
        wb.load_for_export(&archive, "reopened inequality").unwrap();
        assert_eq!(wb.file_import_losses(), (0, 0));
        let rendered = frames_of(&wb, 1);
        of_kind(&rendered[0], segment)
    };
    assert_eq!(paths("&gt;="), 1);
    assert!(paths("&gt;") > 1);
}

/// Pictures of 12 x 8 and 5 x 7 pixels.
const PICTURES: &str = "$imageAsset(_66697273742e706e67, _89504e470d0a1a0a0000000d494844520000000c000000080802000000428689a60000001149444154789c63102c9f4910318c2a0200794a6c61e52114330000000049454e44ae426082)\n\
$imageAsset(_7365636f6e642e706e67, _89504e470d0a1a0a0000000d49484452000000050000000708020000004fc510b90000001149444154789c6358a520808c1868cc07009ae81dcfb73ed2710000000049454e44ae426082)\n\
pic = $image(_66697273742e706e67, 1, false, true, _, screen(10, 40))\n\
pic2 = $image(_7365636f6e642e706e67, 1, false, true, _, screen(60, 40))\n";

#[test]
fn a_picture_fills_at_its_own_size_from_the_origin_of_the_view() {
    use eframe::egui::Color32;
    let mut wb =
        Workbench::from_script(&format!("{PICTURES}{TRIANGLE}k = Circle(A, B)\n")).unwrap();
    wb.set_scripts_allowed(true);
    for line in [
        "SetImage(q, pic)",
        "SetImage(k, pic2)",
        "SetFilling(q, 0.5)",
        "Delete(pic)",
        "Delete(pic2)",
    ] {
        wb.run_command(line).unwrap();
    }
    let drawn = frames_of(&wb, 2);
    // The circle has no opacity, so nothing of it is filled.
    let pictures = textured(&drawn[1]);
    assert_eq!(pictures.len(), 1);
    assert_eq!((drawn[0].uploads, drawn[1].uploads), (1, 0));
    for v in &pictures[0].vertices {
        let local = v.pos - CANVAS.min.to_vec2();
        assert!((v.uv.x * 12.0 - local.x).abs() < 0.01, "{v:?}");
        assert!((v.uv.y * 8.0 - local.y).abs() < 0.01, "{v:?}");
        assert_eq!(v.color, Color32::WHITE.gamma_multiply(0.5));
    }
    // No white under the picture.
    assert_eq!(meshes(&drawn[1]).len(), 1);
    // An opaque circle is filled over its whole disc.
    wb.run_command("SetFilling(k, 1)").unwrap();
    let drawn = frames_of(&wb, 1);
    assert_eq!(textured(&drawn[0]).len(), 2);
    // A picture of the application fills with the colour of the object.
    wb.run_command("SetImage(q, \"pause\")").unwrap();
    let drawn = frames_of(&wb, 1);
    assert_eq!(textured(&drawn[0]).len(), 1);
}

#[test]
fn a_turtle_shows_its_picture_turned_in_place_of_the_animal() {
    let mut wb = Workbench::from_script(&format!("{PICTURES}T = Turtle()\n")).unwrap();
    wb.set_scripts_allowed(true);
    for line in ["SetImage(T, pic)", "Delete(pic)", "Delete(pic2)"] {
        wb.run_command(line).unwrap();
    }
    let drawn = frames_of(&wb, 1);
    let pictures = textured(&drawn[0]);
    assert_eq!(pictures.len(), 1);
    assert!((area(pictures[0]) - 96.0).abs() < 0.01);
    assert_eq!(
        of_kind(&drawn[0], |shape| matches!(shape, Shape::Ellipse(_))),
        0
    );
}

/// `DrawInequality` of a one-variable inequality: a band of the view and
/// no graph; a border that is no polynomial draws nothing.
#[test]
fn an_inequality_of_one_variable_fills_its_band_and_draws_no_graph() {
    let (_, out) = frames("f(x) = x < 1", &[], 1);
    let frame = &out[0];
    let view = Camera::STANDARD.transform(f64::from(CANVAS.width()), f64::from(CANVAS.height()));
    let (border, _) = view.world_to_screen(1.0, 0.0);
    let expected = border * f64::from(CANVAS.height());
    let filled: f64 = meshes(frame)
        .iter()
        .filter(|mesh| mesh.texture_id == TextureId::default())
        .map(|mesh| area(mesh).abs())
        .sum();
    assert!(
        (filled - expected).abs() < 1e-6 * expected,
        "{filled} against {expected}"
    );
    assert_eq!(of_kind(frame, path), 0);
    let (_, out) = frames("f(x) = sin(x) > 0", &[], 1);
    assert!(meshes(&out[0]).is_empty());
    assert_eq!(of_kind(&out[0], path), 0);
}
