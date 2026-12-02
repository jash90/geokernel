//! A turtle: the path its playback has reached and the animal
//! (`DrawTurtle`).

use eframe::egui::{epaint::EllipseShape, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};
use geo_app_core::fill::FillImage;
use geo_kernel::kernel::turtle::drawing::{Pose, PEN_COLOR};
use geo_kernel::kernel::turtle::Turtle;

/// How far outside the area the animal may be and still reach into it.
const REACH: f32 = 16.0;

fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The path as far as the area shows it. Returns where the animal is.
pub(super) fn paint_path(
    painter: &Painter,
    rect: Rect,
    turtle: &Turtle,
    screen: impl Fn(f64, f64) -> (f64, f64),
    stroke: Stroke,
) -> Option<Pose> {
    // a line outside the area may still show its width
    let margin = f64::from(stroke.width);
    let bounds = [
        -margin,
        -margin,
        f64::from(rect.width()) + margin,
        f64::from(rect.height()) + margin,
    ];
    turtle.runs(screen, bounds, |run| {
        let points: Vec<Pos2> = run
            .iter()
            .map(|&(x, y)| rect.min + vec2(x as f32, y as f32))
            .collect();
        painter.add(Shape::line(points, stroke));
    })
}

pub(super) fn paint(
    painter: &Painter,
    rect: Rect,
    turtle: &Turtle,
    picture: Option<&FillImage>,
    screen: impl Fn(f64, f64) -> (f64, f64),
) {
    let pen = color(PEN_COLOR);
    let Some(pose) = paint_path(painter, rect, turtle, screen, Stroke::new(1.0, pen)) else {
        return;
    };
    let at = rect.min + vec2(pose.at.0 as f32, pose.at.1 as f32);
    if let Some(FillImage::Raster(asset)) = picture {
        let [width, height] = asset.size().map(|n| n as f32);
        if rect.expand(width.hypot(height)).contains(at) {
            // `at` of the reference is a pixel to the right, as for the animal
            let at = pose.place((0.0, 0.0));
            let at = rect.min + vec2(at.0 as f32, at.1 as f32);
            super::fill_image::paint_turned(painter, at, pose.angle, asset);
        }
        return;
    }
    if !rect.expand(REACH).contains(at) {
        return;
    }
    let place = |(x, y): (f64, f64)| pos2(rect.min.x + x as f32, rect.min.y + y as f32);
    for [from, to] in pose.legs() {
        painter.line_segment([place(from), place(to)], Stroke::new(2.0, pen));
    }
    for ellipse in pose.ellipses() {
        painter.add(EllipseShape {
            center: place(ellipse.center),
            radius: vec2(ellipse.radii.0 as f32, ellipse.radii.1 as f32),
            fill: color(ellipse.fill),
            stroke: if ellipse.outlined {
                Stroke::new(1.0, pen)
            } else {
                Stroke::NONE
            },
            angle: -pose.angle as f32,
        });
    }
}
