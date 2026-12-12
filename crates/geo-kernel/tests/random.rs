//! The random numbers: `random()`, `RandomBetween` and `RandomUniform`.
//! The tests check ranges and when a number is drawn again, not the numbers.

use geo_kernel::expr::Element;
use geo_kernel::{script, Construction, Value};

fn seeded(lines: &str) -> Construction {
    let mut c = Construction::new();
    c.set_random_seed(42);
    for line in lines.lines() {
        script::exec(&mut c, line).unwrap();
    }
    c
}

fn number(c: &Construction, label: &str) -> f64 {
    match c.value(c.id(label).unwrap()) {
        Value::Number(v) => v,
        Value::Undefined => f64::NAN,
        other => panic!("{label} is {other:?}"),
    }
}

#[test]
fn a_seed_draws_the_numbers_of_java_random() {
    // `new Random(42)`: `nextDouble`, then `nextInt(9)` for 42..50
    let c = seeded("a = random()\nb = RandomBetween(42, 50)");
    assert_eq!(number(&c, "a"), 0.7275636800328681);
    assert_eq!(number(&c, "b"), 42.0);
}

#[test]
fn numbers_stay_in_their_ranges() {
    let mut c = seeded("n = 1\na = RandomBetween(1, 6) + 0 n\nu = RandomUniform(2, 3) + 0 n");
    for k in 0..200 {
        c.set_number(c.id("n").unwrap(), f64::from(k)).unwrap();
        let a = number(&c, "a");
        assert!((1.0..=6.0).contains(&a) && a.fract() == 0.0, "{a}");
        let u = number(&c, "u");
        assert!((2.0..3.0).contains(&u), "{u}");
    }
}

#[test]
fn an_update_of_the_object_draws_again() {
    let mut c =
        seeded("n = 1\na = n + random()\nb = random()\nm = 5\nr = RandomBetween(1, 1000000 m)");
    let (a, b, r) = (number(&c, "a"), number(&c, "b"), number(&c, "r"));
    // an edit that `a` reads draws its number again; `b` and `r` keep theirs
    c.set_number(c.id("n").unwrap(), 2.0).unwrap();
    let a2 = number(&c, "a");
    assert_ne!(a2 - 2.0, a - 1.0);
    assert!((2.0..3.0).contains(&a2));
    assert_eq!(number(&c, "b"), b);
    assert_eq!(number(&c, "r"), r);
    // reading again draws nothing
    assert_eq!(number(&c, "a"), a2);
    // a bound that changes draws again
    c.set_number(c.id("m").unwrap(), 6.0).unwrap();
    assert_ne!(number(&c, "r"), r);
}

#[test]
fn a_fixed_number_changes_only_with_its_bounds() {
    let mut c = seeded("n = 1\nm = 1000000\nf = RandomBetween(1, m, true) + 0 n");
    let f = number(&c, "f");
    c.set_number(c.id("n").unwrap(), 2.0).unwrap();
    assert_eq!(number(&c, "f"), f);
    c.set_number(c.id("m").unwrap(), 2000000.0).unwrap();
    let g = number(&c, "f");
    assert!((1.0..=2000000.0).contains(&g));
    assert_ne!(g, f);
}

#[test]
fn each_element_of_a_sequence_draws_its_own_number() {
    let c = seeded("l = Sequence(random(), t, 1, 10)\nn = Length(Unique(l))\nw = Zip(random(), a, {1, 1, 1})\nm = Length(Unique(w))");
    assert_eq!(number(&c, "n"), 10.0);
    assert_eq!(number(&c, "m"), 3.0);
}

#[test]
fn a_function_keeps_its_number_between_samples() {
    let c = seeded("f(x) = x + random()\na = f(1) - f(0)\nb = f(2) - f(1)");
    assert!((number(&c, "a") - 1.0).abs() < 1e-12);
    assert!((number(&c, "b") - 1.0).abs() < 1e-12);
}

#[test]
fn undefined_and_infinite_bounds() {
    let c = seeded("a = RandomBetween(1, 0/0)\nb = RandomBetween(1, infinity)\nc = random()");
    assert!(number(&c, "a").is_nan());
    assert!(number(&c, "b").is_nan());
    // neither drew a number
    assert_eq!(number(&c, "c"), 0.7275636800328681);
}

