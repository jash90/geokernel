//! The order of the algebra view after an object was replaced, as recorded
//! from Desktop 112919f: its kernel with a view that adds and removes its
//! nodes as `AlgebraTree` does.

use super::Workbench;
use crate::options::Opt;

/// The labels of the shown rows, in the order of the view.
fn shown(w: &mut Workbench) -> String {
    w.refresh_rows();
    let labels: Vec<&str> = w.shown_rows().map(|row| row.label.as_str()).collect();
    labels.join(" ")
}

fn typed(lines: &str) -> Workbench {
    let mut w = Workbench::default();
    w.set_option(Opt::Auxiliary, "true").unwrap();
    for line in lines.split(" | ") {
        w.run_line(line)
            .unwrap_or_else(|e| panic!("{lines}: {line}: {e}"));
        w.refresh_rows();
    }
    w
}

/// The lines before, the line that gives an object another definition, and
/// the labels after it.
const REPLACED: &[(&str, &str, &str)] = &[
    // nothing is computed from the object: it is removed and added last
    ("k = false | w = Slider(k, 10) | d = 2w", "k = 3", "w d k"),
    ("a = 1 | b = a + 1 | c = 5", "b = 2a", "a c b"),
    ("a = 1 | b = a + 1 | c = 5", "b = 3", "a c b"),
    ("a = 1 | b = 1 | B = (3, 4)", "b = a", "a B b"),
    (
        "a = 1 | k = 2 | w = Slider(k, 10) | q = 5",
        "k = 2a",
        "a w q k",
    ),
    ("k = 2 | w = Slider(k, 10) | q = 5", "k = \"abc\"", "w q k"),
    ("A = (1, 2) | B = (3, 4)", "A = \"abc\"", "B A"),
    ("t = \"abc\" | B = (3, 4)", "t = (1, 2)", "B t"),
    ("t = \"abc\" | B = (3, 4)", "t = {1, 2}", "B t"),
    ("t = \"abc\" | B = (3, 4)", "t: x + y = 1", "B t"),
    ("t = \"abc\" | B = (3, 4)", "t(x) = x^2", "B t"),
    ("t = \"abc\" | B = (3, 4)", "t = B + \"\"", "B t"),
    ("a = 1 | t = \"v\" + a | B = (3, 4)", "t = \"abc\"", "a B t"),
    ("c: x^2 + y^2 = 1 | B = (3, 4)", "c: x + y = 4", "B c"),
    ("c: x + y = 4 | B = (3, 4)", "c: x^2 + y^2 = 4", "B c"),
    ("f(x) = x | B = (3, 4)", "f(x, y) = x + y", "B f"),
    ("f(x) = x | B = (3, 4)", "f = 4", "B f"),
    ("f(x) = x | B = (3, 4)", "f = \"abc\"", "B f"),
    ("v = (1, 2) | B = (3, 4)", "v = \"abc\"", "B v"),
    ("L = {1, 2} | B = (3, 4)", "L = \"abc\"", "B L"),
    ("a = 1 | L = {a, 2} | B = (3, 4)", "L = {1, 2}", "a B L"),
    ("a = 1 | L = {1, 2} | B = (3, 4)", "L = {a, 2}", "a B L"),
    ("A = (1, 2) | g: y = 1", "A = Point(g)", "g A"),
    (
        "A = (0, 0) | B = (1, 1) | s = Segment(A, B) | k = 2",
        "s = Line(A, B)",
        "A B k s",
    ),
    (
        "A = (0, 0) | B = (1, 1) | M = Midpoint(A, B) | q = 3",
        "M = Midpoint(B, A)",
        "A B q M",
    ),
    (
        "A = (0, 0) | B = (1, 1) | c = Circle(A, B) | q = 3",
        "c: x^2 + y^2 = 4",
        "A B q c",
    ),
    (
        "f(x) = x | g(x) = f(x) + 1 | B = (3, 4)",
        "g(x) = x^2",
        "f B g",
    ),
    (
        "f(x) = x | g(x) = f(x) + 1 | B = (3, 4)",
        "g(x) = f(x) + 2",
        "f B g",
    ),
    ("a = 1 | f(x) = a x | B = (3, 4)", "f(x) = 2x", "a B f"),
    ("a = 1 | P = (a, 2) | B = (3, 4)", "P = (1, 2a)", "a B P"),
    ("a = 1 | P = (a, 2) | B = (3, 4)", "P = (1, 2)", "a B P"),
    ("b = Slider(0, 5, 1) | q = 1 | a = 4", "b = a", "q a b"),
    (
        "g: y = 0 | h: x = 0 | S = Intersect(g, h) | q = 1",
        "S = (3, 4)",
        "g h q S",
    ),
    ("A1 = 1 | B1 = A1 + 1 | C1 = 5", "B1 = 2 A1", "A1 C1 B1"),
    ("f: y = 2x | B = (3, 4)", "f: y = x^2", "B f"),
    ("f: y = 2x | B = (3, 4)", "f: y^3 = x^2", "B f"),
    (
        "A = (0, 0) | B = (1, 1) | c = Circle(A, 2) | q = 3",
        "c = Circle(A, B)",
        "A B q c",
    ),
    // with an object computed from it the construction is built again: what
    // it reads now goes before it
    ("a = 1 | b = a + 1 | d = b + 1 | q = 5", "b = 2q", "a q b d"),
    ("a = 1 | b = a + 1 | d = b + 1 | q = 5", "b = 7", "a b d q"),
    (
        "A = (0, 0) | B = (1, 1) | C = (1, 3) | p = Polygon(A, B, C) | k = 2",
        "p = 3",
        "A B C p k",
    ),
    (
        "A = (0, 0) | B = (1, 1) | c = Circle(A, 2) | P = Point(c) | q = 3",
        "c = Circle(A, B)",
        "A B c P q",
    ),
    // a free object is set to a value of its own class
    ("a = 1 | b = a + 1 | c = 5", "a = 2", "a b c"),
    (
        "a = 1 | k = 2 | w = Slider(k, 10) | q = 5",
        "k = 3",
        "a k w q",
    ),
    ("a = 30° | B = (3, 4)", "a = 2", "a B"),
    ("a = 2 | B = (3, 4)", "a = 30°", "a B"),
    ("b = true | B = (3, 4)", "b = false", "b B"),
    ("t = \"abc\" | B = (3, 4)", "t = \"xyz\"", "t B"),
    ("t = \"abc\" | B = (3, 4)", "t = \"x\" + \"y\"", "t B"),
    ("L = {1, 2} | B = (3, 4)", "L = {3, 4, 5}", "L B"),
    ("L = {x, x^2} | B = (3, 4)", "L = {x, 0x}", "L B"),
    ("v = (1, 2) | B = (3, 4)", "v = {1, 2}", "v B"),
    ("v = {1, 2} | B = (3, 4)", "v = (1, 2)", "v B"),
    ("c: x^2 + y^2 = 1 | B = (3, 4)", "c: x^2 + 4y^2 = 4", "c B"),
    ("f: y = 2x | B = (3, 4)", "f: x + y = 3", "f B"),
    ("f(x) = x | B = (3, 4)", "f(x) = 0x", "f B"),
    ("f(x) = x | B = (3, 4)", "f(t) = 3", "f B"),
    (
        "k = 2 | w = Slider(0, 10) | q = 5",
        "w = Slider(k, 10)",
        "k w q",
    ),
    // the same definition, and other constants in the same command
    ("a = 1 | b = a + 1 | B = (3, 4)", "b = a+1", "a b B"),
    (
        "A = (0, 0) | c = Circle(A, 2) | B = (3, 4)",
        "c = Circle(A, 3)",
        "A c B",
    ),
    (
        "A = (0, 0) | c = Circle(A, 2) | B = (3, 4) | P = Point(c)",
        "c = Circle(A, 3)",
        "A c B P",
    ),
];

