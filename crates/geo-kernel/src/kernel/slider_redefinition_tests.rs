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

/// `CmdSlider` sets the interval of the angle that is there, which cuts its
/// value as any later one does.
#[test]
fn an_angle_typed_as_a_slider_keeps_its_value() {
    let mut c = load("a = 0°\nb = 40°\nk = 90°\nα = 30°\nβ = 2 α").unwrap();
    for (interval, value) in [("a, k", "30°"), ("b, k", "40°"), ("a, k", "40°")] {
        exec(&mut c, &format!("α = Slider({interval})")).unwrap();
        let value = c.numeric_value(value).unwrap();
        assert_number(&c, "α", value);
        assert_number(&c, "β", 2.0 * value);
    }
}

#[test]
fn an_angle_becomes_a_slider_between_newer_ends() {
    let mut c = load("α = 2°\nm = 2").unwrap();
    exec(&mut c, "α = Slider(0°, m, 15°)").unwrap();
    assert_dependents(&c, "m", &["α"]);
    set(&mut c, "m", 0.01);
    assert_number(&c, "α", 0.01);
}

#[test]
fn assigning_an_angle_slider_to_a_number_leaves_no_dependent_at_its_ends() {
    let mut c = load("m = 2\nα = 2\nβ = 2 α").unwrap();
    // Desktop 112919f: processReplace copies the starting value, even
    // with an existing reader. The temporary angle never owns the label.
    let count = c.len();
    assert_eq!(exec(&mut c, "α = Slider(0°, m, 15°)").unwrap(), None);
    assert_eq!(c.len(), count);
    assert_eq!(c.kind(id(&c, "α")), crate::Kind::Number);
    assert!(!c.has_slider_bounds(id(&c, "α")));
    assert_number(&c, "α", 0.);
    assert_number(&c, "β", 0.);
    assert_dependents(&c, "m", &[]);
    set(&mut c, "m", 1.0);
    assert_number(&c, "β", 0.);
    // The failed form must also roll back its anonymous endpoints.
    exec(&mut c, "α = Slider(0°, bogus, 15°)").unwrap_err();
    assert_eq!(c.len(), count);
    assert_dependents(&c, "m", &[]);
    assert_number(&c, "α", 0.);
}

#[test]
fn a_number_typed_over_its_slider_follows_the_end_it_reads() {
    let mut c = load("b = 0\nk = 2\na = Slider(b, k)").unwrap();
    exec(&mut c, "a = 2 b").unwrap();
    assert_dependents(&c, "k", &[]);
    assert_dependents(&c, "b", &["a"]);
    set(&mut c, "b", 3.0);
    assert_number(&c, "a", 6.0);
}

#[test]
fn the_ends_of_a_slider_know_whether_it_still_reads_them() {
    let mut c = load("b = 0\nk = 2\na = Slider(b, k)").unwrap();
    // a constant is staged as a free number while an end is undefined
    exec(&mut c, "b = ?").unwrap();
    exec(&mut c, "a = 1.5").unwrap();
    let a = id(&c, "a");
    for end in ["b", "k"].map(|label| id(&c, label)) {
        let listed = c.direct_dependents(end).any(|child| child == a);
        assert_eq!(listed, c.reads(a).contains(&end), "{}", c.label(end));
    }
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
