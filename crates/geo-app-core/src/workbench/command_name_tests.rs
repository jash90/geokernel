//! Saving a command beside an object that has the name of the command.

use super::Workbench;

fn labelled_values(w: &Workbench) -> Vec<String> {
    let c = w.construction();
    let labelled = c.ids().filter(|&id| !c.label(id).starts_with('\0'));
    labelled
        .map(|id| format!("{} {:?} {:?}", c.label(id), c.kind(id), c.value(id)))
        .collect()
}

#[test]
fn an_object_named_like_a_command_does_not_change_how_the_command_is_saved() {
    for script in [
        "P = (3, 0)\nc = Circle((0, 0), 1)\n{s, t} = Tangent(P, c)\nTangent = (1, 1)",
        "c: x^2 + 4 y^2 = 4\nF = Focus(c)\nFocus = 3",
        "f(x) = sin(x)\nR = Roots(f, 1, 10)\nRoots = (1, 1)",
        "f(x) = sin(x)\nR = Roots(f, 1, 4)\nRoots = (1, 1)",
        "f(x) = sin(x)\nR = Extremum(f, 1, 4)\nExtremum = 2",
        "f(x) = sin(x)\nb = 10\nR = Roots(f, 1, b)\nd = x(R_{3})\nRoots = (1, 1)",
        "Polygon = 3\nA = (1, 1)\nB = (2, 0.5)\np = Polygon(A, B, 4)\n\
         L = {(0, 0), (4, 0), (0, 4)}\nq = Polygon(L)\nV = Centroid(q)",
        "Intersect = 3\nP = (0, 1)\nQ = (1, 1)\nh(x) = x^2 - 4\n\
         X = Intersect(h, Line(P, Q))\nd = x(X_{1})",
    ] {
        let mut w = Workbench::from_script(script).unwrap();
        // The third root is left, without a value and after two empty slots.
        if let Some(b) = w.construction().id("b") {
            assert!(w.set_number(b, 2.0));
        }
        for _ in 0..2 {
            let bytes = w
                .export_ggb(None)
                .unwrap_or_else(|e| panic!("{script}: {e}"));
            let mut reopened = Workbench::default();
            reopened
                .load_for_export(&bytes, "named.ggb")
                .unwrap_or_else(|e| panic!("{script}: {e}"));
            assert_eq!(labelled_values(&reopened), labelled_values(&w), "{script}");
            w = reopened;
        }
    }
}
