//! A slider that is typed again leaves the ends it had.

use crate::kernel::{Construction, Id};
use crate::script::{exec, load};

fn id(c: &Construction, label: &str) -> Id {
    c.id(label).unwrap()
}

fn set(c: &mut Construction, label: &str, value: f64) {
    c.set_number(id(c, label), value).unwrap();
}

fn assert_number(c: &Construction, label: &str, value: f64) {
    assert_eq!(c.number(id(c, label)), Some(value), "{label}");
}

fn assert_dependents(c: &Construction, label: &str, dependents: &[&str]) {
    let found: Vec<_> = c.direct_dependents(id(c, label)).collect();
    let expected: Vec<_> = dependents.iter().map(|label| id(c, label)).collect();
    assert_eq!(found, expected, "{label}");
}

#[test]
fn an_angle_slider_typed_again_follows_its_new_end() {
    let mut c = load("k = 2\nm = 1.5\nβ = 0°\nα = Slider(β, k)").unwrap();
    exec(&mut c, "α = Slider(β, m)").unwrap();
    assert_dependents(&c, "k", &[]);
    assert_dependents(&c, "m", &["α"]);
    set(&mut c, "α", 1.0);
    set(&mut c, "k", 0.25);
    assert_number(&c, "α", 1.0);
    set(&mut c, "m", 0.5);
    assert_number(&c, "α", 0.5);
}

#[test]
fn a_refused_angle_slider_leaves_no_dependent_at_its_ends() {
    let mut c = load("m = 2\nα = 2°").unwrap();
    exec(&mut c, "α = Slider(0°, m, 15°)").unwrap_err();
    assert_dependents(&c, "m", &[]);
    set(&mut c, "m", 1.0);
}

/// An end acts on them through the value of its slider alone.
#[test]
fn an_optimizer_and_a_locus_do_not_watch_the_ends_of_an_angle_slider() {
    let c = load(
        "k = 4\nβ = 0°\nα = Slider(β, k)\ns = Slider(0, 3)\n\
         f = -(s - 1)^2 + α\nM = Maximize(f, s)\n\
         Q = (s, α)\nL = Locus(Q, s)",
    )
    .unwrap();
    assert_dependents(&c, "k", &["α"]);
}
