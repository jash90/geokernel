//! The order of two tangents after the journal is replayed and after the
//! document is saved and read again.

use super::*;

fn reopened(w: &Workbench) -> Workbench {
    let bytes = w.export_ggb(None).unwrap();
    let mut w = Workbench::default();
    w.load_bytes(&bytes, "tangents.ggb").unwrap();
    w
}

fn move_point(w: &mut Workbench, label: &str, x: f64, y: f64) {
    assert!(w.move_point(w.construction().id(label).unwrap(), x, y));
}

/// The images of `Q` in the first and in the second tangent, which GeoGebra
/// has at the end of `tangentpair-point-002`.
fn assert_images(w: &Workbench, what: &str) {
    let c = w.construction();
    for (label, (x, y)) in [("R", (-0.140, 2.557)), ("S", (-1.092, -1.249))] {
        let (u, v) = c.point(c.id(label).unwrap()).unwrap();
        assert!((u - x).hypot(v - y) < 1e-3, "{what}: {label} = ({u}, {v})");
    }
}

/// A document opened with `P` in the circle, where it has no tangents. The
/// circle leaves `P` in small steps. The journal keeps the step that defines
/// the pair and the next one, which fixes its order, and merges all others.
/// Every way to build the document again keeps the first tangent.
#[test]
fn a_dragged_centre_keeps_the_order_of_the_tangents() {
    let mut w = Workbench::from_script(
        "O = (0, 0)\nc = Circle(O, 1)\nP = (2, 0.5)\ng = Tangent(P, c)\nQ = (2, 1)\n\
         R = Reflect(Q, g_1)\nS = Reflect(Q, g_2)\nZ = (5, 5)\n",
    )
    .unwrap();
    move_point(&mut w, "P", 0.0, 0.5);
    w = reopened(&w);
    let entries = w.log.len();
    w.begin_gesture();
    for step in 1..=11 {
        move_point(&mut w, "O", 0.0, f64::from(step) / 5.0);
    }
    w.end_gesture();
    assert_eq!(w.log.len(), entries + 4, "the drag is four entries");
    assert_images(&w, "drag");
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert_images(&w, "an unrelated deletion");
    assert!(w.undo());
    assert_images(&w, "undo of the deletion");
    assert!(w.undo());
    assert!(w.redo());
    assert_images(&w, "redo of the drag");
    let mut copy = Workbench::default();
    copy.restore_text(&w.snapshot_text()).unwrap();
    assert_images(&copy, "snapshot");
    assert_images(&reopened(&w), "reopened");
}

/// Moves `P` through `spots` in one gesture. The slope `q` of the first
/// tangent stays the same when the document is built again.
fn assert_slope_stays(w: &mut Workbench, spots: &[(f64, f64)], what: &str) {
    let slope = |w: &Workbench| {
        let c = w.construction();
        c.numeric_value(c.label(c.id("q").unwrap())).unwrap()
    };
    w.begin_gesture();
    for &(x, y) in spots {
        move_point(w, "P", x, y);
    }
    w.end_gesture();
    let before = slope(w);
    assert!(w.delete(w.construction().id("Z").unwrap()));
    assert!((slope(w) - before).abs() < 1e-9, "{what}: {before}");
}

/// The step onto the circle, where the two tangents are one line, decides no
/// order. It does not take the place of the step that defined the pair.
#[test]
fn a_step_onto_the_circle_keeps_the_step_that_defined_the_pair() {
    let mut w = Workbench::from_script(
        "A = (0, 0)\nP = (0.5, 0)\nc = Circle(A, 1)\n{g, h} = Tangent(P, c)\nq = Slope(g)\n\
         Z = (5, 5)\n",
    )
    .unwrap();
    let spots = [(0.0, 2.0), (1.0, 0.0), (0.0, -2.0)];
    assert_slope_stays(&mut w, &spots, "over the circle");
}

/// A tool has a pair of its own, and the order of this pair stays too.
#[test]
fn a_tool_keeps_the_order_of_its_tangents() {
    let source = Workbench::from_script(
        "A = (0, 0)\nP = (2, 0.5)\n{g, h} = Tangent(P, Circle(A, 1))\nq = Slope(g)\n",
    )
    .unwrap();
    let texts = geo_import::tools::draft::Texts {
        command: "FirstSlope".into(),
        name: "FirstSlope".into(),
        ..Default::default()
    };
    let mut w = Workbench::from_script("A = (0, 0)\nP = (0.5, 0)\nZ = (5, 5)\n").unwrap();
    let inputs = ["A", "P"].map(str::to_owned);
    let draft = source.tool_draft().unwrap();
    let tool = draft
        .create(&inputs, &["q".to_owned()], &texts, w.custom_tools())
        .unwrap();
    w.add_custom_tool(tool).unwrap();
    w.run_line("q = FirstSlope(A, P)").unwrap();
    assert_slope_stays(&mut w, &[(0.0, 2.0), (0.0, -2.0)], "in a tool");
}
