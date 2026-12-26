//! Which of two tangents is the first one, for a pair made without tangent
//! points. The numbers are those of the golden group `tangentpair`.

use geo_kernel::script::load;
use geo_kernel::Construction;

fn set(c: &mut Construction, label: &str, value: f64) {
    c.set_number(c.id(label).unwrap(), value).unwrap();
}

/// The images of `Q` in the first and in the second tangent.
fn assert_images(c: &Construction, first: (f64, f64), second: (f64, f64), what: &str) {
    for (label, (x, y)) in [("R", first), ("S", second)] {
        let (u, v) = c.point(c.id(label).unwrap()).unwrap();
        assert!((u - x).hypot(v - y) < 1e-3, "{what}: {label} = ({u}, {v})");
    }
}

/// `P` starts in the conic and jumps from the right of it to the left.
fn jump(conic: &str, right: f64, left: f64) -> Construction {
    let mut c = load(&format!(
        "a = -2\nO = (0, 0)\nc = {conic}\nP = (a + 2, 0.5)\n{{g, h}} = Tangent(P, c)\n\
         Q = (2, 1)\nR = Reflect(Q, g)\nS = Reflect(Q, h)\n"
    ))
    .unwrap();
    set(&mut c, "a", right);
    set(&mut c, "a", left);
    c
}

#[test]
fn a_conic_that_moves_with_the_point_keeps_the_order_of_its_tangents() {
    let c = jump("Circle(O, sqrt(2 - a) / 2)", 1.0, -5.0);
    assert_images(&c, (-1.801, -4.380), (1.480, 2.776), "circle");
    let c = jump("Ellipse((-0.5, 0), (0.5, 0), 1 - a / 10)", 1.0, -5.0);
    assert_images(&c, (-2.254, -4.469), (1.300, 3.100), "ellipse");
    // only the end of the arc moves
    let c = jump("CircularArc(O, (1, 0.1), (1, a / 50 - 0.2))", 0.0, -4.0);
    assert_images(&c, (-2.250, -3.523), (1.706, 2.085), "arc");
}

#[test]
fn the_tangents_of_a_fixed_circle_follow_the_nearest_points() {
    let c = jump("Circle(O, 1)", 0.0, -4.0);
    assert_images(&c, (1.715, 2.065), (-2.227, -3.525), "circle");
}

/// `P` leaves the circle in one step, and then only the circle moves. The
/// helper intersection takes the points that the old polar has in the moved
/// circle first, and these are nearer to the other two.
#[test]
fn a_circle_that_moves_alone_first_meets_the_old_polar() {
    let mut c = load(
        "O = (0, 0)\nc = Circle(O, 1)\nP = (0, 0.5)\n{g, h} = Tangent(P, c)\n\
         Q = (2, 1)\nR = Reflect(Q, g)\nS = Reflect(Q, h)\n",
    )
    .unwrap();
    for (label, x, y) in [("P", 2.0, 0.0), ("O", 0.0, 1.0)] {
        c.move_point(c.id(label).unwrap(), x, y).unwrap();
    }
    assert_images(&c, (2.000, -1.000), (1.040, 0.280), "circle");
}

#[test]
fn a_circle_that_moves_with_the_direction_keeps_the_order_of_its_tangents() {
    for (circle, first, second) in [
        ("Circle(O, 1 + a / 10)", (-1.12, -3.16), (0.32, -1.24)),
        ("Circle(O, 1)", (0.8, -0.6), (-1.6, -3.8)),
    ] {
        let mut c = load(&format!(
            "n = -1\na = 4\nO = (0, 0)\nc = {circle}\nl = Line(O, (a, 3 sqrt(n)))\n\
             {{g, h}} = Tangent(l, c)\nQ = (2, 1)\nR = Reflect(Q, g)\nS = Reflect(Q, h)\n"
        ))
        .unwrap();
        set(&mut c, "n", 1.0);
        set(&mut c, "a", -4.0);
        assert_images(&c, first, second, circle);
    }
}
