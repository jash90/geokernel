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
    assert_eq!(w.log.len(), entries + 3, "the drag is three entries");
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
