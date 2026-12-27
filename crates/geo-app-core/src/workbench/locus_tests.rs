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
        // The reference reads a file for these steps: the curve is that of a
        // locus recalculated twice, whatever the number of moves was.
        let mut opened = Workbench::default();
        opened
            .load_bytes(&w.export_ggb(None).unwrap(), "moved.ggb")
            .unwrap();
        let read = points(&opened);
        assert!(w.undo());
        assert_eq!(points(&w), read, "undo after {moves} moves");
        assert!(w.redo());
        assert_eq!(points(&w), read, "redo after {moves} moves");
    }
}

/// The construction of `tangentlocus-incident-001`: `P` comes onto the circle,
/// where both tangents are the same line.
#[test]
fn a_locus_over_the_second_tangent_survives_a_point_on_the_circle() {
    let mut w = Workbench::from_script(
        "k = 2\na = Slider(0, 6, 0.1)\nO = (0, 0)\nc = Circle(O, 1)\n\
         P = (k cos(a), k sin(a))\ng = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\n\
         S = Reflect(Q, g_2)\nL = Locus(R, a)\nM = Locus(S, a)\nZ = (5, 5)\n",
    )
    .unwrap();
    let loci = |w: &Workbench| {
        let c = w.construction();
        ["L", "M"].map(|label| c.locus(c.id(label).unwrap()).unwrap().points.to_vec())
    };
    let sizes = |loci: &[Vec<_>; 2]| [loci[0].len(), loci[1].len()];
    let set = |w: &mut Workbench, k| w.set_number(w.construction().id("k").unwrap(), k);

    let outside = loci(&w);
    assert!(set(&mut w, 1.0));
    let touching = loci(&w);
    assert_eq!((sizes(&outside), sizes(&touching)), ([411, 396], [409; 2]));

    // the journal is replayed
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_eq!(loci(&w), touching);
    // Tangents made with P on the circle hide the second one, and with it the
    // locus over it. The steps make them so (`tangentlocus-redone-001`).
    let hidden = [touching[0].clone(), Vec::new()];
    assert!(w.undo());
    assert_eq!(loci(&w), hidden);
    assert!(w.undo());
    assert_eq!(loci(&w), outside);
    assert!(w.redo());
    assert_eq!(loci(&w), hidden);

    // So does opening a file, until P leaves the circle
    // (`tangentlocus-reopened-001`).
    let bytes = w.export_ggb(None).unwrap();
    let mut w = Workbench::default();
    w.load_bytes(&bytes, "touching.ggb").unwrap();
    assert_eq!(loci(&w), hidden);
    assert!(set(&mut w, 2.0));
    assert_eq!(loci(&w), outside);
    assert!(set(&mut w, 1.0));
    assert_eq!(loci(&w), touching);
}

/// The first move defines the pair of tangents and the second one fixes its
/// order: both stay entries of their own, and all later moves become one.
#[test]
fn a_locus_keeps_its_tangent_when_moves_of_the_slider_are_merged() {
    let mut w = Workbench::from_script(
        "a = Slider(-5, 5, 0.1)\nO = (0, 0)\nc = Circle(O, 1)\nP = (a + 2, 0.5)\n\
         g = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\nZ = (5, 5)\n",
    )
    .unwrap();
    let set = |w: &mut Workbench, a| w.set_number(w.construction().id("a").unwrap(), a);
    let points = |w: &Workbench| {
        let c = w.construction();
        c.locus(c.id("L").unwrap()).unwrap().points.to_vec()
    };
    // the file makes the pair with P inside the circle
    assert!(set(&mut w, -2.0));
    let bytes = w.export_ggb(None).unwrap();
    let mut w = Workbench::default();
    w.load_bytes(&bytes, "inside.ggb").unwrap();
    let entries = w.log.len();
    for a in [0.0, 1.0, 1.5, 2.0, 1.0] {
        assert!(set(&mut w, a));
    }
    assert_eq!(w.log.len(), entries + 3, "the later moves are one entry");
    w.run_line("L = Locus(R, a)").unwrap();
    let live = points(&w);
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_eq!(points(&w), live);
}

/// A new locus moves its point to another place. When a later line of the same
/// input fails, the locus goes and the point is where it was.
#[test]
fn a_failed_line_puts_the_moving_point_back() {
    let mut w = Workbench::from_script(
        "A = (1, 1)\nB = (4, 2)\nr = 1\nf = Hyperbola(A, B, r)\nP = Point(f, 0.0004)\n\
         X = (x(P) + 1, y(P))\n",
    )
    .unwrap();
    let place = |w: &Workbench| w.construction().value(w.construction().id("P").unwrap());
    let fail_after = |w: &mut Workbench, line: &str| {
        let lines = [line.to_owned(), "C = Foo(".to_owned()];
        assert!(w.exec_lines(&lines, false).is_err());
    };
    let at_parameter = place(&w);
    fail_after(&mut w, "L = Locus(X, P)");
    assert_eq!(place(&w), at_parameter);
    w.run_line("L = Locus(X, P)").unwrap();
    let moved = place(&w);
    assert_ne!(moved, at_parameter);
    for line in ["C = (3, 3)", "M = Locus(X, P)", "r = 0.75"] {
        fail_after(&mut w, line);
        assert_eq!(place(&w), moved, "{line}");
    }
}
