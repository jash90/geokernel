//! Functions that calculus commands made (`Def::Calculus`), used wherever
//! a function works: applied in numbers, points, function bodies, lists and
//! curves; searched for roots and extrema; integrated, measured and
//! differentiated again; copied out of a list; transformed; printed.
//!
//! The values are GeoGebra's, recorded in the golden group
//! `appliedcalculus`. What these tests add is every record kind, the
//! bounds on trees that grow after a dependent was parsed, the updates
//! through the kernel's API, and the allocations of a drag.

mod common;

use common::{number_of, point_of};
use geo_kernel::script::{exec, load};
use geo_kernel::{Construction, Def, Id, Value};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

const SAMPLES: [f64; 11] = [-8.0, -4.0, -2.0, -1.0, -0.5, 0.0, 0.5, 1.0, 2.0, 4.0, 8.0];

fn id(c: &Construction, label: &str) -> Id {
    c.id(label).unwrap_or_else(|| panic!("no object `{label}`"))
}

fn text(c: &Construction, label: &str) -> String {
    c.text(id(c, label)).unwrap_or("?").to_owned()
}

fn num(c: &Construction, label: &str) -> f64 {
    number_of(&c.value(id(c, label)))
        .unwrap_or_else(|| panic!("`{label}` is {:?}", c.value(id(c, label))))
}

fn pt(c: &Construction, label: &str) -> (f64, f64) {
    point_of(&c.value(id(c, label)))
        .unwrap_or_else(|| panic!("`{label}` is {:?}", c.value(id(c, label))))
}

fn at(c: &Construction, label: &str, x: f64) -> f64 {
    c.function_value(id(c, label), x).unwrap_or(f64::NAN)
}

/// The samples of a function, for a comparison with GeoGebra's.
fn samples(c: &Construction, label: &str) -> Vec<f64> {
    SAMPLES.iter().map(|&x| at(c, label, x)).collect()
}

/// GeoGebra's comparison rule of the golden data: two numbers agree
/// within `1e-9` relative, a value that is not finite only with one that
/// is not finite either.
fn close(actual: f64, expected: f64) {
    let agrees = if expected.is_finite() {
        actual.is_finite() && (actual - expected).abs() <= 1e-9 * expected.abs().max(1.0)
    } else {
        !actual.is_finite()
    };
    assert!(agrees, "{actual} != {expected}");
}

fn close_samples(actual: Vec<f64>, expected: &[f64]) {
    assert_eq!(actual.len(), expected.len());
    for (a, e) in actual.iter().zip(expected) {
        close(*a, *e);
    }
}

fn undefined(c: &Construction, label: &str) {
    assert!(
        !c.value(id(c, label)).is_defined(),
        "`{label}` is {:?}",
        c.value(id(c, label))
    );
}

fn defined_function(c: &Construction, label: &str) {
    assert_eq!(c.value(id(c, label)), Value::Function, "`{label}`");
}

#[test]
fn curvature_uses_the_parameter_and_reference_arithmetic() {
    let mut c = load(
        "c = Curve(t^2, (t^2 - 1) (t^2 - t + 2), t, -2, 2)\n\
         n = -1\nP = c(n)\nk = Curvature(P, c)",
    )
    .unwrap();
    // Both -1 and 1 map to (1, 0), with different curvature.
    // Values from curvatureprecision-curve-001.
    let n = id(&c, "n");
    for (parameter, expected) in [
        (-1.0, -0.04280040441817641),
        (1.0, 0.08944271909999157),
        (0.75, 0.05548483636963521),
    ] {
        c.set_number(n, parameter).unwrap();
        assert_eq!(num(&c, "k"), expected);
    }
}

// ------------------------------------------------------------- applying it

/// `g = Derivative(f)` of a polynomial in every place a function is
/// applied (`appliedcalculus-apply-001`, `-apply-002`).
#[test]
fn a_derivative_is_applied_like_a_typed_function() {
    let c = load(
        "f(x) = x^3 - 3x\ng = Derivative(f)\nq = g(3)\nr = g(1 + 2)\nP = (2, g(2))\n\
                 h(x) = g(x) + 1\nk(x) = g(x + 1)\nl = {g(1), g(2), g(3)}\n\
                 m = Sequence(g(j), j, 1, 5)\ns = Sum(g(j), j, 1, 5)\n\
                 n = Product(g(j), j, 1, 3)\np = Zip(g(j), j, {1, 2, 3})\n\
                 u = Sort({g(3), g(1), g(2)})\nv = Max({g(1), g(2)})\n\
                 c = Curve(t, g(t), t, 0, 4)\nO = (0, 0)\ncir = Circle(O, g(1))\n\
                 A = (0, 0)\nB = (1, g(1))\nw = Vector(A, B)",
    )
    .unwrap();
    assert!(matches!(c.def(id(&c, "g")), Def::Calculus(_)));
    close(num(&c, "q"), 24.0);
    close(num(&c, "r"), 24.0);
    assert_eq!(pt(&c, "P"), (2.0, 9.0));
    close(at(&c, "h", 0.5), -1.25);
    close(at(&c, "k", 0.5), 3.75);
    assert_eq!(c.elements(id(&c, "l")).unwrap().len(), 3);
    assert_eq!(c.elements(id(&c, "m")).unwrap().len(), 5);
    close(num(&c, "s"), 150.0);
    close(num(&c, "n"), 0.0);
    close(num(&c, "v"), 9.0);
    assert!(c.value(id(&c, "p")).is_defined());
    assert!(matches!(
        c.value(id(&c, "c")),
        Value::Curve {
            start: 0.0,
            end: 4.0
        }
    ));
    // `g(1)` is 0: the circle of radius 0
    assert!(matches!(c.value(id(&c, "cir")), Value::Circle { r, .. } if r == 0.0));
    assert!(matches!(
        c.value(id(&c, "w")),
        Value::Vector { x: 1.0, y: 0.0 }
    ));
}

