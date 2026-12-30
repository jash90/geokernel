//! A new locus moves its point to another place, which the objects below read
//! only when they are computed again. After a deletion everything else is as
//! it was (recordings `locusdriver`).

use super::*;
use crate::interact::ViewTransform;
use geo_kernel::svg::View;

const PATHS: [&str; 2] = [
    "c = Circle(A, 2)\nE = Point(c)\nF = Midpoint(E, B)\nf = Locus(F, E)",
    "f = Hyperbola(A, B, 1)",
];

/// Two points on the path `f`, what reads them, and `Z`, which nothing reads.
fn document(path: &str) -> Workbench {
    Workbench::from_script(&format!(
        "A = (1, 1)\nB = (4, 2)\n{path}\nP = Point(f, 0.0004)\nQ = Point(f, 0.9996)\n\
         X = (x(P) + 1, y(P))\nV = (x(Q) + 1, y(Q))\nJ = (0, 0)\nj = Circle(J, 1)\n\
         S = Point(j)\nZ = (5, 5)\n"
    ))
    .unwrap()
}

/// The value of every object but `but`, and the points of the loci.
fn state(w: &Workbench, but: &[&str]) -> Vec<(String, String)> {
    let c = w.construction();
    let shown = w.object_ids().filter(|&id| !but.contains(&c.label(id)));
    shown
        .map(|id| {
            let points = c.locus(id).map(|locus| locus.points.clone());
            let value = format!("{:?} {points:?}", c.value(id));
            (c.label(id).to_owned(), value)
        })
        .collect()
}

fn delete(w: &mut Workbench, label: &str) {
    assert!(w.delete(w.construction().id(label).unwrap()));
}

fn assert_same(w: &Workbench, live: &[(String, String)], but: &[&str], when: &str) {
    let now = state(w, but);
    let labels = |state: &[(String, String)]| -> Vec<_> {
        state.iter().map(|(label, _)| label.clone()).collect()
    };
    assert_eq!(labels(&now), labels(live), "{when}");
    for (now, live) in now.iter().zip(live) {
        assert!(now.1 == live.1, "{when}: {} is another", live.0);
    }
}

fn at_parameter(w: &mut Workbench) {
    w.run_line("UpdateConstruction()").unwrap();
}

fn run(w: &mut Workbench, lines: &str) {
    for line in lines.lines() {
        match line.trim() {
            "UpdateConstruction()" => at_parameter(w),
            line => w.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}")),
        }
    }
}

/// Everything stays when `Z` goes, and once more when `J2` does.
fn deletion_keeps(lines: &str) {
    for path in PATHS {
        let mut w = document(path);
        run(&mut w, lines);
        run(&mut w, "J2 = (7, 7)");
        let but = ["Z", "J2"];
        let live = state(&w, &but);
        delete(&mut w, "Z");
        assert_same(&w, &live, &but, "after a deletion");
        delete(&mut w, "J2");
        assert_same(&w, &live, &but, "after two deletions");
    }
}

#[test]
fn a_function_keeps_the_place_of_the_point_it_read() {
    deletion_keeps("L = Locus(X, P)\ng(x) = x(P) x\nY = (g(1), 0)\nUpdateConstruction()");
}

#[test]
fn a_function_made_after_the_locus_keeps_the_place() {
    deletion_keeps("L = Locus(X, P)\ng(x) = x(P) x\nY = (g(1), 0)");
}

#[test]
fn an_object_in_a_list_keeps_the_place() {
    deletion_keeps("l = {Circle(P, 1)}\nH = Center(Element(l, 1))\nL = Locus(X, P)");
}

#[test]
fn an_object_below_two_points_keeps_both_places() {
    deletion_keeps("N = Locus(V, Q)\nY = (x(P), x(Q))\nUpdateConstruction()\nL = Locus(X, P)");
    deletion_keeps("N = Locus(V, Q)\nY = (x(P), x(Q))\nL = Locus(X, P)");
}

#[test]
fn a_free_point_on_a_path_below_the_point_stays() {
    for line in ["H = Point(d)", "H = PointIn(d)"] {
        deletion_keeps(&format!(
            "L = Locus(X, P)\nUpdateConstruction()\nd = Circle(P, 1)\n{line}"
        ));
        deletion_keeps(&format!("d = Circle(P, 1)\n{line}\nL = Locus(X, P)"));
    }
}

