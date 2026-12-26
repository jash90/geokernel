//! The order of two tangents in the copy that a locus samples, after each
//! event that recalculates the locus and after those that only draw it again.
//! The expected curves are the ones recorded from the reference.

use super::undo_after_drag_tests::find;
use super::Workbench;
use crate::interact::ViewTransform;
use geo_kernel::svg::View;

const DOCUMENT: &str = "a = Slider(-5, 5, 0.1)\nO = (0, 0)\nc = Circle(O, 1)\nP = (a + 2, 0.5)\n\
     g = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\n\
     L = Locus(R, a)\nM = Locus(S, a)\nZ = (5, 5)\n";

/// Where the curves of `L` and `M` start with `Q` at its place, in the order
/// of the tangents that a new locus has.
const HERE: [(f64, f64); 2] = [(-0.72, -3.98), (1.88, 1.69)];
/// The same with `Q` at (3, 2).
const THERE: [(f64, f64); 2] = [(-1.02, -5.36), (3.16, 1.09)];

fn document() -> Workbench {
    Workbench::from_script(DOCUMENT).unwrap()
}

/// Checks where the two curves start, exchanged after an odd number of
/// recalculations.
#[track_caller]
fn assert_starts(w: &Workbench, mut starts: [(f64, f64); 2], exchanged: bool, what: &str) {
    if exchanged {
        starts.swap(0, 1);
    }
    for (label, (x, y)) in ["L", "M"].into_iter().zip(starts) {
        let points = &w.construction().locus(find(w, label)).unwrap().points;
        let first = points.first().map(|p| (p.x, p.y)).unwrap();
        assert!(
            (first.0 - x).abs() < 0.01 && (first.1 - y).abs() < 0.01,
            "{what}: {label} starts at {first:?}, not at {:?}",
            (x, y)
        );
    }
}

fn window(x: f64) -> ViewTransform {
    let view = View {
        xmin: -x,
        xmax: x,
        ymin: -7.0,
        ymax: 7.0,
    };
    ViewTransform::new(view, 100.0 * x, 700.0)
}

fn drag(w: &mut Workbench, label: &str, path: &[(f64, f64)]) {
    let id = find(w, label);
    w.begin_drag(Some(id));
    for &(x, y) in path {
        assert!(w.drag_point(id, x, y));
    }
    w.end_drag(Some(id), true);
}

#[test]
fn a_command_recalculates_a_locus_through_tangents_once() {
    let mut w = document();
    assert_starts(&w, HERE, false, "new");
    w.run_line("SetValue(a, 1)").unwrap();
    assert_starts(&w, HERE, true, "slider");
    w.run_line("UpdateConstruction()").unwrap();
    assert_starts(&w, HERE, false, "UpdateConstruction");
    w.run_line("SetValue(Q, (3, 2))").unwrap();
    assert_starts(&w, THERE, true, "point");
    w.run_line("SetValue(Q, (3, 2))").unwrap();
    assert_starts(&w, THERE, false, "the same point");
    // the second time only for the command that names the locus's own input
    w.run_line("SetValue(Z, (6, 5))").unwrap();
    assert_starts(&w, THERE, false, "another point");
}

#[test]
fn sampling_for_another_window_keeps_the_tangents_of_the_copy() {
    let mut w = document();
    for i in 1..=3 {
        let i = f64::from(i);
        w.set_locus_view(window(9.0 + i));
        assert_starts(&w, HERE, false, "new");
    }
    w.run_line("SetValue(Q, (3, 2))").unwrap();
    assert_starts(&w, THERE, true, "point");
    w.set_locus_view(window(9.0));
    assert_starts(&w, THERE, true, "window after the point");
    w.run_line("SetValue(Q, (2, 1))").unwrap();
    assert_starts(&w, HERE, false, "point after the window");
}

