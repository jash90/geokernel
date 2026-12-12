//! The contours of function areas, shared by canvas drawing and picking.

use super::{function, Frame, Path, DRAW_DEADLINE};
use crate::{Construction, Id, Value};

/// The function or constant which supplies one side of the integral.
pub fn value(c: &Construction, id: Id, x: f64) -> f64 {
    match c.value(id) {
        Value::Number(value) => value,
        _ => c.function_value(id, x).unwrap_or(f64::NAN),
    }
}

/// The integral's closed outline in world coordinates. DrawIntegral and
/// DrawIntegralFunctions plot the first function forwards and the second
/// backwards. For a definite integral the second is the x-axis.
pub fn integral(c: &Construction, id: Id, frame: &Frame) -> Option<Path> {
    let ([a, b], f, g) = c.integral_area(id)?;
    let view = frame.visible(0.0);
    // DrawIntegral uses five world units; DrawIntegralFunctions converts
    // the same constant from pixels to world units.
    let pad = g.map_or(5.0, |_| 5.0 / frame.scale());
    let (a, b) = (a.max(view.xmin - pad), b.min(view.xmax + pad));
    if !frame.resolves() || a > b {
        return None;
    }
    let deadline = crate::expr::work_done().saturating_add(DRAW_DEADLINE);
    crate::expr::with_work_deadline(deadline, || {
        let mut outline = Vec::new();
        if g.is_none() {
            outline.push((a, 0.0));
        }
        if (b - a).abs() < 1e-8 {
            let top = value(c, f, a);
            let bottom = g.map_or(0.0, |g| value(c, g, a));
            if top.is_finite() && bottom.is_finite() {
                outline.extend([(a, top), (a, bottom)]);
            }
        } else {
            function::append_area_side(&mut |x| value(c, f, x), frame, a, b, &mut outline);
            if let Some(g) = g {
                function::append_area_side(&mut |x| value(c, g, x), frame, b, a, &mut outline);
            } else {
                outline.push((b, 0.0));
            }
        }
        let complete = crate::expr::work_done() < deadline;
        (complete && outline.len() >= 2).then_some(outline)
    })
}

/// DrawUpperLowerSum uses the heights kept by its parent algorithm.
pub fn sum(c: &Construction, id: Id, window: [f64; 2], mut visit: impl FnMut([(f64, f64); 4])) {
    let Some(sum) = c.sum_area(id) else {
        return;
    };
    let [a, b] = sum.bounds;
    if ![a, b].iter().all(|v| v.is_finite()) || a.max(b) < window[0] || a.min(b) > window[1] {
        return;
    }
    let n = sum.intervals();
    let step = (b - a) / n as f64;
    if !step.is_finite() {
        return;
    }
    let (first, last) = if step == 0.0 {
        (0, n.min(1))
    } else {
        let [left, right] = window.map(|x| (x - a) / step);
        (
            (left.min(right).floor() as usize).saturating_sub(1),
            (left.max(right).ceil() as usize).saturating_add(1).min(n),
        )
    };
    for i in first..last {
        let (left, right) = (sum.border(i), sum.border(i + 1));
        if right.max(left) < window[0] || left.min(right) > window[1] {
            continue;
        }
        let top = sum.heights[i];
        let far = sum.heights[i + usize::from(sum.trapezoids)];
        if top.is_finite() && far.is_finite() {
            visit([(left, 0.0), (left, top), (right, far), (right, 0.0)]);
        }
    }
}
