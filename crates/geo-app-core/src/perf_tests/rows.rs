//! The cached algebra rows are those made from scratch, and a change makes
//! only the rows whose value or definition changed.

use super::{session, Rng};
use crate::options::Opt;
use crate::workbench::{Row, Workbench};
use geo_kernel::kernel::Value;

#[test]
fn cached_rows_equal_rows_made_from_scratch_through_random_sessions() {
    for seed in 1..=16u64 {
        let mut wb = Workbench::default();
        let mut rng = Rng(seed * 104_729);
        session(&mut wb, seed * 31, 70, |wb, edit| {
            assert_eq!(
                wb.rows().to_vec(),
                wb.rows_reference(),
                "seed {seed}, after {edit:?}"
            );
            // A few moves outside any gesture, each checked.
            let c = wb.construction();
            let free: Vec<_> = c
                .ids()
                .filter(|&id| matches!(c.value(id), Value::Point { .. }) && c.def(id).is_free())
                .collect();
            if free.is_empty() {
                return;
            }
            let id = free[rng.below(free.len())];
            for _ in 0..2 {
                wb.move_point(id, rng.coord(), rng.coord());
                assert_eq!(
                    wb.rows().to_vec(),
                    wb.rows_reference(),
                    "seed {seed}, a move"
                );
            }
        });
    }
}

/// A grid of `cells` independent cells: a free point with four dependents
/// (segment, circle, midpoint and, through its neighbours, a line).
fn grid(cells: usize) -> Workbench {
    let mut s = String::new();
    for i in 0..cells {
        let x = i as f64 * 5.0;
        s += &format!(
            "P_{{{i}}} = ({x}, 0)\nQ_{{{i}}} = ({}, 0)\nR_{{{i}}} = ({x}, 2)\n\
             s_{{{i}}} = Segment(P_{{{i}}}, R_{{{i}}})\nl_{{{i}}} = Line(Q_{{{i}}}, R_{{{i}}})\n\
             k_{{{i}}} = Circle(P_{{{i}}}, Q_{{{i}}})\nM_{{{i}}} = Midpoint(P_{{{i}}}, Q_{{{i}}})\n",
            x + 2.0
        );
    }
    Workbench::from_script(&s).unwrap()
}

#[test]
fn a_move_makes_only_the_rows_whose_value_changed() {
    for cells in [10, 100] {
        let mut wb = grid(cells);
        wb.rows();
        let (built, made) = (wb.rows_built(), wb.rows_formatted());
        assert_eq!(made, wb.construction().len() as u64, "every row made once");
        let p = wb.construction().id("P_{3}").unwrap();
        // P, its segment, its circle and its midpoint change.
        assert!(wb.move_point(p, 15.5, 0.25));
        wb.rows();
        assert_eq!(wb.rows_formatted() - made, 4, "{cells} cells");
        assert_eq!(wb.rows_built() - built, 1);
        // A move below the shown precision changes values, not texts: the
        // list does not change.
        let (built, made) = (wb.rows_built(), wb.rows_formatted());
        assert!(wb.move_point(p, 15.5 + 1e-9, 0.25));
        wb.rows();
        assert_eq!(wb.rows_built(), built, "{cells} cells");
        assert_eq!(wb.rows_formatted() - made, 4);
        // Nothing changed: nothing is made.
        let made = wb.rows_formatted();
        wb.rows();
        wb.rows();
        assert_eq!(wb.rows_formatted(), made);
    }
}

