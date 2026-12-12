//! `Tangent(point, curve)` for a point written `c(t)`: `AlgoTangentCurve`
//! takes the argument of the call as the curve parameter, so a point where
//! the curve crosses itself gets the tangent of the branch it names.

mod common;

use common::*;

/// `c(t) = (t^2 - 1, t^3 - t)` passes through the origin at `t = 1` (the
/// tangent `y = x`) and at `t = -1` (the tangent `y = -x`).
const NODE: &str = "c = Curve(t^2 - 1, t^3 - t, t, -2, 2)\nk = 1\nA = c(k)\nB = c(-1)\n\
                    s = Tangent(A, c)\nu = Tangent(B, c)\n";

fn unit((a, b, c): (f64, f64, f64)) -> (f64, f64, f64) {
    let n = a.hypot(b);
    (a / n, b / n, c / n)
}

fn assert_line(got: (f64, f64, f64), want: (f64, f64, f64), what: &str) {
    let (g, w) = (unit(got), unit(want));
    let same =
        |s: f64| (g.0 - s * w.0).abs() + (g.1 - s * w.1).abs() + (g.2 - s * w.2).abs() < 1e-12;
    assert!(
        same(1.0) || same(-1.0),
        "{what}: {got:?}, expected {want:?}"
    );
}

#[test]
fn the_argument_of_a_curve_call_picks_the_branch() {
    let c = build(NODE);
    assert_line(line(&c, "s"), (-2.0, 2.0, 0.0), "s at t = 1");
    assert_line(line(&c, "u"), (2.0, 2.0, 0.0), "u at t = -1");
}

#[test]
fn the_tangent_follows_the_argument() {
    let mut c = build(NODE);
    let k = c.id("k").unwrap();
    c.set_number(k, -1.0).unwrap();
    assert_line(line(&c, "s"), (2.0, 2.0, 0.0), "s at t = -1");
    c.set_number(k, 0.5).unwrap();
    // (x', y') = (1, -0.25) at (-0.75, -0.375)
    assert_line(
        line(&c, "s"),
        (0.25, 1.0, -0.75 * -0.25 - 1.0 * -0.375),
        "s at t = 0.5",
    );
}
