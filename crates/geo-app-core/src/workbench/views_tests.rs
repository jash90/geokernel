//! Which graphics views new objects are in (`GeoElement` and its
//! `viewFlags`).

use super::Workbench;
use crate::views::ViewId;

fn views(wb: &Workbench, label: &str) -> [bool; 2] {
    let id = wb.construction().id(label).unwrap();
    ViewId::ALL.map(|view| wb.in_view(id, view))
}

/// The constructor of `GeoElement` puts an object made while the second
/// view is active into that view only (`initWith`); one made in the first
/// view has no list (`viewFlags` null) until a view is put into it or taken
/// out, which starts from no view (`setVisibility`), so it leaves the first.
/// A document read again (an undo, a file) gives every object its list.
#[test]
fn new_objects_are_in_the_view_they_were_made_in() {
    let mut wb = Workbench::default();
    wb.set_perspective("GD").unwrap();
    wb.set_scripts_allowed(true);
    wb.run_line("A = (1, 1)").unwrap();
    wb.run_command("SetActiveView(2)").unwrap();
    wb.run_line("B = (2, 1)").unwrap();
    assert_eq!(views(&wb, "A"), [true, false]);
    assert_eq!(views(&wb, "B"), [false, true]);
    wb.run_command("SetVisibleInView(B, 1, true)").unwrap();
    assert_eq!(views(&wb, "B"), [true, true]);
    wb.run_command("SetActiveView(1)").unwrap();
    for line in ["E = (4, 4)", "F = (4, 5)", "G = (4, 6)", "H = (4, 7)"] {
        wb.run_line(line).unwrap();
    }
    wb.run_command("SetVisibleInView(E, 2, true)").unwrap();
    wb.run_command("SetVisibleInView(F, 2, false)").unwrap();
    assert_eq!(views(&wb, "E"), [false, true]);
    assert_eq!(views(&wb, "F"), [false, false]);
    // once it has a list, it keeps the first view
    wb.run_command("SetVisibleInView(E, 1, true)").unwrap();
    wb.run_command("SetVisibleInView(E, 2, false)").unwrap();
    assert_eq!(views(&wb, "E"), [true, false]);
    // a renamed object has no list either
    wb.run_command("Rename(G, \"K\")").unwrap();
    wb.run_command("SetVisibleInView(K, 2, true)").unwrap();
    assert_eq!(views(&wb, "K"), [false, true]);
    // after an undo every object has its list
    wb.run_line("J = (5, 5)").unwrap();
    assert!(wb.undo());
    wb.run_command("SetVisibleInView(H, 2, true)").unwrap();
    assert_eq!(views(&wb, "H"), [true, true]);
    // and in a file read again
    let mut opened = Workbench::default();
    opened
        .load_bytes(&wb.export_ggb(None).unwrap(), "views")
        .unwrap();
    opened.set_scripts_allowed(true);
    for (label, expected) in [
        ("A", [true, false]),
        ("B", [true, true]),
        ("E", [true, false]),
        ("F", [false, false]),
        ("K", [false, true]),
        ("H", [true, true]),
    ] {
        assert_eq!(views(&opened, label), expected, "{label}");
    }
    opened.run_command("SetVisibleInView(A, 2, true)").unwrap();
    assert_eq!(views(&opened, "A"), [true, true]);
}

#[test]
fn stacked_dot_coordinates_follow_the_view_that_updates_them() {
    use crate::interact::ViewTransform;
    use geo_kernel::svg::View;

    let mut w =
        Workbench::from_script("dots = DotPlot({1, 1.15}, true)\nD = Element(dots, 2)").unwrap();
    w.set_perspective("GD").unwrap();
    let at = |scale: f64| {
        ViewTransform::new(
            View {
                xmin: -400.0 / scale,
                xmax: 400.0 / scale,
                ymin: -300.0 / scale,
                ymax: 300.0 / scale,
            },
            800.0,
            600.0,
        )
    };
    let c = w.construction();
    let dots = c.id("dots").unwrap();
    let d = c.id("D").unwrap();
    w.set_view(at(50.0));
    w.publish_views(Some(at(100.0)));
    assert_eq!(w.construction().point(d), Some((1.0, 0.3)));
    w.set_in_view(&[dots], ViewId::Second, true);
    w.set_in_view(&[dots], ViewId::First, false);
    assert_eq!(w.construction().point(d), Some((1.15, 0.05)));
    w.set_view(at(40.0));
    assert_eq!(w.construction().point(d), Some((1.15, 0.05)));
    w.set_in_view(&[dots], ViewId::First, true);
    assert_eq!(w.construction().point(d), Some((1.0, 0.375)));
    // A view move repositions the list, but the drawable writes the shared
    // point coordinates without cascading to the objects that read them.
    w.set_view(at(50.0));
    assert_eq!(w.construction().point(d), Some((1.0, 0.375)));
    w.publish_views(Some(at(125.0)));
    assert_eq!(w.construction().point(d), Some((1.0, 0.375)));
    // A reader made now copies the coordinates of the view that drew last.
    w.run_line("E = Element(dots, 2)").unwrap();
    let e = w.construction().id("E").unwrap();
    assert_eq!(w.construction().point(e), Some((1.15, 0.04)));
}
