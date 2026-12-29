//! What the window's replay of the recorded drags (`ui_tests/vector_drags`)
//! leaves out: the saved file, the `.geo` script and typed lines after the
//! drag of a free vector.

use super::undo_after_drag_tests::{find, place, shown};
use super::Workbench;
use crate::interact::Hold;
use geo_kernel::Value;

/// A drag of `label` as the window makes it: the press, then two moves.
fn drag(wb: &mut Workbench, label: &str, press: (f64, f64), to: (f64, f64)) -> Hold {
    let id = find(wb, label);
    let drag = wb.press_vector(id, press).unwrap();
    wb.begin_drag(Some(id));
    let middle = ((press.0 + to.0) / 2.0, (press.1 + to.1) / 2.0);
    for (x, y) in [middle, to] {
        let id = find(wb, label);
        match drag.hold() {
            Hold::VectorStart => wb.drag_vector_start(id, x, y),
            _ => _ = wb.drag_vector(id, x, y),
        }
    }
    wb.end_drag(wb.construction().id(label), true);
    drag.hold()
}

type Start = Option<Option<(f64, f64)>>;

fn start(wb: &Workbench, label: &str) -> Start {
    wb.construction().vector_anchor(find(wb, label))
}

fn vector(wb: &Workbench, label: &str) -> (f64, f64) {
    match wb.construction().value(find(wb, label)) {
        Value::Vector { x, y } => (x, y),
        value => panic!("{label} is no vector: {value:?}"),
    }
}

/// The document read again from its script and from its saved file.
fn reopened(wb: &Workbench) -> [Workbench; 2] {
    let mut script = Workbench::default();
    let rejected = script.restore_text(&wb.snapshot_text()).unwrap();
    assert!(rejected.is_empty(), "{rejected:?}");
    let mut file = Workbench::default();
    file.load_bytes(&wb.export_ggb(None).unwrap(), "vector.ggb")
        .unwrap();
    [script, file]
}

/// The document read again from its saved file, which has every object where
/// it is: nothing is lost, and the file can be exported.
fn lossless(wb: &Workbench) -> Workbench {
    let bytes = wb.export_ggb(None).unwrap();
    let mut file = Workbench::default();
    file.load_bytes(&bytes, "vector.ggb").unwrap();
    assert_eq!(file.file_import_losses(), (0, 0));
    let mut checked = Workbench::default();
    checked.load_for_export(&bytes, "vector.ggb").unwrap();
    file
}

#[test]
fn the_start_point_of_a_dragged_vector_is_saved() {
    let mut wb = Workbench::from_script("A = (1, 1)\nu = (4, 0)\nB = A + u").unwrap();
    assert_eq!(
        drag(&mut wb, "u", (0.5, 0.0), (1.5, 1.25)),
        Hold::VectorStart
    );
    assert_eq!(shown(&wb), "A(1, 1) u<4, 0> B(5, 1)");
    let id = find(&wb, "u");
    let tag = ["x", "y", "z", "exp"].map(|key| wb.file_tag(id, "startPoint", key));
    assert_eq!(tag, [Some("1.5"), Some("1.25"), Some("1"), None]);
    // the head goes under the pointer, from the start that stays
    assert_eq!(drag(&mut wb, "u", (5.5, 1.25), (5.0, 3.0)), Hold::Vector);
    let dragged = "A(1, 1) u<3.5, 1.75> B(4.5, 2.75)";
    for mut doc in [wb].into_iter().flat_map(|wb| {
        let [script, file] = reopened(&wb);
        [wb, script, file]
    }) {
        assert_eq!(shown(&doc), dragged);
        assert_eq!(start(&doc, "u"), Some(Some((1.5, 1.25))));
        // the press still tells the two halves apart, and a typed vector
        // keeps its start point
        let u = find(&doc, "u");
        let holds = [(2.0, 1.25), (5.0, 3.0)].map(|at| doc.press_vector(u, at).unwrap().hold());
        assert_eq!(holds, [Hold::VectorStart, Hold::Vector]);
        doc.run_line("u = (2, 2)").unwrap();
        assert_eq!(shown(&doc), "A(1, 1) u<2, 2> B(3, 3)");
        assert_eq!(start(&doc, "u"), Some(Some((1.5, 1.25))));
    }
}