#[test]
fn an_added_object_makes_one_row_and_a_rebuild_only_the_rows_that_changed() {
    let mut wb = grid(20);
    wb.rows();
    let made = wb.rows_formatted();
    wb.run_line("Z = Midpoint(P_{1}, R_{1})").unwrap();
    wb.rows();
    assert_eq!(wb.rows_formatted() - made, 1);
    // Deleting renumbers the objects after the deleted ones; their rows
    // stay, with the new ids.
    let (made, built) = (wb.rows_formatted(), wb.rows_built());
    let z = wb.construction().id("Z").unwrap();
    assert!(wb.delete(z));
    assert_eq!(wb.rows().to_vec(), wb.rows_reference());
    assert_eq!(wb.rows_formatted() - made, 0);
    assert_eq!(wb.rows_built() - built, 1);
    let made = wb.rows_formatted();
    let p = wb.construction().id("P_{1}").unwrap();
    // P, its segment, its circle and its midpoint go.
    assert!(wb.delete(p));
    assert_eq!(wb.rows().to_vec(), wb.rows_reference());
    assert_eq!(wb.rows_formatted() - made, 0);
    // Undo brings them back: their four rows are made.
    let made = wb.rows_formatted();
    assert!(wb.undo());
    assert_eq!(wb.rows().to_vec(), wb.rows_reference());
    assert_eq!(wb.rows_formatted() - made, 4);
    let made = wb.rows_formatted();
    assert!(wb.redo());
    assert_eq!(wb.rows().to_vec(), wb.rows_reference());
    assert_eq!(wb.rows_formatted() - made, 0);
    // Undo of a move: the rows whose value changed back.
    assert!(wb.undo());
    wb.rows();
    let q = wb.construction().id("Q_{3}").unwrap();
    assert!(wb.move_point(q, 16.5, 0.5));
    wb.rows();
    let made = wb.rows_formatted();
    assert!(wb.undo());
    assert_eq!(wb.rows().to_vec(), wb.rows_reference());
    // Q, its line, its circle and its midpoint.
    assert_eq!(wb.rows_formatted() - made, 4);
}

#[test]
fn a_rebuild_makes_the_row_of_a_label_that_names_another_object() {
    // Each pair: the same label, kind and value, from another definition
    // line, another line's labels, or a definition shown another way. A
    // file opened over another replaces the construction in one step.
    let pairs = [
        (
            "A = (1, 2)\nB = (5, 3)\nM = Midpoint(B, A)\n",
            "A = (1, 2)\nB = (5, 3)\nM = Midpoint(A, B)\n",
        ),
        (
            "A = (1, 2)\nB = (5, 3)\nC = (3, 7)\nP = Polygon(A, B, C)\n",
            "a = 5\nA = (1, 2)\nB = (5, 3)\nC = (3, 7)\nP = Polygon(A, B, C)\n",
        ),
        (
            "A = (1, 0)\nB = (0, 0)\nC = (0, 1)\nw = Angle(A, B, C)\n",
            "A = (1, 0)\nB = (0, 0)\nC = (0, 1)\nw = pi / 2\n",
        ),
    ];
    for (one, other) in pairs {
        for (from, to) in [(one, other), (other, one)] {
            let mut wb = Workbench::from_script(from).unwrap();
            wb.rows();
            wb.load_script(to).unwrap();
            assert_eq!(
                wb.rows().to_vec(),
                wb.rows_reference(),
                "{from:?} to {to:?}"
            );
        }
    }
}

#[test]
fn conic_rows_show_the_equation_and_change_only_with_the_conic() {
    let mut wb = Workbench::from_script(
        "A = (-2, 0)\nB = (2, 0)\nm = 3\ne = Ellipse(A, B, m)\nP = (7, 7)\n\
         f(x) = x^2\nk = 1\nh = Hyperbola(A, B, k)\n",
    )
    .unwrap();
    let rows = wb.rows().to_vec();
    assert_eq!(rows, wb.rows_reference());
    // 5x² + 9y² = 45 is x²/9 + y²/5 = 1.
    assert_eq!(rows[3].value.as_deref(), Some("5x² + 9y² = 45"));
    // The sign of the matrix is the reference's.
    assert_eq!(rows[7].value.as_deref(), Some("-3x² + y² = -3"));
    assert_eq!(rows[5].value, None);
    // A point the conics do not read moves: only its own row is made.
    let made = wb.rows_formatted();
    let p = wb.construction().id("P").unwrap();
    assert!(wb.move_point(p, 8.0, 7.5));
    wb.rows();
    assert_eq!(wb.rows_formatted() - made, 1);
    // A focus moves: its row and both conics.
    let made = wb.rows_formatted();
    let a = wb.construction().id("A").unwrap();
    assert!(wb.move_point(a, -2.0, 1.0));
    assert_eq!(wb.rows().to_vec(), wb.rows_reference());
    assert_eq!(wb.rows_formatted() - made, 3);
}

