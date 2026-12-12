// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoCurvatureCurve.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoCurvatureVectorCurve.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoOsculatingCircle.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoCurveCartesian.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/kernelND/GeoConicND.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use crate::algo::{
    calculus,
    curve::{slope, Cartesian},
    path::{PathDef, PathState},
};
use crate::expr::derivative::FunctionDerivative;
use crate::expr::{
    curve_call_argument, function_entry, function_object_entry, sample_entry, Entry,
};
use crate::tol::MIN_PRECISION;
use crate::{Construction, Def, Id, Kind, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurvatureKind {
    Scalar,
    Vector,
    Circle,
}

impl CurvatureKind {
    pub(super) fn kind(self) -> Kind {
        match self {
            Self::Scalar => Kind::Number,
            Self::Vector => Kind::Vector,
            Self::Circle => Kind::Circle,
        }
    }
}

pub(super) fn compute(
    c: &Construction,
    point: Id,
    source: Id,
    output: CurvatureKind,
) -> Option<Value> {
    let (px, py) = c.point(point)?;
    if output == CurvatureKind::Scalar && c.kind(source) == Kind::Function {
        if c.value(source) != Value::Function {
            return None;
        }
        let entry = function_object_entry(c, source)?;
        let first = derivative_at(c, entry, 1, px)?;
        let speed = (1.0 + first * first).sqrt();
        let curvature = derivative_at(c, entry, 2, px)? / (speed * speed * speed);
        return curvature.is_finite().then_some(Value::Number(curvature));
    }
    let (curvature, vector) = match c.kind(source) {
        Kind::Function => {
            let f = FunctionDerivative::new(c, source)?;
            let on_path = (f.value(px) - py).abs() < MIN_PRECISION;
            if output == CurvatureKind::Circle && !on_path {
                return None;
            }
            let first = f.slope(px);
            let second = slope(|x| f.slope(x), px);
            let s2 = 1.0 + first * first;
            (
                second / s2.powf(1.5),
                (-first * second / (s2 * s2), second / (s2 * s2)),
            )
        }
        Kind::Curve => {
            let curve = Cartesian::new(c, source)?;
            let on_path = match c.def(point) {
                Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. })
                    if path == source =>
                {
                    c.path_state(point).map(|state| state.parameter())
                }
                _ => None,
            }
            .filter(|&t| {
                let (x, y) = curve.value(t);
                let (dx, dy) = (x - px, y - py);
                dx * dx + dy * dy < MIN_PRECISION * MIN_PRECISION
            });
            let t = curve_call_argument(c, point, source)
                .or(on_path)
                .unwrap_or_else(|| curve.closest((px, py)));
            let (x, y) = curve.value(t);
            if output == CurvatureKind::Circle && (px - x).hypot(py - y) >= MIN_PRECISION {
                return None;
            }
            let derivatives = if output == CurvatureKind::Scalar {
                calculus::parametric_derivative_coordinates(c, source).and_then(|[x, y]| {
                    Some((
                        (derivative_at(c, &x, 1, t)?, derivative_at(c, &y, 1, t)?),
                        (derivative_at(c, &x, 2, t)?, derivative_at(c, &y, 2, t)?),
                    ))
                })
            } else {
                None
            };
            let ((dx, dy), (ddx, ddy)) =
                derivatives.unwrap_or_else(|| (curve.first(t), curve.second(t)));
            let s2 = dx * dx + dy * dy;
            let speed = s2.sqrt();
            let cross = dx * ddy - ddx * dy;
            (
                cross / (speed * speed * speed),
                (-dy * cross / (s2 * s2), dx * cross / (s2 * s2)),
            )
        }
        _ => {
            let conic = c
                .conic(source)
                .or_else(|| c.arc(source).map(|arc| arc.conic))?;
            if output == CurvatureKind::Circle && !conic.on_full_conic((px, py), MIN_PRECISION) {
                return None;
            }
            let state = PathState::saved(c, source, px, py, None);
            let (x, y, z) = state.coords();
            let (x, y) = (x / z, y / z);
            let [a, b, _, d, e, f] = conic.matrix;
            let (fx, fy) = (a * x + d * y + e, b * y + d * x + f);
            let k =
                (-fy * fy * a + 2.0 * fx * fy * d - fx * fx * b) / (fx * fx + fy * fy).powf(1.5);
            let norm = fx.hypot(fy);
            (k.abs(), (fx * k / norm, fy * k / norm))
        }
    };
    let (vx, vy) = vector;
    match output {
        CurvatureKind::Scalar => curvature.is_finite().then_some(Value::Number(curvature)),
        CurvatureKind::Vector => {
            (vx.is_finite() && vy.is_finite()).then_some(Value::Vector { x: vx, y: vy })
        }
        CurvatureKind::Circle => {
            let r = vx.hypot(vy).recip();
            let radius_squared = r * r;
            let (cx, cy) = (px + radius_squared * vx, py + radius_squared * vy);
            (r.is_finite() && cx.is_finite() && cy.is_finite()).then_some(Value::Circle {
                cx,
                cy,
                r,
            })
        }
    }
}

fn derivative_at(c: &Construction, entry: &Entry, order: u32, at: f64) -> Option<f64> {
    let tree = calculus::derivative_tree(c, entry, order, false)?;
    Some(sample_entry(c, &function_entry(c, tree), at))
}

#[cfg(test)]
mod tests {
    use crate::script::load;

    #[test]
    fn scalar_curvature_preserves_the_reference_digits() {
        let mut c = load("f(x) = x^3 - 2x\nP = (0.75, 4)\nk = Curvature(P, f)").unwrap();
        let p = c.id("P").unwrap();
        let k = c.id("k").unwrap();
        // Recorded in kernelmathprecision/function. Polynomial inputs
        // avoid dependence on the platform's trigonometric functions.
        for (x, expected) in [
            (0.75, "3.913028237353573"),
            (-0.5, "-0.7313502995759114"),
            (1.25, "0.3180849059767807"),
        ] {
            c.move_point(p, x, 4.0).unwrap();
            assert_eq!(c.number(k).unwrap().to_string(), expected);
        }
    }

    #[test]
    fn scalar_curve_curvature_uses_the_parameter_at_a_crossing() {
        let mut c = load(
            "c = Curve(t^2, (t^2 - 1) (t^2 - t + 2), t, -2, 2)\n\
             n = -1\nP = c(n)\nk = Curvature(P, c)",
        )
        .unwrap();
        let n = c.id("n").unwrap();
        let k = c.id("k").unwrap();
        // The two branches share the point (1, 0) in curvatureprecision/curve.
        for (t, expected) in [
            (-1.0, "-0.04280040441817641"),
            (1.0, "0.08944271909999157"),
            (0.75, "0.05548483636963521"),
        ] {
            c.set_number(n, t).unwrap();
            assert_eq!(c.number(k).unwrap().to_string(), expected);
        }
    }
}