/// A point on the vector goes with its start point, also from a saved file,
/// where the vector is read before it has the start point.
#[test]
fn a_point_on_a_vector_follows_its_start_point() {
    let mut wb = Workbench::from_script("u = (4, 0)\nP = Point(u)").unwrap();
    assert!(wb.move_point(find(&wb, "P"), 3.0, 0.0));
    drag(&mut wb, "u", (0.5, 0.0), (1.5, 1.25));
    assert_eq!(place(&wb, "P"), (4.5, 1.25));
    lossless(&wb);
    for mut doc in reopened(&wb) {
        assert_eq!(place(&doc, "P"), (4.5, 1.25));
        assert!(doc.move_point(find(&doc, "P"), 2.5, 7.0));
        assert_eq!(place(&doc, "P"), (2.5, 1.25));
        drag(&mut doc, "u", (5.0, 1.25), (5.5, 5.25));
        assert_eq!(place(&doc, "P"), (2.5, 2.25));
    }
}

/// A point that a press or an undo leaves behind the vector is read again
/// where it was, and goes on by its parameter in the document that is open.
#[test]
fn a_point_left_behind_its_vector_is_saved_where_it_is() {
    let mut wb = Workbench::from_script("u = (4, 0)\nP = Point(u)").unwrap();
    assert!(wb.move_point(find(&wb, "P"), 3.0, 0.0));
    let u = find(&wb, "u");
    wb.press_vector(u, (0.5, 0.0)).unwrap();
    assert_eq!(place(&wb, "P"), (3.0, 0.0));
    for doc in reopened(&wb) {
        assert_eq!(place(&doc, "P"), (3.0, 0.5));
    }
    wb.run_line("SetValue(u, (4, 4))").unwrap();
    assert_eq!(place(&wb, "P"), (3.5, 3.5));
    for doc in reopened(&wb) {
        assert_eq!(place(&doc, "P"), (3.5, 3.5));
    }
    // the redo reads the document that the undo left
    assert!(wb.undo() && wb.redo());
    assert_eq!(place(&wb, "P"), (3.5, 3.5));
}

/// The start point that a press makes is there for the saved file and the
/// next step, though neither the drawing nor a point on the vector follows
/// it before the next update.
#[test]
fn a_press_makes_a_start_point_that_nothing_shows_yet() {
    let mut wb = Workbench::from_script("u = (4, 0)\nP = Point(u, 0.75)").unwrap();
    let u = find(&wb, "u");
    let drawn = |wb: &Workbench| crate::start_point::vector(wb.construction(), find(wb, "u"));
    assert_eq!(
        wb.press_vector(u, (0.5, 0.0)).unwrap().hold(),
        Hold::VectorStart
    );
    assert_eq!(start(&wb, "u"), Some(Some((0.5, 0.5))));
    assert_eq!(drawn(&wb), Some(Some((0.0, 0.0))));
    assert_eq!((place(&wb, "P"), wb.undo_depth()), ((3.0, 0.0), (0, 0)));
    // another press leaves the point that is there
    wb.press_vector(u, (0.75, 0.5)).unwrap();
    assert_eq!(start(&wb, "u"), Some(Some((0.5, 0.5))));
    for doc in reopened(&wb) {
        assert_eq!(start(&doc, "u"), Some(Some((0.5, 0.5))));
        assert_eq!(drawn(&doc), Some(Some((0.5, 0.5))));
        assert_eq!(place(&doc, "P"), (3.5, 0.5));
    }
    wb.draw_vector_starts();
    assert_eq!(drawn(&wb), Some(Some((0.5, 0.5))));
    assert_eq!(place(&wb, "P"), (3.0, 0.0));
    wb.run_line("SetValue(u, (3, 1))").unwrap();
    assert_eq!(place(&wb, "P"), (2.75, 1.25));
    // the undo of that step takes the start point back too
    assert!(wb.undo());
    assert_eq!((start(&wb, "u"), vector(&wb, "u")), (None, (4.0, 0.0)));
    assert!(wb.redo());
    assert_eq!(start(&wb, "u"), Some(Some((0.5, 0.5))));
}

