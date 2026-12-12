//! Icons of the tools, drawn with shapes in a 24 x 24 box: dark strokes,
//! blue given points and red for what the tool creates.

use crate::icons::Pen;
use crate::raster::{Canvas, Textures};
use crate::theme;
use crate::tools::Tool;
use eframe::egui::{self, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2};
use geo_app_core::spreadsheet::{AutoFunction, CreateKind};
use geo_app_core::toolbar::{AnalysisMode, Item};
use geo_kernel::kernel::tools::Tools;

const INK: Color32 = Color32::from_rgb(0x40, 0x40, 0x40);
const POINT: Color32 = theme::FREE_POINT;
const RESULT: Color32 = Color32::from_rgb(0xe0, 0x30, 0x30);

/// The icon of an item of the toolbar.
pub fn paint_item(painter: &Painter, tools: &Tools, item: Item, c: Pos2, half: f32) {
    let text = match item {
        Item::Tool(Tool::Custom(uid)) => {
            let tool = tools.iter().find(|tool| tool.uid == uid);
            if !tool.is_some_and(|t| crate::custom_icons::paint(painter, &t.icon_data, c, half)) {
                paint(painter, Tool::Custom(uid), c, half);
            }
            return;
        }
        Item::Tool(tool) => return paint(painter, tool, c, half),
        Item::Create(CreateKind::List) => "{ }",
        Item::Create(CreateKind::ListOfPoints) => "{·}",
        Item::Create(CreateKind::Matrix) => "[ ]",
        Item::Create(CreateKind::TableText) => "T",
        Item::Create(CreateKind::PolyLine) => return paint(painter, Tool::Polyline, c, half),
        Item::Function(AutoFunction::Sum) => "Σ",
        Item::Function(AutoFunction::Mean) => {
            let bar = [
                c - vec2(0.3 * half, 0.6 * half),
                c + vec2(0.3 * half, -0.6 * half),
            ];
            painter.line_segment(bar, Stroke::new(1.0, INK));
            "x"
        }
        Item::Function(AutoFunction::Count) => "n",
        Item::Function(AutoFunction::Max) => "max",
        Item::Function(AutoFunction::Min) => "min",
        Item::Analysis(AnalysisMode::OneVariable) => "x̄",
        Item::Analysis(AnalysisMode::TwoVariable) => "xy",
        Item::Analysis(AnalysisMode::MultipleVariable) => "x₁x₂",
    };
    let font = FontId::proportional(if text.len() > 3 { half } else { 1.2 * half });
    painter.text(c, Align2::CENTER_CENTER, text, font, INK);
}

/// The icon of an item as a PNG image at the chosen toolbar resource size.
pub(crate) fn picture(item: Item, pixels: usize) -> Option<Vec<u8>> {
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(pixels as f32));
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(rect),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        let tools = Tools::default();
        paint_item(
            ui.painter(),
            &tools,
            item,
            rect.center(),
            0.5 * pixels as f32,
        );
    });
    let mut textures = Textures::default();
    textures.set(&mut out.textures_delta);
    let mut canvas = Canvas::new(pixels, pixels);
    canvas.draw(&ctx.tessellate(out.shapes, 1.0), &textures);
    geo_kernel::kernel::image::encode_png(pixels, pixels, canvas.frame().pixels.as_flattened())
}

