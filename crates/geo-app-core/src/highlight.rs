//! Geometry of the selection highlight, with no UI types.
//!
//! Kept apart from `draw.rs`: it is derived from a [`Value`] and the current
//! transform only.

use crate::interact::ViewTransform;
use geo_kernel::kernel::Value;

/// A highlight in screen coordinates (pixels, origin at the drawing area's
/// top-left corner).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Highlight {
    Point {
        x: f64,
        y: f64,
    },
    /// A straight piece of the plane: a segment, or a line or a ray clipped
    /// far outside the area.
    Stroke {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
}

/// The highlight for `value`, or `None` for kinds without one (undefined
/// objects, numbers, kinds this module does not know about, circles, which
/// the window draws again in the glow, and vectors, whose value has no start
/// point).
///
/// `width` and `height` are the drawing area size in pixels; a line and a ray
/// are extended past its edges. Line coefficients need not be normalised.
pub fn of_value(value: &Value, t: &ViewTransform, width: f64, height: f64) -> Option<Highlight> {
    let finite = |vs: &[f64]| vs.iter().all(|v| v.is_finite());
    let h = of_value_unchecked(value, t, width, height)?;
    // The painter takes f32: anything that overflows there is dropped.
    let ok = match h {
        Highlight::Point { x, y } => finite(&[x as f32 as f64, y as f32 as f64]),
        Highlight::Stroke { x1, y1, x2, y2 } => finite(&[
            x1 as f32 as f64,
            y1 as f32 as f64,
            x2 as f32 as f64,
            y2 as f32 as f64,
        ]),
    };
    ok.then_some(h)
}