#[test]
fn each_move_of_a_drag_recalculates_a_locus_once() {
    let path = [(2.3, 1.2), (2.6, 1.6), (3.0, 2.0)];
    for moves in 1..=3 {
        let mut w = document();
        drag(&mut w, "Q", &path[3 - moves..]);
        assert_starts(&w, THERE, moves % 2 == 1, "drag");
        // the places come back in one recalculation
        assert!(w.undo());
        assert_starts(&w, HERE, moves % 2 == 0, "undo of the drag");
        assert!(w.redo());
        assert_starts(&w, THERE, moves % 2 == 1, "redo of the drag");
    }
}

#[test]
fn a_view_command_recalculates_a_locus_as_often_as_it_moves_the_view() {
    for (line, exchanged) in [
        ("Pan(40, 30)", true),
        ("CenterView((1, 1))", true),
        ("ZoomIn(-6, -5, 6, 5)", true),
        // an animation of fifteen steps
        ("SetAxesRatio(1, 2)", true),
        ("ShowAxes(false)", true),
        ("ShowGrid(false)", true),
        // a zoom by a factor has four steps
        ("ZoomIn(2)", false),
        ("ZoomOut(2)", false),
    ] {
        let mut w = document();
        w.run_line(line).unwrap();
        assert_starts(&w, HERE, exchanged, line);
        w.run_line("SetValue(Q, (3, 2))").unwrap();
        assert_starts(&w, THERE, !exchanged, line);
        assert!(w.undo());
        assert_starts(&w, HERE, true, "undo of the point");
        assert!(w.undo());
        assert_starts(&w, HERE, true, "undo of the view");
    }
}

#[test]
fn properties_and_names_keep_the_tangents_of_the_copy() {
    for line in [
        "SetColor(R, \"red\")",
        "SetCaption(R, \"r\")",
        "Rename(R, \"T\")",
        "Rename(c, \"d\")",
        "Y = (6, 5)",
    ] {
        let mut w = document();
        w.run_line(line).unwrap();
        assert_starts(&w, HERE, false, line);
        // the document is read
        assert!(w.undo());
        assert_starts(&w, HERE, true, "undo");
        assert!(w.redo());
        assert_starts(&w, HERE, true, "redo");
    }
}

#[test]
fn a_new_locus_starts_its_own_copy() {
    let mut w = document();
    w.run_line("SetValue(a, 1)").unwrap();
    w.run_line("Delete(M)").unwrap();
    w.run_line("M = Locus(R, a)").unwrap();
    // `L` goes on exchanged, `M` over the same point starts in the live order
    assert_starts(&w, [HERE[1], HERE[0]], false, "new");
}

#[test]
fn opening_a_file_starts_the_copies_with_three_recalculations() {
    let bytes = document().export_ggb(None).unwrap();
    let mut w = Workbench::default();
    w.load_bytes(&bytes, "loci.ggb").unwrap();
    assert_starts(&w, HERE, true, "opened");
    w.run_line("SetValue(a, 1)").unwrap();
    assert_starts(&w, HERE, false, "slider");
}

#[test]
fn changing_another_object_keeps_the_tangents_of_the_copy() {
    for line in [
        "Delete(Z)",
        "Z = (6, 6)",
        "Z = Midpoint(O, Q)",
        "SetVisibleInView(Z, 1, false)",
    ] {
        for set in [false, true] {
            let mut w = document();
            let starts = if set { THERE } else { HERE };
            if set {
                w.run_line("SetValue(Q, (3, 2))").unwrap();
            }
            w.run_line(line).unwrap();
            assert_starts(&w, starts, set, line);
            assert!(w.undo());
            assert_starts(&w, starts, true, "undo");
        }
    }
}

/// The reference knows no consent: the command recalculates the loci of a
/// document whose scripts may not run, and the scripts still wait.
#[test]
fn update_construction_without_consent_recalculates_loci_and_runs_no_script() {
    let mut w = document();
    w.attach_script("Z", "update", "SetValue(Q, (3, 2))")
        .unwrap();
    let moved = |w: &Workbench| {
        w.construction().value(find(w, "Q")) == geo_kernel::Value::Point { x: 3.0, y: 2.0 }
    };
    w.set_scripts_allowed(false);
    w.run_line("UpdateConstruction()").unwrap();
    assert!(!moved(&w), "the script ran without consent");
    assert_starts(&w, HERE, true, "UpdateConstruction");
    w.set_scripts_allowed(true);
    w.run_line("UpdateConstruction()").unwrap();
    assert!(moved(&w), "the script did not run with consent");
}