#[test]
fn a_replaced_object_stands_at_once_where_the_reference_has_it() {
    let mut wrong = Vec::new();
    for &(lines, line, after) in REPLACED {
        let mut w = typed(lines);
        let before = shown(&mut w);
        let mut check = |what: &str, seen: String, expected: &str| {
            if seen != expected {
                wrong.push(format!("{lines} | {line}: {what}: {seen}, not {expected}"));
            }
        };
        if let Err(e) = w.run_line(line) {
            check("typed", e, "");
            continue;
        }
        check("replaced", shown(&mut w), after);
        assert!(w.undo());
        check("undo", shown(&mut w), &before);
        assert!(w.redo());
        check("redo", shown(&mut w), after);
        let mut opened = Workbench::default();
        opened
            .load_bytes(&w.export_ggb(None).unwrap(), "order.ggb")
            .unwrap();
        check("file", shown(&mut opened), after);
        let mut restored = Workbench::default();
        restored.restore_text(&w.snapshot_text()).unwrap();
        check("journal", shown(&mut restored), after);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_replaced_object_moves_its_row_and_makes_no_other() {
    let mut w = typed("a = 1 | b = a + 1 | c = 5 | d = 6");
    for (line, after) in [
        ("b = 2a", "a c d b"),
        ("c = \"abc\"", "a d b c"),
        ("b = 4", "a d c b"),
        ("d = 7", "a d c b"),
    ] {
        let made = w.rows_formatted();
        w.run_line(line).unwrap();
        assert_eq!(shown(&mut w), after, "{line}");
        assert_eq!(w.rows_formatted() - made, 1, "{line}");
    }
    // Nor does a value that changes later.
    let a = w.construction().id("a").unwrap();
    let made = w.rows_formatted();
    assert!(w.set_number(a, 3.0));
    assert_eq!(shown(&mut w), "a d c b");
    assert_eq!(w.rows_formatted() - made, 1);
}

#[test]
fn a_replaced_object_is_put_into_its_group_at_once() {
    for (sort, lines, line, before, after) in [
        // free and dependent objects
        ("0", "a = 1 | b = a + 1 | c = 5", "b = 3", "a c b", "a b c"),
        ("0", "a = 1 | b = 1 | c = 5", "b = 2a", "a b c", "a c b"),
        // the types: Liczba, Punkt, Tekst
        (
            "1",
            "A = (1, 2) | B = (3, 4) | k = 1",
            "A = \"abc\"",
            "k A B",
            "k B A",
        ),
        // one layer, by the labels
        (
            "2",
            "A = (1, 2) | B = (3, 4) | k = 1",
            "A = \"abc\"",
            "A B k",
            "A B k",
        ),
    ] {
        let mut w = typed(lines);
        w.set_option(Opt::AlgebraSort, sort).unwrap();
        assert_eq!(shown(&mut w), before, "{sort}: {lines}");
        w.run_line(line).unwrap();
        assert_eq!(shown(&mut w), after, "{sort}: {line}");
        assert!(w.undo());
        assert_eq!(shown(&mut w), before, "{sort}: undo of {line}");
        assert!(w.redo());
        assert_eq!(shown(&mut w), after, "{sort}: redo of {line}");
    }
}

/// `ConstructionTableDataD.moveInConstructionList` moves the rows of the
/// protocol alone. The algebra view keeps its nodes until it is made again.
#[test]
fn a_move_in_the_protocol_waits_for_the_next_algebra_view() {
    let moved = |lines: &str| {
        let mut w = typed(lines);
        let last = w.construction().protocol_elements().count() - 1;
        let before = shown(&mut w);
        assert!(w.move_protocol_element(last, 0));
        assert_eq!(shown(&mut w), before, "{lines}");
        w
    };
    let mut w = moved("a = 1 | b = 2 | c = 3");
    assert!(w.undo());
    assert_eq!(shown(&mut w), "a b c");
    assert!(w.redo());
    assert_eq!(shown(&mut w), "c a b");
    w.run_line("d = 4").unwrap();
    assert_eq!(shown(&mut w), "c a b d");

    // Later objects stand behind the nodes that stay.
    let mut w = moved("a = 1 | b = 2 | c = 3");
    for (line, after) in [
        ("b = 7", "a b c"),
        ("d = 4", "a b c d"),
        ("b = a + 1", "a c d b"),
        ("e = 5", "a c d b e"),
    ] {
        w.run_line(line).unwrap();
        assert_eq!(shown(&mut w), after, "{line}");
    }
    assert!(w.undo());
    assert_eq!(shown(&mut w), "c a d b");

    // A replaced object with others computed from it, and another order of
    // the view, make the view again.
    let mut w = moved("a = 1 | b = 2 | d = b | c = 3");
    w.run_line("b = a").unwrap();
    assert_eq!(shown(&mut w), "c a b d");
    let mut w = moved("a = 1 | b = 2 | c = 3");
    w.set_option(Opt::AlgebraSort, "1").unwrap();
    assert_eq!(shown(&mut w), "a b c");
    w.set_option(Opt::AlgebraSort, "3").unwrap();
    assert_eq!(shown(&mut w), "c a b");

    // An element that comes over the current step is added at its place.
    let mut w = typed("a = 1 | b = 2 | c = 3");
    assert!(w.set_construction_step(1));
    assert!(w.move_protocol_element(2, 0));
    assert_eq!(shown(&mut w), "c a b");
}
