//! A polygon, a polyline, an arc, a sector and a segment are numbers in a
//! formula: what reads them follows a moved vertex, undo, redo, a new name and
//! a saved file.

use geo_app_core::workbench::Workbench;
use geo_kernel::Value;

const LABELS: [&str; 7] = ["n", "m", "r", "D", "q", "u", "t"];

fn document() -> Workbench {
    let mut w = Workbench::default();
    for line in [
        "A = (0, 0)",
        "B = (4, 0)",
        "C = (0, 2)",
        "p = Polygon(A, B, C)",
        "n = p / 2",
        "m = n + 1",
        "r = sqrt(p)",
        "D = (p, 1)",
        "f(x) = p x",
        "q = f(3)",
        "u = If(p > 5, 1, 2)",
        "g(x) = x^2",
        "t = g(p)",
    ] {
        w.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    w
}

fn values(w: &Workbench) -> Vec<f64> {
    let c = w.construction();
    let value = |label| match c.value(c.id(label).unwrap_or_else(|| panic!("`{label}` is lost"))) {
        Value::Number(v) => v,
        Value::Point { x, .. } => x,
        other => panic!("{label}: {other:?}"),
    };
    LABELS.into_iter().map(value).collect()
}

/// The numbers that belong to a polygon of the area `area`.
fn of(area: f64) -> Vec<f64> {
    let branch = if area > 5.0 { 1.0 } else { 2.0 };
    vec![
        area / 2.0,
        area / 2.0 + 1.0,
        area.sqrt(),
        area,
        3.0 * area,
        branch,
        area * area,
    ]
}

#[test]
fn a_formula_follows_the_area_of_a_polygon() {
    let mut w = document();
    assert_eq!(values(&w), of(4.0));
    let b = w.construction().id("B").unwrap();
    assert!(w.move_point(b, 9.0, 0.0));
    assert_eq!(values(&w), of(9.0));
    assert!(w.undo());
    assert_eq!(values(&w), of(4.0));
    assert!(w.redo());
    assert_eq!(values(&w), of(9.0));
}

#[test]
fn a_renamed_and_saved_polygon_stays_in_its_formulas() {
    let mut w = document();
    w.rename_object("p", "area").unwrap();
    let b = w.construction().id("B").unwrap();
    assert!(w.move_point(b, 9.0, 0.0));
    assert_eq!(values(&w), of(9.0));
    let mut again = Workbench::default();
    let bytes = w.export_ggb(None).unwrap();
    assert_eq!(again.load_bytes(&bytes, "shapes.ggb"), Ok(()));
    assert_eq!(again.file_import_losses(), (0, 0));
    let b = again.construction().id("B").unwrap();
    assert!(again.move_point(b, 4.0, 0.0));
    assert_eq!(values(&again), of(4.0));
}

#[test]
fn formulas_go_with_their_polygon() {
    let mut w = document();
    let p = w.construction().id("p").unwrap();
    assert!(w.delete(p));
    assert!(w.construction().id("n").is_none() && w.construction().id("t").is_none());
    assert!(w.undo());
    assert_eq!(values(&w), of(4.0));
}