#[test]
fn commands_are_read_in_any_case() {
    let c = seeded("b = 100\na = randomUniform(0, b)");
    assert_eq!(number(&c, "a"), 72.75636800328681);
}

#[test]
fn update_construction_draws_every_number_again() {
    let mut c = seeded("a = random()\nb = 2 a\nf = RandomBetween(1, 1000000, true)\nl = Sequence(random(), t, 1, 3)");
    let (a, f) = (number(&c, "a"), number(&c, "f"));
    let l = c.elements(c.id("l").unwrap()).unwrap().len();
    assert!(c.redraw_random_numbers());
    let a2 = number(&c, "a");
    assert_ne!(a2, a);
    assert_eq!(number(&c, "b"), 2.0 * a2);
    // a fixed number keeps its value while its bounds stay
    assert_eq!(number(&c, "f"), f);
    assert_eq!(c.elements(c.id("l").unwrap()).unwrap().len(), l);
}

#[test]
fn set_value_keeps_what_fits_the_command() {
    // `setRandomValue`: `random()` clamps to [0, 1], `RandomBetween` keeps
    // a rounded value inside its bounds, `RandomUniform` clamps
    let mut c = seeded("a = random()\nr = RandomBetween(1, 6)\nu = RandomUniform(2, 3)");
    let id = |c: &Construction, l: &str| c.id(l).unwrap();
    assert!(c.set_random_root_values(id(&c, "a"), &[0.5], false));
    assert_eq!(number(&c, "a"), 0.5);
    assert!(c.set_random_root_values(id(&c, "a"), &[7.0], false));
    assert_eq!(number(&c, "a"), 1.0);
    assert!(c.set_random_root_values(id(&c, "r"), &[4.4], false));
    assert_eq!(number(&c, "r"), 4.0);
    assert!(c.set_random_root_values(id(&c, "r"), &[9.0], false));
    assert_eq!(number(&c, "r"), 4.0);
    assert!(c.set_random_root_values(id(&c, "u"), &[5.0], false));
    assert_eq!(number(&c, "u"), 3.0);
    // a refused number that a file restores is drawn again
    assert!(c.set_random_root_values(id(&c, "r"), &[9.0], true));
    let r = number(&c, "r");
    assert!((1.0..=6.0).contains(&r));
    assert_eq!(c.random_root_values(id(&c, "r")), Some(vec![r]));
    // an expression around the command is no random root
    let mut c = seeded("b = 2 random()");
    assert!(!c.set_random_root_values(id(&c, "b"), &[0.5], false));
}

fn numbers(c: &Construction, label: &str) -> Vec<f64> {
    let id = c.id(label).unwrap();
    c.elements(id)
        .unwrap()
        .iter()
        .map(|e| match e {
            Element::Value(_, Value::Number(v)) => v,
            _ => panic!("{label} has a non-number"),
        })
        .collect()
}

#[test]
fn a_list_of_random_numbers() {
    let mut c = seeded("n = 5\nl = RandomBetween(1, 6, n)\nu = RandomUniform(2, 3, 4)");
    let l = numbers(&c, "l");
    assert_eq!(l.len(), 5);
    assert!(
        l.iter()
            .all(|v| (1.0..=6.0).contains(v) && v.fract() == 0.0),
        "{l:?}"
    );
    let u = numbers(&c, "u");
    assert_eq!(u.len(), 4);
    assert!(u.iter().all(|v| (2.0..3.0).contains(v)), "{u:?}");
    // `ensureListSize` drops every second element from `n - 1` on
    c.set_number(c.id("n").unwrap(), 2.0).unwrap();
    assert_eq!(numbers(&c, "l").len(), 3);
    c.set_number(c.id("n").unwrap(), 7.0).unwrap();
    assert_eq!(numbers(&c, "l").len(), 7);
    c.set_number(c.id("n").unwrap(), 0.0).unwrap();
    assert!(c.elements(c.id("l").unwrap()).is_none_or(|e| e.is_empty()));
}