/// The start point that the properties window took away is made again.
#[test]
fn a_press_gives_a_start_point_after_one_was_taken_away() {
    use crate::properties::Field::StartPoint;
    let mut wb = Workbench::from_script("A = (1, 1)\nu = (4, 0)").unwrap();
    for source in ["A", ""] {
        wb.edit_property(&["u".into()], StartPoint, source, None)
            .unwrap();
    }
    let u = find(&wb, "u");
    assert_eq!(start(&wb, "u"), None);
    wb.press_vector(u, (1.0, 0.0)).unwrap();
    assert_eq!(start(&wb, "u"), Some(Some((1.0, 1.0))));
}

/// A point on a vector whose start point is a point of the construction or an
/// expression, also after that start point moved and in a file.
#[test]
fn a_point_on_a_vector_follows_the_point_it_starts_at() {
    use crate::properties::Field::StartPoint;
    for (source, dy) in [("A", 0.0), ("A + (0, 1)", 1.0)] {
        let mut wb =
            Workbench::from_script("u = (4, 0)\nP = Point(u)\nA = (1, 1)\nQ = P + (1, 0)").unwrap();
        assert!(wb.move_point(find(&wb, "P"), 3.0, 0.0));
        wb.edit_property(&["u".into()], StartPoint, source, None)
            .unwrap();
        assert_eq!(place(&wb, "P"), (4.0, 1.0 + dy));
        wb.run_line("SetValue(A, (0, 2))").unwrap();
        assert_eq!(place(&wb, "P"), (3.0, 2.0 + dy));
        for mut doc in reopened(&wb).into_iter().chain([lossless(&wb)]) {
            assert_eq!(place(&doc, "P"), (3.0, 2.0 + dy));
            assert!(doc.move_point(find(&doc, "A"), 1.0, 0.0));
            assert_eq!(place(&doc, "P"), (4.0, dy));
            assert_eq!(place(&doc, "Q"), (5.0, dy));
            doc.run_line("SetValue(u, (0, 4))").unwrap();
            assert_eq!(place(&doc, "P"), (1.0, 3.0 + dy));
            // the point stays on the vector, which starts at the origin again
            assert!(doc.delete(find(&doc, "A")));
            assert_eq!((start(&doc, "u"), place(&doc, "P")), (None, (0.0, 3.0)));
            assert_eq!(place(&doc, "Q"), (1.0, 3.0));
            assert!(doc.undo());
            assert_eq!(place(&doc, "P"), (1.0, 3.0 + dy));
        }
    }
}

/// A start point that depends on a point of its own vector ends.
#[test]
fn a_vector_that_starts_at_a_point_on_itself_is_updated_once_in_a_while() {
    use crate::properties::Field::StartPoint;
    let mut wb = Workbench::from_script("u = (4, 0)\nP = Point(u)\nD = P + (0, 1)").unwrap();
    wb.edit_property(&["u".into()], StartPoint, "D", None)
        .unwrap();
    wb.run_line("SetValue(u, (3, 1))").unwrap();
    assert!(start(&wb, "u").flatten().is_some());
}

