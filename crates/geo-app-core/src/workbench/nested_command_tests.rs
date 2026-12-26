//! The life of a line with a command inside a command: its hidden objects
//! come and go with it, and its text stays as typed.

use super::*;

/// The first opening may write a definition in another way, a second does not.
fn reopened(wb: &Workbench) -> Workbench {
    let open = |wb: &Workbench| {
        let mut again = Workbench::default();
        let bytes = wb.export_ggb(None).unwrap();
        again.load_bytes(&bytes, "file.ggb").unwrap();
        again
    };
    let once = open(wb);
    let same = once.export_ggb(None).unwrap() == open(&once).export_ggb(None).unwrap();
    assert!(same, "a second saving changes the file");
    once
}

/// The objects, hidden ones too, with their values. A hidden name holds a
/// number that counts objects, so only the kind of it is told.
fn objects(wb: &Workbench) -> Vec<String> {
    let c = wb.construction();
    let name = |id| match c.label(id).strip_prefix('\0') {
        Some(hidden) => hidden.trim_end_matches(|c: char| c.is_ascii_digit()),
        None => c.label(id),
    };
    c.ids()
        .map(|id| format!("{} = {:?}", name(id), c.value(id)))
        .collect()
}

fn definition(wb: &Workbench, label: &str) -> String {
    wb.property_value(wb.construction.id(label).unwrap(), Field::Definition)
}

/// `line` defines `w` or `W`, and reads the object `input`.
fn check(script: &str, line: &str, input: &str) {
    let label = line.split([' ', '(']).next().unwrap();
    let mut wb = Workbench::from_script(script).unwrap();
    let before = objects(&wb);
    wb.run_line(line)
        .unwrap_or_else(|error| panic!("{line}: {error}"));
    let after = objects(&wb);
    let typed = definition(&wb, label);

    assert!(wb.undo(), "{line}");
    assert_eq!(objects(&wb), before, "undone: {line}");
    assert!(wb.redo(), "{line}");
    assert_eq!(objects(&wb), after, "redone: {line}");

    let again = reopened(&wb);
    assert_eq!(objects(&again).last(), after.last(), "opened: {line}");
    assert_eq!(definition(&again, label), typed, "opened: {line}");
    let mut text = Workbench::default();
    assert_eq!(text.restore_text(&wb.snapshot_text()).unwrap(), []);
    assert_eq!(objects(&text), after, "the text of the document: {line}");

    let renamed = format!("{input}_7");
    wb.rename_object(input, &renamed).unwrap();
    assert_ne!(definition(&wb, label), typed, "{line}");
    assert!(definition(&wb, label).contains(&renamed), "{line}");
    assert_eq!(objects(&wb).last(), after.last(), "renamed: {line}");
    assert!(wb.undo(), "{line}");

    // An edit in place can leave hidden objects behind; no file has them.
    wb.run_line(&format!("{label} = \"text\"")).unwrap();
    assert_eq!(
        objects(&reopened(&wb)).len(),
        before.len() + 1,
        "redefined: {line}"
    );
    assert!(wb.undo(), "{line}");
    assert_eq!(objects(&wb), after, "{line}");

    let id = wb.construction.id(label).unwrap();
    assert!(wb.delete(id), "{line}");
    assert_eq!(objects(&wb), before, "deleted: {line}");
    assert!(wb.undo(), "{line}");
    let id = wb.construction.id(input).unwrap();
    assert!(wb.delete(id), "{line}");
    assert!(wb.construction.id(label).is_none(), "{line}");
    let left = objects(&wb);
    assert!(left.iter().all(|object| before.contains(object)), "{line}");
}

const PLANE: &str = "A = (1, 2)\nB = (4, 1)\nC = (2, 5)\nn = 3\nf(x) = x^3 - 3x + 1\n\
                     k = Ellipse((-2, 0), (2, 0), B)\nc = Circle((0, 0), 2)\nq = Polygon(A, B, C)\n";

#[test]
fn the_first_result_of_a_nested_command() {
    for (line, input) in [
        ("w = Circle(Focus(k), 2)", "k"),
        ("w = Slope(Tangent(B, c))", "c"),
        ("w = Slope(Tangent(A, x^2 + y^2 = 1))", "A"),
        ("w = Distance(B, Root(f, 0, 3))", "f"),
        ("W = Midpoint(Vertex(q), C)", "q"),
        ("W = Rotate(A, Angle(q), B)", "q"),
        ("w = Length(Segment(A, 3))", "A"),
        ("w = Area(Translate(q, (1, 1)))", "q"),
        ("w = Slope(Tangent(Focus(k), Circle(Vertex(k), 1)))", "k"),
    ] {
        check(PLANE, line, input);
    }
}

#[test]
fn an_equation_with_a_nested_command() {
    for (line, input) in [
        ("w = Radius(x^2 + y^2 = Distance(A, B))", "A"),
        ("w = Slope(y = Distance(A, B) x + 1)", "B"),
    ] {
        check(PLANE, line, input);
    }
}

#[test]
fn a_nested_polygon_of_expressions() {
    for (line, input) in [
        ("w = Area(Polygon(A, B, (1, n)))", "n"),
        ("w = Area(Polygon(A, Midpoint(B, C), C))", "B"),
        ("w = Perimeter(Polygon(A, B, n + 1))", "n"),
    ] {
        check(PLANE, line, input);
    }
}