#[test]
fn set_value_of_random_lists_and_sequences() {
    let mut c = seeded("l = RandomUniform(0, 10, 3)\na = Sequence(RandomBetween(1, k), k, 1, 5)");
    let id = |c: &Construction, l: &str| c.id(l).unwrap();
    // `AlgoRandomUniformList.setRandomValue` clamps
    assert!(c.set_random_root_values(id(&c, "l"), &[4.5, 12.0, -1.0], false));
    assert_eq!(numbers(&c, "l"), [4.5, 10.0, 0.0]);
    // `AlgoSequence.setRandomValue`: a refused number is drawn again
    assert!(c.set_random_root_values(id(&c, "a"), &[3.0, -2.0, 3.0, 2.0, 5.0], false));
    let a = numbers(&c, "a");
    assert_eq!(a[0], 1.0);
    assert!(a[1] == 1.0 || a[1] == 2.0);
    assert_eq!(a[2..], [3.0, 2.0, 5.0]);
    assert_eq!(c.random_root_values(id(&c, "a")).unwrap(), a);
}

#[test]
fn a_random_element_and_a_random_discrete_value() {
    let mut c = seeded(
        "n = 1\nl = {3, 5, 7} + 0 n\ne = RandomElement(l)\nP = RandomElement({(1, 2), (3, 4)})\nd = RandomDiscrete({1, 2, 3}, {4, 5, 6}) + 0 n",
    );
    for k in 0..50 {
        c.set_number(c.id("n").unwrap(), f64::from(k)).unwrap();
        assert!([3.0, 5.0, 7.0].contains(&number(&c, "e")));
        assert!([1.0, 2.0, 3.0].contains(&number(&c, "d")));
    }
    assert!(matches!(c.value(c.id("P").unwrap()), Value::Point { .. }));
    // an empty list, unequal lengths or an undefined probability draw nothing
    let c = seeded(
        "e = RandomElement({})\nd = RandomDiscrete({1, 2}, {1})\nf = RandomDiscrete({1, 2}, {1, 0/0})\nr = random()",
    );
    assert!(number(&c, "d").is_nan() && number(&c, "f").is_nan());
    assert_eq!(number(&c, "r"), 0.7275636800328681);
}

#[test]
fn set_value_of_a_random_element_takes_an_equal_element() {
    // `AlgoRandomElement.setRandomValue`: the first equal element, else
    // the element stays
    let mut c =
        seeded("l = {3, 5, 7, 5}\ne = RandomElement(l)\nP = RandomElement({(1, 2), (7, 7)})");
    let id = |c: &Construction, l: &str| c.id(l).unwrap();
    assert!(c.set_random_element(id(&c, "e"), &Value::Number(5.0)));
    assert_eq!(number(&c, "e"), 5.0);
    assert_eq!(c.random_root_values(id(&c, "e")), Some(vec![2.0]));
    assert!(c.set_random_element(id(&c, "e"), &Value::Number(4.0)));
    assert_eq!(number(&c, "e"), 5.0);
    assert!(c.set_random_element(id(&c, "P"), &Value::Point { x: 7.0, y: 7.0 }));
    assert_eq!(c.value(id(&c, "P")), Value::Point { x: 7.0, y: 7.0 });
    // a saved position comes back
    assert!(c.set_random_root_values(id(&c, "e"), &[3.0], true));
    assert_eq!(number(&c, "e"), 7.0);
    let l = id(&c, "l");
    assert!(!c.set_random_element(l, &Value::Number(5.0)));
}

fn point(c: &Construction, label: &str) -> Option<(f64, f64)> {
    match c.value(c.id(label).unwrap()) {
        Value::Point { x, y } => Some((x, y)),
        Value::HomogeneousPoint { x, y, z } => Some((x / z, y / z)),
        _ => None,
    }
}

#[test]
fn normal_binomial_and_poisson_numbers() {
    // `CommandsTest.cmdRandomNormal` (rounded), `cmdRandomBinomial` and
    // `cmdRandomPoisson`, each with a new seed
    let c = seeded("a = RandomNormal(42, 4)");
    assert!((number(&c, "a") - 46.56762).abs() < 1e-5);
    assert_eq!(number(&seeded("b = RandomBinomial(42, 0.05)"), "b"), 1.0);
    assert_eq!(number(&seeded("p = RandomPoisson(42)"), "p"), 46.0);
    let mut c = seeded(
        "n = 1\nb = RandomBinomial(10, 0.5) + 0 n\np = RandomPoisson(3) + 0 n\nq = RandomPoisson(250) + 0 n",
    );
    for k in 0..200 {
        c.set_number(c.id("n").unwrap(), f64::from(k)).unwrap();
        let b = number(&c, "b");
        assert!((0.0..=10.0).contains(&b) && b.fract() == 0.0, "{b}");
        let (p, q) = (number(&c, "p"), number(&c, "q"));
        assert!(
            p >= 0.0 && p.fract() == 0.0 && q > 100.0 && q.fract() == 0.0,
            "{p} {q}"
        );
    }
    // a negative deviation or probability and a mean that is not positive
    let c = seeded("a = RandomNormal(0, -1)\nb = RandomBinomial(5, -0.1)\np = RandomPoisson(0)");
    for label in ["a", "b", "p"] {
        assert!(number(&c, label).is_nan(), "{label}");
    }
}