fn of_value_unchecked(
    value: &Value,
    t: &ViewTransform,
    width: f64,
    height: f64,
) -> Option<Highlight> {
    let finite = |vs: &[f64]| vs.iter().all(|v| v.is_finite());
    match *value {
        Value::Point { x, y } if finite(&[x, y]) => {
            let (x, y) = t.world_to_screen(x, y);
            Some(Highlight::Point { x, y })
        }
        Value::Segment { x1, y1, x2, y2 } if finite(&[x1, y1, x2, y2]) => {
            let (x1, y1) = t.world_to_screen(x1, y1);
            let (x2, y2) = t.world_to_screen(x2, y2);
            Some(Highlight::Stroke { x1, y1, x2, y2 })
        }
        Value::Line { .. } => {
            let (a, b, c) = value.unit_line()?;
            // Foot of the perpendicular from the area centre, then walk
            // along the direction (b, -a) far enough to leave the area.
            let (mx, my) = t.screen_to_world(0.5 * width, 0.5 * height);
            let d = a * mx + b * my + c;
            let (fx, fy) = (mx - a * d, my - b * d);
            let reach = (width / t.xscale()).hypot(height / t.yscale()) + d.abs();
            let (x1, y1) = t.world_to_screen(fx - reach * b, fy + reach * a);
            let (x2, y2) = t.world_to_screen(fx + reach * b, fy - reach * a);
            Some(Highlight::Stroke { x1, y1, x2, y2 })
        }
        // From its start point along (b, -a), as far as the line goes.
        Value::Ray { x, y, a, b, .. } if finite(&[x, y, a, b]) => {
            let length = a.hypot(b);
            let (mx, my) = t.screen_to_world(0.5 * width, 0.5 * height);
            let reach = (width / t.xscale()).hypot(height / t.yscale()) + (x - mx).hypot(y - my);
            let (x1, y1) = t.world_to_screen(x, y);
            let (x2, y2) = t.world_to_screen(x + reach * (b / length), y - reach * (a / length));
            Some(Highlight::Stroke { x1, y1, x2, y2 })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Camera;

    fn t() -> ViewTransform {
        Camera {
            cx: 0.0,
            cy: 0.0,
            xscale: 10.0,
            yscale: 10.0,
        }
        .transform(200.0, 100.0)
    }

    #[test]
    fn point_maps_to_screen() {
        let h = of_value(&Value::Point { x: 1.0, y: 2.0 }, &t(), 200.0, 100.0);
        assert_eq!(h, Some(Highlight::Point { x: 110.0, y: 30.0 }));
    }

    #[test]
    fn line_stroke_lies_on_the_line_and_leaves_the_area() {
        // x = 2, with a deliberately unnormalised coefficient pair.
        let v = Value::Line {
            a: 4.0,
            b: 0.0,
            c: -8.0,
        };
        let Some(Highlight::Stroke { x1, y1, x2, y2 }) = of_value(&v, &t(), 200.0, 100.0) else {
            panic!("expected a stroke");
        };
        // World x = 2 is screen x = 120 for both ends.
        assert!((x1 - 120.0).abs() < 1e-9 && (x2 - 120.0).abs() < 1e-9);
        let (lo, hi) = (y1.min(y2), y1.max(y2));
        assert!(lo < 0.0 && hi > 100.0);
    }

    #[test]
    fn a_ray_stroke_starts_at_its_point_and_leaves_the_area() {
        // from (1, 2) to the right and up, with an unnormalised direction
        let v = Value::Ray {
            x: 1.0,
            y: 2.0,
            a: -3.0,
            b: 4.0,
            c: -5.0,
        };
        let Some(Highlight::Stroke { x1, y1, x2, y2 }) = of_value(&v, &t(), 200.0, 100.0) else {
            panic!("expected a stroke");
        };
        assert_eq!((x1, y1), (110.0, 30.0));
        assert!(x2 > 200.0 && y2 < 0.0, "({x2}, {y2})");
        assert!(((y2 - y1) / (x2 - x1) + 0.75).abs() < 1e-9);
        let point = Value::Ray {
            x: 1.0,
            y: 2.0,
            a: 0.0,
            b: 0.0,
            c: 0.0,
        };
        assert_eq!(of_value(&point, &t(), 200.0, 100.0), None);
    }

    #[test]
    fn large_diagonal_has_the_same_highlight_as_a_unit_scale_diagonal() {
        let highlight = |a, b, c| of_value(&Value::Line { a, b, c }, &t(), 200.0, 100.0);
        let diagonal = highlight(1.0, -1.0, 0.0);
        assert!(diagonal.is_some());
        assert_eq!(highlight(1.62e308, -1.62e308, 0.0), diagonal);
        assert_eq!(highlight(1.0, -1.0, f64::INFINITY), None);
    }

    #[test]
    fn line_far_from_the_centre_still_crosses_the_area() {
        let v = Value::Line {
            a: 0.0,
            b: 1.0,
            c: -400.0,
        }; // y = 400, off screen
        let Some(Highlight::Stroke { x1, x2, .. }) = of_value(&v, &t(), 200.0, 100.0) else {
            panic!("expected a stroke");
        };
        assert!(x1.min(x2) < 0.0 && x1.max(x2) > 200.0);
    }

    #[test]
    fn values_that_overflow_f32_are_skipped() {
        let t = t();
        let far_point = Value::Point { x: 1e300, y: 0.0 };
        assert_eq!(of_value(&far_point, &t, 200.0, 100.0), None);
        let far_segment = Value::Segment {
            x1: 0.0,
            y1: 0.0,
            x2: 0.0,
            y2: -1e300,
        };
        assert_eq!(of_value(&far_segment, &t, 200.0, 100.0), None);
        // A line whose offset is so large that its ends overflow.
        let far_line = Value::Line {
            a: 0.0,
            b: 1.0,
            c: -1e300,
        };
        assert_eq!(of_value(&far_line, &t, 200.0, 100.0), None);
    }

    #[test]
    fn nothing_for_undefined_numbers_and_bad_lines() {
        let t = t();
        assert_eq!(of_value(&Value::Undefined, &t, 200.0, 100.0), None);
        assert_eq!(of_value(&Value::Number(1.0), &t, 200.0, 100.0), None);
        assert_eq!(
            of_value(
                &Value::Line {
                    a: 0.0,
                    b: 0.0,
                    c: 1.0
                },
                &t,
                200.0,
                100.0
            ),
            None
        );
        assert_eq!(
            of_value(
                &Value::Point {
                    x: f64::NAN,
                    y: 0.0
                },
                &t,
                200.0,
                100.0
            ),
            None
        );
    }
}
