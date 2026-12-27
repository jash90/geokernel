//! Complex numbers: the imaginary unit, the complex arithmetic, the
//! functions of a complex number and their texts, compared with what
//! GeoGebra gives for the same lines. The strings are the ones the
//! `complexnumbers` recordings hold.

// The expected coordinates are recorded values, some a digit off a constant.
#![allow(clippy::approx_constant)]

use geo_kernel::algo::point::CoordMode;
use geo_kernel::{script, Construction, Kind, Value};

fn build(script: &str) -> Construction {
    script::load(script).unwrap_or_else(|e| panic!("{script}: {e}"))
}

fn point(c: &Construction, label: &str) -> (f64, f64) {
    match c.value(c.id(label).unwrap()) {
        Value::Point { x, y } => (x, y),
        other => panic!("{label} is {other:?}"),
    }
}

fn close(actual: (f64, f64), expected: (f64, f64)) -> bool {
    let near = |a: f64, b: f64| a == b || (a - b).abs() <= 1e-9 * b.abs().max(1.0);
    near(actual.0, expected.0) && near(actual.1, expected.1)
}

fn assert_point(c: &Construction, label: &str, expected: (f64, f64)) {
    let actual = point(c, label);
    assert!(
        close(actual, expected),
        "{label} is {actual:?}, expected {expected:?}"
    );
}

fn assert_number(c: &Construction, label: &str, expected: f64) {
    match c.value(c.id(label).unwrap()) {
        Value::Number(v) => assert!(
            v == expected || (v - expected).abs() <= 1e-9 * expected.abs().max(1.0),
            "{label} is {v}, expected {expected}"
        ),
        other => panic!("{label} is {other:?}"),
    }
}

fn text(c: &Construction, label: &str) -> String {
    c.text(c.id(label).unwrap()).unwrap().to_owned()
}

fn undefined(c: &Construction, label: &str) {
    assert_eq!(c.value(c.id(label).unwrap()), Value::Undefined, "{label}");
}

#[test]
fn the_imaginary_unit_makes_a_complex_point() {
    let c = build("w = 2 + 3i\nu = 2 + 3\u{3af}\nv = i\np = (1 + i) (2 - i)\na = -i\nb = 3i\nq = 2 i\nd = 1 - i");
    for label in ["w", "u", "v", "p", "a", "b", "q", "d"] {
        assert_eq!(c.kind(c.id(label).unwrap()), Kind::Point, "{label}");
        assert!(c.def(c.id(label).unwrap()).is_free(), "{label}");
        assert_eq!(
            c.coordinate_mode(c.id(label).unwrap()),
            Some(CoordMode::Complex),
            "{label}"
        );
    }
    assert_point(&c, "w", (2.0, 3.0));
    assert_point(&c, "u", (2.0, 3.0));
    assert_point(&c, "v", (0.0, 1.0));
    assert_point(&c, "p", (3.0, 1.0));
    assert_point(&c, "a", (-0.0, -1.0));
    assert_point(&c, "b", (0.0, 3.0));
    assert_point(&c, "q", (0.0, 2.0));
    assert_point(&c, "d", (1.0, -1.0));
}

#[test]
fn an_object_labelled_i_stays_an_object() {
    let c = build("i = 7\nk = 2 + 3i\nh = 2 + 3\u{3af}\nq = i i\nr = i^2\ns = i * \u{3af}");
    assert_number(&c, "k", 23.0);
    assert_number(&c, "q", 49.0);
    assert_number(&c, "r", 49.0);
    assert_point(&c, "s", (0.0, 7.0));
    assert_point(&c, "h", (2.0, 3.0));
}

#[test]
fn the_variable_of_a_sequence_hides_the_imaginary_unit() {
    let c = build("l = Sequence(i^2, i, 1, 5)\nm = Sum(i^2, i, 1, 5)\nn = 2 + i");
    assert_number(&c, "m", 55.0);
    assert_point(&c, "n", (2.0, 1.0));
}

#[test]
fn a_label_may_be_the_imaginary_unit_itself() {
    let c = build("i = 1 + 2i");
    assert_point(&c, "i", (1.0, 2.0));
    assert_eq!(
        c.coordinate_mode(c.id("i").unwrap()),
        Some(CoordMode::Complex)
    );
}

#[test]
fn powers_products_and_quotients() {
    let c = build(
        "A = 1 + 2i\nB = A + 1\nC = A - 1\nD = 1 - A\nE = A * A\nF = A / A\nG = A * 2\nH = 2 * A\n\
         I = -A\nJ = A^2\nK = A^3\nL = A^0\nM = A^(-1)\nN = A^(1/2)\nP = A^(1 + i)\nQ = 2^i\n\
         R = \u{212f}^A\nS = A^A\nT = A / 2\nU = 2 / A\nV = A + 0 i\nW = 0 + 0i",
    );
    assert_point(&c, "B", (2.0, 2.0));
    assert_point(&c, "C", (0.0, 2.0));
    assert_point(&c, "D", (0.0, -2.0));
    assert_point(&c, "E", (-3.0, 4.0));
    assert_point(&c, "F", (1.0, 0.0));
    assert_point(&c, "G", (2.0, 4.0));
    assert_point(&c, "H", (2.0, 4.0));
    assert_point(&c, "I", (-1.0, -2.0));
    assert_point(&c, "J", (-3.0, 4.0));
    assert_point(&c, "K", (-11.0, -2.0));
    assert_point(&c, "L", (1.0, 0.0));
    assert_point(
        &c,
        "M",
        (0.200_000_000_000_000_04, -0.399_999_999_999_999_97),
    );
    assert_point(&c, "N", (1.272_019_649_514_069, 0.786_151_377_757_423_3));
    assert_point(
        &c,
        "P",
        (-0.247_200_044_262_917_22, 0.696_450_487_082_543_2),
    );
    assert_point(&c, "Q", (0.769_238_901_363_972_1, 0.638_961_276_313_634_8));
    assert_point(&c, "R", (-1.131_204_383_756_813_5, 2.471_726_672_004_818_8));
    assert_point(
        &c,
        "S",
        (-0.222_517_156_801_772_67, 0.100_709_131_136_075_41),
    );
    assert_point(&c, "T", (0.5, 1.0));
    assert_point(&c, "U", (0.4, -0.8));
    assert_point(&c, "V", (1.0, 2.0));
    assert_point(&c, "W", (0.0, 0.0));
    for label in ["B", "E", "F", "Q", "W"] {
        assert_eq!(
            c.coordinate_mode(c.id(label).unwrap()),
            Some(CoordMode::Complex),
            "{label}"
        );
    }
}

#[test]
fn cartesian_points_and_vectors_in_the_operations() {
    let c = build(
        "A = (1, 2)\nB = (3, 4)\nv = (1, 2)\nw = (3, 4)\nc1 = A + B\nc2 = A + 1\nc3 = 1 + A\n\
         c4 = A - 1\nc5 = 1 - A\nc6 = A * B\nc7 = A / B\nc8 = 1 / A\nc9 = A * 2\nc10 = A^2\n\
         c11 = A^3\nc12 = v * w\nc13 = v / w\nc14 = v + 1\nc16 = v^2\nc18 = A + v\nc20 = A * v\n\
         c21 = A / v\nc23 = -A",
    );
    // the lowercase labels make vectors of the Cartesian results
    for label in ["c1", "c2", "c3", "c4", "c5", "c9", "c14", "c18", "c23"] {
        assert_eq!(c.kind(c.id(label).unwrap()), Kind::Vector, "{label}");
    }
    // a quotient of two points is a complex number, so a point whatever the label
    for label in ["c7", "c8", "c13", "c21"] {
        assert_eq!(c.kind(c.id(label).unwrap()), Kind::Point, "{label}");
        assert_eq!(
            c.coordinate_mode(c.id(label).unwrap()),
            Some(CoordMode::Complex),
            "{label}"
        );
    }
    assert_point(&c, "c7", (0.44, 0.08));
    assert_point(&c, "c8", (0.2, -0.4));
    assert_point(&c, "c13", (0.44, 0.08));
    assert_point(&c, "c21", (1.0, 0.0));
    for label in ["c6", "c10", "c12", "c16", "c20"] {
        assert_eq!(c.kind(c.id(label).unwrap()), Kind::Number, "{label}");
    }
    assert_number(&c, "c6", 11.0);
    assert_number(&c, "c10", 5.0);
    undefined(&c, "c11");
}