pub fn paint(painter: &Painter, tool: Tool, c: Pos2, half: f32) {
    let u = half / 12.0;
    let ink = Pen {
        painter,
        c,
        u,
        color: INK,
        width: (u * 1.5).max(1.0),
    };
    let red = Pen {
        color: RESULT,
        ..ink
    };
    let dot = |x: f32, y: f32| ink.dot(x, y, 2.4, POINT);
    let new_dot = |x: f32, y: f32| ink.dot(x, y, 2.4, RESULT);
    match tool {
        Tool::Relation => {
            dot(-8.0, 6.0);
            dot(8.0, -6.0);
            ink.line((-5.0, -2.0), (5.0, -2.0));
            ink.line((-5.0, 2.0), (5.0, 2.0));
        }
        Tool::RigidPolygon => {
            ink.poly(&[(-9.0, 8.0), (-5.0, -8.0), (9.0, -4.0), (8.0, 8.0)], true);
            red.line((-9.0, 8.0), (9.0, -4.0));
            dot(-9.0, 8.0);
            new_dot(-5.0, -8.0);
        }
        Tool::SegmentFixed => {
            ink.line((-8.0, 3.0), (8.0, 3.0));
            dot(-8.0, 3.0);
            new_dot(8.0, 3.0);
            ink.line((-8.0, -5.0), (8.0, -5.0));
            ink.line((-8.0, -7.0), (-8.0, -3.0));
            ink.line((8.0, -7.0), (8.0, -3.0));
        }
        Tool::AngleFixed => {
            ink.poly(&[(-1.0, -9.0), (-8.0, 7.0), (10.0, 7.0)], false);
            red.poly(&[(-5.0, 0.0), (-1.0, 2.0), (0.0, 7.0)], false);
            new_dot(-1.0, -9.0);
            dot(-8.0, 7.0);
        }
        Tool::Extremum => {
            ink.poly(
                &[
                    (-9.0, -7.0),
                    (-5.0, 2.0),
                    (0.0, 6.0),
                    (5.0, 2.0),
                    (9.0, -7.0),
                ],
                false,
            );
            new_dot(0.0, 6.0);
        }
        Tool::Roots => {
            ink.line((-11.0, 0.0), (11.0, 0.0));
            ink.poly(
                &[
                    (-10.0, -8.0),
                    (-5.0, 0.0),
                    (0.0, 4.0),
                    (5.0, 0.0),
                    (10.0, -8.0),
                ],
                false,
            );
            new_dot(-5.0, 0.0);
            new_dot(5.0, 0.0);
        }
        Tool::PointOnObject => {
            ink.poly(
                &[
                    (-10.0, 7.0),
                    (-5.0, -1.0),
                    (0.0, -4.0),
                    (6.0, -3.0),
                    (10.0, 3.0),
                ],
                false,
            );
            new_dot(0.0, -4.0);
        }
        Tool::ComplexNumber => {
            ink.line((-10.0, 8.0), (10.0, 8.0));
            ink.line((-8.0, 10.0), (-8.0, -10.0));
            red.line((-8.0, 8.0), (4.0, -4.0));
            new_dot(4.0, -4.0);
        }
        Tool::AttachDetach => {
            ink.line((-10.0, 7.0), (10.0, 7.0));
            dot(0.0, -7.0);
            new_dot(0.0, 7.0);
            red.poly(&[(-4.0, -1.0), (0.0, 2.0), (4.0, -1.0)], false);
        }
        Tool::Move => {
            let arrow = [
                (-6.0, -10.0),
                (-6.0, 8.0),
                (-1.8, 4.2),
                (1.2, 10.5),
                (4.0, 9.0),
                (1.2, 3.0),
                (6.5, 3.0),
            ];
            ink.fill_poly(&arrow, theme::WHITE);
            ink.poly(&arrow, true);
        }
        Tool::Point => {
            dot(-3.0, 3.0);
            red.line((2.0, -10.0), (2.0, -4.0));
            red.line((-1.0, -7.0), (5.0, -7.0));
        }
        Tool::Intersect => {
            ink.line((-10.0, -8.0), (10.0, 8.0));
            ink.line((-10.0, 8.0), (10.0, -8.0));
            new_dot(0.0, 0.0);
        }
        Tool::Midpoint => {
            ink.line((-10.0, 6.0), (10.0, -6.0));
            dot(-10.0, 6.0);
            dot(10.0, -6.0);
            new_dot(0.0, 0.0);
        }
        Tool::Line => {
            ink.line((-11.0, 9.0), (11.0, -9.0));
            dot(-5.0, 4.1);
            dot(5.0, -4.1);
        }
        Tool::Segment => {
            ink.line((-8.0, 7.0), (8.0, -7.0));
            dot(-8.0, 7.0);
            dot(8.0, -7.0);
        }
        Tool::Ray => {
            ink.line((-8.0, 7.0), (11.0, -9.0));
            dot(-8.0, 7.0);
            dot(1.5, -1.0);
        }
        Tool::Vector | Tool::VectorFromPoint => {
            ink.line((-9.0, 7.0), (8.0, -6.0));
            ink.fill_poly(&[(10.0, -8.0), (3.0, -6.5), (7.0, -1.5)], INK);
            dot(-9.0, 7.0);
            if tool == Tool::VectorFromPoint {
                red.line((-7.0, 1.0), (1.0, -5.0));
            }
        }
        Tool::Perpendicular => {
            ink.line((-11.0, 7.0), (11.0, 7.0));
            red.line((0.0, -11.0), (0.0, 11.0));
            dot(0.0, -5.0);
        }
        Tool::Parallel => {
            ink.line((-11.0, 9.0), (11.0, 1.0));
            red.line((-11.0, -1.0), (11.0, -9.0));
            dot(0.0, -5.0);
        }
        Tool::Bisector => {
            ink.line((-9.0, 6.0), (9.0, 6.0));
            dot(-9.0, 6.0);
            dot(9.0, 6.0);
            red.line((0.0, -11.0), (0.0, 11.0));
        }
        Tool::AngleBisector => {
            ink.line((-10.0, 9.0), (10.0, 9.0));
            ink.line((-10.0, 9.0), (6.0, -9.0));
            red.line((-10.0, 9.0), (11.0, -0.5));
            dot(-10.0, 9.0);
        }
        Tool::Tangents => {
            ink.circle(-2.0, 2.0, 7.0);
            red.line((-11.0, -6.6), (11.0, -6.6));
            red.line((-9.0, 9.0), (11.0, -6.6));
            dot(11.0, -6.6);
        }
        Tool::Polar => {
            ink.circle(-3.0, 0.0, 7.5);
            red.line((2.0, -11.0), (2.0, 11.0));
            dot(9.0, 0.0);
        }
        Tool::FitLine => {
            red.line((-10.0, 7.0), (10.0, -7.0));
            dot(-8.0, 2.0);
            dot(-4.0, 4.5);
            dot(-1.0, -3.0);
            dot(4.0, -1.0);
            dot(8.0, -5.5);
        }
        Tool::Circle => {
            ink.circle(0.0, 0.0, 9.0);
            dot(0.0, 0.0);
            dot(6.4, -6.4);
        }
        Tool::CircleRadius => {
            ink.circle(0.0, 0.0, 9.0);
            red.line((0.0, 0.0), (9.0, 0.0));
            dot(0.0, 0.0);
        }
        Tool::Circle3 => {
            ink.circle(0.0, 0.0, 9.0);
            dot(-9.0, 0.0);
            dot(6.4, -6.4);
            dot(4.5, 7.8);
        }
        Tool::Polygon | Tool::VectorPolygon => {
            let pts = [(-10.0, 6.0), (-3.0, -9.0), (10.0, -3.0), (5.0, 9.0)];
            painter.add(eframe::egui::Shape::convex_polygon(
                pts.iter()
                    .map(|&(x, y)| c + eframe::egui::vec2(x, y) * u)
                    .collect(),
                crate::theme::POLYGON.gamma_multiply(0.15),
                eframe::egui::Stroke::NONE,
            ));
            red.poly(&pts, true);
            for (x, y) in pts {
                dot(x, y);
            }
            if tool == Tool::VectorPolygon {
                ink.line((-5.0, 4.0), (4.0, -3.0));
                ink.fill_poly(&[(5.0, -4.0), (0.0, -2.0), (3.0, 1.0)], INK);
            }
        }
        Tool::RegularPolygon => {
            let pts: Vec<(f32, f32)> = (0..5)
                .map(|i| {
                    let a = (i as f32 * 72.0 - 90.0).to_radians();
                    (10.0 * a.cos(), 10.0 * a.sin())
                })
                .collect();
            red.poly(&pts, true);
            dot(pts[3].0, pts[3].1);
            dot(pts[2].0, pts[2].1);
        }
        Tool::Semicircle => {
            red.poly(&Pen::arc(0.0, 4.0, 9.0, 0.0, 180.0), false);
            dot(-9.0, 4.0);
            dot(9.0, 4.0);
        }
        Tool::CircularArc
        | Tool::CircumcircularArc
        | Tool::CircularSector
        | Tool::CircumcircularSector => {
            let arc = Pen::arc(0.0, 3.0, 9.0, 0.0, 145.0);
            red.poly(&arc, false);
            let end = arc[arc.len() - 1];
            if matches!(tool, Tool::CircularSector | Tool::CircumcircularSector) {
                red.poly(&[arc[0], (0.0, 3.0), end], false);
            }
            let middle = if matches!(tool, Tool::CircumcircularArc | Tool::CircumcircularSector) {
                arc[arc.len() / 2]
            } else {
                (0.0, 3.0)
            };
            for (x, y) in [arc[0], middle, end] {
                dot(x, y);
            }
        }
        Tool::Compasses => {
            ink.poly(&[(-9.0, 9.0), (0.0, -9.0), (9.0, 9.0)], false);
            dot(0.0, -9.0);
            red.poly(&Pen::arc(-8.0, 9.0, 17.0, 0.0, 27.0), false);
        }
        Tool::Ellipse | Tool::Conic5 => {
            let rim: Vec<_> = Pen::arc(0.0, 0.0, 10.0, 0.0, 360.0)
                .into_iter()
                .map(|(x, y)| (x, y * 0.65))
                .collect();
            red.poly(&rim, true);
            if tool == Tool::Ellipse {
                dot(-6.0, 0.0);
                dot(6.0, 0.0);
                dot(0.0, -6.5);
            } else {
                for i in [1, 4, 7, 10, 13] {
                    dot(rim[i].0, rim[i].1);
                }
            }
        }
        Tool::Hyperbola => {
            for sign in [-1.0, 1.0] {
                red.poly(
                    &[
                        (10.0 * sign, -9.0),
                        (5.0 * sign, -4.0),
                        (3.0 * sign, 0.0),
                        (5.0 * sign, 4.0),
                        (10.0 * sign, 9.0),
                    ],
                    false,
                );
                dot(6.0 * sign, 0.0);
            }
            dot(5.0, -4.0);
        }
        Tool::Parabola => {
            ink.line((-11.0, 8.0), (11.0, 8.0));
            red.poly(
                &[
                    (-9.0, -9.0),
                    (-6.0, 0.0),
                    (-3.0, 4.0),
                    (0.0, 5.0),
                    (3.0, 4.0),
                    (6.0, 0.0),
                    (9.0, -9.0),
                ],
                false,
            );
            dot(0.0, 1.0);
        }
        Tool::Polyline => {
            let pts = [(-10.0, 5.0), (-4.0, -6.0), (3.0, 4.0), (10.0, -5.0)];
            red.poly(&pts, false);
            for (x, y) in pts {
                dot(x, y);
            }
        }
        Tool::Area => {
            let outline = [(-10.0, 8.0), (-6.0, -8.0), (9.0, -4.0), (8.0, 8.0)];
            ink.fill_poly(&outline, RESULT.gamma_multiply(0.25));
            red.poly(&outline, true);
            for x in [-4.0, 0.0, 4.0] {
                ink.line((x - 2.0, 5.0), (x + 2.0, -2.0));
            }
        }
        Tool::Slope => {
            ink.line((-11.0, 9.0), (11.0, -9.0));
            red.poly(&[(-7.0, 5.7), (6.0, 5.7), (6.0, -4.9)], false);
        }
        Tool::Angle => {
            ink.line((-10.0, 8.0), (10.0, 8.0));
            ink.line((-10.0, 8.0), (4.0, -9.0));
            red.poly(&Pen::arc(-10.0, 8.0, 9.0, 0.0, 50.0), false);
            dot(-10.0, 8.0);
        }
        Tool::Distance => {
            ink.line((-10.0, 4.0), (10.0, 4.0));
            ink.line((-10.0, 0.0), (-10.0, 8.0));
            ink.line((10.0, 0.0), (10.0, 8.0));
            red.line((-6.0, -6.0), (6.0, -6.0));
            red.line((-6.0, -9.0), (-6.0, -3.0));
            red.line((6.0, -9.0), (6.0, -3.0));
        }
        Tool::ReflectLine => {
            ink.line((0.0, -11.0), (0.0, 11.0));
            ink.fill_poly(&[(-10.0, 6.0), (-3.0, 6.0), (-3.0, -6.0)], POINT);
            red.poly(&[(10.0, 6.0), (3.0, 6.0), (3.0, -6.0)], true);
        }
        Tool::ReflectPoint => {
            ink.fill_poly(&[(-11.0, -2.0), (-4.0, -2.0), (-4.0, -9.0)], POINT);
            red.poly(&[(11.0, 2.0), (4.0, 2.0), (4.0, 9.0)], true);
            ink.dot(0.0, 0.0, 2.4, INK);
        }
        Tool::ReflectCircle => {
            ink.circle(0.0, 0.0, 8.0);
            dot(3.0, -1.5);
            new_dot(10.5, -5.0);
            ink.dot(0.0, 0.0, 1.6, INK);
        }
        Tool::Rotate => {
            ink.fill_poly(&[(2.0, 9.0), (10.0, 9.0), (10.0, 2.0)], POINT);
            red.poly(&Pen::arc(0.0, 0.0, 9.0, 10.0, 150.0), false);
            red.fill_poly(&[(-9.5, -7.0), (-4.5, -9.0), (-9.0, -2.0)], RESULT);
            ink.dot(0.0, 0.0, 2.2, INK);
        }
        Tool::Translate => {
            ink.fill_poly(&[(-11.0, 10.0), (-4.0, 10.0), (-4.0, 3.0)], POINT);
            red.poly(&[(3.0, -3.0), (10.0, -3.0), (10.0, -10.0)], true);
            ink.line((-8.0, 1.0), (1.0, -7.0));
            ink.fill_poly(&[(3.0, -9.0), (-2.5, -7.5), (1.0, -4.0)], INK);
        }
        Tool::Dilate => {
            ink.fill_poly(&[(-4.0, 3.0), (1.0, 3.0), (1.0, -2.0)], POINT);
            red.poly(&[(-4.0, 3.0), (11.0, 3.0), (11.0, -11.0)], true);
            ink.dot(-10.0, 8.0, 2.2, INK);
        }
        Tool::MoveView => {
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                ink.line((0.0, 0.0), (dx * 10.0, dy * 10.0));
                let (tx, ty) = (dx * 11.0, dy * 11.0);
                let (nx, ny) = (-dy * 3.5, dx * 3.5);
                ink.fill_poly(
                    &[
                        (tx, ty),
                        (tx - dx * 5.0 + nx, ty - dy * 5.0 + ny),
                        (tx - dx * 5.0 - nx, ty - dy * 5.0 - ny),
                    ],
                    INK,
                );
            }
        }
        Tool::ZoomIn | Tool::ZoomOut => {
            ink.circle(-2.0, -2.0, 7.5);
            ink.line((3.5, 3.5), (10.5, 10.5));
            ink.line((-6.0, -2.0), (2.0, -2.0));
            if tool == Tool::ZoomIn {
                ink.line((-2.0, -6.0), (-2.0, 2.0));
            }
        }
        Tool::ShowHideLabel => {
            ink.poly(&[(-9.0, 3.0), (-4.0, -7.0), (9.0, -7.0), (9.0, 3.0)], true);
            ink.dot(-4.0, -2.0, 1.4, POINT);
            red.line((-8.0, 9.0), (10.0, -9.0));
        }
        Tool::CopyVisualStyle => {
            ink.poly(&[(-9.0, -7.0), (3.0, -7.0), (3.0, 0.0), (-9.0, 0.0)], true);
            red.poly(
                &[(3.0, -4.0), (8.0, -4.0), (8.0, 4.0), (0.0, 4.0), (0.0, 9.0)],
                false,
            );
        }
        Tool::MoveRotate => {
            ink.poly(&Pen::arc(0.0, 0.0, 8.0, 20.0, 300.0), false);
            ink.dot(0.0, 0.0, 2.2, POINT);
            red.poly(&[(8.0, -7.0), (4.0, -7.0), (4.0, -11.0)], false);
        }
        Tool::Image => {
            ink.poly(
                &[(-10.0, -8.0), (10.0, -8.0), (10.0, 8.0), (-10.0, 8.0)],
                true,
            );
            ink.poly(
                &[
                    (-10.0, 6.0),
                    (-3.0, -1.0),
                    (1.0, 3.0),
                    (5.0, 0.0),
                    (10.0, 5.0),
                ],
                false,
            );
            ink.dot(4.0, -4.0, 1.6, RESULT);
        }
        Tool::Custom(_) => {
            ink.poly(&[(-3.0, -9.0), (3.0, -9.0), (3.0, 1.0), (-3.0, 1.0)], true);
            red.line((0.0, 1.0), (0.0, 9.0));
            new_dot(0.0, 9.0);
        }
        Tool::FunctionInspector => {
            ink.poly(&[(-9.0, -8.0), (9.0, -8.0), (9.0, 8.0), (-9.0, 8.0)], true);
            ink.line((-9.0, -3.0), (9.0, -3.0));
            ink.line((-9.0, 2.0), (9.0, 2.0));
            red.line((0.0, -8.0), (0.0, 8.0));
        }
        Tool::FreehandShape => {
            ink.poly(&[(-9.0, 7.0), (-3.0, -7.0), (9.0, -3.0), (5.0, 7.0)], true);
            ink.dot(-3.0, -7.0, 1.8, RESULT);
        }
        Tool::FreehandFunction => {
            ink.poly(
                &[
                    (-9.0, 5.0),
                    (-5.0, 1.0),
                    (-1.0, 2.0),
                    (3.0, 0.0),
                    (9.0, -7.0),
                ],
                false,
            );
            ink.dot(3.0, 0.0, 2.0, RESULT);
        }
        Tool::ShowHide => {
            let top = Pen::arc(0.0, 6.0, 12.0, 30.0, 150.0);
            let bottom = Pen::arc(0.0, -6.0, 12.0, 210.0, 330.0);
            ink.poly(&top, false);
            ink.poly(&bottom, false);
            ink.dot(0.0, 0.0, 3.2, POINT);
            red.line((-10.0, 9.0), (10.0, -9.0));
        }
        Tool::Slider => {
            ink.line((-9.0, 4.0), (9.0, 4.0));
            ink.dot(3.0, 4.0, 3.1, RESULT);
            ink.line((-9.0, -3.0), (-4.0, -3.0));
        }
        Tool::Text => {
            ink.line((-8.0, -7.0), (8.0, -7.0));
            ink.line((0.0, -7.0), (0.0, 8.0));
            ink.line((-4.0, 8.0), (4.0, 8.0));
        }
        Tool::PenStroke => {
            ink.poly(
                &[
                    (-9.0, 8.0),
                    (-4.0, 6.0),
                    (8.0, -6.0),
                    (5.0, -9.0),
                    (-7.0, 3.0),
                ],
                true,
            );
        }
        Tool::Locus => {
            ink.poly(&Pen::arc(0.0, 0.0, 8.0, 30.0, 320.0), false);
            ink.dot(7.0, -4.0, 2.3, RESULT);
        }
        Tool::CreateList => {
            ink.poly(
                &[(-5.0, -8.0), (-8.0, -6.0), (-8.0, 6.0), (-5.0, 8.0)],
                false,
            );
            ink.poly(&[(5.0, -8.0), (8.0, -6.0), (8.0, 6.0), (5.0, 8.0)], false);
            ink.dot(-2.0, 2.0, 1.8, POINT);
            ink.dot(2.0, -2.0, 1.8, RESULT);
        }
        Tool::InputBox => {
            ink.poly(
                &[(-10.0, -6.0), (10.0, -6.0), (10.0, 6.0), (-10.0, 6.0)],
                true,
            );
            ink.line((-5.0, -3.0), (-5.0, 3.0));
        }
        Tool::Button => {
            ink.poly(
                &[(-10.0, -6.0), (10.0, -6.0), (10.0, 6.0), (-10.0, 6.0)],
                true,
            );
            ink.line((-5.0, 0.0), (5.0, 0.0));
        }
        Tool::Checkbox => {
            ink.poly(&[(-8.0, -8.0), (8.0, -8.0), (8.0, 8.0), (-8.0, 8.0)], true);
            red.poly(&[(-4.0, 0.0), (-1.0, 3.0), (5.0, -4.0)], false);
        }
        Tool::Delete => {
            ink.fill_poly(
                &[(-9.0, 2.0), (1.0, -8.0), (9.0, 0.0), (-1.0, 10.0)],
                theme::WHITE,
            );
            ink.poly(&[(-9.0, 2.0), (1.0, -8.0), (9.0, 0.0), (-1.0, 10.0)], true);
            red.fill_poly(
                &[(-9.0, 2.0), (-4.0, -3.0), (4.0, 5.0), (-1.0, 10.0)],
                RESULT,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_picture() {
        for (mode, _) in geo_app_core::toolbar::TOOLS {
            let item = geo_app_core::toolbar::item(*mode, &Tools::default()).unwrap();
            let bytes = picture(item, 64).unwrap();
            let image = image::load_from_memory(&bytes).unwrap().into_rgb8();
            assert_eq!(image.dimensions(), (64, 64));
            let ink = image.pixels().filter(|p| p.0 != [255; 3]).count();
            assert!(ink > 8, "{mode}");
        }
    }
}