#[test]
fn a_tangent_stays_undefined() {
    deletion_keeps("K = (3.5, 2.5)\no = Circle(K, 2.405)\ng = Tangent(P, o)\nL = Locus(X, P)");
}

/// The replay starts without the window that the loci were sampled in.
#[test]
fn a_locus_sampled_in_a_view_keeps_the_place() {
    let view = View {
        xmin: -6.0,
        xmax: 10.0,
        ymin: -5.0,
        ymax: 7.0,
    };
    let view = ViewTransform::new(view, 800.0, 600.0);
    for path in PATHS {
        let mut w = document(path);
        w.set_locus_view(view);
        run(
            &mut w,
            "R = S + (x(P), 1)\nO = Locus(R, S)\nU = Point(O, 0.25)\nL = Locus(X, P)",
        );
        let live = state(&w, &["Z"]);
        delete(&mut w, "Z");
        w.set_locus_view(view);
        assert_same(&w, &live, &["Z"], "after a deletion");
    }
}

/// The path of the second moved point depends on the first one.
#[test]
fn a_moved_point_on_a_path_below_another_one_keeps_its_places() {
    for lines in [
        "h = Hyperbola(A, X, 1)\nW = Point(h, 0.0004)\nT = (x(W) + 1, y(P))\n\
         L = Locus(X, P)\nM = Locus(T, W)\nY = (x(W), x(P))",
        "h = Hyperbola(A, X, 1)\nW = Point(h, 0.0004)\nT = (x(W) + 1, y(P))\n\
         M = Locus(T, W)\nL = Locus(X, P)\nY = (x(W), x(P))",
    ] {
        deletion_keeps(lines);
    }
}

/// What the edit changes is computed with the point where it stands now.
#[test]
fn a_filled_cell_updates_what_reads_it_together_with_the_point() {
    for path in PATHS {
        let mut w = document(path);
        run(
            &mut w,
            "A1 = 1\nY = (x(P) + A1, 0)\nD = (x(P), 1)\nL = Locus(X, P)",
        );
        let x = |w: &Workbench, label| {
            let c = w.construction();
            c.point(c.id(label).unwrap()).unwrap().0
        };
        let (place, before) = (x(&w, "P"), x(&w, "D"));
        assert_ne!(place, before);
        let live = state(&w, &["A1", "Y"]);
        run(&mut w, "FillRow(1, {3})");
        assert_eq!(x(&w, "Y"), place + 3.0);
        assert_same(&w, &live, &["A1", "Y"], "after a fill");
        let live = state(&w, &["Z"]);
        delete(&mut w, "Z");
        assert_same(&w, &live, &["Z"], "after a fill and a deletion");
    }
}

/// The view traces the curve anew, and a parameter means another place there.
/// The locus can be made before the view is known.
#[test]
fn a_point_on_a_curve_traced_in_a_view_stays() {
    let view = View {
        xmin: -6.0,
        xmax: 10.0,
        ymin: -5.0,
        ymax: 7.0,
    };
    let view = ViewTransform::new(view, 800.0, 600.0);
    let place = |w: &Workbench| {
        let c = w.construction();
        c.point(c.id("P").unwrap()).unwrap()
    };
    let mut w = Workbench::from_script(
        "f: x^3 + y^3 - 3x y = 0.1\nP = Point(f, 0.3)\nX = (x(P) + 1, y(P))\n",
    )
    .unwrap();
    let (x, y) = place(&w);
    let assert_there = |w: &Workbench, when: &str| {
        let now = place(w);
        assert!((now.0 - x).hypot(now.1 - y) < 1e-6, "{when}: {now:?}");
    };
    run(&mut w, "L = Locus(X, P)");
    w.set_locus_view(view);
    run(&mut w, "M = Locus(X, P)");
    assert_there(&w, "after the loci");
    at_parameter(&mut w);
    assert_there(&w, "after an update");
    let file = w.export_ggb(None).unwrap();
    let mut opened = Workbench::default();
    opened.load_bytes(&file, "own.ggb").unwrap();
    assert_eq!(opened.file_import_losses(), (0, 0));
    assert_there(&opened, "in its own file");
}