#[test]
fn the_functions_of_a_complex_number() {
    let c = build(
        "w = 3 + 4i\na = real(w)\nb = imaginary(w)\nc = conjugate(w)\nd = arg(w)\ne = alt(w)\n\
         f = abs(w)\ng = exp(w)\nh = ln(w)\ni2 = sqrt(w)\nj = cbrt(w)\nk = sin(w)\nl = cos(w)\n\
         m = tan(w)\nn = asin(w)\no = acos(w)\np = atan(w)\nq = sinh(w)\nr = cosh(w)\ns = tanh(w)\n\
         t = x(w)\nu = y(w)\nv = floor(w)\naf = nroot(w, 3)\nag = csc(w)\nah = sec(w)\nai = cot(w)",
    );
    assert_number(&c, "a", 3.0);
    assert_number(&c, "b", 4.0);
    assert_number(&c, "f", 5.0);
    assert_number(&c, "t", 3.0);
    assert_number(&c, "u", 4.0);
    assert_eq!(c.kind(c.id("d").unwrap()), Kind::Angle);
    assert_number(&c, "d", 0.927_295_218_001_612_2);
    assert_number(&c, "e", 0.0);
    assert_point(&c, "c", (3.0, -4.0));
    assert_point(&c, "g", (-13.128_783_081_462_158, -15.200_784_463_067_954));
    assert_point(&c, "h", (1.609_437_912_434_100_3, 0.927_295_218_001_612_2));
    assert_point(&c, "i2", (2.0, 1.0));
    assert_point(&c, "j", (1.628_937_145_922_175_8, 0.520_174_502_304_545_8));
    assert_point(&c, "af", (1.628_937_145_922_175_8, 0.520_174_502_304_545_8));
    assert_point(&c, "k", (3.853_738_037_919_377, -27.016_813_258_003_932));
    assert_point(&c, "l", (-27.034_945_603_074_224, -3.851_153_334_811_777));
    assert_point(
        &c,
        "m",
        (-1.873_462_046_294_784_2e-4, 0.999_355_987_381_473_2),
    );
    assert_point(&c, "n", (0.633_983_865_639_177_3, 2.305_509_031_243_468_5));
    assert_point(&c, "o", (0.936_812_461_155_719_9, -2.305_509_031_243_477));
    assert_point(&c, "p", (1.448_306_995_231_464_4, 0.158_997_191_679_999_18));
    assert_point(&c, "q", (-6.548_120_040_911_002_5, -7.619_231_720_321_41));
    assert_point(&c, "r", (-6.580_663_040_551_157, -7.581_552_742_746_545));
    assert_point(&c, "s", (1.000_709_536_067_233, 0.004_908_258_067_496_06));
    assert_point(&c, "v", (3.0, 4.0));
    assert_point(
        &c,
        "ag",
        (0.005_174_473_184_019_397_6, 0.036_275_889_628_626_02),
    );
    assert_point(
        &c,
        "ah",
        (-0.036_253_496_915_868_87, 0.005_164_344_607_753_179),
    );
    assert_point(
        &c,
        "ai",
        (-1.875_877_379_836_591_7e-4, -1.000_644_392_471_559),
    );
    for label in ["g", "h", "i2", "j", "k", "v", "af"] {
        assert_eq!(
            c.coordinate_mode(c.id(label).unwrap()),
            Some(CoordMode::Complex),
            "{label}"
        );
    }
    // a Cartesian point is the complex number of its coordinates
    let d = build("A = (3, 4)\na = real(A)\nc = conjugate(A)\nd = arg(A)\ne = alt(A)\ng = exp(A)\nh = sqrt(A)");
    assert_number(&d, "a", 3.0);
    assert_point(&d, "c", (3.0, -4.0));
    assert_number(&d, "d", 0.927_295_218_001_612_2);
    assert_number(&d, "e", 0.0);
    assert_point(&d, "g", (-13.128_783_081_462_158, -15.200_784_463_067_954));
    assert_point(&d, "h", (2.0, 1.0));
    assert_eq!(
        d.coordinate_mode(d.id("h").unwrap()),
        Some(CoordMode::Complex)
    );
    // of a real number
    let r = build("a = real(3)\nb = imaginary(3)\nc = conjugate(3)\nd = arg(3)\ne = arg(-3)\nf = arg(0)\ng = alt(3)");
    assert_number(&r, "a", 3.0);
    assert_number(&r, "b", 0.0);
    assert_number(&r, "c", 3.0);
    assert_number(&r, "d", 0.0);
    assert_number(&r, "e", std::f64::consts::PI);
    assert_number(&r, "f", 0.0);
    assert_number(&r, "g", 0.0);
}

#[test]
fn functions_that_take_a_number_only_are_refused() {
    for bad in [
        "w = 3 + 4i\nb = sgn(w)",
        "w = 3 + 4i\nb = w!",
        "w = 3 + 4i\nb = log(w)",
        "w = 3 + 4i\nb = log10(w)",
        "w = 3 + 4i\nb = gamma(w)",
        "w = 3 + 4i\nb = acosh(w)",
        "w = 3 + 4i\nb = atand(w)",
        "w = 3 + 4i\nb = fractionalPart(w)",
        "w = 3 + 4i\nb = w < w",
    ] {
        assert!(script::load(bad).is_err(), "{bad}");
    }
}

#[test]
fn undefined_and_infinite_values() {
    let c = build(
        "a = 1 / (0 + 0i)\nb = (1 + i) / 0\nu = \u{221e} + i\nw = -\u{221e} + i\nj = 0^0\nk = 0^i\n\
         l = i^0\nm = i^i\np = (0 + 0i)^0\nr = (1 + i)^(0 + 0i)\nt = ? + i\nz1 = abs(\u{221e})\n\
         z2 = real(?)\nz3 = imaginary(?)\nz4 = conjugate(?)\nz5 = arg(?)\nz6 = arg(\u{221e})\n\
         zh = (1 + i) * \u{221e}\nzi = (1 + i) + \u{221e}\nzk = \u{221e} - (1 + i)\nzl = \u{221e} / (1 + i)\n\
         zm = (1 + i) / \u{221e}\nh = ln(0 + 0i)",
    );
    for label in ["a", "k", "p", "t", "z2", "z4", "z5", "z6"] {
        undefined(&c, label);
    }
    assert_point(&c, "b", (f64::INFINITY, f64::INFINITY));
    assert_point(&c, "u", (f64::INFINITY, 1.0));
    assert_point(&c, "w", (f64::NEG_INFINITY, 1.0));
    assert_number(&c, "j", 1.0);
    assert_point(&c, "l", (1.0, 0.0));
    assert_point(&c, "m", (0.207_879_576_350_761_93, 0.0));
    assert_point(&c, "r", (1.0, 0.0));
    assert_number(&c, "z1", f64::INFINITY);
    assert_number(&c, "z3", 0.0);
    assert_point(&c, "zh", (f64::INFINITY, f64::INFINITY));
    assert_point(&c, "zi", (f64::INFINITY, 1.0));
    assert_point(&c, "zk", (f64::INFINITY, -1.0));
    assert_point(&c, "zl", (f64::INFINITY, f64::NEG_INFINITY));
    assert_point(&c, "zm", (0.0, 0.0));
    assert_point(&c, "h", (f64::NEG_INFINITY, 0.0));
    // a real square root of a negative number stays undefined
    let d = build("k = sqrt(-4)\nl = (-1)^(1 / 2)\no = ln(-1)");
    undefined(&d, "k");
    undefined(&d, "l");
    undefined(&d, "o");
}

