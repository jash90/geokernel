//! The marks that tell where an object has read the moving point of a locus.

use crate::kernel::Construction;
use crate::script::{exec, load};

fn document(param: &str) -> Construction {
    let point = format!("P = Point(f, {param})");
    let lines = [
        "A = (1, 1)",
        "f = Hyperbola(A, (4, 2), 1)",
        &point,
        "k = 1",
        "X = (x(P) + k, y(P))",
        "L = Locus(X, P)",
        "Y = (x(P), k)",
    ];
    load(&lines.join("\n")).unwrap()
}

#[test]
fn a_document_without_a_moved_point_keeps_no_marks() {
    let mut c = document("0.3");
    c.set_number(c.id("k").unwrap(), 2.0).unwrap();
    exec(&mut c, "M = Locus(X, P)").unwrap();
    let mut replayed = document("0.3");
    replayed.carry_tangents_from(&c, &[]);
    for c in [&c, &replayed] {
        assert!(c.list_paths.placements.is_empty());
        assert_eq!(c.list_paths.seen.capacity(), 0);
    }
}

#[test]
fn an_object_computed_after_the_locus_is_marked() {
    let mut c = document("0.0004");
    let [x, y, k] = ["X", "Y", "k"].map(|label| c.id(label).unwrap());
    assert_eq!(c.list_paths.seen.get(x.0), Some(&0));
    assert_eq!(c.list_paths.seen.get(y.0), None);
    c.set_number(k, 2.0).unwrap();
    assert_eq!(c.list_paths.seen[x.0], 1);
}
