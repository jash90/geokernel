//! The numbers of the random commands survive undo and a saved document
//! (`SetRandomValue`), and F9 and `SetValue` change them.

use super::*;

fn number(w: &Workbench, label: &str) -> f64 {
    let c = w.construction();
    match c.value(c.id(label).unwrap()) {
        Value::Number(v) => v,
        other => panic!("{label} is {other:?}"),
    }
}

fn random_document() -> Workbench {
    let mut w = Workbench::default();
    w.run_line("r = RandomBetween(1, 1000000)").unwrap();
    w.run_line("u = RandomUniform(0, 1)").unwrap();
    w.run_line("a = random()").unwrap();
    w
}

#[test]
fn undo_keeps_the_numbers_drawn() {
    let mut w = random_document();
    let (r, u, a) = (number(&w, "r"), number(&w, "u"), number(&w, "a"));
    w.run_line("n = 5").unwrap();
    assert!(w.undo());
    assert_eq!(number(&w, "r"), r);
    assert_eq!(number(&w, "u"), u);
    assert_eq!(number(&w, "a"), a);
}

#[test]
fn a_saved_document_keeps_the_numbers_drawn() {
    let w = random_document();
    let text = w.snapshot_text();
    let mut reopened = Workbench::default();
    assert!(reopened.restore_text(&text).unwrap().is_empty());
    for label in ["r", "u", "a"] {
        assert_eq!(number(&reopened, label), number(&w, label), "{label}");
    }
}

#[test]
fn set_value_gives_a_random_command_its_number() {
    let mut w = random_document();
    let r = number(&w, "r");
    w.run_line("SetValue(r, 7)").unwrap();
    assert_eq!(number(&w, "r"), 7.0);
    // out of the bounds: the number stays
    w.run_line("SetValue(r, 0)").unwrap();
    assert_eq!(number(&w, "r"), 7.0);
    w.run_line("SetValue(u, 3)").unwrap();
    assert_eq!(number(&w, "u"), 1.0);
    let text = w.snapshot_text();
    let mut reopened = Workbench::default();
    reopened.restore_text(&text).unwrap();
    assert_eq!(number(&reopened, "r"), 7.0);
    assert_eq!(number(&reopened, "u"), 1.0);
    while number(&w, "r") == 7.0 && w.undo() {}
    assert_eq!(number(&w, "r"), r);
}

#[test]
fn recomputing_draws_new_numbers_that_undo_keeps() {
    let mut w = random_document();
    w.run_line("b = 2 r").unwrap();
    let r = number(&w, "r");
    assert!(w.recompute_construction());
    let r2 = number(&w, "r");
    assert_ne!(r2, r);
    assert_eq!(number(&w, "b"), 2.0 * r2);
    let text = w.snapshot_text();
    let mut reopened = Workbench::default();
    reopened.restore_text(&text).unwrap();
    assert_eq!(number(&reopened, "r"), r2);
}

#[test]
fn set_value_of_a_random_element_survives_reopen() {
    let mut wb = Workbench::default();
    wb.run_line("P = RandomElement({(1, 2), (7, 7), (3, 3)})")
        .unwrap();
    wb.run_line("SetValue(P, (7, 7))").unwrap();
    let point = |wb: &Workbench| wb.construction().value(wb.construction().id("P").unwrap());
    assert_eq!(point(&wb), Value::Point { x: 7.0, y: 7.0 });
    let mut again = Workbench::default();
    again.restore_text(&wb.snapshot_text()).unwrap();
    assert_eq!(point(&again), Value::Point { x: 7.0, y: 7.0 });
}

#[test]
fn replacing_a_dependent_list_replays_random_algorithms_in_load_order() {
    let mut w = Workbench::default();
    w.set_scripts_allowed(true);
    for line in [
        "left = {1, 2}",
        "right = {3, 4}",
        "last = {5}",
        "joined = Join({left, right})",
        "read = Element(joined, 3)",
        "SetSeed(1)",
        "order = Shuffle(right)",
        "offset = RandomBetween(-20, 20) / 2",
        "joined = Join(left, right, last)",
        "check = RandomBetween(1, 10000)",
    ] {
        w.run_command(line).unwrap();
    }
    // Recorded with the pinned GeoGebra harness after the two passes of
    // the XML rebuild, including the anonymous draw in the quotient.
    assert_eq!(number(&w, "check"), 5593.0);
}

fn value(w: &Workbench, label: &str) -> Value {
    let c = w.construction();
    c.value(c.id(label).unwrap())
}

#[test]
fn undo_and_reopen_keep_random_points_and_shuffles() {
    // `RedefineTest.undoShouldNotRandomizeShuffle`; `AlgoRandomPointIn*`
    // keep a saved point that lies in their region (`setRandomValue`)
    let mut w = Workbench::default();
    w.run_line("L_1 = Shuffle(1..10)").unwrap();
    w.run_line("p = Polygon((0, 0), (4, 0), (0, 3))").unwrap();
    w.run_line("P = RandomPointIn(p)").unwrap();
    let (list, point) = (value(&w, "L_1"), value(&w, "P"));
    let shuffled = |w: &Workbench| {
        let c = w.construction();
        format!("{:?}", c.elements(c.id("L_1").unwrap()))
    };
    let order = shuffled(&w);
    w.run_line("n = 1").unwrap();
    assert!(w.undo());
    assert_eq!(shuffled(&w), order);
    assert_eq!(value(&w, "P"), point);
    let mut reopened = Workbench::default();
    assert!(reopened
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(shuffled(&reopened), order);
    assert_eq!(value(&reopened, "P"), point);
    assert_eq!(value(&reopened, "L_1"), list);
    // `SetValue` gives the point when it lies inside
    w.run_line("SetValue(P, (1, 1))").unwrap();
    assert_eq!(value(&w, "P"), Value::Point { x: 1.0, y: 1.0 });
    w.run_line("SetValue(P, (9, 9))").unwrap();
    assert_eq!(value(&w, "P"), Value::Point { x: 1.0, y: 1.0 });
    let mut reopened = Workbench::default();
    reopened.restore_text(&w.snapshot_text()).unwrap();
    assert_eq!(value(&reopened, "P"), Value::Point { x: 1.0, y: 1.0 });
}