#[test]
fn branch_cuts_and_signs_of_zero() {
    let c = build(
        "c = (-1 + 0i)^(1 / 3)\nd = (-1 - 0.0 i)^(1 / 3)\ne = (-8 + 0i)^(1 / 3)\ng = (-1 + 0i)^2.5\n\
         h = ln(-1 + 0i)\ni2 = ln(-1 - 0i)\nj = sqrt(-1 - 0i)\nl = (1 + 0i)^(-1)\nn = (-2 + 0i)^(2 / 3)\n\
         o = (2 + 3i)^(-2)\np = (2 + 3i)^5\nu = (2 + 3i)^(-5)\nw = (2 + 3i)^(2 / 3)\ng2 = 2^(1 + i)\n\
         z5 = \u{212f}^(2 + 3i)\nz8 = (-2)^(1 + i)\nzb = (-2 + 0i)^(2)",
    );
    assert_point(&c, "c", (0.500_000_000_000_000_1, 0.866_025_403_784_438_6));
    assert_point(&c, "d", (0.500_000_000_000_000_1, -0.866_025_403_784_438_6));
    assert_point(&c, "e", (1.0, 1.732_050_807_568_877));
    assert_point(&c, "g", (3.061_616_997_868_383e-16, 1.0));
    assert_point(&c, "h", (0.0, std::f64::consts::PI));
    assert_point(&c, "i2", (0.0, -std::f64::consts::PI));
    assert_point(&c, "j", (0.0, -1.0));
    assert_point(&c, "l", (1.0, -0.0));
    assert_point(&c, "n", (-0.793_700_525_984_099_3, 1.374_729_636_998_602_6));
    assert_point(
        &c,
        "o",
        (-0.029_585_798_816_568_046, -0.071_005_917_159_763_32),
    );
    assert_point(&c, "p", (122.0, -597.0));
    assert_point(
        &c,
        "u",
        (3.285_814_706_983_434_7e-4, 0.001_607_894_573_827_139_6),
    );
    assert_point(&c, "w", (1.864_440_592_788_113_8, 1.432_702_373_014_988));
    assert_point(&c, "g2", (1.538_477_802_727_944_2, 1.277_922_552_627_269_5));
    assert_point(&c, "z5", (-7.315_110_094_901_103, 1.042_743_656_235_904_5));
    assert_point(
        &c,
        "z8",
        (-0.066_483_654_017_713_32, -0.055_224_040_736_666_03),
    );
    assert_point(&c, "zb", (4.0, -0.0));
}

#[test]
fn comparison_of_complex_numbers() {
    let c = build(
        "w = 1 + 2i\nu = 1 + 2i\nq = (1, 2)\na = w == u\nc = w == 1\nd = w != u\ne = w == q\n\
         g = w == w\nj = w == (1, 2)\nk = (1, 2) == w\nl = 1 + 2i == (1, 2)\nm = 1 + 2i == 1 + 2i\n\
         n = w == 1 + 2i\no = w + 1 == 2 + 2i\nv = 1 + 0i\np = v == 1\nr = v == (1, 0)\ns = v == i\n\
         t = 1 + 0i == 1\nu2 = 0 + 0i == 0\nv2 = 2 i == (0, 2)",
    );
    for label in ["a", "e", "g", "j", "k", "l", "m", "n", "o", "r", "v2"] {
        assert_eq!(c.value(c.id(label).unwrap()), Value::Bool(true), "{label}");
    }
    // a complex number is never equal to a number, whatever its parts
    for label in ["c", "d", "s", "p", "t", "u2"] {
        assert_eq!(c.value(c.id(label).unwrap()), Value::Bool(false), "{label}");
    }
    assert!(script::load("w = 1 + 2i\nf = w < u").is_err());
}

#[test]
fn a_function_applied_to_a_complex_argument() {
    let c = build(
        "f(x) = x^2 + 1\na = f(i)\nb = f(1 + i)\nc = f(2)\nw = 2 + i\nd = f(w)\ne = f(w + 1)\n\
         g = f(sqrt(w))\nh = f(f(i))\nk = f(1 / 0)\nl = f(?)\nm = f(-1)\nn = f(i) + 1\no = 2 f(i)\n\
         p = f(i) f(i)\nq = f(i)^2\ns = f(i) == -1\np2(x) = abs(x)\nh1 = p2(3 + 4i)\n\
         q2(x) = x == i\ni1 = q2(i)\ni2 = q2(1)\nr2(x) = If(x == i, 1, 2)\nj1 = r2(i)\nj2 = r2(1)\n\
         s2(x) = exp(x)\nk1 = s2(i pi)\nt2(x) = ln(x)\nl1 = t2(-1)\nl2 = t2(-1 + 0i)",
    );
    for label in ["a", "b", "d", "e", "g", "h", "n", "o", "p", "q", "k1", "l2"] {
        assert_eq!(c.kind(c.id(label).unwrap()), Kind::Point, "{label}");
        assert_eq!(
            c.coordinate_mode(c.id(label).unwrap()),
            Some(CoordMode::Complex),
            "{label}"
        );
    }
    assert_point(&c, "a", (0.0, 0.0));
    assert_point(&c, "b", (1.0, 2.0));
    assert_point(&c, "d", (4.0, 4.0));
    assert_point(&c, "e", (9.0, 6.0));
    assert_point(&c, "g", (3.0, 1.0));
    assert_point(&c, "h", (1.0, 0.0));
    assert_point(&c, "n", (1.0, 0.0));
    assert_point(&c, "k1", (-1.0, 1.224_646_799_147_353_2e-16));
    assert_point(&c, "l2", (0.0, std::f64::consts::PI));
    assert_number(&c, "c", 5.0);
    assert_number(&c, "k", f64::INFINITY);
    assert_number(&c, "m", 2.0);
    assert_number(&c, "h1", 5.0);
    assert_number(&c, "j1", 1.0);
    assert_number(&c, "j2", 2.0);
    undefined(&c, "l");
    undefined(&c, "l1");
    assert_eq!(c.value(c.id("s").unwrap()), Value::Bool(false));
    assert_eq!(c.value(c.id("i1").unwrap()), Value::Bool(true));
    assert_eq!(c.value(c.id("i2").unwrap()), Value::Bool(false));
}

#[test]
fn dependents_follow_a_move() {
    let mut c = build(
        "A = (1, 2)\nw = A + i\nu = A / A\nv = A * A\nq = sqrt(A)\nt = Text(w)\ns = w^2\nc = w^i",
    );
    let a = c.id("A").unwrap();
    assert_point(&c, "w", (1.0, 3.0));
    assert_eq!(text(&c, "t"), "1 + 3\u{3af}");
    assert_number(&c, "v", 5.0);
    c.move_point(a, 3.0, -4.0).unwrap();
    assert_point(&c, "w", (3.0, -3.0));
    assert_point(&c, "u", (1.0, -0.0));
    assert_number(&c, "v", 25.0);
    assert_point(&c, "q", (2.0, -1.0));
    assert_eq!(text(&c, "t"), "3 - 3\u{3af}");
    assert_point(&c, "s", (0.0, -18.0));
    c.move_point(a, 0.0, 0.0).unwrap();
    assert_point(&c, "w", (0.0, 1.0));
    undefined(&c, "u");
    assert_eq!(text(&c, "t"), "\u{3af}");
    c.move_point(a, -1.0, 0.0).unwrap();
    assert_point(&c, "q", (0.0, 1.0));
    assert_eq!(text(&c, "t"), "-1 + \u{3af}");
    c.move_point(a, -1.0, -1e-7).unwrap();
    assert_point(
        &c,
        "q",
        (4.999_999_999_999_994_5e-8, -1.000_000_000_000_001),
    );
    assert_eq!(text(&c, "t"), "-1 + 1\u{3af}");
}