/// A new vector has the start point of its command only, in the open document
/// and in what is read again (recorded: `vector_redefined_*`).
#[test]
fn a_new_definition_takes_the_start_point_away() {
    for reader in ["", "\nD = A + u"] {
        let script = format!("A = (1, 1)\nB = (3, 2)\nu = (4, 0){reader}");
        let mut wb = Workbench::from_script(&script).unwrap();
        wb.press_vector(find(&wb, "u"), (0.5, 0.0)).unwrap();
        wb.run_line("u = Vector(A, B)").unwrap();
        let drawn = |wb: &Workbench| {
            let c = wb.construction();
            let id = find(wb, "u");
            let given = crate::start_point::vector(c, id);
            given.unwrap_or_else(|| geo_kernel::algo::vector::start(c, id))
        };
        for mut doc in reopened(&wb).into_iter().chain([wb]) {
            assert_eq!((start(&doc, "u"), drawn(&doc)), (None, Some((1.0, 1.0))));
            doc.run_line("u = (2, 2)").unwrap();
            assert_eq!((start(&doc, "u"), drawn(&doc)), (None, Some((0.0, 0.0))));
        }
    }
    // a typed value stays the same vector, which is drawn where it starts
    let mut wb = Workbench::from_script("u = (4, 0)").unwrap();
    let u = find(&wb, "u");
    wb.press_vector(u, (0.5, 0.0)).unwrap();
    assert!(wb.construction().start_is_undrawn(u));
    wb.run_line("u = (2, 2)").unwrap();
    assert!(!wb.construction().start_is_undrawn(u));
    assert_eq!(start(&wb, "u"), Some(Some((0.5, 0.5))));
}

/// The step of a drag holds a vector made of points without names by its
/// look, after its points that have names (recorded: `vector_*_typed_points`).
#[test]
fn a_vector_made_of_typed_points_is_put_back_by_its_start_point() {
    for (line, other) in [
        ("v = Vector((0, 0), (4, 0))", None),
        ("B = (4, 0)\nv = Vector((0, 0), B)", Some("B")),
    ] {
        let mut wb = Workbench::from_script(line).unwrap();
        let v = find(&wb, "v");
        let drawn = |wb: &Workbench| {
            let c = wb.construction();
            let id = find(wb, "v");
            let given = crate::start_point::vector(c, id);
            given.unwrap_or_else(|| geo_kernel::algo::vector::start(c, id))
        };
        let points = crate::interact::free_input_points(wb.construction(), v);
        wb.begin_drag(Some(v));
        for _ in 0..2 {
            wb.drag_by_points(&[v], &points, (0.5, 0.75));
        }
        wb.end_drag(Some(v), true);
        assert_eq!(drawn(&wb), Some((1.0, 1.5)));
        assert!(wb.undo());
        assert_eq!(drawn(&wb), Some((0.0, 0.0)));
        if let Some(other) = other {
            assert_eq!(place(&wb, other), (4.0, 0.0));
        }
        assert!(wb.redo());
        assert_eq!(drawn(&wb), Some((1.0, 1.5)));
        wb.run_line("T = (7, 5)").unwrap();
        // this undo loads the document from before the drag
        assert!(wb.undo());
        assert_eq!(drawn(&wb), Some((0.0, 0.0)));
        assert!(wb.undo() && wb.redo());
        assert_eq!(drawn(&wb), Some((1.0, 1.5)));
    }
}

/// The undo of a drag gives a vector the named start point that it has: the
/// points on it stay measured (recorded: `vector_point_on_named_head_undone`).
#[test]
fn the_undo_of_a_drag_leaves_a_named_start_point_alone() {
    use crate::properties::Field::StartPoint;
    let mut wb = Workbench::from_script("A = (1, 1)\nu = (4, 0)\nP = Point(u)").unwrap();
    wb.edit_property(&["u".into()], StartPoint, "A", None)
        .unwrap();
    for mut doc in reopened(&wb).into_iter().chain([wb]) {
        drag(&mut doc, "u", (4.5, 1.0), (5.0, 2.0));
        assert!(doc.undo());
        assert!(!doc.construction().path_is_unmeasured(find(&doc, "u")));
        assert!(doc.move_point(find(&doc, "P"), 5.0, 2.0));
        assert_eq!(place(&doc, "P"), (5.0, 2.0));
    }
}