/// The styles of the algebra view (`Opt::AlgebraStyle`), the one that shows
/// definitions and values first.
const STYLES: [&str; 4] = ["3", "0", "1", "2"];

/// The rows of the algebra view, brought up to date, in its order.
fn shown(wb: &mut Workbench) -> Vec<Row> {
    wb.refresh_rows();
    wb.shown_rows().cloned().collect()
}

/// The rows shown are those made from scratch, in the order of the
/// construction and in the style of the algebra view.
fn assert_fresh(wb: &mut Workbench, style: &str, what: &str) {
    let rows = shown(wb);
    assert_eq!(rows, wb.rows_anew(), "style {style}, {what}");
    // the oracle knows this style alone
    if style == STYLES[0] {
        assert_eq!(rows, wb.rows_reference(), "{what}");
    }
}

/// `line` typed over an object of `script`: the rows after it, its undo and
/// its redo, in every style of the algebra view. Whether it was redefined in
/// place, without a rebuild.
fn follows_edit(script: &str, line: &str) -> bool {
    let mut in_place = true;
    for style in STYLES {
        let mut wb = Workbench::from_script(script).unwrap();
        wb.set_option(Opt::AlgebraStyle, style).unwrap();
        // cells are shown as well
        wb.set_option(Opt::Auxiliary, "true").unwrap();
        wb.rows();
        let rebuilds = wb.rebuilds();
        wb.run_line(line).unwrap();
        in_place &= wb.rebuilds() == rebuilds;
        assert_fresh(&mut wb, style, &format!("{script:?}, then {line:?}"));
        assert!(wb.undo());
        assert_fresh(&mut wb, style, &format!("{script:?}, undo of {line:?}"));
        assert!(wb.redo());
        assert_fresh(&mut wb, style, &format!("{script:?}, redo of {line:?}"));
    }
    in_place
}

fn assert_redefined_in_place(script: &str, line: &str) {
    assert!(follows_edit(script, line), "{line:?} is not in place");
}

#[test]
fn a_redefined_function_shows_its_new_formula_at_once() {
    // The script, the line typed over `f`, and what the last row shows
    // before and after it.
    let cases = [
        ("f(x) = x\n", "f(x) = 0x", ["x", "0"]),
        ("f(x) = x\n", "f(x) = x^2", ["x", "x^{2}"]),
        ("f(x) = 3\n", "f(x) = 5", ["3", "5"]),
        ("f(x) = x > 2\n", "f(x) = x > 3", ["x > 2", "x > 3"]),
        ("f(x, y) = x + y\n", "f(x, y) = x y", ["x + y", r"x \; y"]),
        ("f(x, y) = 3\n", "f(x, y) = 5", ["3", "5"]),
        ("f: x > y\n", "f: x > 2y", ["x > y", r"x > 2 \; y"]),
        (
            "f(x) = x\ng = Derivative(f)\n",
            "f(x) = x^2",
            ["1", r"2 \; x"],
        ),
        (
            "f(x, y) = x y\ng = Derivative(f, x)\n",
            "f(x, y) = x^2 y",
            ["y", r"2 \; x \; y"],
        ),
    ];
    for (script, line, [before, after]) in cases {
        let mut wb = Workbench::from_script(script).unwrap();
        let assert_shows = |wb: &mut Workbench, body: &str| {
            assert_eq!(wb.rows().to_vec(), wb.rows_reference(), "{line:?}");
            let formula = wb.rows().last().unwrap().formula.clone().unwrap();
            let shown = formula.split_once(" = ").unwrap().1;
            assert_eq!(shown, body, "{line:?}");
        };
        assert_shows(&mut wb, before);
        wb.run_line(line).unwrap();
        assert_shows(&mut wb, after);
        assert!(wb.undo());
        assert_shows(&mut wb, before);
        assert!(wb.redo());
        assert_shows(&mut wb, after);
        assert_redefined_in_place(script, line);
    }
}