#[test]
fn a_free_complex_point_follows_a_drag() {
    let mut c = build(
        "A = 1 + 2i\nB = A + 1\nC = A * A\nD = abs(A)\nt = Text(A)\ns = \"\" + A\nu = SurdText(A)",
    );
    let a = c.id("A").unwrap();
    assert!(c.is_movable(a));
    assert_eq!(text(&c, "t"), "1 + 2\u{3af}");
    assert_eq!(text(&c, "s"), "1 + 2\u{3af}");
    assert_eq!(text(&c, "u"), "1+2\u{3af}");
    c.move_point(a, -2.0, 3.0).unwrap();
    assert_point(&c, "B", (-1.0, 3.0));
    assert_point(&c, "C", (-5.0, -12.0));
    assert_number(&c, "D", 13.0f64.sqrt());
    assert_eq!(text(&c, "t"), "-2 + 3\u{3af}");
    assert_eq!(c.coordinate_mode(a), Some(CoordMode::Complex));
}

#[test]
fn sliders_in_a_complex_number() {
    let mut c = build(
        "a = 2\nb = 3\nw = a + b i\nv = w * w\nu = w / 2\nt = Text(w)\nq = sqrt(w)\ns = arg(w)\n\
         d = conjugate(w)\ne = real(w)\nf = imaginary(w)\ng = abs(w)\nh = ln(w)",
    );
    let (a, b) = (c.id("a").unwrap(), c.id("b").unwrap());
    assert_eq!(text(&c, "t"), "2 + 3\u{3af}");
    c.set_number(a, 0.0).unwrap();
    assert_eq!(text(&c, "t"), "3\u{3af}");
    assert_point(&c, "v", (-9.0, 0.0));
    assert_point(&c, "q", (1.224_744_871_391_589, 1.224_744_871_391_589_2));
    assert_point(&c, "h", (1.098_612_288_668_109_8, 1.570_796_326_794_896_6));
    assert_number(&c, "e", 0.0);
    c.set_number(b, -3.0).unwrap();
    assert_point(&c, "w", (0.0, -3.0));
    assert_point(&c, "d", (-0.0, 3.0));
    c.set_number(b, 0.0).unwrap();
    assert_eq!(text(&c, "t"), "0\u{3af}");
    // a dependent point with an infinite coordinate is undefined
    undefined(&c, "h");
}

#[test]
fn texts_of_complex_numbers() {
    let c = build(
        "w = 2 + 3i\nt1 = Text(w)\nt2 = FormulaText(w)\nt3 = \"\" + w\nt4 = SurdText(w)\n\
         t5 = Text(1 + i)\nt6 = FormulaText(1 + i)\nt7 = \"\" + (2 + 3i)\nt8 = SurdText(1 + i)\n\
         t9 = SurdText(2.5 + 3i)\nt13 = \"\" + i\nt14 = Text(i)\nt15 = FormulaText(i)\nt16 = Text(-i)\n\
         t17 = Text(0 + 0i)\nt19 = Text(1 - 2i)\nt20 = Text(-2 + 3i)\nt23 = Text(1.23456789 + 2.3456789i)\n\
         t24 = Text(100000 + 200000i)\nt25 = Text(1E20 + 2E20 i)\nt26 = Text(0.001 + 0.002i)\n\
         t27 = \"\" + (1 + i) (2 - i)\nt28 = Text((1 + i) (2 - i))\nt29 = FormulaText((1 + i) (2 - i))\n\
         t31 = SurdText(3 + 4i)\nt32 = SurdText(sqrt(2) + sqrt(3) i)\nt33 = SurdText(1/3 + 2/3 i)\n\
         t34 = Text(w + i)\nt35 = Text(w / 0)\nt36 = Text(? + i)\nt37 = Text(1 / 0 + i)\n\
         t38 = Text(-1 + i)\nt42 = Text(-1 + 0i)\nt43 = Text(-0.0 + i)\nt44 = Text(1 + 0i)\n\
         t45 = Text(0 + i)\nt46 = Text(1.5 + i)\nt47 = Text(1 + 1.5i)\nt49 = Text(1 + 1i)\n\
         t50 = Text(3 + (-1)i)\nt51 = Text(0.5 + 0.5i)\nt53 = Text(-0.5 - 0.5i)\nt54 = Text(100 + 100i)\n\
         t56 = Text(0.1 + 0.2i)\nt57 = Text(1.005 + 2.005i)\nt58 = Text(123456789 + 987654321i)\n\
         t59 = Text(1E15 + 1E15 i)\nt60 = Text(1E16 + 1E16 i)\nt61 = Text(0.00001 + 0.00001i)\n\
         t62 = Text(\u{221e} + i)\nt63 = Text(-\u{221e} + i)\nt65 = FormulaText(w + 1)\n\
         t66 = FormulaText(w * w)\nt67 = FormulaText(w / w)\nt69 = FormulaText(-w)\n\
         t70 = FormulaText(sqrt(w))\nt74 = FormulaText(conjugate(w))\nt75 = FormulaText(real(w))\n\
         t76 = FormulaText(imaginary(w))\nt77 = FormulaText(abs(w))\nt78 = FormulaText(arg(w))\n\
         t82 = Text(w^2)\nt83 = Text(sqrt(-1 - 0i))\nt84 = Text(sqrt(w))\nt85 = Text(w * 2)\n\
         t87 = Text(2w)\nt88 = Text(w i)\nt93 = Text(w - w)\nt94 = Text(i i)\nt95 = Text(1 + 2i + 3)\n\
         t96 = Text((1 + i) / (1 - i))\nt97 = Text((1 + i)^2)\nt98 = Text(i^3)\nt99 = Text(exp(i pi))\n\
         u1 = Text(exp(i pi/6))\nu2 = Text(2 exp(i pi/6))\nu4 = Text(i^(1/2))\nu5 = Text(2^(1/2) i)\n\
         u6 = Text(i / 2)\nu11 = Text(-2 i)\nu17 = Text(0.5 i)\nu21 = Text(1/2 + i)\nu23 = Text(1 + 1/3 i)\n\
         u36 = Text(1 + 0.005 i)\nu37 = Text(1 + 0.004999 i)\nu38 = Text(1 + 0.015 i)\n\
         u52 = Text(1 + 0.0150001 i)\nu54 = Text(1 + 0.999 i)\nu67 = Text(1 + 0.9999999999999999 i)\n\
         u68 = Text(1 + 0.99999999999999999 i)",
    );
    let expected = [
        ("t1", "2 + 3\u{3af}"),
        ("t2", "2 + 3i"),
        ("t3", "2 + 3\u{3af}"),
        ("t4", "2+3\u{3af}"),
        ("t5", "1 + \u{3af}"),
        ("t6", "1 + i"),
        ("t7", "(2 + 3\u{3af})"),
        ("t8", "1+1\u{3af}"),
        ("t9", " \\frac{ 5 }{ 2 } +3\u{3af}"),
        ("t13", "\u{3af}"),
        ("t14", "\u{3af}"),
        ("t15", "i"),
        ("t16", "-\u{3af}"),
        ("t17", "0\u{3af}"),
        ("t19", "1 - 2\u{3af}"),
        ("t20", "-2 + 3\u{3af}"),
        ("t23", "1.23 + 2.35\u{3af}"),
        ("t24", "100000 + 200000\u{3af}"),
        (
            "t25",
            "1 \u{22c5} 10\u{b2}\u{2070} + 2 \u{22c5} 10\u{b2}\u{2070}\u{3af}",
        ),
        ("t26", "0 + 0\u{3af}"),
        ("t27", "(3 + \u{3af})"),
        ("t28", "3 + \u{3af}"),
        ("t29", "3 + i"),
        ("t31", "3+4\u{3af}"),
        ("t32", "\\sqrt{2}+\\sqrt{3}\u{3af}"),
        ("t33", " \\frac{ 1 }{ 3 } + \\frac{ 2 }{ 3 } \u{3af}"),
        ("t34", "2 + 4\u{3af}"),
        ("t37", "\u{221e} + \u{3af}"),
        ("t38", "-1 + \u{3af}"),
        ("t42", "-1 + 0\u{3af}"),
        ("t43", "\u{3af}"),
        ("t44", "1 + 0\u{3af}"),
        ("t45", "\u{3af}"),
        ("t46", "1.5 + \u{3af}"),
        ("t47", "1 + 1.5\u{3af}"),
        ("t49", "1 + \u{3af}"),
        ("t50", "3 - \u{3af}"),
        ("t51", "0.5 + 0.5\u{3af}"),
        ("t53", "-0.5 - 0.5\u{3af}"),
        ("t54", "100 + 100\u{3af}"),
        ("t56", "0.1 + 0.2\u{3af}"),
        ("t57", "1 + 2\u{3af}"),
        ("t58", "123456789 + 987654321\u{3af}"),
        ("t59", "1000000000000000 + 1000000000000000\u{3af}"),
        (
            "t60",
            "1 \u{22c5} 10\u{00b9}\u{2076} + 1 \u{22c5} 10\u{00b9}\u{2076}\u{3af}",
        ),
        ("t61", "0 + 0\u{3af}"),
        ("t62", "\u{221e} + \u{3af}"),
        ("t63", "-\u{221e} + \u{3af}"),
        ("t65", "3 + 3i"),
        ("t66", "-5 + 12i"),
        ("t67", "1 + 0i"),
        ("t69", "-2 - 3i"),
        ("t70", "1.67 + 0.9i"),
        ("t74", "2 - 3i"),
        ("t75", "2"),
        ("t76", "3"),
        ("t77", "3.61"),
        ("t78", "56.31\u{b0}"),
        ("t82", "-5 + 12\u{3af}"),
        ("t83", "-\u{3af}"),
        ("t84", "1.67 + 0.9\u{3af}"),
        ("t85", "4 + 6\u{3af}"),
        ("t87", "4 + 6\u{3af}"),
        ("t88", "-3 + 2\u{3af}"),
        ("t93", "0\u{3af}"),
        ("t94", "-1 + 0\u{3af}"),
        ("t95", "4 + 2\u{3af}"),
        ("t96", "\u{3af}"),
        ("t97", "2\u{3af}"),
        ("t98", "-\u{3af}"),
        ("t99", "-1 + 0\u{3af}"),
        ("u1", "0.87 + 0.5\u{3af}"),
        ("u2", "1.73 + \u{3af}"),
        ("u4", "0.71 + 0.71\u{3af}"),
        ("u5", "1.41\u{3af}"),
        ("u6", "0.5\u{3af}"),
        ("u11", "-2\u{3af}"),
        ("u17", "0.5\u{3af}"),
        ("u21", "0.5 + \u{3af}"),
        ("u23", "1 + 0.33\u{3af}"),
        ("u36", "1 + 0.01\u{3af}"),
        ("u37", "1 + 0\u{3af}"),
        ("u38", "1 + 0.01\u{3af}"),
        ("u52", "1 + 0.02\u{3af}"),
        ("u54", "1 + 1\u{3af}"),
        ("u67", "1 + 1\u{3af}"),
        ("u68", "1 + \u{3af}"),
    ];
    for (label, want) in expected {
        assert_eq!(text(&c, label), want, "{label}");
    }
    for label in ["t35", "t36"] {
        assert!(c.text(c.id(label).unwrap()).is_none(), "{label}");
    }
}

