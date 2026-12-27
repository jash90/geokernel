//! The marks that tell where an object has read the moving point of a locus.

use crate::kernel::Construction;
use crate::script::{exec, load};

fn document(path: &str, param: &str) -> Construction {
    let point = format!("P = Point(f, {param})");
    let lines = [
        "A = (1, 1)",
        path,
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
    // A dyadic parameter on a horizontal segment projects to itself
    // exactly, including the point's path parameter.
    let stationary = || document("f = Segment(A, (3, 1))", "0.5");
    let mut c = stationary();
    c.set_number(c.id("k").unwrap(), 2.0).unwrap();
    exec(&mut c, "M = Locus(X, P)").unwrap();
    let mut replayed = stationary();
    replayed.carry_tangents_from(&c, &[]);
    for c in [&c, &replayed] {
        assert!(c.list_paths.placements.is_empty());
        assert_eq!(c.list_paths.seen.capacity(), 0);
    }
}

#[test]
fn the_complete_path_state_decides_whether_a_projection_needs_a_mark() {
    // At 0.3, a round trip on the hyperbola can change t by one ulp
    // while leaving x and y identical. The platform math library decides.
    let mut c = load(
        "A = (1, 1)\nf = Hyperbola(A, (4, 2), 1)\nP = Point(f, 0.3)\n\
                      k = 1\nX = (x(P) + k, y(P))",
    )
    .unwrap();
    let p = c.id("P").unwrap();
    let mut expected = Vec::new();
    for label in ["L", "M"] {
        let before = c.path_state(p).unwrap();
        let projected = c.project_locus_driver(c.id("f").unwrap(), before);
        let owner = exec(&mut c, &format!("{label} = Locus(X, P)"))
            .unwrap()
            .unwrap();
        assert_eq!(c.path_state(p), Some(projected));
        if projected != before {
            expected.push((owner, p, before));
        }
        assert_eq!(c.list_paths.placements, expected);
        assert_eq!(c.list_paths.seen.capacity() == 0, expected.is_empty());
        c.set_number(c.id("k").unwrap(), 2.0).unwrap();
    }
}

#[test]
fn an_object_computed_after_the_locus_is_marked() {
    let mut c = document("f = Hyperbola(A, (4, 2), 1)", "0.0004");
    let [x, y, k] = ["X", "Y", "k"].map(|label| c.id(label).unwrap());
    assert_eq!(c.list_paths.seen.get(x.0), Some(&0));
    assert_eq!(c.list_paths.seen.get(y.0), None);
    c.set_number(k, 2.0).unwrap();
    assert_eq!(c.list_paths.seen[x.0], 1);
}