#[test]
fn functions_that_read_a_redefined_function_show_what_it_became() {
    for (script, line) in [
        ("f(x) = x\ng(x) = f(x) + 1\n", "f(x) = x^2"),
        ("f(x) = x\ng(x) = f(2x)\nh(x) = g(x + 1)\n", "f(x) = x^3"),
        ("f(x, y) = x y\ng(x, y) = f(x, y) + 1\n", "f(x, y) = x + y"),
        ("f(x) = x\nL = {f, 2f}\ng = Element(L, 1)\n", "f(x) = x^3"),
        ("f(x) = x\nt = FormulaText(f)\n", "f(x) = 0x"),
        ("a = 1\nf(x) = a x\n", "f(x) = a x^2"),
        ("a = 1\nf(x, y) = a x y\n", "f(x, y) = a x + y"),
        ("f(x) = x\ng = f\n", "g = 2f"),
    ] {
        assert_redefined_in_place(script, line);
    }
}

#[test]
fn a_function_with_another_variable_is_another_row() {
    // Only the head of the line tells them apart, also after the rebuild
    // of an undo.
    for (script, line) in [("f(x) = 3\n", "f(t) = 3"), ("f(x, y) = 3\n", "f(u, v) = 3")] {
        assert_redefined_in_place(script, line);
    }
}

#[test]
fn a_function_follows_the_inputs_that_its_formula_names() {
    for (script, line) in [
        // the terms are written out, also where `n` keeps its name
        ("n = 3\nk(x) = Sum(x^j, j, 1, n)\n", "n = 4"),
        ("n = 3\nk(x, y) = Sum(x^j, j, 1, n) + y\n", "n = 4"),
        // the exponent follows the name of the function when it is whole
        ("n = 3\nk(x, y) = sin(x)^n + y\n", "n = 2.5"),
        // the same number of the other kind
        ("a = 30°\nf(x) = a x\n", "a = pi / 6"),
        // a product that becomes a call
        ("a = 2\nk(x) = a (x + 1)\n", "a(x) = x^2"),
        ("a = 2\nk(x, y) = a (x + 1) + y\n", "a(x) = x^2"),
        ("f(x) = x\ng = f\n", "f(t) = t^2"),
    ] {
        follows_edit(script, line);
    }
}

#[test]
fn every_kind_redefined_in_place_shows_its_new_definition() {
    for (script, line) in [
        // the same value from another definition
        ("a = 1\nb = a + 1\n", "b = 2a"),
        ("a = 1\nP = (a, 2)\n", "P = (1, 2a)"),
        ("a = 1\nv = Vector((1, a))\n", "v = Vector((a, 1))"),
        ("a = 1\nb = a < 2\n", "b = a < 3"),
        ("a = 1\nL = {a, 2}\n", "L = {2 - a, 2}"),
        ("a = 1\nM = {{a, 2}, {3, 4}}\n", "M = {{1, 2a}, {3, 4}}"),
        ("a = 30°\nb = a + 10°\n", "b = a * 4 / 3"),
        ("A1 = 1\nB1 = A1 + 1\n", "B1 = 2 A1"),
        // another value
        ("a = 1\nb = a + 1\n", "b = 5a"),
        ("a = 1\nt = \"v\" + a\n", "t = \"w\" + a"),
        ("c: x^2 + y^2 = 1\n", "c: x^2 + y^2 = 4"),
        ("L = {x, x^2}\n", "L = {x, 0x}"),
        // a free object from a dependent one and back
        ("a = 1\nb = a + 1\n", "b = 3"),
        ("a = 1\nb = 3\n", "b = a + 1"),
        ("a = 1\nP = (1, 2a)\n", "P = (1, 2)"),
        // a reader becomes a number
        ("d = 5°\na = d + 0°\nb = 2a\n", "a = Slider(0, 5, 1)"),
    ] {
        assert_redefined_in_place(script, line);
    }
}