#[test]
fn texts_with_a_cartesian_point_in_the_complex_arithmetic() {
    let c = build(
        "A = 1 + 2i\nB = (3, 4)\nt54 = Text(A + B)\nt55 = Text(B + A)\nt56 = Text(B / A)\n\
         t57 = Text(B * A)\nt58 = Text(B^2)\nt59 = Text(B^A)\nt61 = Text(sqrt(B))\nt62 = Text(exp(B))\n\
         t63 = Text(sin(B))\nt64 = Text(arg(B))\nt65 = Text(alt(B))\nt66 = Text(conjugate(B))\n\
         t67 = Text(real(B))\nt68 = Text(B + 1)\nt69 = Text(1 - B)\nt70 = Text(floor(B))\n\
         t71 = Text(ToComplex(B))\nt72 = Text(ToPolar(B))\nt73 = Text(ToPolar(A))\nt74 = Text(B / B)\nt75 = Text(B / 0)\n\
         t76 = Text(0 / B)\nt77 = Text(2 B)\nt78 = Text(B i)\nt80 = Text(-B)\nt81 = Text(B - B)\nt82 = Text(B^3)\nt83 = Text(B^0.5)\n\
         t84 = Text(abs(B))\nt85 = Text(B B)\nt86 = Text(abs(B) i)\nt87 = Text(x(B) + y(B) i)\n\
         t88 = Text(B + 0)",
    );
    let expected = [
        ("t54", "4 + 6\u{3af}"),
        ("t55", "4 + 6\u{3af}"),
        ("t56", "2.2 - 0.4\u{3af}"),
        ("t57", "-5 + 10\u{3af}"),
        ("t58", "25"),
        ("t59", "-0.42 - 0.66\u{3af}"),
        ("t61", "2 + \u{3af}"),
        ("t62", "-13.13 - 15.2\u{3af}"),
        ("t63", "3.85 - 27.02\u{3af}"),
        ("t64", "53.13\u{b0}"),
        ("t65", "0\u{b0}"),
        ("t66", "3 - 4\u{3af}"),
        ("t67", "3"),
        ("t68", "(4, 5)"),
        ("t69", "(-2, -3)"),
        ("t70", "(3, 4)"),
        ("t71", "3 + 4\u{3af}"),
        ("t72", "(5; 53.13\u{b0})"),
        ("t73", "(2.24; 63.43\u{b0})"),
        ("t74", "1 + 0\u{3af}"),
        ("t76", "0\u{3af}"),
        ("t77", "(6, 8)"),
        ("t78", "-4 + 3\u{3af}"),
        ("t80", "(-3, -4)"),
        ("t81", "(0, 0)"),
        ("t84", "5"),
        ("t85", "25"),
        ("t86", "5\u{3af}"),
        ("t87", "3 + 4\u{3af}"),
        ("t88", "(3, 4)"),
    ];
    for (label, want) in expected {
        assert_eq!(text(&c, label), want, "{label}");
    }
    for label in ["t75", "t82", "t83"] {
        assert!(c.text(c.id(label).unwrap()).is_none(), "{label}");
    }
}

#[test]
fn lists_of_complex_numbers() {
    let c = build(
        "l = {1 + i, 2 - i, i}\na = l(1)\nd = l * l\ne = 2 * l\nf = l / l\nj = abs(l)\nk = real(l)\n\
         l2 = conjugate(l)\nm = Sum(l)\nn = Length(l)\no = l(2) * l(3)\nz5 = Text(l)\ns = Sequence(k i, k, 1, 4)\n\
         z8 = Element(l, 1)\nz9 = First(l, 2)\nt = Text(s)\nu = Text(z9)\ntd = Text(d)\nte = Text(e)\n\
         tf = Text(f)\ntj = Text(j)\ntk = Text(k)\ntl = Text(l2)\ntm = Text(m)\nta = Text(a)\ntz = Text(z8)",
    );
    assert_point(&c, "o", (1.0, 2.0));
    assert_number(&c, "n", 3.0);
    let expected = [
        ("z5", "{1 + \u{3af}, 2 - \u{3af}, \u{3af}}"),
        ("t", "{\u{3af}, 2\u{3af}, 3\u{3af}, 4\u{3af}}"),
        ("u", "{1 + \u{3af}, 2 - \u{3af}}"),
        // the results of the list arithmetic are plain points
        ("td", "{(0, 2), (3, -4), (-1, 0)}"),
        ("te", "{(2, 2), (4, -2), (0, 2)}"),
        ("tf", "{(1, 0), (1, 0), (1, 0)}"),
        ("tj", "{1.41, 2.24, 1}"),
        ("tk", "{1, 2, 0}"),
        ("tl", "{(1, -1), (2, 1), (0, -1)}"),
        ("tm", "(3, 1)"),
        ("ta", "1 + \u{3af}"),
        ("tz", "1 + \u{3af}"),
    ];
    for (label, want) in expected {
        assert_eq!(text(&c, label), want, "{label}");
    }
    assert!(script::load("l = {1 + i, 2 - i, i}\nb = l^i").is_err());
    assert!(script::load("l = {1, 2}\nb = l * i").is_err());
}

