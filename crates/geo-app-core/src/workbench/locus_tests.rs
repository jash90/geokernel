//! Loci after the journal is replayed.

use super::*;

/// The journal keeps one entry for several moves of the same point, so a
/// rebuild updates the locus less often than the session did.
#[test]
fn deleting_an_unrelated_point_keeps_a_locus_through_a_tangent() {
    let src = "a = Slider(-5, 5, 0.1)\nO = (0, 0)\nc = Circle(O, 1)\nP = (a + 2, 0.5)\n\
               g = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\nL = Locus(R, a)\nZ = (5, 5)\n";
    for moves in 1..=3 {
        let mut w = Workbench::from_script(src).unwrap();
        let entries = w.log.len();
        for i in 1..=moves {
            let q = w.construction().id("Q").unwrap();
            assert!(w.move_point(q, 1.0, f64::from(i)));
        }
        assert_eq!(w.log.len(), entries + 1, "the moves are one entry");
        let points = |w: &Workbench| {
            let c = w.construction();
            c.locus(c.id("L").unwrap()).unwrap().points.clone()
        };
        let live = points(&w);
        assert!(w.delete(w.construction().id("Z").unwrap()));
        assert_eq!(points(&w), live, "deletion after {moves} moves");
        assert!(w.undo());
        assert_eq!(points(&w), live, "undo after {moves} moves");
        assert!(w.redo());
        assert_eq!(points(&w), live, "redo after {moves} moves");
    }
}