#[test]
fn binomial_trials_are_bounded() {
    let c = seeded("b = RandomBinomial(10^12, 0.5)\nn = RandomBinomial(-3, 0.5)");
    assert!(number(&c, "b").is_nan());
    assert_eq!(number(&c, "n"), 0.0);
}

#[test]
fn a_random_polynomial_draws_again_at_every_update() {
    let mut c = seeded("d = 3\nf = RandomPolynomial(d, -4, 4)");
    // the values at a few places tell the polynomials apart
    let text = |c: &Construction| {
        let f = c.id("f").unwrap();
        format!("{:?}", [0.5, 1.5, 2.5, 3.5].map(|x| c.function_value(f, x)))
    };
    let first = text(&c);
    let mut seen = std::collections::HashSet::from([first.clone()]);
    for k in 0..20 {
        c.set_number(c.id("d").unwrap(), 3.0 + f64::from(k % 2) * 0.5)
            .unwrap();
        seen.insert(text(&c));
    }
    assert!(seen.len() > 10, "{seen:?}");
    // `UpdateConstruction` draws again too
    let before = text(&c);
    assert!(c.redraw_random_numbers());
    assert_ne!(text(&c), before);
    // degree past the bound, empty and undefined ranges
    let c = seeded(
        "f = RandomPolynomial(10^9, 0, 1)\ng = RandomPolynomial(2, 0, 0)\nh = RandomPolynomial(2, 0.2, 0.8)",
    );
    for label in ["f", "g", "h"] {
        assert_eq!(c.value(c.id(label).unwrap()), Value::Undefined, "{label}");
    }
}

#[test]
fn a_random_point_lies_in_its_region() {
    let mut c = seeded(
        "n = 1\nc = Circle((1, 2), n + 1)\ne = Ellipse((0, 0), (4, 0), 5)\np = Polygon((0, 0), (4, 0), (0, 3))\nl = {(0, 0), (2, 0), (2, 2), (0, 2)}\nA = RandomPointIn(c)\nB = RandomPointIn(e)\nC = RandomPointIn(p)\nD = RandomPointIn(l)\nE = RandomPointIn(-1, 1, 5, 6 n)",
    );
    for k in 0..50 {
        c.set_number(c.id("n").unwrap(), 1.0 + f64::from(k) * 1e-3)
            .unwrap();
        let n = number(&c, "n");
        let (x, y) = point(&c, "A").unwrap();
        assert!((x - 1.0).hypot(y - 2.0) <= n + 1.0, "A {x} {y}");
        let (x, y) = point(&c, "E").unwrap();
        assert!(
            (-1.0..=1.0).contains(&x) && (5.0..=6.0 * n).contains(&y),
            "E {x} {y}"
        );
    }
    let (x, y) = point(&c, "B").unwrap();
    assert!(x.hypot(y) + (x - 4.0).hypot(y) <= 10.0 + 1e-9, "B {x} {y}");
    let (x, y) = point(&c, "C").unwrap();
    assert!(
        x >= 0.0 && y >= 0.0 && 3.0 * x + 4.0 * y <= 12.0 + 1e-9,
        "C {x} {y}"
    );
    let (x, y) = point(&c, "D").unwrap();
    assert!(
        (0.0..=2.0).contains(&x) && (0.0..=2.0).contains(&y),
        "D {x} {y}"
    );
    let before = point(&c, "C");
    assert!(c.redraw_random_numbers());
    assert_ne!(point(&c, "C"), before);
    // the four numbers are the bounds of x, then of y (`(0, 1)` in the reference)
    assert_eq!(
        point(&seeded("P = RandomPointIn(0, 0, 1, 1)"), "P"),
        Some((0.0, 1.0))
    );
}