#[test]
fn a_conditional_with_complex_branches() {
    let c = build(
        "w = 1 + 2i\nA = (3, 4)\nc = true\np = If(c, w, A)\nq = If(c, w, 1)\nr = If(c, 1, w)\n\
         t = If(c, A, A + 1)\nu = If(c, w + 1, A + 1)\ntp = Text(p)\ntr = Text(r)\ntt = Text(t)",
    );
    assert_point(&c, "p", (1.0, 2.0));
    assert_point(&c, "q", (1.0, 2.0));
    assert_point(&c, "r", (1.0, 0.0));
    assert_point(&c, "u", (2.0, 2.0));
    assert_eq!(text(&c, "tp"), "1 + 2\u{3af}");
    assert_eq!(text(&c, "tr"), "1 + 0\u{3af}");
    assert_eq!(text(&c, "tt"), "(3, 4)");
}

#[test]
fn conversions_keep_the_coordinate_style() {
    let c = build(
        "A = (1, 2)\nv = (3, 4)\nn = 5\na = ToComplex(A)\nb = ToComplex(v)\nc = ToComplex(n)\n\
         d = ToComplex(1 + 2i)\ne = ToPolar(1 + 2i)\nf = ToPoint(1 + 2i)\ng = ToPoint(a)\n\
         p = b + 1\nq = b * b\nr = 2 * b\ns = b^2\nt = b / b\nu = b + i\nx1 = b i\nz1 = sqrt(b)\n\
         a2 = b + (3, 4)\nb2 = ToPoint(b)\nc2 = ToPolar(b)\nd2 = ToComplex(c2)\ne2 = ToComplex(b)",
    );
    assert_eq!(c.kind(c.id("a").unwrap()), Kind::Point);
    assert_eq!(
        c.coordinate_mode(c.id("a").unwrap()),
        Some(CoordMode::Complex)
    );
    assert_eq!(c.kind(c.id("b").unwrap()), Kind::Vector);
    assert_eq!(
        c.coordinate_mode(c.id("b").unwrap()),
        Some(CoordMode::Complex)
    );
    assert_point(&c, "c", (5.0, 0.0));
    assert_eq!(
        c.coordinate_mode(c.id("c").unwrap()),
        Some(CoordMode::Complex)
    );
    assert_point(&c, "d", (1.0, 2.0));
    assert_eq!(
        c.coordinate_mode(c.id("d").unwrap()),
        Some(CoordMode::Complex)
    );
    assert_eq!(
        c.coordinate_mode(c.id("e").unwrap()),
        Some(CoordMode::Polar)
    );
    assert_eq!(
        c.coordinate_mode(c.id("f").unwrap()),
        Some(CoordMode::Cartesian)
    );
    for label in ["p", "q", "r", "s", "t", "u", "x1", "z1", "a2"] {
        assert_eq!(c.kind(c.id(label).unwrap()), Kind::Point, "{label}");
        assert_eq!(
            c.coordinate_mode(c.id(label).unwrap()),
            Some(CoordMode::Complex),
            "{label}"
        );
    }
    assert_point(&c, "p", (4.0, 4.0));
    assert_point(&c, "q", (-7.0, 24.0));
    assert_point(&c, "r", (6.0, 8.0));
    assert_point(&c, "s", (-7.0, 24.0));
    assert_point(&c, "t", (1.0, 0.0));
    assert_point(&c, "u", (3.0, 5.0));
    assert_point(&c, "x1", (-4.0, 3.0));
    assert_point(&c, "z1", (2.0, 1.0));
    assert_point(&c, "a2", (6.0, 8.0));
    assert_eq!(
        c.coordinate_mode(c.id("b2").unwrap()),
        Some(CoordMode::Cartesian)
    );
    assert_eq!(
        c.coordinate_mode(c.id("c2").unwrap()),
        Some(CoordMode::Polar)
    );
    assert_eq!(
        c.coordinate_mode(c.id("d2").unwrap()),
        Some(CoordMode::Complex)
    );
    assert_eq!(
        c.coordinate_mode(c.id("e2").unwrap()),
        Some(CoordMode::Complex)
    );
}

#[test]
fn polar_coordinates_use_unsnapped_desktop_trigonometry_after_an_edit() {
    let mut c = build("t = 1.3069631097630552\nP = (1; t)\nv = (1; t)");
    for (t, x, y) in [
        (1.3069631097630552, 0.2607830366329706, 0.9653974351553285),
        (260.0, -0.7301941571456378, 0.6832397038158508),
        (std::f64::consts::FRAC_PI_2, 6.123233995736766e-17, 1.0),
        (321307.9594422229, -4.429600834596129e-17, -1.0),
    ] {
        c.set_number(c.id("t").unwrap(), t).unwrap();
        assert_eq!(point(&c, "P"), (x, y));
        assert_eq!(c.value(c.id("v").unwrap()), Value::Vector { x, y });
    }
}

#[test]
fn polar_input() {
    let c = build("p1 = (2; pi/4)\np2 = 2 \u{212f}^(i pi/4)\np3 = 2 exp(i pi/4)\np5 = (1 + i) \u{212f}^(i pi/2)");
    // a polar pair with a lower-case label is a vector
    assert!(
        matches!(c.value(c.id("p1").unwrap()), Value::Vector { x, y }
        if close((x, y), (std::f64::consts::SQRT_2, std::f64::consts::SQRT_2)))
    );
    assert_eq!(c.kind(c.id("p2").unwrap()), Kind::Point);
    assert_eq!(
        c.coordinate_mode(c.id("p2").unwrap()),
        Some(CoordMode::Complex)
    );
    assert_point(&c, "p2", (1.414_213_562_373_095, 1.414_213_562_373_095));
    assert_point(&c, "p3", (1.414_213_562_373_095, 1.414_213_562_373_095));
    // `(1 + i) i` is `-1 + i`
    assert_point(&c, "p5", (-1.0, 1.0));
}

#[test]
fn folds_and_sequences() {
    let c = build(
        "l = Sequence(k i, k, 1, 4)\nm = Sequence(i^k, k, 1, 4)\np = Product(k i, k, 1, 3)\n\
         Q = Sum({1 + i, 2 + i})\nR = Sum({i, 2i, 3i})\ns = Product({1 + i, 2})\nw = 1 + i\n\
         u = Sum(w + k, k, 1, 2)\nz1 = Element({i, 1 + i}, 2)",
    );
    assert_point(&c, "p", (-0.0, -6.0));
    assert_eq!(
        c.coordinate_mode(c.id("p").unwrap()),
        Some(CoordMode::Complex)
    );
    assert_point(&c, "Q", (3.0, 2.0));
    assert_eq!(c.coordinate_mode(c.id("Q").unwrap()), None);
    assert_point(&c, "R", (0.0, 6.0));
    assert_point(&c, "u", (5.0, 2.0));
    assert_point(&c, "z1", (1.0, 1.0));
    assert_eq!(
        c.coordinate_mode(c.id("z1").unwrap()),
        Some(CoordMode::Complex)
    );
}

#[test]
fn the_coordinate_style_is_set_when_the_object_is_defined() {
    // The style of a dependent point is the one its expression evaluated
    // to when it was defined; it then stays, as `AlgoDependentPoint`
    // computes coordinates only.
    let mut c = build("A = (1, 2)\nB = A + 1\nt = Text(A)\nu = Text(B)");
    let (a, b) = (c.id("A").unwrap(), c.id("B").unwrap());
    assert_eq!(c.coordinate_mode(b), None);
    // the properties dialog makes `A` a complex number: `B` follows in
    // value, not in style
    c.set_coordinate_style(a, CoordMode::Complex).unwrap();
    assert_point(&c, "B", (2.0, 2.0));
    assert_eq!(text(&c, "t"), "1 + 2\u{3af}");
    assert_eq!(text(&c, "u"), "(2, 2)");
    c.set_coordinate_style(b, CoordMode::Complex).unwrap();
    assert_eq!(text(&c, "u"), "2 + 2\u{3af}");
    c.set_coordinate_style(a, CoordMode::Cartesian).unwrap();
    assert_point(&c, "B", (2.0, 3.0));
    assert_eq!(text(&c, "u"), "2 + 3\u{3af}");
    c.set_coordinate_style(b, CoordMode::Polar).unwrap();
    assert_eq!(text(&c, "u"), "(3.61; 56.31\u{b0})");
    // a conversion follows its definition
    let v = c.id("A").unwrap();
    script::exec(&mut c, "w = ToComplex(A)").unwrap();
    let w = c.id("w").unwrap();
    assert_eq!(
        c.set_coordinate_style(w, CoordMode::Cartesian),
        Err(geo_kernel::Error::NotFree("w".into()))
    );
    assert_eq!(c.kind(v), Kind::Point);
}