#[test]
fn an_undefined_function_follows_its_other_inputs() {
    let script = |a: &str, b: i32| {
        format!("a = {a}\nb = {b}\nk(x, y) = a x + Sum(y^j, j, 1, b)\nf(x) = a x + b\n")
    };
    for style in STYLES {
        let mut wb = Workbench::from_script(&script("?", 1)).unwrap();
        wb.set_option(Opt::AlgebraStyle, style).unwrap();
        wb.rows();
        for line in ["b = 2", "a = 1", "a = ?", "b = 3"] {
            wb.run_line(line).unwrap();
            assert_fresh(&mut wb, style, line);
        }
        rows_of_drag(&mut wb, "b");
        for _ in 0..3 {
            assert!(wb.undo());
            assert_fresh(&mut wb, style, "undo");
        }
        for _ in 0..3 {
            assert!(wb.redo());
            assert_fresh(&mut wb, style, "redo");
        }
        wb.load_script(&script("?", 9)).unwrap();
        assert_fresh(&mut wb, style, "another file");
    }
    let mut wb = Workbench::from_script(&script("?", 1)).unwrap();
    wb.rows();
    wb.run_line("b = 2").unwrap();
    let formula = wb.rows().last().unwrap().formula.clone().unwrap();
    assert_eq!(formula.split_once(" = ").unwrap().1, r"? \; x + 2");
}

#[test]
fn a_rigid_polygon_changes_the_rows_of_the_points_it_takes_over() {
    let points = "A = (0, 0)\nB = (1, 0)\nC = (1, 1)\n";
    let line = "p = RigidPolygon(A, B, C)";
    assert_redefined_in_place(points, line);
    let mut wb = Workbench::from_script(points).unwrap();
    assert!(wb.rows().iter().all(|row| row.free));
    wb.run_line(line).unwrap();
    let free: Vec<bool> = wb.rows()[..3].iter().map(|row| row.free).collect();
    assert_eq!(free, [true, false, false]);
    assert_eq!(wb.rows()[1].value.as_deref(), Some("(1, 0)"));
    // It also removes the other point of the intersection and its reader.
    assert_redefined_in_place(
        "g: y = 0\nk: x^2 + y^2 = 4\nA = (0, 0)\nB = (0, 3)\nI = Intersect(g, k)\n\
         D = I_{1} + (0, 1)\nE = (5, 5)\n",
        "p = RigidPolygon(A, I_{2}, B)",
    );
}

#[test]
fn a_function_given_another_value_shows_it() {
    for style in STYLES {
        let mut wb =
            Workbench::from_script("a = 1\nb = 2\nf(x) = a x\ng(x) = f(x) + 1\nh(x) = a sin(x)\n")
                .unwrap();
        wb.set_option(Opt::AlgebraStyle, style).unwrap();
        wb.rows();
        for line in [
            // The definition stays, and `h` computes it again when `a`
            // changes: here to the number that its value read from `b`.
            "ParseToFunction(h, \"b x^2\")",
            "a = 2",
            "ParseToFunction(f, \"b x^2\")",
            "b = 3",
            "ParseToFunction(g, \"x^3\")",
            "ParseToFunction(g, \"x^4\")",
            "a = 4",
            "ParseToFunction(f, \"x\")",
        ] {
            wb.run_line(line).unwrap();
            assert_fresh(&mut wb, style, line);
        }
        while wb.undo() {
            assert_fresh(&mut wb, style, "undo");
        }
    }
}

