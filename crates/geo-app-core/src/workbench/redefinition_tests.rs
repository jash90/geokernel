//! An object typed again follows the numbers its new line reads.

use super::*;

fn typed_again() -> Workbench {
    let mut w = Workbench::default();
    for line in ["k = 2", "e: x^2 + k y^2 = 4", "e: x^2 + k y^2 = 5"] {
        w.run_line(line).unwrap();
    }
    w
}

/// The equation of the conic once its number is set.
fn equation_at(w: &mut Workbench, k: f64) -> String {
    assert!(w.set_number(w.construction().id("k").unwrap(), k));
    let c = w.construction();
    c.formatted_equation(c.id("e").unwrap()).unwrap()
}

#[test]
fn a_conic_typed_again_follows_its_number() {
    let mut w = typed_again();
    assert_eq!(equation_at(&mut w, 1.0), "x² + 1 y² = 5");
    // the redo types the conic again
    assert!(w.undo() && w.undo() && w.redo());
    assert_eq!(equation_at(&mut w, 1.0), "x² + 1 y² = 5");
}

#[test]
fn deleting_the_number_of_a_conic_typed_again_keeps_a_later_point() {
    let mut w = typed_again();
    w.run_line("A = (3, 3)").unwrap();
    assert!(w.delete(w.construction().id("k").unwrap()));
    let c = w.construction();
    assert_eq!(c.ids().map(|id| c.label(id)).collect::<Vec<_>>(), ["A"]);
}

#[test]
fn an_angle_typed_again_as_a_slider_follows_its_end() {
    let mut w = Workbench::default();
    for line in ["k = 2", "β = 0°", "α = 2°", "α = Slider(β, k)"] {
        w.run_line(line).unwrap();
    }
    for (label, value) in [("α", 1.5), ("k", 1.0)] {
        assert!(w.set_number(w.construction().id(label).unwrap(), value));
    }
    let c = w.construction();
    assert_eq!(c.value(c.id("α").unwrap()), Value::Number(1.0));
}