#[test]
fn a_random_point_takes_a_given_point_inside() {
    let mut c = seeded(
        "p = Polygon((0, 0), (4, 0), (0, 3))\nC = RandomPointIn(p)\nB = RandomPointIn(0, 1, 0, 1)",
    );
    let id = |c: &Construction, l: &str| c.id(l).unwrap();
    assert!(c.set_random_root_values(id(&c, "C"), &[1.0, 1.0], false));
    assert_eq!(point(&c, "C"), Some((1.0, 1.0)));
    assert_eq!(c.random_root_values(id(&c, "C")), Some(vec![1.0, 1.0]));
    // outside: `SetValue` changes nothing, a file that loads draws again
    assert!(c.set_random_root_values(id(&c, "C"), &[5.0, 5.0], false));
    assert_eq!(point(&c, "C"), Some((1.0, 1.0)));
    assert!(c.set_random_root_values(id(&c, "C"), &[5.0, 5.0], true));
    assert_ne!(point(&c, "C"), Some((1.0, 1.0)));
    // the box keeps a point strictly inside
    assert!(c.set_random_root_values(id(&c, "B"), &[0.5, 0.25], false));
    assert_eq!(point(&c, "B"), Some((0.5, 0.25)));
    assert!(c.set_random_root_values(id(&c, "B"), &[1.0, 0.25], false));
    assert_eq!(point(&c, "B"), Some((0.5, 0.25)));
}

#[test]
fn the_rejection_search_of_a_flat_polygon_is_bounded() {
    // the reference searches without end; here the point is undefined
    let c = seeded("p = Polygon((0, 0), (1, 1), (2, 2))\nP = RandomPointIn(p)");
    assert_eq!(point(&c, "P"), None);
}

#[test]
fn shuffle_and_sample() {
    let mut c = seeded("n = 1\nl = Shuffle(1..10)\ns = Sample({3, 5, 7}, 2)\nr = Sample({3, 5}, 6, true)\nt = Sample({3}, 2) + 0 n");
    // `RedefineTest.setValueShouldChangeShuffle`
    assert_eq!(numbers(&c, "l"), [8., 7., 3., 2., 6., 10., 4., 1., 5., 9.]);
    let mut sorted = numbers(&c, "s");
    assert_eq!(sorted.len(), 2);
    sorted.sort_by(f64::total_cmp);
    assert!(sorted.windows(2).all(|w| w[0] < w[1]));
    assert!(numbers(&c, "r").iter().all(|v| *v == 3.0 || *v == 5.0));
    assert_eq!(numbers(&c, "r").len(), 6);
    assert!(c.elements(c.id("t").unwrap()).is_none_or(|e| e.is_empty()));
    // `SetValue`: equal elements first, the missing ones drawn after them
    let l = c.id("l").unwrap();
    let given = [1., 2., 3., 4., 5., 6., 7., 11., 9., 10.];
    assert!(c.set_random_root_values(l, &given, false));
    assert_eq!(numbers(&c, "l"), [1., 2., 3., 4., 5., 6., 7., 9., 10., 8.]);
    // another length changes nothing
    assert!(!c.set_random_root_values(l, &[1.0], false));
    assert_eq!(numbers(&c, "l"), [1., 2., 3., 4., 5., 6., 7., 9., 10., 8.]);
    // numbers as arguments make the list (`wrapInList`)
    let c = seeded("l = Shuffle(1, 2, 3, 4, 5, 6, 7, 8, 9, 10)");
    assert_eq!(numbers(&c, "l"), [8., 7., 3., 2., 6., 10., 4., 1., 5., 9.]);
    let mut c = seeded("");
    assert!(script::exec(&mut c, "m = Shuffle({1}, {2})").is_err());
}

#[test]
fn a_random_point_in_separate_points() {
    // the points make the same polygon as a list of them, so the draws agree
    let a = seeded("A = (0, 0)\nB = (2, 0)\nC = (2, 2)\nP = RandomPointIn(A, B, C, (0, 2))");
    let b = seeded("l = {(0, 0), (2, 0), (2, 2), (0, 2)}\nP = RandomPointIn(l)");
    assert_eq!(point(&a, "P"), point(&b, "P"));
    let (x, y) = point(&a, "P").unwrap();
    assert!(
        (0.0..=2.0).contains(&x) && (0.0..=2.0).contains(&y),
        "P {x} {y}"
    );
    // two points are no form of the command
    let mut c = seeded("A = (0, 0)\nB = (2, 0)");
    assert!(script::exec(&mut c, "P = RandomPointIn(A, B)").is_err());
}