/// Every `CalculusDef` that makes a function, applied in a number, in a
/// point, in a function body, in a list and in a sequence; the samples
/// are GeoGebra's (`appliedcalculus-apply-003`, `-004`, `-005`).
#[test]
fn every_record_kind_is_applied() {
    let cases: [(&str, f64, f64); 8] = [
        // `2x sin(x) + x² cos(x)`
        (
            "f(x) = x^2 sin(x)\ng = NDerivative(f)",
            3.0,
            -8.063_212_421_044_806,
        ),
        // the antiderivative of `6x² - 6`, zero at 0
        ("f(x) = 6x^2 - 6\ng = Integral(f)", 3.0, 36.0),
        // `1 - cos(2x)`: the rules, with no constant
        (
            "f(x) = sin(2x)\ng = NIntegral(f)",
            1.0,
            0.208_073_418_274_571,
        ),
        // `2 - cos(x)` on `[a, c]`, through `(a, b)`
        (
            "f(x) = sin(x)\na = 0\nb = 1\nc = 4\ng = NIntegral(f, a, b, c)",
            2.0,
            2.416_146_836_547_142_6,
        ),
        ("g = Polynomial({(0, 1), (1, 3), (2, 7)})", 3.0, 13.0),
        ("g = Function({0, 4, 1, 2, 3, 4, 5})", 2.0, 3.0),
        ("g = Function()", 3.0, f64::NAN),
        ("f(x) = x^2\nd = Derivative(f)\ng = Derivative(d)", 3.0, 2.0),
    ];
    for (src, x, expected) in cases {
        let src = format!(
            "{src}\nx0 = {x}\nq = g(x0)\nP = (x0, g(x0))\nh(x) = g(x) + 1\n\
             l = {{g(x0)}}\nm = Sequence(g(k), k, 0, 2)"
        );
        let c = load(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let actual = at(&c, "g", x);
        if expected.is_nan() {
            // the empty data function has no value anywhere, and is defined
            assert!(actual.is_nan(), "{src}: {actual}");
            defined_function(&c, "g");
            defined_function(&c, "h");
            undefined(&c, "q");
            undefined(&c, "P");
            assert_eq!(c.elements(id(&c, "l")).unwrap().len(), 1);
            assert_eq!(c.elements(id(&c, "m")).unwrap().len(), 3);
            continue;
        }
        close(actual, expected);
        close(num(&c, "q"), expected);
        close(pt(&c, "P").0, x);
        close(pt(&c, "P").1, expected);
        close(at(&c, "h", x), expected + 1.0);
        assert_eq!(c.elements(id(&c, "l")).unwrap().len(), 1);
        assert_eq!(c.elements(id(&c, "m")).unwrap().len(), 3);
    }
}

/// `SolveODE` needs the CAS: the reference without one leaves both
/// symbolic forms undefined, also for a polynomial slope
/// (`odesymbolic-nocas-001`).
#[cfg(not(feature = "giac"))]
#[test]
fn symbolic_ode_is_undefined_without_the_cas() {
    let c = load("f(x) = 2x\nP = (1, 1)\ng = SolveODE(f)\nh = SolveODE(f, P)").unwrap();
    undefined(&c, "g");
    undefined(&c, "h");
}

/// The freehand function and the empty data function as GeoGebra records
/// them (`appliedcalculus-apply-005`, `-apply-006`, `-texts-005`,
/// `-texts-006`).
#[test]
fn the_sampled_records_are_defined_where_geogebra_defines_them() {
    let c = load(
        "g = Function({0, 4, 1, 2, 3, 4, 5})\nq = g(2)\nh(x) = g(x) + 1\n\
                 k(x) = g(x + 1)\nP = (3, g(3))\nl = Sequence(g(j), j, 1, 5)\n\
                 c = Curve(t, g(t), t, 0, 4)\nt = Text(g)\nu = FormulaText(g)\n\
                 v = LaTeX(g)\no = Coefficients(g)",
    )
    .unwrap();
    close(num(&c, "q"), 3.0);
    close(at(&c, "k", 2.0), 4.0);
    close(at(&c, "k", 3.0), 5.0);
    assert_eq!(pt(&c, "P"), (3.0, 4.0));
    // undefined outside `[0, 4]`
    close_samples(
        samples(&c, "h"),
        &[
            f64::NAN,
            f64::NAN,
            f64::NAN,
            f64::NAN,
            f64::NAN,
            2.0,
            2.5,
            3.0,
            4.0,
            6.0,
            f64::NAN,
        ],
    );
    close_samples(
        samples(&c, "k"),
        &[
            f64::NAN,
            f64::NAN,
            f64::NAN,
            1.0,
            1.5,
            2.0,
            2.5,
            3.0,
            4.0,
            f64::NAN,
            f64::NAN,
        ],
    );
    assert_eq!(c.elements(id(&c, "l")).unwrap().len(), 5);
    assert_eq!(text(&c, "t"), "freehand(x)");
    assert_eq!(text(&c, "u"), "freehand(x)");
    assert_eq!(text(&c, "v"), "freehand(x)");
    assert_eq!(c.elements(id(&c, "o")).unwrap().len(), 0);

    let c = load(
        "g = Function()\nq = g(3)\nh(x) = g(x) + 1\nP = (1, g(1))\nb = IsDefined(g)\n\
                 l = {g, g}\nr = Integral(g, 0, 1)\nt = Text(g)\nu = FormulaText(g)\n\
                 v = LaTeX(g)\no = Coefficients(g)",
    )
    .unwrap();
    undefined(&c, "q");
    defined_function(&c, "g");
    defined_function(&c, "h");
    assert!(at(&c, "h", 1.0).is_nan());
    undefined(&c, "P");
    assert_eq!(c.value(id(&c, "b")), Value::Bool(true));
    assert_eq!(c.elements(id(&c, "l")).unwrap().len(), 2);
    undefined(&c, "r");
    assert_eq!(text(&c, "t"), "DataFunction[x]");
    assert_eq!(text(&c, "u"), r"DataFunction\left[x \right]");
    assert_eq!(text(&c, "v"), r"DataFunction\left[x \right]");
    assert_eq!(c.elements(id(&c, "o")).unwrap().len(), 0);
}

/// A function that reads a function a command made, and a calculus command
/// of such a function (`appliedcalculus-apply-007`, `-chain-001` to
/// `-006`).
#[test]
fn calculus_of_a_calculus_function() {
    let c = load(
        "f(x) = x^3 - 3x\ng = Derivative(f)\nh(x) = g(x) g(x)\nk(x) = g(g(x))\n\
                  n = Product(g(j), j, 1, 3)\np = Zip(g(j), j, {1, 2, 3})\n\
                  u = Sort({g(3), g(1), g(2)})\nv = Max({g(1), g(2)})",
    )
    .unwrap();
    close_samples(
        samples(&c, "h"),
        &[
            35_721.0, 2_025.0, 81.0, 0.0, 5.0625, 9.0, 5.0625, 0.0, 81.0, 2_025.0, 35_721.0,
        ],
    );
    close_samples(
        samples(&c, "k"),
        &[
            107_160.0, 6_072.0, 240.0, -3.0, 12.1875, 24.0, 12.1875, -3.0, 240.0, 6_072.0,
            107_160.0,
        ],
    );
    close(num(&c, "n"), 0.0);
    close(num(&c, "v"), 9.0);

    let c = load(
        "f(x) = x^5 - x\ng = Derivative(f)\nh = Derivative(g)\nk = Derivative(h)\n\
                  q = k(2)\nw(x) = k(x) + h(x)\nr = Integral(k, 0, 1)\nl = Roots(k)",
    )
    .unwrap();
    close(num(&c, "q"), 240.0);
    close_samples(
        samples(&c, "w"),
        &[
            -6_400.0, -320.0, 80.0, 40.0, 12.5, 0.0, 17.5, 80.0, 400.0, 2_240.0, 14_080.0,
        ],
    );
    close(num(&c, "r"), 20.0);
    undefined(&c, "l");

    let c = load(
        "f(x) = x^2 sin(x)\ng = NDerivative(f)\nh = NDerivative(g)\nq = h(2)\n\
                  w(x) = h(x) + 1\nR = Root(h, 1, 3)",
    )
    .unwrap();
    close(num(&c, "q"), -5.147_769_546_028_503);
    close(at(&c, "w", 2.0), -4.147_769_546_028_503);
    close(pt(&c, "R").0, 1.519_855_298_431_13);

    let c = load(
        "f(x) = x^4 - 2x^2\ng = Derivative(f)\nh = Integral(g)\nk = Derivative(h)\n\
                  q = h(2)\nr = k(2)\nw(x) = h(x) - f(x)\nv(x) = k(x) - g(x)",
    )
    .unwrap();
    close(num(&c, "q"), 8.0);
    close(num(&c, "r"), 24.0);
    close(at(&c, "w", 3.0), 0.0);
    close(at(&c, "v", 3.0), 0.0);

    // a derivative of order 2000 of a polynomial is the zero function
    let c = load(
        "n = 2000\nf(x) = x^3\ng = Derivative(f, n)\nq = g(2)\nh(x) = g(x) + 1\n\
                  m = NDerivative(f, 12)\nr = m(2)\nk = NDerivative(x^3 sin(x), 6)\ns = k(2)",
    )
    .unwrap();
    close(num(&c, "q"), 0.0);
    close(at(&c, "h", -5.0), 1.0);
    close(num(&c, "r"), 0.0);
    close(num(&c, "s"), 176.374_205_568_280_1);
}

/// Without the CAS GeoGebra leaves the symbolic derivative of a
/// non-polynomial undefined, and so is everything that reads it
/// (`appliedcalculus-nocas-001` to `-004`).
#[test]
fn a_derivative_that_needs_the_cas_leaves_its_dependents_undefined() {
    let c = load(
        "f(x) = sin(x)\ng = Derivative(f)\nq = g(3)\nh(x) = g(x) + 1\nR = Root(g, 0, 4)\n\
                  P = (1, g(1))\nint = Integral(g, 0, 3)\nb = IsDefined(g)\n\
                  l = Sequence(g(j), j, 1, 3)\nk = Dilate(g, 2)\nm = Function(g, 0, 3)\n\
                  p = Coefficients(g)\nt = Text(g)\nu = FormulaText(g)\nl2 = {g, g}\n\
                  o = Element(l2, 1)\niv = Invert(g)\nd = NDerivative(g)",
    )
    .unwrap();
    for label in [
        "g", "q", "h", "R", "P", "int", "k", "p", "t", "o", "iv", "d",
    ] {
        undefined(&c, label);
    }
    // the formula of an undefined function is the undefined text
    assert_eq!(text(&c, "u"), "?");
    assert_eq!(c.value(id(&c, "b")), Value::Bool(false));
    let list = c.elements(id(&c, "l")).unwrap();
    assert_eq!(list.len(), 3);
    // a function whose input is undefined is undefined; the restriction of
    // GeoGebra keeps its domain and shows no value
    defined_function(&c, "m");
    assert!(at(&c, "m", 1.0).is_nan());

    // the derivative of a conditional function needs the CAS, its
    // `NDerivative` picks a branch
    let c = load(
        "f(x) = If(x < 1, x^2, 2x)\ng = Derivative(f)\nq = g(3)\nh(x) = g(x) + 1\n\
                  R = Root(g, -1, 1)\nd = NDerivative(f)\nw = d(3)\nk(x) = d(x) + 1\n\
                  U = Root(d, -1, 1)\nt = Tangent(1, d)",
    )
    .unwrap();
    for label in ["g", "q", "h", "R"] {
        undefined(&c, label);
    }
    close(num(&c, "w"), 2.0);
    close(at(&c, "k", 0.5), 2.0);
    assert_eq!(pt(&c, "U"), (0.0, 0.0));
    // the slope of the derivative tree at 1 is 0: its else branch
    assert!(matches!(c.value(id(&c, "t")), Value::Line { a, b: 1.0, c: -2.0 } if a == 0.0));

    // the derivative of a rule tree needs the CAS; its `NDerivative` is
    // defined (`appliedcalculus-nocas-003`)
    let c = load(
        "f(x) = x^2 sin(x)\ng = NDerivative(f)\nh = Derivative(g)\nq = h(3)\n\
                  k(x) = h(x) + 1\nR = Root(h, 1, 3)\nw = NDerivative(g)\nv = w(3)",
    )
    .unwrap();
    undefined(&c, "h");
    undefined(&c, "q");
    undefined(&c, "k");
    undefined(&c, "R");
    close(num(&c, "v"), -12.867_750_015_624_416);
}

// -------------------------------------------------- roots, integrals, measures

/// Roots, tangents, intersections, measures and the integral commands read
/// the record of a derivative (`appliedcalculus-roots-001`).
#[test]
fn roots_tangents_and_measures_read_the_record() {
    let c = load(
        "f(x) = x^3 - 3x\ng = Derivative(f)\nR = Root(g, -2, 0)\nl = Roots(g)\n\
                  ext = Extremum(g)\nt = Tangent(1, g)\nA = (1, 2)\nu = Tangent(A, g)\n\
                  Q = Intersect(g, xAxis)\nN = Min(g, -2, 0)\nX = Max(g, 0, 2)\n\
                  B = (1, 1)\nC = ClosestPoint(g, B)\nd = Distance(B, g)\nw = TurningPoint(g)\n\
                  n = Degree(g)\no = Coefficients(g)\ncv = Curvature((1, 0), g)\n\
                  int = Integral(g, 0, 3)\nj = IntegralBetween(g, 0, 3)\nk = NIntegral(g, 0, 3)\n\
                  tra = TrapezoidalSum(g, 0, 3, 4)\nleft = LeftSum(g, 0, 3, 4)\n\
                  rect = RectangleSum(g, 0, 3, 4, 0.5)\nup = UpperSum(g, 0, 3, 4)\n\
                  low = LowerSum(g, 0, 3, 4)\nlen = Length(g, 0, 3)\ndg = Derivative(g)\n\
                  nd = NDerivative(g)\np = Integral(g)\nq = NIntegral(g)\niv = Invert(g)\n\
                  as = Asymptote(g)\nP = Point(g)\nA1 = (1, 0)\n\
                  osc = OsculatingCircle(A1, g)",
    )
    .unwrap();
    assert_eq!(pt(&c, "R"), (-1.0, 0.0));
    assert!(c.id("l").is_none());
    assert_eq!(pt(&c, "l_{1}"), (-1.0, 0.0));
    assert_eq!(pt(&c, "l_{2}"), (1.0, 0.0));
    assert_eq!(pt(&c, "ext"), (0.0, -3.0));
    // y = 6x - 6 through (1, 3)
    assert_eq!(
        c.value(id(&c, "t")),
        Value::Line {
            a: -6.0,
            b: 1.0,
            c: 6.0
        }
    );
    assert_eq!(c.value(id(&c, "u")), c.value(id(&c, "t")));
    assert_eq!(pt(&c, "Q_{1}"), (-1.0, 0.0));
    assert_eq!(pt(&c, "Q_{2}"), (1.0, 0.0));
    close(pt(&c, "N").0, -2.035_767_130_236_259e-8);
    close(pt(&c, "N").1, -2.999_999_999_999_998_7);
    close(pt(&c, "X").0, 1.999_999_941_644_591_5);
    close(pt(&c, "X").1, 8.999_999_299_735_109);
    close(pt(&c, "C").0, 1.151_530_609_310_269_7);
    close(pt(&c, "C").1, 0.978_068_232_535_443_3);
    close(num(&c, "d"), 0.153_109_529_363_985_03);
    undefined(&c, "w");
    close(num(&c, "n"), 2.0);
    let coefficients = c.elements(id(&c, "o")).unwrap();
    assert_eq!(coefficients.len(), 3);
    close(num(&c, "int"), 18.0);
    close(num(&c, "j"), 18.0);
    close(num(&c, "k"), 18.0);
    close(num(&c, "tra"), 18.843_75);
    close(num(&c, "left"), 8.718_75);
    close(num(&c, "rect"), 17.578_125);
    close(num(&c, "up"), 28.968_747_415_955_62);
    close(num(&c, "low"), 8.718_75);
    close(num(&c, "len"), 27.340_325_370_423_542);
    close(num(&c, "cv"), 0.026_659_295_238_706_596);
    // the second derivative is the line 6x, its integral `x³ - 3x`, and
    // the inverse of the parabola's right branch `sqrt((x + 3) / 3)`
    close(at(&c, "dg", 0.5), 3.0);
    close(at(&c, "nd", 0.5), 3.0);
    close(at(&c, "p", 2.0), 2.0);
    close(at(&c, "q", 2.0), 2.0);
    close(at(&c, "iv", 0.5), 1.080_123_449_734_643_5);
    close(at(&c, "iv", 2.0), 1.290_994_448_735_805_6);
    assert!(at(&c, "iv", -8.0).is_nan());
    assert_eq!(c.elements(id(&c, "as")).unwrap().len(), 0);
    let (x, y) = pt(&c, "P");
    close(y, 3.0 * x * x - 3.0);
    assert!(matches!(
        c.value(id(&c, "osc")),
        Value::Circle { .. } | Value::Conic { .. }
    ));

    let c = load(
        "f(x) = x^3 - 3x\ng = Derivative(f)\nw(x) = x\nP = Intersect(g, w)\n\
                  Q = Intersect(g, y = x)\nk = OsculatingCircle((1, 0), g)\n\
                  v = Curvature((1, 0), g)",
    )
    .unwrap();
    close(pt(&c, "P_{1}").0, -0.847_127_088_940_816_9);
    close(pt(&c, "P_{2}").0, 1.180_460_421_916_243_3);
    close(num(&c, "v"), 0.026_659_295_238_706_596);
}

/// The same for a rule tree, a polynomial through points and an
/// antiderivative (`appliedcalculus-roots-002` to `-005`).
#[test]
fn the_numeric_commands_read_every_kind_of_record() {
    let c = load(
        "f(x) = x^2 sin(x)\ng = NDerivative(f)\nR = Root(g, -2, 0)\nl = Roots(g)\n\
                  t = Tangent(1, g)\nA = (1, 2)\nu = Tangent(A, g)\nQ = Intersect(g, xAxis)\n\
                  B = (1, 1)\nC = ClosestPoint(g, B)\nd = Distance(B, g)\nn = Degree(g)\n\
                  o = Coefficients(g)\ncv = Curvature((1, 0), g)\nint = Integral(g, 0, 3)\n\
                  j = IntegralBetween(g, 0, 3)\nk = NIntegral(g, 0, 3)\n\
                  tra = TrapezoidalSum(g, 0, 3, 4)\nleft = LeftSum(g, 0, 3, 4)\n\
                  rect = RectangleSum(g, 0, 3, 4, 0.5)\nlen = Length(g, 0, 3)\n\
                  nd = NDerivative(g)\nq = NIntegral(g)\nw = TurningPoint(g)\nas = Asymptote(g)",
    )
    .unwrap();
    assert_eq!(pt(&c, "R"), (0.0, 0.0));
    for (k, x) in [
        (1, -2.288_929_728_109_290_6),
        (2, 2.288_929_728_109_290_6),
        (3, 5.086_985_292_390_935),
        (4, 8.096_163_563_804_835),
        (5, 11.172_705_883_358_462),
    ] {
        close(pt(&c, &format!("l_{{{k}}}")).0, x);
    }
    assert_eq!(
        c.value(id(&c, "t")),
        Value::Line {
            a: -3.002_680_208_280_456,
            b: 1.0,
            c: 0.779_435_932_796_523
        }
    );
    assert_eq!(c.value(id(&c, "u")), c.value(id(&c, "t")));
    assert_eq!(pt(&c, "Q"), (0.0, 0.0));
    close(pt(&c, "C").0, 0.647_854_663_217_849);
    close(pt(&c, "C").1, 1.116_603_967_207_188_4);
    close(num(&c, "d"), 0.370_948_545_469_408_2);
    close(num(&c, "int"), 1.270_080_072_558_528_6);
    close(num(&c, "j"), 1.270_080_072_558_528_6);
    close(num(&c, "k"), 1.270_080_072_558_528_6);
    close(num(&c, "tra"), 0.656_453_252_085_297);
    close(num(&c, "left"), 3.680_157_909_977_099_4);
    close(num(&c, "rect"), 1.580_831_055_521_086_3);
    close(num(&c, "len"), 15.011_121_289_346_896);
    close(at(&c, "nd", 0.5), 2.594_159_816_338_100_6);
    // the rule integrator cannot integrate the tree: defined, no value
    defined_function(&c, "q");
    assert!(at(&c, "q", 1.0).is_nan());
    undefined(&c, "w");
    undefined(&c, "n");
    undefined(&c, "o");
    undefined(&c, "as");

    let c = load(
        "A = (0, 1)\nB = (1, 3)\nC = (2, 7)\ng = Polynomial({A, B, C})\n\
                  R = Root(g, -2, 0)\nl = Roots(g)\next = Extremum(g)\nt = Tangent(1, g)\n\
                  Q = Intersect(g, xAxis)\nN = Min(g, -2, 0)\nX = Max(g, 0, 2)\n\
                  B1 = (1, 1)\nC1 = ClosestPoint(g, B1)\nd = Distance(B1, g)\nn = Degree(g)\n\
                  o = Coefficients(g)\nint = Integral(g, 0, 3)\nup = UpperSum(g, 0, 3, 4)\n\
                  low = LowerSum(g, 0, 3, 4)\nlen = Length(g, 0, 3)\ndg = Derivative(g)\n\
                  nd = NDerivative(g)\np = Integral(g)\nq = NIntegral(g)\nas = Asymptote(g)",
    )
    .unwrap();
    // `x² + x + 1` has no root
    undefined(&c, "R");
    undefined(&c, "l");
    undefined(&c, "Q");
    assert_eq!(pt(&c, "ext"), (-0.5, 0.75));
    assert_eq!(
        c.value(id(&c, "t")),
        Value::Line {
            a: -3.0,
            b: 1.0,
            c: 0.0
        }
    );
    close(pt(&c, "N").0, -0.5);
    close(pt(&c, "N").1, 0.75);
    close(pt(&c, "X").0, 1.999_999_941_644_591_5);
    close(pt(&c, "X").1, 6.999_999_708_222_961);
    close(pt(&c, "C1").0, 0.317_182_646_506_771_64);
    close(pt(&c, "C1").1, 1.417_787_477_751_811_4);
    close(num(&c, "d"), 0.800_491_046_044_686_7);
    close(num(&c, "n"), 2.0);
    assert_eq!(c.elements(id(&c, "o")).unwrap().len(), 3);
    close(num(&c, "int"), 16.5);
    close(num(&c, "up"), 21.281_248_921_419_955);
    close(num(&c, "low"), 12.281_25);
    close(num(&c, "len"), 12.461_502_073_685_638);
    close(at(&c, "dg", 2.0), 5.0);
    close(at(&c, "nd", 2.0), 5.0);
    close(at(&c, "p", 3.0), 16.5);
    close(at(&c, "q", 3.0), 16.5);
    assert_eq!(c.elements(id(&c, "as")).unwrap().len(), 0);

    let c = load(
        "f(x) = 6x^2 - 6\ng = Integral(f)\nR = Root(g, -2, 0)\nl = Roots(g)\n\
                  ext = Extremum(g)\nt = Tangent(1, g)\nB = (1, 1)\nC = ClosestPoint(g, B)\n\
                  d = Distance(B, g)\nint = Integral(g, 0, 3)\ncv = Curvature((1, 0), g)\n\
                  len = Length(g, 0, 3)\ndg = Derivative(g)\nnd = NDerivative(g)\n\
                  p = Integral(g)\nq = NIntegral(g)\niv = Invert(g)\nas = Asymptote(g)\n\
                  n = Degree(g)\no = Coefficients(g)",
    )
    .unwrap();
    close(pt(&c, "R").0, -1.732_050_807_568_877_4);
    close(pt(&c, "l_{1}").0, -1.732_050_807_568_877_4);
    assert_eq!(pt(&c, "l_{2}"), (0.0, 0.0));
    close(pt(&c, "l_{3}").0, 1.732_050_807_568_877_4);
    assert_eq!(pt(&c, "ext_{1}"), (-1.0, 4.0));
    assert_eq!(pt(&c, "ext_{2}"), (1.0, -4.0));
    assert_eq!(
        c.value(id(&c, "t")),
        Value::Line {
            a: 0.0,
            b: 1.0,
            c: 4.0
        }
    );
    close(pt(&c, "C").0, 1.805_673_257_380_695);
    close(pt(&c, "C").1, 0.940_596_551_566_278_2);
    close(num(&c, "d"), 0.807_860_239_982_286_5);
    close(num(&c, "int"), 13.5);
    close(num(&c, "cv"), 12.0);
    close(num(&c, "len"), 44.334_858_303_574_15);
    close(at(&c, "p", 8.0), 1_856.0);
    close(at(&c, "q", 8.0), 1_856.0);
    undefined(&c, "iv");
    assert_eq!(c.elements(id(&c, "as")).unwrap().len(), 0);
    close(num(&c, "n"), 3.0);
    assert_eq!(c.elements(id(&c, "o")).unwrap().len(), 4);

    // `NIntegral(sin(2x))` is `1 - cos(2x)`: its roots are the zeros of
    // the sine (`appliedcalculus-roots-005`)
    let c = load(
        "f(x) = sin(2x)\ng = NIntegral(f)\nR = Root(g, 0, 4)\nl = Roots(g)\n\
                  t = Tangent(1, g)\nQ = Intersect(g, xAxis)\nB = (1, 1)\n\
                  C = ClosestPoint(g, B)\nn = Degree(g)\no = Coefficients(g)\n\
                  cv = Curvature((1, 0), g)",
    )
    .unwrap();
    close(pt(&c, "R").0, std::f64::consts::FRAC_PI_4);
    close(pt(&c, "l_{1}").0, -3.926_990_816_987_241_4);
    close(pt(&c, "l_{9}").0, 8.639_379_797_371_932);
    let Value::Line { a, b, c: d } = c.value(id(&c, "t")) else {
        panic!("a line");
    };
    close(a, -0.909_297_426_825_681_7);
    assert_eq!((b, d), (1.0, 0.701_224_008_552_110_5));
    close(pt(&c, "Q").0, -0.785_398_163_407_726_6);
    close(pt(&c, "C").0, 1.297_613_293_121_796);
    close(pt(&c, "C").1, 0.427_209_149_541_091_4);
    undefined(&c, "n");
    undefined(&c, "o");
    close(num(&c, "cv"), -0.337_079_476_852_567_95);
}

/// The numeric interval while its numbers move (`appliedcalculus-roots-006`).
#[test]
fn the_numeric_interval_follows_its_numbers() {
    let mut c = load(
        "f(x) = sin(x)\na = 0\nb = 1\nc = 4\ng = NIntegral(f, a, b, c)\n\
                      int = Integral(g, 0, 2)\nd = NDerivative(g)\nl = Length(g, 0.5, 2)\n\
                      h(x) = g(x) + 1\nP = (2, g(2))",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    close(at(&c, "g", 1.0), 1.459_697_694_131_860_2);
    close(at(&c, "g", 2.0), 2.416_146_836_547_142_6);
    close(at(&c, "g", 4.0), 2.653_643_620_863_612);
    assert!(at(&c, "g", 4.5).is_nan());
    close(num(&c, "int"), 3.090_702_573_174_318);
    close(at(&c, "d", 1.0), 0.841_470_984_807_896_5);
    close(num(&c, "l"), 1.988_807_757_653_690_4);
    c.set_number(id(&c, "c"), 2.0).unwrap();
    assert!(at(&c, "g", 4.0).is_nan());
    close(at(&c, "g", 2.0), 2.416_146_836_547_142_6);
    c.set_number(id(&c, "b"), 2.0).unwrap();
    close(num(&c, "int"), 5.090_702_573_174_319);
    close(at(&c, "g", 2.0), 3.416_146_836_547_142_6);
    c.set_number(id(&c, "a"), 1.0).unwrap();
    close(at(&c, "g", 1.0), 2.0);
    close(at(&c, "g", 2.0), 2.956_449_142_415_282_3);
    assert!(at(&c, "g", 0.5).is_nan());
    undefined(&c, "int");
    undefined(&c, "l");
    c.set_number(id(&c, "c"), 4.0).unwrap();
    close(at(&c, "g", 4.0), 3.193_945_926_731_751_6);
}
// ------------------------------------------------------------------- copies

/// A copy of a list element reaches the record, and follows the list
/// (`appliedcalculus-copies-001`, `-003`).
#[test]
fn a_copy_of_a_list_element_reads_the_record() {
    let mut c = load(
        "f(x) = x^2\nd = Derivative(f)\nl = {d, d}\ng = Element(l, 2)\n\
                     q = g(3)\nh(x) = g(x) + 1\nr = Integral(g, 0, 3)\nS = Root(g, -5, 5)\n\
                     P = (1, g(1))\nm = Roots(g)\nt = Tangent(1, g)\nk = NDerivative(g)\n\
                     u = Length(g, 0, 3)\nb = IsDefined(g)\ntx = Text(g)\nft = FormulaText(g)",
    )
    .unwrap();
    close(num(&c, "q"), 6.0);
    close(at(&c, "h", 2.0), 5.0);
    close(num(&c, "r"), 9.0);
    assert_eq!(pt(&c, "S"), (0.0, 0.0));
    assert_eq!(pt(&c, "P"), (1.0, 2.0));
    // one root: a point, as GeoGebra records it
    assert_eq!(pt(&c, "m"), (0.0, 0.0));
    assert_eq!(
        c.value(id(&c, "t")),
        Value::Line {
            a: -2.0,
            b: 1.0,
            c: 0.0
        }
    );
    close(at(&c, "k", 7.0), 2.0);
    close(num(&c, "u"), 6.708_203_932_499_369);
    assert_eq!(c.value(id(&c, "b")), Value::Bool(true));
    assert_eq!(text(&c, "tx"), "2x");
    exec(&mut c, "f(x) = x^3").unwrap();
    close(num(&c, "q"), 27.0);
    close(num(&c, "r"), 27.0);
    assert_eq!(pt(&c, "P"), (1.0, 3.0));
    undefined(&c, "m");
    close(num(&c, "u"), 27.340_325_370_423_542);

    let c = load(
        "f(x) = x^2 sin(x)\nd = NDerivative(f)\nl = {d, d}\ng = First(l)\n\
                  k = Element(g, 1)\nq = k(3)\nh(x) = k(x) + 1\nR = Root(k, 1, 3)\n\
                  o = Coefficients(k)\nt = Text(k)",
    )
    .unwrap();
    close(num(&c, "q"), -8.063_212_421_044_806);
    close(at(&c, "h", 0.0), 1.0);
    close(pt(&c, "R").0, 2.288_929_728_103_404_2);
    undefined(&c, "o");
    assert_eq!(text(&c, "t"), "NDerivative(f)");
}

/// The copy picks its element as the index moves, and follows the source
/// through a copy of a copy, a sequence and a redefinition
/// (`appliedcalculus-copies-002`, `-004`).
#[test]
fn a_copy_follows_its_index_and_the_list() {
    let mut c = load(
        "a = 1\nf(x) = a x^2\nd = Derivative(f)\nl = {f, d}\nidx = 2\n\
                      g = Element(l, idx)\nq = g(3)\nh(x) = g(x) + 1\nr = Integral(g, 0, 3)\n\
                      t = Tangent(1, g)\nu = Length(g, 0, 3)\nb = IsDefined(g)\n\
                      m = Sequence(g(j), j, 1, 5)\nl2 = {g, g}\no = Element(l2, 1)\n\
                      p = Element(Sequence(g(j), j, 1, 3), 2)\ns = Sum({g(1), g(2)})\n\
                      w(x) = o(x) + 1",
    )
    .unwrap();
    close(num(&c, "q"), 6.0);
    close(at(&c, "h", 0.0), 1.0);
    close(num(&c, "r"), 9.0);
    close(num(&c, "u"), 6.708_203_932_499_369);
    close(at(&c, "o", 3.0), 6.0);
    close(num(&c, "p"), 4.0);
    close(num(&c, "s"), 6.0);
    close(at(&c, "w", 0.0), 1.0);
    assert_eq!(c.elements(id(&c, "m")).unwrap().len(), 5);
    assert_eq!(c.value(id(&c, "b")), Value::Bool(true));
    c.set_number(id(&c, "idx"), 1.0).unwrap();
    close(num(&c, "q"), 9.0);
    close(at(&c, "h", 0.0), 1.0);
    close(num(&c, "r"), 9.0);
    close(num(&c, "u"), 9.747_088_758_973_613);
    close(at(&c, "o", 3.0), 9.0);
    close(num(&c, "p"), 4.0);
    close(num(&c, "s"), 5.0);
    c.set_number(id(&c, "idx"), 2.0).unwrap();
    c.set_number(id(&c, "a"), 3.0).unwrap();
    close(num(&c, "q"), 18.0);
    close(num(&c, "r"), 27.0);
    close(num(&c, "u"), 18.248_287_590_894_662);
    exec(&mut c, "f(x) = a x^3").unwrap();
    close(num(&c, "q"), 81.0);
    close(num(&c, "r"), 81.0);
    close(num(&c, "u"), 81.143_949_280_714_88);
}

// ------------------------------------------------------------- transformations

/// `Dilate`, `Function(g, a, b)` and `If` of a record
/// (`appliedcalculus-transforms-001` to `-005`).
#[test]
fn the_transformations_of_a_record() {
    let mut c = load(
        "f(x) = x^2\nd = Derivative(f)\ng = Dilate(d, 2)\nq = g(3)\n\
                      h(x) = g(x) + 1\nA = (0, 1)\nk = Dilate(d, 3, A)\nr = k(3)\n\
                      w(x) = k(x) + g(x)\ns = Roots(k)",
    )
    .unwrap();
    // `2 d(x / 2)` is the line `2x`; `3 d(x / 3) - 2` the same line less 2
    close(num(&c, "q"), 6.0);
    close(at(&c, "h", 5.0), 11.0);
    close(num(&c, "r"), 4.0);
    close(at(&c, "w", 3.0), 10.0);
    assert_eq!(pt(&c, "s"), (1.0, 0.0));
    exec(&mut c, "f(x) = x^3").unwrap();
    // `3x²` and its dilation by 3: `x²`
    close(num(&c, "q"), 13.5);
    close(at(&c, "h", 5.0), 38.5);
    close(num(&c, "r"), 7.0);
    close(pt(&c, "s").0, -1.414_213_584_814_997);

    let c = load(
        "f(x) = x^2 sin(x)\nd = NDerivative(f)\ng = Dilate(d, 2)\nq = g(3)\n\
                  h(x) = g(x) + 1\nr = Integral(g, 0, 2)",
    )
    .unwrap();
    close(num(&c, "q"), 6.303_287_327_128_99);
    close(at(&c, "h", 3.0), 7.303_287_327_128_99);
    close(num(&c, "r"), 3.365_883_939_231_586);

    let c = load(
        "f(x) = x^3 - 3x\ng = Derivative(f)\nh = Function(g, 0, 3)\nq = h(2)\n\
                  k(x) = h(x) + 1\nu = Roots(h)\nP = (1, h(1))\nv = Length(h, 0, 3)\n\
                  tx = Text(h)\nft = LaTeX(h)",
    )
    .unwrap();
    close(num(&c, "q"), 9.0);
    close(at(&c, "k", 0.0), -2.0);
    assert!(at(&c, "h", -0.5).is_nan() && at(&c, "h", 3.5).is_nan());
    assert!(at(&c, "k", -0.5).is_nan());
    assert_eq!(pt(&c, "u"), (1.0, 0.0));
    assert_eq!(pt(&c, "P"), (1.0, 0.0));
    close(num(&c, "v"), 27.340_325_370_423_542);
    assert_eq!(text(&c, "tx"), "If(0 ≤ x ≤ 3, 3x² - 3)");
    assert_eq!(
        text(&c, "ft"),
        r"3 \; x^{2} - 3, \;\;\;\; \left(0 \leq x \leq 3 \right)"
    );

    let mut c = load(
        "f(x) = x^3 - 3x\ng = Derivative(f)\na = 3\nh = If(a > 1, g, x)\n\
                      q = h(3)\nk(x) = h(x) + 1\nR = Root(h, -2, 0)\nu = Roots(h)\n\
                      P = (1, h(1))",
    )
    .unwrap();
    close(num(&c, "q"), 24.0);
    close(at(&c, "k", 1.0), 1.0);
    assert_eq!(pt(&c, "R"), (-1.0, 0.0));
    assert_eq!(pt(&c, "u_{1}"), (-1.0, 0.0));
    assert_eq!(pt(&c, "u_{2}"), (1.0, 0.0));
    c.set_number(id(&c, "a"), 0.0).unwrap();
    close(num(&c, "q"), 3.0);
    close(at(&c, "k", 1.0), 2.0);
    assert_eq!(pt(&c, "R"), (0.0, 0.0));
    assert!(c.id("u_{2}").is_none() || !c.value(id(&c, "u_{2}")).is_defined());
    c.set_number(id(&c, "a"), 2.0).unwrap();
    close(num(&c, "q"), 24.0);
    assert_eq!(pt(&c, "u_{2}"), (1.0, 0.0));

    // a cubic has no inverse; the numeric inverse of a parabola's branch
    let c = load(
        "f(x) = 6x^2 - 6\ng = Integral(f)\nh = Invert(g)\nq = h(2)\n\
                  k(x) = h(x) + 1\nw(x) = Invert(f)\nv = NInvert(g)",
    )
    .unwrap();
    undefined(&c, "h");
    undefined(&c, "q");
    undefined(&c, "k");
    close(at(&c, "w", 0.5), 1.040_832_999_733_066_3);
    undefined(&c, "v");
}

// -------------------------------------------------------------------- texts

/// The texts of a record: its tree, or the command when GeoGebra keeps
/// the tree secret (`appliedcalculus-texts-001` to `-004`).
#[test]
fn texts_show_the_record_or_the_secret_command() {
    let c = load(
        "f(x) = x^3 - 3x\ng = Derivative(f)\nt = Text(g)\nu = FormulaText(g)\n\
                  v = LaTeX(g)\nval = Text(g, true)\nsub = Text(g, false)\nw = \"q = \" + g(3)\n\
                  o = Coefficients(g)",
    )
    .unwrap();
    assert_eq!(text(&c, "t"), "3x² - 3");
    assert_eq!(text(&c, "u"), r"3 \; x^{2} - 3");
    assert_eq!(text(&c, "v"), r"3 \; x^{2} - 3");
    assert_eq!(text(&c, "val"), "3x² - 3");
    assert_eq!(text(&c, "sub"), "3x² - 3");
    assert_eq!(text(&c, "w"), "q = 24");
    assert_eq!(c.elements(id(&c, "o")).unwrap().len(), 3);

    let c = load(
        "f(x) = x^2 sin(x)\ng = NDerivative(f)\nt = Text(g)\nu = FormulaText(g)\n\
                  v = LaTeX(g)\nval = Text(g, true)\nsub = Text(g, false)\n\
                  w = \"q = \" + g(3)\no = Coefficients(g)\nh = NDerivative(g, 2)\n\
                  th = Text(h)\nlh = LaTeX(h)",
    )
    .unwrap();
    assert_eq!(text(&c, "t"), "NDerivative(f)");
    assert_eq!(text(&c, "u"), r"NDerivative\left(f \right)");
    assert_eq!(text(&c, "v"), r"NDerivative\left(f \right)");
    assert_eq!(text(&c, "val"), "NDerivative(f)");
    assert_eq!(text(&c, "sub"), "NDerivative(f)");
    assert_eq!(text(&c, "w"), "q = -8.06");
    undefined(&c, "o");
    assert_eq!(text(&c, "th"), "NDerivative(g, 2)");
    assert_eq!(text(&c, "lh"), r"NDerivative\left(g, 2 \right)");

    let c = load(
        "f(x) = sin(2x)\ng = NIntegral(f)\nt = Text(g)\nu = FormulaText(g)\n\
                  v = LaTeX(g)\nval = Text(g, true)\nw = \"q = \" + g(1)\no = Coefficients(g)",
    )
    .unwrap();
    assert_eq!(text(&c, "t"), "NIntegral(f)");
    assert_eq!(text(&c, "u"), r"\int f\,\mathrm{d}x");
    assert_eq!(text(&c, "v"), r"\int f\,\mathrm{d}x");
    assert_eq!(text(&c, "val"), "NIntegral(f)");
    assert_eq!(text(&c, "w"), "q = 0.21");
    undefined(&c, "o");

    let c = load(
        "f(x) = sin(x)\na = 0\nb = 1\nc = 4\ng = NIntegral(f, a, b, c)\n\
                  t = Text(g)\nu = FormulaText(g)\nv = LaTeX(g)\nval = Text(g, true)\n\
                  w = \"q = \" + g(1)\no = Coefficients(g)",
    )
    .unwrap();
    assert_eq!(text(&c, "t"), "NIntegral(f, a, b, c)");
    assert_eq!(text(&c, "u"), r"\int\limits_{a}^{b}f\,\mathrm{d}x");
    assert_eq!(text(&c, "v"), r"\int\limits_{a}^{b}f\,\mathrm{d}x");
    assert_eq!(text(&c, "val"), "NIntegral(f, a, b, c)");
    assert_eq!(text(&c, "w"), "q = 1.46");
    undefined(&c, "o");

    let c = load(
        "f(x) = 6x^2 - 6\ng = Integral(f)\nt = Text(g)\nu = FormulaText(g)\n\
                  v = LaTeX(g)\nw = \"q = \" + g(2)\nA = (0, 1)\nB = (1, 3)\nC = (2, 7)\n\
                  p = Polynomial({A, B, C})\ntp = Text(p)\nup = FormulaText(p)\n\
                  vp = LaTeX(p)\nwp = \"q = \" + p(3)\nop = Coefficients(p)",
    )
    .unwrap();
    assert_eq!(text(&c, "t"), "2x³ - 6x");
    assert_eq!(text(&c, "u"), r"2 \; x^{3} - 6 \; x");
    assert_eq!(text(&c, "v"), r"2 \; x^{3} - 6 \; x");
    assert_eq!(text(&c, "w"), "q = 4");
    assert_eq!(text(&c, "tp"), "x² + x + 1");
    assert_eq!(text(&c, "up"), "x^{2} + x + 1");
    assert_eq!(text(&c, "vp"), "x^{2} + x + 1");
    assert_eq!(text(&c, "wp"), "q = 13");
    assert_eq!(c.elements(id(&c, "op")).unwrap().len(), 3);
}

/// A function that reads a record shows the record expanded in its value
/// string and its definition in `Text(h, false)`, as for a typed function
/// (`appliedcalculus-texts-007` to `-009`).
#[test]
fn a_function_that_reads_a_record_prints_it_expanded() {
    let sources = ["f(x) = x^3 - 3x\ng = Derivative(f)", "g(x) = 3x^2 - 3"];
    for source in sources {
        let c = load(&format!(
            "{source}\nh(x) = g(x) + 1\nk(x) = 2 g(x)\nm(x) = g(x + 1)\n\
             t1 = Text(h)\nt2 = Text(h, true)\nt3 = Text(h, false)\nt4 = FormulaText(h)\n\
             t5 = LaTeX(h)\nt6 = Text(k)\nt7 = FormulaText(k)\nt8 = Text(m)\nt9 = LaTeX(m)\n\
             t10 = Text(g(3) + 1)\nt11 = FormulaText(g(3) + 1)\nt13 = Text(Function(g, 0, 3))\n\
             t14 = FormulaText(m)\nt15 = Text(k, false)\nt16 = LaTeX(Function(g, 0, 3))"
        ))
        .unwrap();
        let expect = [
            ("t1", "3x² - 3 + 1"),
            ("t2", "3x² - 3 + 1"),
            ("t3", "g(x) + 1"),
            ("t4", r"3 \; x^{2} - 3 + 1"),
            ("t5", r"3 \; x^{2} - 3 + 1"),
            ("t6", "2 (3x² - 3)"),
            ("t7", r"2 \; \left(3 \; x^{2} - 3 \right)"),
            ("t8", "3(x + 1)² - 3"),
            ("t9", r"3 \; \left(x + 1 \right)^{2} - 3"),
            ("t10", "25"),
            ("t11", "25"),
            ("t13", "If(0 ≤ x ≤ 3, 3x² - 3)"),
            ("t14", r"3 \; \left(x + 1 \right)^{2} - 3"),
            ("t15", "2g(x)"),
            // Unlike plain Text (t13), LaTeX renders the interval after the
            // branch (GeoFunction.conditionalLaTeX, both source forms).
            (
                "t16",
                r"3 \; x^{2} - 3, \;\;\;\; \left(0 \leq x \leq 3 \right)",
            ),
        ];
        for (label, expected) in expect {
            assert_eq!(text(&c, label), expected, "{source}: {label}");
        }
    }

    // a secret record shows the command where the call is expanded
    let c = load(
        "f(x) = x^2 sin(x)\ng = NDerivative(f)\nh(x) = g(x) + 1\nk(x) = 2 g(x)\n\
                  m(x) = g(x + 1)\nt1 = Text(h)\nt3 = Text(h, false)\nt4 = FormulaText(h)\n\
                  t6 = Text(k)\nt7 = FormulaText(k)\nt8 = Text(m)\nt9 = LaTeX(m)\n\
                  t10 = Text(g(3) + 1)\nt13 = Text(Function(g, 0, 3))",
    )
    .unwrap();
    let expect = [
        ("t1", "NDerivative(f) + 1"),
        ("t3", "g(x) + 1"),
        ("t4", r"NDerivative\left(f \right) + 1"),
        ("t6", "2 (NDerivative(f))"),
        ("t7", r"2 \; \left(NDerivative\left(f \right) \right)"),
        ("t8", "NDerivative(f)"),
        ("t9", r"NDerivative\left(f \right)"),
        ("t10", "-7.06"),
        ("t13", "If(0 ≤ x ≤ 3, NDerivative(f))"),
    ];
    for (label, expected) in expect {
        assert_eq!(text(&c, label), expected, "{label}");
    }

    // a slider's value is substituted as in the typed function
    let c = load(
        "a = 2\nf(x) = a x^3 - x\ng = Derivative(f)\nh(x) = g(x) + 1\n\
                  t1 = Text(g)\nt2 = Text(g, true)\nt3 = Text(h)\nt4 = Text(h, true)\n\
                  t5 = FormulaText(h)\nt6 = LaTeX(h)\nt7 = Text(g(3))\nt8 = Text(h(3))",
    )
    .unwrap();
    let expect = [
        ("t1", "6x² - 1"),
        ("t2", "6x² - 1"),
        ("t3", "6x² - 1 + 1"),
        ("t4", "6x² - 1 + 1"),
        ("t5", r"6 \; x^{2} - 1 + 1"),
        ("t6", r"6 \; x^{2} - 1 + 1"),
        ("t7", "53"),
        ("t8", "54"),
    ];
    for (label, expected) in expect {
        assert_eq!(text(&c, label), expected, "{label}");
    }
}

// ------------------------------------------------------------------ updates

/// The dependents follow a slider and a redefinition of the source
/// (`appliedcalculus-updates-001`, `-002`).
#[test]
fn the_dependents_follow_the_source() {
    let mut c = load(
        "a = 2\nf(x) = a x^3 - x\ng = Derivative(f)\nq = g(3)\nh(x) = g(x) + 1\n\
                      R = Root(g, -5, 5)\nP = (1, g(1))\nl = {g(1), g(2), g(3)}\n\
                      int = Integral(g, 0, 3)\nt = Tangent(1, g)\nu = Length(g, 0, 3)\n\
                      tx = Text(g)\nft = FormulaText(h)",
    )
    .unwrap();
    let state = |c: &Construction,
                 q: f64,
                 root: f64,
                 py: f64,
                 int: f64,
                 length: f64,
                 shown: &str,
                 latex: &str| {
        close(num(c, "q"), q);
        close(at(c, "h", 0.0), 0.0);
        if root.is_nan() {
            undefined(c, "R");
        } else {
            close(pt(c, "R").0, root);
        }
        close(pt(c, "P").1, py);
        close(num(c, "int"), int);
        close(num(c, "u"), length);
        assert_eq!(text(c, "tx"), shown);
        assert_eq!(text(c, "ft"), latex);
    };
    state(
        &c,
        53.0,
        -0.408_248_290_463_863,
        5.0,
        51.0,
        54.199_031_773_020_66,
        "6x² - 1",
        r"6 \; x^{2} - 1 + 1",
    );
    c.set_number(id(&c, "a"), -1.0).unwrap();
    state(
        &c,
        -28.0,
        f64::NAN,
        -4.0,
        -30.0,
        27.340_325_370_423_542,
        "-3x² - 1",
        r"-3 \; x^{2} - 1 + 1",
    );
    c.set_number(id(&c, "a"), 0.0).unwrap();
    state(&c, -1.0, f64::NAN, -1.0, -3.0, 3.0, "-1", "-1 + 1");
    c.set_number(id(&c, "a"), 0.5).unwrap();
    state(
        &c,
        12.5,
        -0.816_496_580_927_726,
        0.5,
        10.5,
        14.065_318_371_764_137,
        "1.5x² - 1",
        r"1.5 \; x^{2} - 1 + 1",
    );
    exec(&mut c, "f(x) = a x^4 - x").unwrap();
    state(
        &c,
        53.0,
        0.793_700_525_984_1,
        1.0,
        37.5,
        54.476_837_910_531_29,
        "2x³ - 1",
        r"2 \; x^{3} - 1 + 1",
    );
    c.set_number(id(&c, "a"), 1.0).unwrap();
    state(
        &c,
        107.0,
        0.629_960_524_947_437_6,
        3.0,
        78.0,
        108.342_928_008_648_03,
        "4x³ - 1",
        r"4 \; x^{3} - 1 + 1",
    );
}

/// `appliedcalculus-updates-002`: every kind of dependent after a
/// redefinition of the source.
#[test]
fn every_dependent_follows_a_redefinition() {
    let mut c = load(
        "f(x) = x^3 - 3x\ng = Derivative(f)\nq = g(3)\nh(x) = g(x) + 1\n\
                      R = Root(g, -5, 5)\nP = (1, g(1))\nl = {g(1), g(2), g(3)}\n\
                      int = Integral(g, 0, 3)\nt = Tangent(1, g)\nu = Length(g, 0, 3)\n\
                      v = Roots(g)\next = Extremum(g)\nk = Dilate(g, 2)\nd = Derivative(g)\n\
                      nd = NDerivative(g)\ne = Integral(g)\niv = Invert(g)\n\
                      C = ClosestPoint(g, P)\ntx = Text(g)\nft = FormulaText(h)",
    )
    .unwrap();
    close(num(&c, "q"), 24.0);
    close(num(&c, "int"), 18.0);
    close(num(&c, "u"), 27.340_325_370_423_542);
    assert_eq!(
        c.value(id(&c, "t")),
        Value::Line {
            a: -6.0,
            b: 1.0,
            c: 6.0
        }
    );
    assert_eq!(pt(&c, "v_{1}"), (-1.0, 0.0));
    assert_eq!(pt(&c, "v_{2}"), (1.0, 0.0));
    assert_eq!(pt(&c, "ext"), (0.0, -3.0));
    close(at(&c, "k", 3.0), 7.5);
    close(at(&c, "d", 1.0), 6.0);
    close(at(&c, "nd", 1.0), 6.0);
    close(at(&c, "e", 2.0), 2.0);
    close(at(&c, "iv", 0.5), 1.080_123_449_734_643_5);
    close(pt(&c, "C").0, 1.0);
    close(pt(&c, "C").1, -1.3e-15);
    assert_eq!(text(&c, "tx"), "3x² - 3");
    assert_eq!(text(&c, "ft"), r"3 \; x^{2} - 3 + 1");
    exec(&mut c, "f(x) = x^4 - 3x^2").unwrap();
    // g = 4x³ - 6x
    close(num(&c, "q"), 90.0);
    close(at(&c, "h", 1.0), -1.0);
    assert_eq!(pt(&c, "R"), (0.0, 0.0));
    assert_eq!(pt(&c, "P"), (1.0, -2.0));
    assert_eq!(c.elements(id(&c, "l")).unwrap().len(), 3);
    close(num(&c, "int"), 54.0);
    assert_eq!(
        c.value(id(&c, "t")),
        Value::Line {
            a: -6.0,
            b: 1.0,
            c: 8.0
        }
    );
    close(num(&c, "u"), 95.899_901_499_023_88);
    close(pt(&c, "v_{1}").0, -1.224_744_871_391_589);
    assert_eq!(pt(&c, "v_{2}"), (0.0, 0.0));
    close(pt(&c, "ext").0, -std::f64::consts::FRAC_1_SQRT_2);
    close(pt(&c, "ext").1, 2.828_427_124_746_190_3);
    close(at(&c, "k", 1.0), -5.0);
    close(at(&c, "d", 1.0), 6.0);
    close(at(&c, "e", 1.0), -2.0);
    close(pt(&c, "C").0, 1.0);
    assert_eq!(text(&c, "tx"), "4x³ - 6x");
}

/// `appliedcalculus-updates-003` and `-006`: a rule tree and an
/// antiderivative under their source's changes.
#[test]
fn rule_trees_and_antiderivatives_follow_their_source() {
    let mut c = load(
        "a = 2\nf(x) = a sin(x)\ng = NDerivative(f)\nq = g(3)\nh(x) = g(x) + 1\n\
                      R = Root(g, 1, 3)\nu = Length(g, 0, 3)\nk = Dilate(g, 2)\ntx = Text(g)\n\
                      ft = FormulaText(h)\nd = NIntegral(g)\nl = {g, g}\no = Element(l, 2)\n\
                      w = o(3)",
    )
    .unwrap();
    let state = |c: &Construction, q: f64, length: f64, copy: f64| {
        close(num(c, "q"), q);
        close(at(c, "h", 3.0), q + 1.0);
        close(pt(c, "R").0, std::f64::consts::FRAC_PI_2);
        close(num(c, "u"), length);
        close(num(c, "w"), copy);
        assert_eq!(text(c, "tx"), "NDerivative(f)");
        assert_eq!(text(c, "ft"), r"NDerivative\left(f \right) + 1");
    };
    state(
        &c,
        -1.979_984_993_200_890_8,
        5.126_911_535_985_855_5,
        -1.979_984_993_200_890_8,
    );
    close(at(&c, "k", 2.0), 2.161_209_223_472_559);
    c.set_number(id(&c, "a"), -1.0).unwrap();
    state(
        &c,
        0.989_992_496_600_445_4,
        3.678_135_310_973_950_7,
        0.989_992_496_600_445_4,
    );
    close(at(&c, "k", 2.0), -1.080_604_611_736_279_5);
    exec(&mut c, "f(x) = a cos(x)").unwrap();
    close(num(&c, "q"), 0.141_120_008_059_867_2);
    close(num(&c, "u"), 3.620_289_246_240_829_6);
    close(num(&c, "w"), num(&c, "q"));
    undefined(&c, "R");
    close(at(&c, "k", 2.0), 1.682_941_969_615_793);

    let mut c = load(
        "f(x) = 6x^2 - 6\ng = Integral(f)\nq = g(3)\nh(x) = g(x) - 1\n\
                      R = Root(g, -2, 0)\nint = Integral(g, 0, 3)\nt = Tangent(1, g)\n\
                      u = Length(g, 0, 3)\ntx = Text(g)\nft = FormulaText(h)\n\
                      l = {g, g}\no = Element(l, 2)\nw = o(3)",
    )
    .unwrap();
    close(num(&c, "q"), 36.0);
    close(at(&c, "h", 1.0), -5.0);
    close(pt(&c, "R").0, -1.732_050_807_568_877_4);
    close(num(&c, "int"), 13.5);
    close(num(&c, "u"), 44.334_858_303_574_15);
    close(num(&c, "w"), 36.0);
    assert_eq!(text(&c, "tx"), "2x³ - 6x");
    exec(&mut c, "f(x) = 6x^2").unwrap();
    close(num(&c, "q"), 54.0);
    close(at(&c, "h", 1.0), 1.0);
    assert_eq!(pt(&c, "R"), (0.0, 0.0));
    close(num(&c, "int"), 40.5);
    close(num(&c, "u"), 54.476_837_910_531_29);
    close(num(&c, "w"), 54.0);
    close(at(&c, "h", 1.0), 1.0);
    assert_eq!(text(&c, "tx"), "2x³");
}

/// `appliedcalculus-updates-005`: a polynomial through points whose
/// points move.
#[test]
fn a_polynomial_through_moved_points_updates_its_dependents() {
    let mut c = load(
        "A = (0, 1)\nB = (1, 3)\nC = (2, 7)\ng = Polynomial({A, B, C})\n\
                      q = g(3)\nh(x) = g(x) - 1\nR = Root(g, -1, 1)\nint = Integral(g, 0, 3)\n\
                      t = Tangent(1, g)\nk = Dilate(g, 2)\nl = {g, g}\no = Element(l, 1)\n\
                      w = o(2)\ntx = Text(g)",
    )
    .unwrap();
    close(num(&c, "q"), 13.0);
    close(at(&c, "h", 0.0), 0.0);
    undefined(&c, "R");
    close(num(&c, "int"), 16.5);
    assert_eq!(
        c.value(id(&c, "t")),
        Value::Line {
            a: -3.0,
            b: 1.0,
            c: 0.0
        }
    );
    close(num(&c, "w"), 7.0);
    assert_eq!(text(&c, "tx"), "x² + x + 1");
    c.move_point(id(&c, "B"), 1.0, 1.0).unwrap();
    // `3x² - 3x + 1`
    close(num(&c, "q"), 19.0);
    close(at(&c, "h", 0.0), 0.0);
    close(num(&c, "int"), 16.5);
    assert_eq!(
        c.value(id(&c, "t")),
        Value::Line {
            a: -3.0,
            b: 1.0,
            c: 2.0
        }
    );
    close(num(&c, "w"), 7.0);
    c.move_point(id(&c, "C"), 2.0, 2.0).unwrap();
    close(num(&c, "q"), 4.0);
    close(num(&c, "int"), 5.25);
    close(num(&c, "w"), 2.0);
}

// ------------------------------------------------------------------- bounds

/// A function whose tree grows after its dependent was parsed stays
/// bounded: the parser's bound on the expanded tree is checked again
/// where the evaluator descends into the grown tree.
#[test]
fn a_record_that_grows_after_a_dependent_was_parsed_stays_bounded() {
    // `g(x) = 1` when `h` is parsed: 60 nested calls pass the parser
    let mut c = load(&format!(
        "f(x) = x\ng = NDerivative(f)\nh(x) = {}g(x){}\nq = h(2)",
        "g(".repeat(60),
        ")".repeat(60)
    ))
    .unwrap();
    close(at(&c, "h", 2.0), 1.0);
    close(num(&c, "q"), 1.0);
    // the record grows to a tree far deeper than the whole of `h` may be
    let nested = format!("f(x) = {}x{}", "sin(".repeat(60), ")".repeat(60));
    exec(&mut c, &nested).unwrap();
    defined_function(&c, "g");
    assert!(at(&c, "g", 1.0).is_finite());
    // `h` is a defined function; its expanded tree no longer fits
    defined_function(&c, "h");
    assert!(at(&c, "h", 2.0).is_nan());
    undefined(&c, "q");
    // a dependent parsed now is refused by the parser's own bound
    let refused = load(&format!("{nested}\ng = NDerivative(f)\nh(x) = g(g(g(x)))"));
    let error = refused.err().expect("the dependent is refused");
    let error = error.to_string();
    assert!(
        error.contains("nested too deeply") || error.contains("too large"),
        "{error}"
    );
    // and shrinks back: the old dependent works again
    exec(&mut c, "f(x) = x").unwrap();
    close(at(&c, "h", 2.0), 1.0);
    close(num(&c, "q"), 1.0);
}

/// The chain `f1(x) = g0(x) + g0(x)`, `g1 = NDerivative(f1)`, `f2(x) =
/// g1(x) + g1(x)`, ... of 60 links: every record triples its source, so
/// the chain stops at the bounds of a record and of the parser, and the
/// rest is refused, in bounded time.
#[test]
fn a_chain_of_doubling_derivatives_is_bounded() {
    let start = Instant::now();
    let mut c = Construction::new();
    let mut refused = None;
    for k in 0..60 {
        let line = match k {
            0 => "f0(x) = x sin(x)\ng0 = NDerivative(f0)".to_owned(),
            k => format!(
                "f{k}(x) = g{j}(x) + g{j}(x)\ng{k} = NDerivative(f{k})",
                j = k - 1
            ),
        };
        for line in line.split('\n') {
            if let Err(error) = exec(&mut c, line) {
                refused = Some((line.to_owned(), error.to_string()));
                break;
            }
        }
        if refused.is_some() {
            break;
        }
    }
    let (line, error) = refused.expect("the chain is cut");
    assert!(
        line.starts_with("f") && error.contains("too large"),
        "{line}: {error}"
    );
    let defined = (0..60)
        .filter(|k| {
            c.id(&format!("g{k}"))
                .is_some_and(|id| c.value(id).is_defined())
        })
        .count();
    assert!((3..20).contains(&defined), "{defined} links defined");
    // well under a second in a release build
    assert!(
        start.elapsed().as_secs_f64() < 30.0,
        "{:?}",
        start.elapsed()
    );
}

/// 2000 derivative objects in a chain, and one derivative of order 2000.
#[test]
fn chains_of_two_thousand_derivatives_are_bounded() {
    let start = Instant::now();
    let mut src = String::from("f(x) = x^3 sin(x)\ng0 = NDerivative(f)\n");
    for k in 1..=2000 {
        src.push_str(&format!("g{k} = NDerivative(g{})\n", k - 1));
    }
    src.push_str("q = g2000(1)\nh(x) = g2000(x) + 1\n");
    let c = load(&src).unwrap();
    let defined = (0..=2000)
        .filter(|&k| {
            c.id(&format!("g{k}"))
                .is_some_and(|id| c.value(id).is_defined())
        })
        .count();
    assert!((3..100).contains(&defined), "{defined} links defined");
    undefined(&c, "q");
    undefined(&c, "h");
    // a polynomial of order 2000 is the zero function; a rule tree of
    // that order stops at its bounds
    let c = load(
        "f(x) = x^3\ng = Derivative(f, 2000)\nq = g(2)\nh(x) = g(x) + 1\n\
                  m = NDerivative(f, 2000)\nr = m(2)\nint = Integral(g, 0, 1)\n\
                  t = Tangent(1, g)\nl = Length(g, 0, 1)",
    )
    .unwrap();
    close(num(&c, "q"), 0.0);
    close(at(&c, "h", -5.0), 1.0);
    close(num(&c, "r"), 0.0);
    close(num(&c, "int"), 0.0);
    close(num(&c, "l"), 1.0);
    // the rule integrator of 2000 passes stops at its work bound
    let c = load(
        "f(x) = x^3 sin(x)\ng = NDerivative(f, 2000)\nq = g(2)\n\
                  h = Derivative(f, 2000)",
    )
    .unwrap();
    undefined(&c, "g");
    undefined(&c, "q");
    undefined(&c, "h");
    assert!(
        start.elapsed().as_secs_f64() < 120.0,
        "{:?}",
        start.elapsed()
    );
}

/// A record that grows through a slider: the derivative order of a rule
/// tree (`appliedcalculus-slider-004`). The order 2000 stops at the work
/// bound of a record, which leaves the function and its dependents
/// undefined; the order 1 builds it again.
#[test]
fn a_derivative_order_that_grows_stays_bounded() {
    let start = Instant::now();
    let mut c = load(
        "n = 1\nf(x) = x^3 sin(x)\ng = NDerivative(f, n)\nq = g(2)\n\
                      h(x) = g(x) + 1\nR = Root(g, 1, 3)\nl = Length(g, 0, 3)\n\
                      s = Sequence(g(k), k, 1, 3)\nd = Dilate(g, 2)\nm = Function(g, 0, 3)\n\
                      o = Element({g, g}, 1)\nw = o(2)\nint = Integral(g, 0, 3)\n\
                      nd = NDerivative(g)\ncv = Curvature((1, 0), g)\nt = Tangent(1, g)\n\
                      tx = Text(g)",
    )
    .unwrap();
    let state = |c: &Construction, q: f64| {
        close(num(c, "q"), q);
        close(at(c, "h", 2.0), q + 1.0);
        close(at(c, "o", 2.0), q);
        assert_eq!(text(c, "tx"), "NDerivative(f, n)");
    };
    state(&c, 7.582_394_429_531_041);
    c.set_number(id(&c, "n"), 2.0).unwrap();
    state(&c, -6.350_334_369_828_692);
    c.set_number(id(&c, "n"), 3.0).unwrap();
    state(&c, -38.931_034_228_090_44);
    c.set_number(id(&c, "n"), 0.0).unwrap();
    state(&c, 7.274_379_414_605_454);
    c.set_number(id(&c, "n"), 2000.0).unwrap();
    // the rule integrator of 2000 passes stops at the work bound
    for label in [
        "g", "q", "h", "R", "l", "d", "o", "w", "int", "nd", "cv", "t", "tx",
    ] {
        undefined(&c, label);
    }
    // the sequence and the restriction stay defined objects
    assert!(matches!(c.value(id(&c, "s")), Value::List { .. }));
    defined_function(&c, "m");
    c.set_number(id(&c, "n"), 1.0).unwrap();
    state(&c, 7.582_394_429_531_041);
    // one build at the work bound: about a third of a second in a release
    // build, tens of times that in a debug build
    assert!(
        start.elapsed().as_secs_f64() < 120.0,
        "{:?}",
        start.elapsed()
    );
}

// -------------------------------------------------------------- allocations

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

fn note() {
    // `try_with`: the thread-local storage may be gone while a thread exits.
    if COUNTING.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
    }
}

// SAFETY: every method forwards to `System` with the same arguments; the
// counters are plain thread-local cells without destructors, so touching
// them cannot allocate or recurse.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note();
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note();
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note();
        // SAFETY: same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The allocations `f` makes on this thread.
fn allocations(f: impl FnOnce()) -> u64 {
    ALLOCATIONS.with(|n| n.set(0));
    COUNTING.with(|on| on.set(true));
    f();
    COUNTING.with(|on| on.set(false));
    ALLOCATIONS.with(Cell::get)
}

/// The allocations of four slider updates with the script `script`, after
/// a warm-up.
fn update_allocations(script: &str) -> u64 {
    let mut c = load(script).unwrap();
    for v in [2.5, 2.0, 2.5, 2.0] {
        c.set_number(id(&c, "a"), v).unwrap();
    }
    allocations(|| {
        for v in [2.5, 2.0, 2.5, 2.0] {
            c.set_number(id(&c, "a"), v).unwrap();
        }
    })
}

/// Moving a slider that a calculus function reads rebuilds its record
/// once; every dependent that only reads the function (a number, a point,
/// a function body, a restriction, a copy, a list of values) then
/// recomputes without allocating. The searches (`Root`, `Tangent`) use
/// the same few allocations as for a typed function.
#[test]
fn the_readers_of_a_calculus_function_recompute_without_allocating() {
    const SOURCE: &str = "a = 2\nf(x) = a x^3 - x\ng = Derivative(f)";
    const READERS: [&str; 8] = [
        "q = g(3)",
        "h(x) = g(x) + 1",
        "k(x) = g(x + 1) + g(x)",
        "P = (1, g(1))",
        "l = {g(1), g(2)}",
        "m = Function(g, 0, 3)",
        "l2 = {g, g}\no = Element(l2, 2)\nw = o(3)\nw2(x) = o(x) + 1",
        "k2 = Dilate(g, 2)\nw3 = k2(3)",
    ];
    let bare = update_allocations(SOURCE);
    assert!(bare > 0, "the record is rebuilt");
    for reader in READERS {
        let with = update_allocations(&format!("{SOURCE}\n{reader}"));
        assert_eq!(with, bare, "`{reader}`: {with} allocations, {bare} without");
    }

    let mut full = load(&format!("{SOURCE}\n{}", READERS.join("\n"))).unwrap();
    for v in [2.5, 2.0, 2.5, 2.0] {
        full.set_number(id(&full, "a"), v).unwrap();
    }
    let samples = allocations(|| {
        for i in 0..200 {
            let x = f64::from(i) * 0.05;
            for label in ["g", "h", "k", "o", "m", "k2", "w2"] {
                let _ = full.function_value(id(&full, label), x);
            }
            for label in ["q", "w", "P", "l", "w3"] {
                let _ = full.value(id(&full, label));
            }
        }
    });
    assert_eq!(samples, 0, "sampling allocated");
}

/// Sampling a rule tree, a restriction and a copy allocates nothing
/// either, in and outside the work meter.
#[test]
fn sampling_records_allocates_nothing() {
    let c = load(
        "f(x) = x^2 sin(x)\ng = NDerivative(f)\nh(x) = g(x) + 1\n\
                  m = Function(g, 0, 3)\nl = {g, g}\no = Element(l, 2)\nw(x) = o(x) g(x)\n\
                  a = 0\nb = 1\nc = 4\nn = NIntegral(f, a, b, c)\nk(x) = n(x) + 1\n\
                  p = Polynomial({(0, 1), (1, 3), (2, 7)})\nq(x) = p(x) - 1\n\
                  d = Derivative(x^3 - x)\nr(x) = d(x) g(x)",
    )
    .unwrap();
    let samples = allocations(|| {
        for i in 0..400 {
            let x = f64::from(i) * 0.05 - 10.0;
            for label in ["g", "h", "m", "o", "w", "n", "k", "p", "q", "d", "r"] {
                let _ = c.function_value(id(&c, label), x);
            }
        }
    });
    assert_eq!(samples, 0, "sampling allocated");
}

// ------------------------------------------------------ coefficients as fractions

/// The symbolic polynomial of GeoGebra prints a coefficient as the
/// fraction it resolves to, as a multiple of π, or as its number
/// (`appliedcalculus-fractions-001`, `-002` and `-004`).
#[test]
fn polynomial_coefficients_print_as_geogebra_resolves_them() {
    let c = load(
        "f(x) = x^2 / 3\ng = Derivative(f)\nh = Integral(f)\nk(x) = h(x) + 1\ndd = Derivative(g)\n\
         p = Integral(g)\ntd = Text(g)\nth = Text(h)\nuh = LaTeX(h)\nud = LaTeX(g)\ntk = Text(k)\n\
         tdd = Text(dd)\ntp = Text(p)\no = Coefficients(h)\nto = Text(o)\nq = g(2)\nr = h(2)",
    )
    .unwrap();
    assert_eq!(text(&c, "td"), "2 / 3 x");
    assert_eq!(text(&c, "th"), "1 / 9 x³");
    assert_eq!(text(&c, "uh"), r"\frac{1}{9} \; x^{3}");
    assert_eq!(text(&c, "ud"), r"\frac{2}{3} \; x");
    assert_eq!(text(&c, "tk"), "1 / 9 x³ + 1");
    assert_eq!(text(&c, "tdd"), "0.67");
    assert_eq!(text(&c, "tp"), "1 / 3 x²");
    assert_eq!(text(&c, "to"), "{0.11, 0, 0, 0}");
    close(num(&c, "q"), 4.0 / 3.0);
    close(num(&c, "r"), 8.0 / 9.0);

    let c = load(
        "f(x) = x^4 / 5 - 2x^3 / 3\ng = Derivative(f)\nh = Integral(f)\nm(x) = h(x) - f(x)\n\
         td = Text(g)\nth = Text(h)\nuh = LaTeX(h)\ntm = Text(m)\num = LaTeX(m)\nq = g(1)\nr = h(1)",
    )
    .unwrap();
    assert_eq!(text(&c, "td"), "4 / 5 x³ - 2x²");
    assert_eq!(text(&c, "th"), "1 / 25 x⁵ - 1 / 6 x⁴");
    assert_eq!(
        text(&c, "uh"),
        r"\frac{1}{25} \; x^{5} + \frac{-1}{6} \; x^{4}"
    );
    assert_eq!(text(&c, "tm"), "1 / 25 x⁵ - 1 / 6 x⁴ - (x⁴ / 5 - 2x³ / 3)");
    assert_eq!(
        text(&c, "um"),
        r"\frac{1}{25} \; x^{5} + \frac{-1}{6} \; x^{4} - \left(\frac{x^{4}}{5} - 2 \cdot \frac{x^{3}}{3} \right)"
    );
    close(num(&c, "q"), 0.8 - 2.0);
    close(num(&c, "r"), 1.0 / 25.0 - 1.0 / 6.0);

    // a decimal literal of at most three decimals is a fraction; the
    // constant term of a derivative is the coefficient of x as the
    // expansion wrapped it, a number unless a decimal literal of its own
    let c = load(
        "f(x) = 0.2x^4\ng = Derivative(f)\nh = Integral(f)\np(x) = x^2 + 0.5x\ndp = Derivative(p)\n\
         ip = Integral(p)\ns(x) = x^2 + x * 0.5\nds = Derivative(s)\ntd = Text(g)\nth = Text(h)\n\
         uh = LaTeX(h)\ntdp = Text(dp)\ntip = Text(ip)\ntds = Text(ds)\nq = g(1)\nr = h(1)",
    )
    .unwrap();
    assert_eq!(text(&c, "td"), "4 / 5 x³");
    assert_eq!(text(&c, "th"), "1 / 25 x⁵");
    assert_eq!(text(&c, "uh"), r"\frac{1}{25} \; x^{5}");
    assert_eq!(text(&c, "tdp"), "2x + 0.5");
    assert_eq!(text(&c, "tip"), "1 / 3 x³ + 1 / 4 x²");
    assert_eq!(text(&c, "tds"), "2x + 1 / 2");
    close(num(&c, "q"), 0.8);
    close(num(&c, "r"), 0.04);
}

/// A coefficient that resolves to no whole quotient prints as its number,
/// a multiple of π as π (`appliedcalculus-fractions-005`).
#[test]
fn coefficients_that_resolve_to_no_fraction_print_as_numbers() {
    let c = load(
        "f(x) = π x^2\ng = Derivative(f)\nh = Integral(f)\np(x) = π / 3 x^3\ndp = Derivative(p)\n\
         b2(x) = x^2 / π\ndr = Derivative(b2)\ns(x) = x^2 / 7\nis = Integral(s)\n\
         t(x) = sqrt(2) x^2\ndt = Derivative(t)\nv(x) = 0.333333333333 x^2\ndv = Derivative(v)\n\
         w(x) = x^2 / 0.5\ndw = Derivative(w)\nzz(x) = 3.5 x^2\niz = Integral(zz)\n\
         u(x) = -x^2 / 4\ndu = Derivative(u)\niu = Integral(u)\ntg = Text(g)\nug = LaTeX(g)\n\
         th = Text(h)\nuh = LaTeX(h)\ntdp = Text(dp)\ntdr = Text(dr)\ntis = Text(is)\n\
         tdt = Text(dt)\ntdv = Text(dv)\ntdw = Text(dw)\ntiz = Text(iz)\ntdu = Text(du)\n\
         tiu = Text(iu)\nuiu = LaTeX(iu)\nq = g(1)\nr = h(1)",
    )
    .unwrap();
    assert_eq!(text(&c, "tg"), "2π x");
    assert_eq!(text(&c, "ug"), r"2 \; \pi  \; x");
    assert_eq!(text(&c, "th"), "π / 3 x³");
    assert_eq!(text(&c, "uh"), r"\frac{\pi }{3} \; x^{3}");
    assert_eq!(text(&c, "tdp"), "π x²");
    assert_eq!(text(&c, "tdr"), "0.64x");
    assert_eq!(text(&c, "tis"), "1 / 21 x³");
    assert_eq!(text(&c, "tdt"), "2.83x");
    assert_eq!(text(&c, "tdv"), "0.67x");
    assert_eq!(text(&c, "tdw"), "4x");
    assert_eq!(text(&c, "tiz"), "7 / 6 x³");
    assert_eq!(text(&c, "tdu"), "-1 / 2 x");
    assert_eq!(text(&c, "tiu"), "-1 / 12 x³");
    assert_eq!(text(&c, "uiu"), r"\frac{-1}{12} \; x^{3}");
    close(num(&c, "q"), 2.0 * std::f64::consts::PI);
    close(num(&c, "r"), std::f64::consts::PI / 3.0);
}

/// The fractions follow a slider and the chains of the commands
/// (`appliedcalculus-fractions-003`, `-006` and `-007`).
#[test]
fn fractions_follow_a_slider_and_the_chains() {
    let mut c = load(
        "a = 2\nf(x) = (a / 3) x^2\ng = Derivative(f)\nh = Integral(f)\ntg = Text(g)\nth = Text(h)\n\
         uh = LaTeX(h)\nq = g(1)\nr = h(1)",
    )
    .unwrap();
    let state = |c: &Construction, tg: &str, th: &str, uh: &str, q: f64, r: f64| {
        assert_eq!(text(c, "tg"), tg);
        assert_eq!(text(c, "th"), th);
        assert_eq!(text(c, "uh"), uh);
        close(num(c, "q"), q);
        close(num(c, "r"), r);
    };
    state(
        &c,
        "4 / 3 x",
        "2 / 9 x³",
        r"\frac{2}{9} \; x^{3}",
        4.0 / 3.0,
        2.0 / 9.0,
    );
    c.set_number(id(&c, "a"), 1.0).unwrap();
    state(
        &c,
        "2 / 3 x",
        "1 / 9 x³",
        r"\frac{1}{9} \; x^{3}",
        2.0 / 3.0,
        1.0 / 9.0,
    );
    c.set_number(id(&c, "a"), 4.0).unwrap();
    state(
        &c,
        "8 / 3 x",
        "4 / 9 x³",
        r"\frac{4}{9} \; x^{3}",
        8.0 / 3.0,
        4.0 / 9.0,
    );
    c.set_number(id(&c, "a"), 0.5).unwrap();
    state(
        &c,
        "1 / 3 x",
        "0.06x³",
        r"0.06 \; x^{3}",
        1.0 / 3.0,
        1.0 / 18.0,
    );

    let c = load(
        "f(x) = (x + 1)^9 / 4\ng = Derivative(f)\nh = Integral(f)\nk(x) = x^3 / 6\ndk = Derivative(k)\n\
         ddk = Derivative(dk)\nik = Integral(k)\np(x) = x^5 / 120\ndp = Derivative(p)\nip = Integral(p)\n\
         tg = Text(g)\nth = Text(h)\nuh = LaTeX(h)\ntdk = Text(dk)\ntddk = Text(ddk)\ntik = Text(ik)\n\
         tdp = Text(dp)\ntip = Text(ip)\nq = g(1)\nr = h(1)",
    )
    .unwrap();
    assert_eq!(
        text(&c, "tg"),
        "9 / 4 x⁸ + 18x⁷ + 63x⁶ + 126x⁵ + 315 / 2 x⁴ + 126x³ + 63x² + 18x + 2.25"
    );
    assert_eq!(
        text(&c, "th"),
        "1 / 40 x¹⁰ + 1 / 4 x⁹ + 9 / 8 x⁸ + 3x⁷ + 21 / 4 x⁶ + 63 / 10 x⁵ + 21 / 4 x⁴ + 3x³ + \
         9 / 8 x² + 1 / 4 x"
    );
    assert_eq!(
        text(&c, "uh"),
        r"\frac{1}{40} \; x^{10} + \frac{1}{4} \; x^{9} + \frac{9}{8} \; x^{8} + 3 \; x^{7} + \frac{21}{4} \; x^{6} + \frac{63}{10} \; x^{5} + \frac{21}{4} \; x^{4} + 3 \; x^{3} + \frac{9}{8} \; x^{2} + \frac{1}{4} \; x"
    );
    assert_eq!(text(&c, "tdk"), "1 / 2 x²");
    assert_eq!(text(&c, "tddk"), "x");
    assert_eq!(text(&c, "tik"), "1 / 24 x⁴");
    assert_eq!(text(&c, "tdp"), "1 / 24 x⁴");
    assert_eq!(text(&c, "tip"), "1 / 720 x⁶");
    close(num(&c, "q"), 9.0 * 256.0 / 4.0);
    close(num(&c, "r"), 1023.0 / 40.0);

    let c = load(
        "f(x) = (x + 1)^14 / 4\ng = Integral(f)\nd = Derivative(f)\nh(x) = (2x + 1)^3 / 4\n\
         dh = Derivative(h)\nih = Integral(h)\np(x) = (x + 1)^4 / 4\ndp = Derivative(p)\n\
         ip = Integral(p)\ntg = Text(g)\nug = LaTeX(g)\ntd = Text(d)\ntdh = Text(dh)\n\
         tih = Text(ih)\nuih = LaTeX(ih)\ntdp = Text(dp)\ntip = Text(ip)\nq = g(1)\nr = ih(1)",
    )
    .unwrap();
    assert_eq!(
        text(&c, "tg"),
        "1 / 60 x¹⁵ + 1 / 4 x¹⁴ + 7 / 4 x¹³ + 91 / 12 x¹² + 91 / 4 x¹¹ + 1001 / 20 x¹⁰ + \
         1001 / 12 x⁹ + 429 / 4 x⁸ + 429 / 4 x⁷ + 1001 / 12 x⁶ + 1001 / 20 x⁵ + 91 / 4 x⁴ + \
         91 / 12 x³ + 7 / 4 x² + 1 / 4 x"
    );
    assert_eq!(text(&c, "td"), "(14(x + 1)^(14 - 1)) / 4");
    assert_eq!(text(&c, "tdh"), "6x² + 6x + 1.5");
    assert_eq!(text(&c, "tih"), "1 / 2 x⁴ + x³ + 3 / 4 x² + 1 / 4 x");
    assert_eq!(
        text(&c, "uih"),
        r"\frac{1}{2} \; x^{4} + x^{3} + \frac{3}{4} \; x^{2} + \frac{1}{4} \; x"
    );
    assert_eq!(text(&c, "tdp"), "x³ + 3x² + 3x + 1");
    assert_eq!(
        text(&c, "tip"),
        "1 / 20 x⁵ + 1 / 4 x⁴ + 1 / 2 x³ + 1 / 2 x² + 1 / 4 x"
    );
    close(num(&c, "q"), ((2f64).powi(15) - 1.0) / 60.0);
    close(num(&c, "r"), 0.5 + 1.0 + 0.75 + 0.25);
}

// ------------------------------------------------------ a power above the expansion degree

/// A power above the expansion degree of a base that is no variable keeps
/// `Derivative` on the rule tree of `Derivative.get`, built with the
/// reductions of `ExpressionNode.multiply`: a derivative of exactly 1 is
/// not written and the exponent goes in front
/// (`appliedcalculus-powers-001`, `-002` and `-004`).
#[test]
fn a_power_above_the_expansion_degree_keeps_the_rule_tree() {
    let c = load(
        "f(x) = (x + 1)^11 / 4\ng = Derivative(f)\nh = Derivative(f, 2)\nk = NDerivative(f)\n\
         m(x) = g(x) + 1\ntg = Text(g)\nug = LaTeX(g)\nth = Text(h)\ntm = Text(m)\nq = g(1)\n\
         r = h(1)\nw = k(1)",
    )
    .unwrap();
    assert_eq!(text(&c, "tg"), "(11(x + 1)^(11 - 1)) / 4");
    assert_eq!(
        text(&c, "ug"),
        r"\frac{11 \; \left(x + 1 \right)^{11 - 1}}{4}"
    );
    assert_eq!(text(&c, "tm"), "(11(x + 1)^(11 - 1)) / 4 + 1");
    close(num(&c, "q"), 11.0 * 1024.0 / 4.0);
    close(num(&c, "r"), 11.0 * 10.0 * 512.0 / 4.0);
    close(num(&c, "w"), 11.0 * 1024.0 / 4.0);

    let c = load(
        "f(x) = x^3 (x + 1)^11\ng = Derivative(f)\nh(x) = 2(x + 1)^11 - 3(x + 2)^11\n\
         k = Derivative(h)\nm(x) = (1 - x)^11\nn = Derivative(m)\np(x) = (x^2 + 1)^11\n\
         q = Derivative(p)\ntg = Text(g)\nug = LaTeX(g)\ntk = Text(k)\ntn = Text(n)\n\
         tq = Text(q)\nv = g(1)\nw = k(1)\nyy = n(1)\nzz = q(1)",
    )
    .unwrap();
    assert_eq!(
        text(&c, "tg"),
        "11(x + 1)^(11 - 1) x³ + 3x^(3 - 1) (x + 1)¹¹"
    );
    assert_eq!(
        text(&c, "ug"),
        r"11 \; \left(x + 1 \right)^{11 - 1} \; x^{3} + 3 \; x^{3 - 1} \; \left(x + 1 \right)^{11}"
    );
    assert_eq!(
        text(&c, "tk"),
        "2 * 11(x + 1)^(11 - 1) - 3 * 11(x + 2)^(11 - 1)"
    );
    assert_eq!(text(&c, "tn"), "11(-(1 - x)^(11 - 1))");
    assert_eq!(text(&c, "tq"), "11 * 2x (x² + 1)^(11 - 1)");
    close(num(&c, "v"), 11.0 * 1024.0 + 3.0 * 2048.0);
    close(num(&c, "w"), 2.0 * 11.0 * 1024.0 - 3.0 * 11.0 * 59049.0);
    close(num(&c, "yy"), 0.0);
    close(num(&c, "zz"), 11.0 * 1024.0 * 2.0);

    let mut c = load(
        "a = 2\nf(x) = (a x)^11\ng = Derivative(f)\nh(x) = 3(x + 1)^11 + 2\nk = Derivative(h)\n\
         tg = Text(g)\nug = LaTeX(g)\ntk = Text(k)\nq = g(1)\nr = k(1)",
    )
    .unwrap();
    let state = |c: &Construction, a: f64| {
        let value = format!("{}", a);
        assert_eq!(text(c, "tg"), format!("11 * {value} ({value} x)^(11 - 1)"));
        assert_eq!(
            text(c, "ug"),
            format!(r"11 \cdot {value} \; \left({value} \; x \right)^{{11 - 1}}")
        );
        assert_eq!(text(c, "tk"), "3 * 11(x + 1)^(11 - 1)");
        close(num(c, "q"), 11.0 * a * a.powi(10));
        close(num(c, "r"), 3.0 * 11.0 * 1024.0);
    };
    state(&c, 2.0);
    c.set_number(id(&c, "a"), 3.0).unwrap();
    state(&c, 3.0);
    c.set_number(id(&c, "a"), 0.5).unwrap();
    state(&c, 0.5);

    let c = load(
        "f(x) = If(x < 1, (x + 1)^11, x^2)\ng = Derivative(f)\nh(x) = (x^3 / 3 + 1)^11\n\
         k = Derivative(h)\np(x) = (x + 1)^12 + (x + 1)^11\nq = Derivative(p)\ntg = Text(g)\n\
         tk = Text(k)\nuk = LaTeX(k)\ntq = Text(q)\nv = g(1)\nw = g(2)\nyy = k(1)\nzz = q(1)",
    )
    .unwrap();
    // GeoGebra leaves the derivative of the conditional undefined too
    undefined(&c, "g");
    assert_eq!(text(&c, "tk"), "11(3x^(3 - 1)) / 3 (x³ / 3 + 1)^(11 - 1)");
    assert_eq!(
        text(&c, "uk"),
        r"11 \cdot \frac{3 \; x^{3 - 1}}{3} \; \left(\frac{x^{3}}{3} + 1 \right)^{11 - 1}"
    );
    assert_eq!(text(&c, "tq"), "12(x + 1)^(12 - 1) + 11(x + 1)^(11 - 1)");
    close(num(&c, "yy"), 11.0 * (4.0f64 / 3.0).powi(10));
    close(num(&c, "zz"), 12.0 * 2048.0 + 11.0 * 1024.0);
}

/// The symbolic coefficients stay bounded: a long sum keeps its
/// coefficients whole, the constants of a deep expansion fold into
/// numbers, and the values answer within the budget on the default stack.
#[test]
fn symbolic_coefficients_stay_bounded() {
    fn balanced(terms: &[&str]) -> String {
        fn join(terms: &[&str]) -> String {
            match terms {
                [one] => (*one).into(),
                _ => {
                    let half = terms.len() / 2;
                    format!("({} + {})", join(&terms[..half]), join(&terms[half..]))
                }
            }
        }
        join(terms)
    }
    // 3000 summands: the coefficient of x² of the sum of 3000 squares
    // nests a level per summand as a fraction, past the bound it folds
    let terms: Vec<&str> = vec!["(x + 1)^2"; 3000];
    let script = format!(
        "f(x) = {}\nd = Derivative(f)\nh = Integral(f)\nq = d(3)\nr = h(3)",
        balanced(&terms)
    );
    let start = Instant::now();
    let c = load(&script).unwrap();
    assert_eq!(num(&c, "q"), 24000.0);
    close(num(&c, "r"), 3000.0 * 21.0);
    assert!(
        start.elapsed().as_secs() < 20,
        "{}s",
        start.elapsed().as_secs()
    );

    // a power of products: the derivative answers and its text is a number
    let start = Instant::now();
    let c = load("a = 1\nb = 1\nf(x) = (a x + b)^300\nd = Derivative(f)\nt = Text(d)").unwrap();
    defined_function(&c, "d");
    assert!(text(&c, "t").starts_with("300"));
    close(at(&c, "d", 1.0), 300.0 * 2f64.powi(299));
    assert!(
        start.elapsed().as_secs() < 20,
        "{}s",
        start.elapsed().as_secs()
    );

    // a power beyond the fraction bound: the antiderivative answers with
    // the same values (its coefficients print as numbers, past the depth
    // the text formatter reads on a small stack)
    let start = Instant::now();
    let c = load("f(x) = (x + 1)^150 / 4\ng = Integral(f)\nq = g(1)\nr = g(0)").unwrap();
    defined_function(&c, "g");
    close(num(&c, "q"), ((2f64).powi(151) - 1.0) / 604.0);
    close(num(&c, "r"), 0.0);
    assert!(
        start.elapsed().as_secs() < 20,
        "{}s",
        start.elapsed().as_secs()
    );
}

/// The depth bound of an expanded tree is the parser's: a chain of typed
/// functions that it accepts evaluates, with and without a nested argument.
#[test]
fn typed_chains_the_parser_accepts_evaluate() {
    let mut script = String::from("f0(x) = x + 1\nh0(x) = x + 1\n");
    for i in 1..100 {
        script.push_str(&format!("f{i}(x) = f{}(x) + 1\n", i - 1));
    }
    for i in 1..40 {
        script.push_str(&format!("h{i}(x) = h{}(h0(x)) + 1\n", i - 1));
    }
    script.push_str("a = f99(1)\nb = f55(f55(1))\nd = h39(1)\n");
    let c = load(&script).unwrap();
    for (label, value) in [("a", 101.0), ("b", 113.0), ("d", 80.0)] {
        assert_eq!(
            c.value(c.id(label).unwrap()),
            Value::Number(value),
            "{label}"
        );
    }
}

#[test]
fn the_text_of_a_function_that_calls_lines_and_freehand_functions_prints() {
    let c = load(
        "f(x) = x^2\na = Line((0, 0), (1, 2))\nv = Line((1, 0), (1, 2))\ng = Function({0, 4, 1, 2, 3})\n\
         e = Function()\nh(x) = f(x) + a(x)\nk(x) = f(x) + g(x)\nm(x) = f(x) + v(x)\n\
         s = Text(h)\nt = Text(k)\nu = Text(m)\nw = FormulaText(k)\n\
         n(x) = f(x) + e(x)\no = Text(n)",
    )
    .unwrap();
    assert_eq!(text(&c, "s"), "x² + 2x");
    assert_eq!(text(&c, "t"), "x² + freehand(x)");
    // a vertical line is no function
    assert_eq!(text(&c, "u"), "x² + v(x)");
    assert_eq!(text(&c, "o"), "x² + DataFunction[x]");
    assert_eq!(text(&c, "w"), "x^{2} + freehand(x)");
}

#[test]
fn data_functions_take_the_values_between_their_keys() {
    let c = load(
        "f = DataFunction({1, 2, 4, 7}, {3, 5, 1, 2})\na = f(3)\nb = f(1)\n\
         g = DataFunction({1, 2, 4, 7}, {3, 5, 1, 2}, 2 x)\nd = g(1.5)\n\
         k = Integral(f, 1, 4)\nt = Text(f)\nu = Text(g)\nv = FormulaText(g)\n\
         e = DataFunction()\nw = e(1)\n\
         s = DataFunction(Sequence(k, k, 1, 5000), Sequence(k^2, k, 1, 5000))\n\
         z0 = s(4000.5)",
    )
    .unwrap();
    close(num(&c, "a"), 3.0);
    close(num(&c, "b"), 3.0);
    close(num(&c, "d"), 3.0);
    close(num(&c, "k"), 10.0);
    assert_eq!(text(&c, "t"), "DataFunction[x]");
    assert_eq!(text(&c, "u"), "DataFunction[2x]");
    undefined(&c, "w");
    close(num(&c, "z0"), (4000.0 * 4000.0 + 4001.0 * 4001.0) / 2.0);
}

#[test]
fn readers_of_a_data_function_keep_their_values() {
    let mut c =
        load("n = 1\nf = DataFunction({0, n, 3}, {n, 2 n, 3})\na = f(1)\nb = f(1) + 0 n").unwrap();
    let n = id(&c, "n");
    c.set_number(n, 2.0).unwrap();
    close(at(&c, "f", 1.0), 3.0);
    close(num(&c, "a"), 2.0);
    close(num(&c, "b"), 3.0);
}

#[test]
fn a_hostile_key_list_of_a_data_function_is_bounded() {
    let c = load(
        "f = DataFunction(Join({0, 2}, Sequence(1, k, 1, 5000), {3}), Sequence(k, k, 1, 5003))\n\
         a = f(2.5)\ng = DataFunction({1, 2}, n)",
    );
    assert!(c.is_err());
    let c = load(
        "f = DataFunction(Join({0, 2}, Sequence(1, k, 1, 5000), {3}), Sequence(k, k, 1, 5003))\n\
         a = f(2.5)",
    )
    .unwrap();
    undefined(&c, "a");
    defined_function(&c, "f");
}

#[test]
fn the_walk_over_the_keys_of_a_data_function_is_charged() {
    use geo_kernel::expr::{with_evaluation_budget, work_done};
    let mut c = load(
        "f = DataFunction(Join({0, 2}, Sequence(1, k, 1, 4000), {3}), Sequence(k, k, 1, 4003))\n\
         g = DataFunction(Sequence(k, k, 1, 4003), Sequence(k, k, 1, 4003))",
    )
    .unwrap();
    let sample = |c: &Construction, label: &str| {
        let before = work_done();
        c.function_value(c.id(label).unwrap(), 1.5);
        work_done() - before
    };
    assert!(sample(&c, "f") >= 1000);
    assert!(sample(&c, "g") < 100);
    // a caller with a budget stops after few samples
    let f = c.id("f").unwrap();
    let before = work_done();
    with_evaluation_budget(10_000, || {
        geo_kernel::script::exec(&mut c, "r = Roots(f, 0.1, 2.9)").ok();
    });
    assert!(c.function_value(f, 2.5).is_some());
    assert!(work_done() - before < 100_000);
}

/// The arbitrary constant of `SolveODE(f)` is the free number `c_1`, or
/// the next free `c_n`, which the solution reads (`odesymbolic-constant-*`).
#[cfg(feature = "giac")]
#[test]
fn the_constant_of_a_general_solution_is_a_number() {
    use geo_kernel::kernel::Value;
    if !geo_kernel::giac_backend_active() {
        return;
    }
    let number = |c: &geo_kernel::Construction, label: &str| match c.value(c.id(label).unwrap()) {
        Value::Number(v) => v,
        other => panic!("{label} is {other:?}"),
    };
    let at = |c: &geo_kernel::Construction, label: &str, x: f64| {
        c.function_value(c.id(label).unwrap(), x).unwrap()
    };
    let mut c = load("f(x) = x\ng = SolveODE(f)\nk = c_{1} + 1").unwrap();
    assert!(c.is_arbitrary_constant(c.id("c_{1}").unwrap()));
    assert_eq!(number(&c, "k"), 1.0);
    let k = c.id("c_{1}").unwrap();
    c.set_number(k, 2.0).unwrap();
    assert_eq!(at(&c, "g", 2.0), 4.0);
    assert_eq!(number(&c, "k"), 3.0);
    // a number of that label is taken: the next index
    let c = load("c_1 = 5\nf(x) = x\ng = SolveODE(f)\nk = c_{2} + 1").unwrap();
    assert!(!c.is_arbitrary_constant(c.id("c_1").unwrap()));
    assert_eq!(number(&c, "k"), 1.0);
    // a factor of a product starts at 1
    let c = load("f(x, y) = y\ng = SolveODE(f)").unwrap();
    assert_eq!(number(&c, "c_{1}"), 1.0);
    // with a point there is no constant
    let c = load("g = SolveODE(x, (0, 1))").unwrap();
    assert!(c.id("c_{1}").is_none());
    // a saved constant before its command is taken again
    let c = load("c_1 = 2\n$arbitraryConstant(_635f31)\nf(x) = x\ng = SolveODE(f)").unwrap();
    assert!(c.id("c_{2}").is_none());
    assert_eq!(at(&c, "g", 0.0), 2.0);
    // a line may name the constant without braces (`labelVariants`)
    let c = load("f(x) = x\ng = SolveODE(f)\nk = c_1 + 1").unwrap();
    assert_eq!(number(&c, "k"), 1.0);
}

#[test]
fn sampled_numeric_integrals_interpolate_and_follow_edits() {
    let mut c =
        load("n = 0\nf(x) = If(x==0,0,sin(x^2)/x^2)\ng = NIntegral(f,0,n,10)\na = g(4)").unwrap();
    // CommandsTest.java:2953 and 2956.
    close(num(&c, "a"), 1.260896484161912);
    close(at(&c, "g", 0.0), 0.0);
    assert!(at(&c, "g", -0.1).is_nan());
    close(at(&c, "g", 0.05), 0.5 * at(&c, "g", 0.1));
    c.set_number(id(&c, "n"), 2.0).unwrap();
    close(num(&c, "a"), 3.260896484161912);
}

#[test]
fn a_sampled_integral_refuses_an_unbounded_table_and_recovers() {
    let mut c = load("n = 10^20\nf(x) = If(x<1,1,2)\ng = NIntegral(f,0,0,n)").unwrap();
    assert!(at(&c, "g", 0.5).is_nan());
    c.set_number(id(&c, "n"), 0.8).unwrap();
    close(at(&c, "g", 0.5), 0.5);
}

#[test]
fn sampled_integrals_share_the_callers_evaluation_budget() {
    use geo_kernel::expr::{with_evaluation_budget, work_done};
    let mut c = load("n = 0\nf(x) = If(x<1,1,2)\ng = NIntegral(f,0,0,n)").unwrap();
    let n = id(&c, "n");
    let start = work_done();
    with_evaluation_budget(256, || c.set_number(n, 100.0)).unwrap();
    assert!(work_done() - start < 1024);
    undefined(&c, "g");
    c.set_number(n, 2.0).unwrap();
    close(at(&c, "g", 1.5), 2.0);
}