#[test]
fn redefinitions_in_any_order_never_leave_an_old_row() {
    let lines = [
        "f(x) = x",
        "f(x) = 0x",
        "f(x) = a x",
        "f(t) = 3",
        "f(x) = 3",
        "g(x) = f(x) + 1",
        "g(x) = x^2",
        "k(x, y) = x y",
        "k(x, y) = b x + y",
        "a = 1",
        "a = 2",
        "b = a + 1",
        "b = 2a",
        "b = 2",
        // these fail and leave nothing behind
        "f(x) = g(x)",
        "g(x) = x + missing",
    ];
    for seed in 1..=12u64 {
        let mut rng = Rng(seed * 7919);
        let mut wb = Workbench::from_script(
            "a = 1\nb = a + 1\nf(x) = x\ng(x) = f(x) + 1\nk(x, y) = x y\nd = Derivative(k, x)\n",
        )
        .unwrap();
        for step in 0..60 {
            match rng.below(6) {
                0 => {
                    wb.undo();
                }
                1 => {
                    wb.redo();
                }
                _ => {
                    let _ = wb.run_line(lines[rng.below(lines.len())]);
                }
            }
            // Sometimes several edits come between two frames.
            if rng.below(3) != 0 {
                assert_fresh(&mut wb, "3", &format!("seed {seed}, step {step}"));
            }
        }
    }
}

/// Drags the point or the number `label` in five steps: how many rows each
/// step makes.
fn rows_of_drag(wb: &mut Workbench, label: &str) -> Vec<u64> {
    let id = wb.construction().id(label).unwrap();
    wb.begin_gesture();
    let made = (1..=5)
        .map(|step| {
            let to = 7.0 + f64::from(step);
            assert!(if label == "P" {
                wb.move_point(id, to, 7.5)
            } else {
                wb.set_number(id, to)
            });
            rows_made(wb)
        })
        .collect();
    wb.end_gesture();
    made
}

/// How many rows the next refresh makes; they are those made from scratch.
fn rows_made(wb: &mut Workbench) -> u64 {
    let made = wb.rows_formatted();
    assert_eq!(shown(wb), wb.rows_anew());
    wb.rows_formatted() - made
}

#[test]
fn a_drag_makes_no_row_of_a_function_that_does_not_read_what_moves() {
    for style in STYLES {
        let mut wb = Workbench::from_script(
            "a = 1\nP = (7, 7)\nf(x) = x\nh(x) = x^3 + 1\nk(x, y) = x y\nm(x) = a x\n\
             n(x, y) = a x + y\nb = a + 1\nu = ?\nq(x) = u x\n\
             c_1 = 1\nc_2 = 2\nc_3 = 3\nc_4 = 4\nc_5 = 5\nc_6 = 6\n\
             r(x, y) = c_1 x^2 + c_2 x y + c_3 y^2 + c_4 x + c_5 y + c_6\n",
        )
        .unwrap();
        wb.set_option(Opt::AlgebraStyle, style).unwrap();
        wb.rows();
        // The point alone; the number with its three readers.
        assert_eq!(rows_of_drag(&mut wb, "P"), [1; 5]);
        assert_eq!(rows_of_drag(&mut wb, "a"), [4; 5]);
        // A redefinition makes one row, and the drags after it make those
        // they made before.
        for line in ["f(x) = 0x", "f(x) = x^2", "k(x, y) = x + y", "b = 2a"] {
            wb.run_line(line).unwrap();
            assert_eq!(rows_made(&mut wb), 1, "{line:?}");
            assert_eq!(rows_made(&mut wb), 0, "{line:?}");
            assert_eq!(rows_of_drag(&mut wb, "P"), [1; 5], "after {line:?}");
            assert_eq!(rows_of_drag(&mut wb, "a"), [4; 5], "after {line:?}");
        }
        // Undo and redo rebuild the construction and keep the other rows,
        // but the values alone do not tell that `b` and `u` have their
        // definitions still.
        let made = if style == "0" { 3 } else { 1 };
        wb.run_line("f(x) = 5").unwrap();
        assert_eq!(rows_made(&mut wb), 1);
        assert!(wb.undo());
        assert_eq!(rows_made(&mut wb), made, "style {style}");
        assert!(wb.redo());
        assert_eq!(rows_made(&mut wb), made, "style {style}");
    }
}