#[test]
fn a_new_style_types_the_readers_again() {
    let lines = "t = Text(A + 1)\nf(x) = x^2\ng(x) = x + real(f(A))\ns = g(0)\nl = {A, A + 1}\n\
                 u = Text(l)\nP = Product(l)\nk: real(A) x + y = 3\nT = Text(Sum(l))";
    for (before, style, after) in [
        ("A = 1 + 2i", CoordMode::Cartesian, "A = (1, 2)"),
        (
            "A = (1, 2)",
            CoordMode::Complex,
            "A = (1, 2)\n$coordStyle(A, complex)",
        ),
    ] {
        let mut c = build(&format!("{before}\n{lines}"));
        let a = c.id("A").unwrap();
        c.set_coordinate_style(a, style).unwrap();
        let expected = build(&format!("{after}\n{lines}"));
        for label in ["t", "u", "T"] {
            assert_eq!(text(&c, label), text(&expected, label), "{label}");
        }
        for label in ["s", "l", "P", "k"] {
            assert_eq!(
                c.value(c.id(label).unwrap()),
                expected.value(expected.id(label).unwrap()),
                "{label}"
            );
        }
    }
    // a reader of another kind than its new value is undefined until the
    // style comes back
    let mut c = build("A = (1, 2)\nn = A * A\nh(x) = x + A * A\nv = (3, 4)\nw = v + v");
    let a = c.id("A").unwrap();
    c.set_coordinate_style(a, CoordMode::Complex).unwrap();
    undefined(&c, "n");
    c.set_coordinate_style(a, CoordMode::Cartesian).unwrap();
    assert_number(&c, "n", 5.0);
    assert!(c.value(c.id("h").unwrap()).is_defined());
    let v = c.id("v").unwrap();
    c.set_coordinate_style(v, CoordMode::Complex).unwrap();
    assert_eq!(
        c.value(c.id("w").unwrap()),
        Value::Vector { x: 6.0, y: 8.0 }
    );
}

#[test]
fn a_dependent_complex_number_keeps_its_style() {
    let mut c = build("A = 1 + 2i\nB = A + 1\nC = B + 1\nt = Text(B)\nu = Text(C)");
    let (a, b, d) = (c.id("A").unwrap(), c.id("B").unwrap(), c.id("C").unwrap());
    for id in [b, d] {
        assert_eq!(c.coordinate_mode(id), Some(CoordMode::Complex));
    }
    // `A` back to Cartesian coordinates: `B` is computed like a point and
    // still shown as a complex number
    c.set_coordinate_style(a, CoordMode::Cartesian).unwrap();
    assert_point(&c, "B", (2.0, 3.0));
    assert_eq!(text(&c, "t"), "2 + 3\u{3af}");
    // `C` reads `B` as the complex number it still is
    assert_point(&c, "C", (3.0, 3.0));
    assert_eq!(text(&c, "u"), "3 + 3\u{3af}");
}

#[test]
fn a_redefined_point_keeps_its_coordinate_style() {
    let mut c = build("A = 1 + 2i\nt = Text(A)");
    script::exec(&mut c, "A = (5, 6)").unwrap();
    assert_point(&c, "A", (5.0, 6.0));
    assert_eq!(text(&c, "t"), "5 + 6\u{3af}");
    let mut c = build("A = (5, 6)\nt = Text(A)");
    script::exec(&mut c, "A = 1 + 2i").unwrap();
    assert_point(&c, "A", (1.0, 2.0));
    assert_eq!(c.coordinate_mode(c.id("A").unwrap()), None);
    assert_eq!(text(&c, "t"), "(1, 2)");
}

#[test]
fn polar_pairs_keep_their_style() {
    let c = build(
        "A = (5; 53\u{b0})\nB = A + 1\nC = (1; 45\u{b0})\nv = C * 2\nD = 2 C\nE = C / 2\nF = sqrt(C)\n\
         G = C^2\nP = C + C\nS = C / A\nt = Text(A)\nu = Text(B)",
    );
    for label in ["A", "B", "C", "v", "D", "E", "P"] {
        assert_eq!(
            c.coordinate_mode(c.id(label).unwrap()),
            Some(CoordMode::Polar),
            "{label}"
        );
    }
    for label in ["F", "S"] {
        assert_eq!(
            c.coordinate_mode(c.id(label).unwrap()),
            Some(CoordMode::Complex),
            "{label}"
        );
    }
    assert_eq!(c.kind(c.id("v").unwrap()), Kind::Vector);
    assert_number(&c, "G", 1.0);
    assert_point(&c, "A", (3.009_075_115_760_242, 3.993_177_550_236_464));
    assert_point(&c, "B", (4.009_075_115_760_242, 4.993_177_550_236_464));
    assert_point(&c, "F", (0.923_879_532_511_286_7, 0.382_683_432_365_089_7));
    assert_eq!(text(&c, "t"), "(5; 53\u{b0})");
    assert_eq!(text(&c, "u"), "(6.4; 51.24\u{b0})");
}

#[test]
fn a_function_of_a_point_argument_reads_its_first_coordinate() {
    let c = build(
        "f(x) = x^2\na = f((3, 4))\nb = f((3; 4))\nA = (3, 4)\nv = (3, 4)\ne = f(A)\n\
         k = f(v)\nh(x) = sqrt(x)\no = h(A)\nq = f((-3, 4))\nr = f(3)",
    );
    for label in ["a", "b", "e", "k", "q", "r"] {
        assert_number(&c, label, 9.0);
    }
    assert_number(&c, "o", 1.732_050_807_568_877_2);
    let c =
        build("g: x > 1\nc = g((3, 4))\nd = g((0, 4))\nA = (3, 4)\nm = g(A)\nv = (0, 4)\nn = g(v)");
    for (label, value) in [("c", true), ("d", false), ("m", true), ("n", false)] {
        assert_eq!(c.value(c.id(label).unwrap()), Value::Bool(value), "{label}");
    }
}

#[test]
fn product_of_a_list_of_coordinates() {
    let c = build(
        "l = {1 + i, 2 - i, i}\nP = Product(l)\nQ = Product({1 + i, 2 - i})\n\
         R = Product({(1, 2), (3, 4)})\nN = Product({1 + i, 2})\nO = Product({(1, 2), 3})\n\
         p8 = Product({(1, 2), (3, 4)}, 1)\ne = Product({})\nW = Sum({1 + i, 2})",
    );
    assert_point(&c, "P", (-1.0, 3.0));
    assert_point(&c, "Q", (3.0, 1.0));
    assert_point(&c, "R", (-5.0, 10.0));
    assert_eq!(
        c.value(c.id("p8").unwrap()),
        Value::Vector { x: 1.0, y: 2.0 }
    );
    for label in ["N", "O", "W"] {
        assert_eq!(c.kind(c.id(label).unwrap()), Kind::Point, "{label}");
        undefined(&c, label);
    }
    assert_eq!(c.kind(c.id("e").unwrap()), Kind::Number);
    undefined(&c, "e");
}

#[test]
fn list_arithmetic_prints_pairs() {
    let c = build(
        "l = {1 + i, 2 - i, i}\nm = l + 1\nn = 1 - l\no = {1, 2} + 2 i\np = {1, 2} + sqrt(-1 + 0i)\n\
         t = Text(l)\nu = Text(m)\nw = Text(n)\nxt = Text(o)\nyt = Text(p)",
    );
    for (label, want) in [
        ("t", "{1 + \u{3af}, 2 - \u{3af}, \u{3af}}"),
        ("u", "{(2, 1), (3, -1), (1, 1)}"),
        ("w", "{(0, -1), (-1, 1), (1, -1)}"),
        ("xt", "{1 + 2\u{3af}, 2 + 2\u{3af}}"),
        ("yt", "{1 + \u{3af}, 2 + \u{3af}}"),
    ] {
        assert_eq!(text(&c, label), want, "{label}");
    }
}