fn started(w: &Workbench, label: &str) -> f64 {
    let points = &w.construction().locus(find(w, label)).unwrap().points;
    points[0].x
}

#[test]
fn a_tangent_that_follows_another_comes_back_after_four_recalculations() {
    let mut w = Workbench::from_script(
        "a = Slider(-5, 5, 0.1)\nO = (0, 0)\nQ = (2, 1)\nP = (a + 2, 0.5)\nc = Circle(O, 1)\n\
         g = Tangent(P, c)\nS = Reflect(Q, g_1)\nk = Circle(Q, 0.5)\nh = Tangent(S, k)\n\
         R = Reflect(O, h_1)\nL = Locus(R, a)\n",
    )
    .unwrap();
    let at = |w: &Workbench, x: f64, what: &str| {
        let started = started(w, "L");
        assert!((started - x).abs() < 0.01, "{what}: {started}");
    };
    for x in [2.68, 0.90, 1.71, 2.84, 2.68] {
        at(&w, x, "pan");
        w.run_line("Pan(40, 30)").unwrap();
    }
    // a document that is read has the curve after three
    assert!(w.undo());
    at(&w, 2.84, "undo");
    let bytes = w.export_ggb(None).unwrap();
    w.load_bytes(&bytes, "loci.ggb").unwrap();
    at(&w, 2.84, "opened");
}

#[test]
fn a_new_definition_goes_on_with_the_copy_or_starts_it() {
    let (point, center) = ("SetValue(Q, (3, 2))", "SetValue(O, (0, 0.5))");
    for (lines, x) in [
        // a free object, or other constants of the same command: once
        (&["O = (0, 0.5)", point][..], 0.72),
        (&["O = (0, 0)", point], -1.02),
        (&["c = Circle(O, 1.5)", point], -3.22),
        // the point of the locus defined as it is: not at all
        (&["R = Reflect(Q, g_1)", point], 3.16),
        // the document is read
        (&["R = Reflect(Q, g_2)", point], 3.16),
        (&["R = Midpoint(Q, Reflect(Q, g_1))", point], 0.99),
        (
            &["R = Reflect(Q, g_2)", "R = Reflect(Q, g_1)", point],
            -1.02,
        ),
        // the locus defined as it is: once
        (&["L = Locus(R, a)", point], -1.02),
        (&[point, "L = Locus(R, a)", center], 2.61),
    ] {
        let mut w = document();
        for line in lines {
            w.run_line(line).unwrap();
        }
        let started = started(&w, "L");
        assert!((started - x).abs() < 0.01, "{lines:?}: {started}");
    }
}

#[test]
fn a_command_for_the_looks_of_an_origin_recalculates_the_locus() {
    for (line, exchanged) in [
        ("SetTrace(O, true)", true),
        ("SetPointStyle(O, 1)", true),
        ("SetTooltipMode(O, 1)", true),
        ("SetVisibleInView(O, 1, false)", true),
        ("SetConditionToShowObject(O, true)", true),
        ("SetPointSize(O, 7)", false),
        ("SetFixed(O, true)", false),
        ("SetTrace(R, true)", false),
    ] {
        let mut w = document();
        w.run_line(line).unwrap();
        assert_starts(&w, HERE, exchanged, line);
    }
}

#[test]
fn a_view_that_follows_numbers_moves_once_for_each_of_them() {
    for (right, exchanged) in [("6", true), ("j", false)] {
        let mut w = document();
        w.run_line("j = 6").unwrap();
        w.run_line(&format!("ZoomIn(-j, -5, {right}, 5)")).unwrap();
        let before = started(&w, "L");
        w.run_line("SetValue(j, 7)").unwrap();
        assert_eq!(started(&w, "L") != before, exchanged, "{right}");
        assert!(w.undo());
        // the document is read with three recalculations and one for each number
        assert_starts(&w, HERE, !exchanged, right);
    }
}
