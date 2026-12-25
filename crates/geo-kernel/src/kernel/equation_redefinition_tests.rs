//! A typed conic is redefined in place, on the record it has.

use crate::kernel::Construction;
use crate::script::{exec, load};

fn redefined() -> Construction {
    let mut c = load("k = 2\ne: x^2 + k y^2 = 4").unwrap();
    exec(&mut c, "e: x^2 + k y^2 = 5").unwrap();
    c
}

fn assert_conic(c: &Construction, y_squared: f64, text: &str) {
    let e = c.id("e").unwrap();
    assert_eq!(
        c.equation_coefficient_values(e).unwrap(),
        [1.0, 0.0, y_squared, 0.0, 0.0, -5.0]
    );
    assert_eq!(c.formatted_equation(e).as_deref(), Some(text));
}

#[test]
fn the_parameter_of_a_redefined_conic_moves_it() {
    let mut c = redefined();
    c.set_number(c.id("k").unwrap(), 1.0).unwrap();
    assert_conic(&c, 1.0, "x² + 1 y² = 5");
}

/// The next object gets the number the staged equation had.
#[test]
fn the_object_made_after_a_redefined_conic_does_not_read_its_parameter() {
    let mut c = redefined();
    exec(&mut c, "A = (3, 3)").unwrap();
    let (k, e) = (c.id("k").unwrap(), c.id("e").unwrap());
    assert_eq!(c.direct_dependents(k).collect::<Vec<_>>(), [e]);
    // not a cycle
    exec(&mut c, "k = x(A)").unwrap();
    assert_conic(&c, 3.0, "x² + 3 y² = 5");
}
