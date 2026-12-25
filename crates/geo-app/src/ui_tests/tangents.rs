//! Tangents and other multi-output commands while their point is dragged.

use super::*;

const TANGENTS: &str =
    "A = (0, 0)\nr = 2\nk = Circle(A, r)\nP = (5, 0)\nt = Tangent(P, k)\nQ = (-4, 3)\n";

/// Drags P across the circle with the pointer, places a point with the tool,
/// then walks the undo stack all the way back and forward. Every rebuild must
/// bring the objects back under their own labels.
fn labels_survive_rebuilds(script: &str, from: Pos2, to: Pos2, expect: &[&str]) {
    let mut h = harness(script);
    let start_x = point_x(&h, "P");
    drag(&mut h, from, to);
    assert!((point_x(&h, "P") - start_x).abs() > 0.2, "the drag moved P");
    assert!(h.state().wb.construction().id("Q").is_some());
    h.state_mut().tool.set_tool(Tool::Point);
    click(&mut h, world(3.0, 3.0));
    let moved_x = point_x(&h, "P");
    let full = labels(&h);
    assert_eq!(&full[..expect.len()], expect);
    undo(&mut h);
    undo(&mut h);
    assert_eq!(labels(&h), expect);
    assert!(h.state().wb.notice.is_none());
    redo(&mut h);
    redo(&mut h);
    assert_eq!(labels(&h), full);
    assert!(h.state().wb.notice.is_none());
    assert!((point_x(&h, "P") - moved_x).abs() < 1e-9);
}

#[test]
fn two_tangents_keep_their_labels_when_the_point_is_dragged_around() {
    labels_survive_rebuilds(
        TANGENTS,
        world(5.0, 0.0),
        world(6.0, 1.0),
        &["A", "r", "k", "P", "t_{1}", "t_{2}", "Q"],
    );
}

#[test]
fn one_tangent_keeps_its_label_when_the_point_is_dragged_around_inside() {
    labels_survive_rebuilds(
        &TANGENTS.replace("(5, 0)", "(1, 0)"),
        world(1.0, 0.0),
        world(0.5, 0.5),
        &["A", "r", "k", "P", "t", "Q"],
    );
}

fn is_undefined(h: &Harness<'_, App>, label: &str) -> bool {
    let c = h.state().wb.construction();
    matches!(c.value(c.id(label).unwrap()), Value::Undefined)
}

fn p_at(h: &Harness<'_, App>) -> (f64, f64) {
    let c = h.state().wb.construction();
    let Value::Point { x, y } = c.value(c.id("P").unwrap()) else {
        panic!("P is not a point");
    };
    (x, y)
}

/// Everything the user can see of the construction.
fn snapshot(h: &Harness<'_, App>) -> Vec<(String, String)> {
    let c = h.state().wb.construction();
    c.ids()
        .map(|id| (c.label(id).to_owned(), format!("{:?}", c.value(id))))
        .collect()
}

#[test]
fn dragging_into_the_circle_undefines_both_tangents_and_they_come_back() {
    let all = ["A", "r", "k", "P", "t_{1}", "t_{2}", "Q"];
    let mut h = harness(TANGENTS);
    // A fast drag: the first pointer move is already far from the point.
    drag(&mut h, world(5.0, 0.0), world(1.0, 0.0));
    assert_eq!(labels(&h), all);
    let (x, y) = p_at(&h);
    assert!((x - 1.0).abs() < 1e-6 && y.abs() < 1e-6, "{x} {y}");
    assert!(is_undefined(&h, "t_{1}") && is_undefined(&h, "t_{2}"));
    let state = snapshot(&h);
    // The undo of an unrelated delete takes the drag back too, and the redo
    // of the drag reproduces exactly that state.
    let q = h.state().wb.construction().id("Q").unwrap();
    assert!(h.state_mut().wb.delete(q));
    assert!(is_undefined(&h, "t_{1}"));
    for _ in 0..2 {
        undo(&mut h);
        assert_eq!(labels(&h), all);
        assert_eq!(p_at(&h), (5.0, 0.0));
        assert!(!is_undefined(&h, "t_{1}") && !is_undefined(&h, "t_{2}"));
    }
    redo(&mut h);
    assert_eq!(snapshot(&h), state);
    assert!(h.state().wb.notice.is_none());
    // Dragging back out brings both tangents back under the same labels.
    drag(&mut h, world(1.0, 0.0), world(6.0, 1.0));
    assert_eq!(labels(&h), all);
    assert!(!is_undefined(&h, "t_{1}") && !is_undefined(&h, "t_{2}"));
}

/// Both lines get a label with the drag that defines them, as in GeoGebra
/// (`waitinggroups-tangent-001`).
#[test]
fn both_tangents_of_an_undefined_command_appear_with_the_drag() {
    let script = TANGENTS.replace("(5, 0)", "(1, 0)");
    let hidden = ["A", "r", "k", "P", "t", "Q"];
    let all = ["A", "r", "k", "P", "t_{1}", "t", "Q"];
    let mut h = harness(&script);
    assert_eq!(labels(&h), hidden);
    assert!(is_undefined(&h, "t"));
    drag(&mut h, world(1.0, 0.0), world(5.0, 0.0));
    assert_eq!(labels(&h), all);
    assert!(!is_undefined(&h, "t_{1}") && !is_undefined(&h, "t"));
    let state = snapshot(&h);
    // The undo of the drag leaves both lines in the document.
    undo(&mut h);
    assert_eq!(labels(&h), all);
    assert!(is_undefined(&h, "t_{1}") && is_undefined(&h, "t"));
    redo(&mut h);
    assert_eq!(snapshot(&h), state);
    // The step of a delete holds the document from before the drag, and does
    // not say what the second line waits for.
    let q = h.state().wb.construction().id("Q").unwrap();
    assert!(h.state_mut().wb.delete(q));
    for _ in 0..2 {
        undo(&mut h);
        assert_eq!(labels(&h), hidden);
        assert!(is_undefined(&h, "t"));
    }
    redo(&mut h);
    assert!(!is_undefined(&h, "t") && !is_undefined(&h, "f"));
    assert_eq!(labels(&h).len(), all.len());
    redo(&mut h);
    let all = &all[..6];
    assert_eq!(labels(&h), all);
    drag(&mut h, world(5.0, 0.0), world(1.0, 0.0));
    assert_eq!(labels(&h), all);
    assert!(is_undefined(&h, "t_{1}") && is_undefined(&h, "t"));
    assert!(h.state().wb.notice.is_none());
}

#[test]
fn deleting_one_tangent_says_the_sibling_goes_too() {
    let mut h = harness(TANGENTS);
    // Row 4 is t_{1}, under A, r, k and P.
    click(&mut h, row_menu(3.0 * ROW + ROW_DEPENDENT, true));
    h.get_by_label_contains("razem z t_{2}").click();
    h.run();
    assert_eq!(labels(&h), ["A", "r", "k", "P", "Q"]);
}