#[test]
fn a_random_number_that_read_the_point_is_not_drawn_again() {
    for path in PATHS {
        let mut w = document(path);
        run(&mut w, "r = x(P) random()\nL = Locus(X, P)");
        w.undo();
        w.redo();
        let live = state(&w, &["Z"]);
        delete(&mut w, "Z");
        assert_same(&w, &live, &["Z"], "after a deletion");
    }
}

/// A file has a window of its own, but a point on an implicit curve stays
/// where the one that is shown puts it (recorded).
#[test]
fn the_shown_window_wins_over_the_one_of_the_file() {
    let mut w = Workbench::from_script(
        "$samplingView(-0.5, 3.96, -0.735, 3, 200, 200)\nc: x^3 + y^3 = 8\nA = Point(c)",
    )
    .unwrap();
    let view = View {
        xmin: -8.92,
        xmax: 8.92,
        ymin: -7.47,
        ymax: 7.47,
    };
    w.set_view(ViewTransform::new(view, 892.0, 747.0));
    let assert_there = |w: &Workbench, when: &str| {
        let c = w.construction();
        let (x, y) = c.point(c.id("A").unwrap()).unwrap();
        assert!((x - 3.02).hypot(y + 2.69) < 0.01, "{when}: ({x}, {y})");
    };
    w.move_point(w.construction().id("A").unwrap(), 3.0, -2.7);
    assert_there(&w, "after the move");
    run(&mut w, "Z = (1, 1)");
    w.undo();
    assert_there(&w, "after the undo");
    w.redo();
    assert_there(&w, "after the redo");
    delete(&mut w, "Z");
    assert_there(&w, "after the deletion");
}

/// A zoom samples a locus anew and moves the point on it. A deletion leaves
/// the point there, and an undo puts it where it was when the step was stored
/// (recorded).
#[test]
fn a_point_on_a_locus_keeps_its_place_after_a_zoom() {
    let script = "$samplingView(-8.92, 8.92, -7.47, 7.47, 50, 50)\nB = (2.05, -0.31)\n\
         g: y = -0.22x - 0.54\nQ = Point(g)\n\
         SetCoords(Q, 0.42312094620373897, -0.6330866081648227)\nM = Midpoint(Q, B)\n\
         h = PerpendicularLine(M, Line(Q, B))\nN = Intersect(h, PerpendicularLine(Q, g))\n\
         L = Locus(N, Q)\nA = Point(L)\nSetCoords(A, 1.0830791445542305, 0.5400108324656244)\n\
         d = Circle(B, A)";
    let assert_at = |w: &Workbench, at: (f64, f64), when: &str| {
        let c = w.construction();
        let (x, y) = c.point(c.id("A").unwrap()).unwrap();
        assert!((x - at.0).hypot(y - at.1) < 0.01, "{when}: ({x}, {y})");
    };
    let zoomed = View {
        xmin: -598.0 / 120.0,
        xmax: 294.0 / 120.0,
        ymin: -281.0 / 120.0,
        ymax: 466.0 / 120.0,
    };
    let (file, shown, moved) = ((1.08, 0.54), (0.81, 1.72), (1.07, 1.22));
    let [mut w, mut other] = [(); 2].map(|()| Workbench::from_script(script).unwrap());
    for w in [&mut w, &mut other] {
        assert_at(w, file, "in the file");
        w.set_view(ViewTransform::new(zoomed, 892.0, 747.0));
        w.set_locus_view(ViewTransform::new(zoomed, 892.0, 747.0));
        assert_at(w, shown, "after the zoom");
    }
    delete(&mut w, "d");
    assert_at(&w, shown, "after the deletion");
    w.undo();
    assert_at(&w, file, "after its undo");
    w.redo();
    assert_at(&w, shown, "after its redo");
    let b = |w: &Workbench| w.construction().id("B").unwrap();
    other.move_point(b(&other), 3.0, 1.0);
    assert_at(&other, moved, "after a move");
    other.move_point(b(&other), 1.0, -2.0);
    other.undo();
    assert_at(&other, moved, "after the undo of the next");
}