#[test]
fn the_vector_product_of_any_two_coordinates() {
    let c = build(
        "A = (1, 2)\nv = (3, 4)\nW = 1 + 2i\na = A \u{2297} v\nb = W \u{2297} A\nc = v \u{2297} W",
    );
    assert_number(&c, "a", -2.0);
    assert_number(&c, "b", 0.0);
    assert_number(&c, "c", 2.0);
}

#[test]
fn a_complex_vector_prints_in_its_style() {
    let c = build("v = (1, 2)\nw = ToComplex(v)\nt = Text(w)\nu = Text(ToPolar(v))");
    assert_eq!(c.kind(c.id("w").unwrap()), Kind::Vector);
    assert_eq!(text(&c, "t"), "1 + 2\u{3af}");
    assert_eq!(text(&c, "u"), "(2.24; 63.43\u{b0})");
}

#[test]
fn recorded_texts_of_complex_literals() {
    // The strings of the `complexnumbers-literals-001` recording.
    let c = build(
        "t1 = Text(1 + 2i)\nt2 = Text(i)\nt3 = Text(-i)\nt4 = Text(2i)\nt5 = Text(1 + 0i)\n\
         t6 = Text(0 + 0i)\nt7 = Text(1 + 2.5i)\nt8 = Text(-0.5 - 0.25i)\nt9 = Text(1000000i)\n\
         t10 = Text(123456789 + 987654321i)\nt11 = Text(2 + 4\u{3af})\nt12 = Text(1/3 + 2/3 i)\n\
         t13 = Text(100000 + 200000i)\nt14 = Text(1E20 + 2E20 i)\nt15 = Text(0.001 + 0.002i)\n\
         t16 = Text(sqrt(2) + sqrt(3) i)\nt17 = Text(sqrt(2) + 2 sqrt(3) i)\nt18 = Text(1 + i)\n\
         t19 = Text(1 - i)\nt20 = Text(2 - 3i)\nt21 = Text(3 + i)\nt22 = Text(2 + 2i)\n\
         t23 = Text((1 + i)^2)\nt24 = Text(sqrt(-1 + 0i))\nt25 = Text(sqrt(-4))\n\
         t26 = Text((-1)^(1/2))\nt27 = Text(exp(i pi))\nt28 = Text(exp(i pi / 3))\n\
         t29 = Text(1 / i)\nt30 = Text(conjugate(1 + i))",
    );
    for (label, want) in [
        ("t1", "1 + 2\u{3af}"),
        ("t2", "\u{3af}"),
        ("t3", "-\u{3af}"),
        ("t4", "2\u{3af}"),
        ("t5", "1 + 0\u{3af}"),
        ("t6", "0\u{3af}"),
        ("t7", "1 + 2.5\u{3af}"),
        ("t8", "-0.5 - 0.25\u{3af}"),
        ("t9", "1000000\u{3af}"),
        ("t10", "123456789 + 987654321\u{3af}"),
        ("t11", "2 + 4\u{3af}"),
        ("t12", "0.33 + 0.67\u{3af}"),
        ("t13", "100000 + 200000\u{3af}"),
        (
            "t14",
            "1 \u{22c5} 10\u{b2}\u{2070} + 2 \u{22c5} 10\u{b2}\u{2070}\u{3af}",
        ),
        ("t15", "0 + 0\u{3af}"),
        ("t16", "1.41 + 1.73\u{3af}"),
        ("t17", "1.41 + 3.46\u{3af}"),
        ("t18", "1 + \u{3af}"),
        ("t19", "1 - \u{3af}"),
        ("t20", "2 - 3\u{3af}"),
        ("t21", "3 + \u{3af}"),
        ("t22", "2 + 2\u{3af}"),
        ("t23", "2\u{3af}"),
        ("t24", "\u{3af}"),
        ("t27", "-1 + 0\u{3af}"),
        ("t28", "0.5 + 0.87\u{3af}"),
        ("t29", "-\u{3af}"),
        ("t30", "1 - \u{3af}"),
    ] {
        assert_eq!(text(&c, label), want, "{label}");
    }
    for label in ["t25", "t26"] {
        assert!(c.text(c.id(label).unwrap()).is_none(), "{label}");
    }
}

#[test]
fn recorded_values_of_the_arithmetic_and_function_recordings() {
    // The points of the `complexnumbers-arithmetic-001` and
    // `complexnumbers-functions-001` recordings.
    let c = build(
        "A = 1 + 2i\nB = 3 - 4i\nC = A + B\nD = A - B\nE = A * B\nF = A / B\nG = A + 1\nH = 1 - A\n\
         I = A * 2\nJ = 2 * A\nK = -A\nL = A^2\nM = A^3\nN = A^(-1)\nO = A^(1/2)\nT = A / 2\n\
         U = 2 / A\nV = A + 0 i\nW = 0 + 0i\nX = A / 0\nY = 0 / A",
    );
    assert_point(&c, "C", (4.0, -2.0));
    assert_point(&c, "D", (-2.0, 6.0));
    assert_point(&c, "E", (11.0, 2.0));
    assert_point(&c, "F", (-0.2, 0.4));
    assert_point(&c, "G", (2.0, 2.0));
    assert_point(&c, "H", (0.0, -2.0));
    assert_point(&c, "I", (2.0, 4.0));
    assert_point(&c, "J", (2.0, 4.0));
    assert_point(&c, "K", (-1.0, -2.0));
    assert_point(&c, "L", (-3.0, 4.0));
    assert_point(&c, "M", (-11.0, -2.0));
    assert_point(&c, "N", (0.2, -0.4));
    assert_point(&c, "O", (1.272_019_649_514_069, 0.786_151_377_757_423_3));
    assert_point(&c, "T", (0.5, 1.0));
    assert_point(&c, "U", (0.4, -0.8));
    assert_point(&c, "V", (1.0, 2.0));
    assert_point(&c, "W", (0.0, 0.0));
    undefined(&c, "X");
    assert_point(&c, "Y", (0.0, 0.0));
    let c = build(
        "A = 3 + 4i\nb = real(A)\nc = imaginary(A)\nD = conjugate(A)\ne1 = arg(A)\nf = alt(A)\n\
         g = abs(A)\nh = x(A)\nk = y(A)\nM = floor(A)\nP = sqrt(A)\nQ = exp(A)\nR = ln(A)\n\
         T = sin(A)\nU = cos(A)\nW = tan(A)\nBs = arcsin(A)\ne2 = sqrt(-4)",
    );
    assert_number(&c, "b", 3.0);
    assert_number(&c, "c", 4.0);
    assert_point(&c, "D", (3.0, -4.0));
    assert_number(&c, "e1", 0.927_295_218_001_612_2);
    assert_number(&c, "f", 0.0);
    assert_number(&c, "g", 5.0);
    assert_number(&c, "h", 3.0);
    assert_number(&c, "k", 4.0);
    assert_point(&c, "M", (3.0, 4.0));
    assert_point(&c, "P", (2.0, 1.0));
    assert_point(&c, "Q", (-13.128_783_081_462_158, -15.200_784_463_067_954));
    assert_point(&c, "R", (1.609_437_912_434_100_3, 0.927_295_218_001_612_2));
    assert_point(&c, "T", (3.853_738_037_919_377, -27.016_813_258_003_932));
    assert_point(&c, "U", (-27.034_945_603_074_224, -3.851_153_334_811_777));
    assert_point(
        &c,
        "W",
        (-0.000_187_346_204_629_478_42, 0.999_355_987_381_473_2),
    );
    assert_point(&c, "Bs", (0.633_983_865_639_177_3, 2.305_509_031_243_468_5));
    undefined(&c, "e2");
}
