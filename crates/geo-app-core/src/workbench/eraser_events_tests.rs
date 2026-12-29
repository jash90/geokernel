//! What the eraser does beside its cut: the update scripts of the strokes it
//! hits and of the copies that read them, the fixed cells of the spreadsheet
//! it cannot take, and the step of its drag. The expected documents are the
//! ones recorded from the reference, with one mouse event for every place in
//! the paths here.

use super::undo_after_drag_tests::{find, opened, play, Step, Z};
use super::Workbench;
use crate::app::App;
use crate::interact::ViewTransform;
use crate::tools::Tool;
use crate::view::Camera;
use geo_kernel::Value;

/// Counts the update events of its object.
const COUNT: &str = "SetValue(n, n + 1)";
/// Each writes a digit of its own: the order of the events.
const ONE: &str = "SetValue(n, 10n + 1)";
const TWO: &str = "SetValue(n, 10n + 2)";
const THREE: &str = "SetValue(n, 10n + 3)";
const LINE: &str = "stroke1 = PenStroke((-3, 2), (-1, 2))";

/// The view of the recordings: the origin at (400, 300), 50 px a unit.
fn view() -> ViewTransform {
    let camera = Camera {
        cx: 0.0,
        cy: 0.0,
        xscale: 50.0,
        yscale: 50.0,
    };
    camera.transform(800.0, 600.0)
}

/// The labelled objects: numbers and points with their values, strokes with
/// the number of their lines, and a question mark for what is undefined.
fn state(wb: &Workbench) -> String {
    let c = wb.construction();
    // a long row of digits is computed too
    let short = |value: f64| match value.round() {
        whole if (value - whole).abs() <= 1e-9 * whole.abs().max(1.0) => whole + 0.0,
        _ => (value * 1e9).round() / 1e9,
    };
    let object = |id| {
        let label = c.label(id);
        match c.value(id) {
            Value::Number(value) if value.is_finite() => format!("{label}={}", short(value)),
            Value::Point { x, y } if x.is_finite() => {
                format!("{label}({}, {})", short(x), short(y))
            }
            Value::Undefined | Value::Number(_) | Value::Point { .. } => format!("{label}?"),
            _ => match c.stroke(id) {
                Some(stroke) => format!("{label}:{}", stroke.runs(1).len()),
                None => label.to_owned(),
            },
        }
    };
    let named = c
        .ids()
        .filter(|&id| !c.label(id).is_empty() && !c.label(id).starts_with('\0'));
    named.map(object).collect::<Vec<_>>().join(" ")
}

/// A document, then lines of the input bar, and the update scripts.
struct Case<'a> {
    script: String,
    lines: &'a [&'a str],
    scripts: &'a [(&'a str, &'a str)],
}

impl Case<'_> {
    fn app(&self) -> App {
        let mut wb = opened(&self.script, &[]);
        for line in self.lines {
            wb.run_line(line).unwrap();
        }
        for (label, text) in self.scripts {
            wb.attach_script(label, "update", text).unwrap();
        }
        let mut app = App::new(wb, None);
        app.select_tool(Tool::Delete);
        app
    }

    /// Drags the eraser along `path`, then takes the drag back and does it
    /// again, over and over: the documents are the `expected` ones, with
    /// scripts that run at once and in the frames of the window.
    fn check(&self, path: &[(f64, f64)], expected: &[&str]) {
        for window in [false, true] {
            let mut app = self.app();
            let depth = app.wb.undo_depth().0;
            rub(&mut app, path, window);
            assert_eq!(app.wb.undo_depth(), (depth + 1, 0), "one step");
            for (index, expected) in expected.iter().enumerate() {
                match index {
                    0 => {}
                    _ if index % 2 == 1 => assert!(app.wb.undo()),
                    _ => assert!(app.wb.redo()),
                }
                let when = format!("after {index} undos and redos (window: {window})");
                assert_eq!(state(&app.wb), *expected, "{when}");
            }
        }
    }
}

/// One drag of the eraser. In the window every place is a frame, and the
/// button goes up in the last one.
fn rub(app: &mut App, path: &[(f64, f64)], window: bool) {
    app.wb.begin_rub();
    for (index, &at) in path.iter().enumerate() {
        if window {
            app.wb.defer_scripts();
        }
        app.erase_at(&view(), at, 5.0);
        if index + 1 == path.len() {
            app.wb.end_gesture();
        }
        if window {
            app.wb.run_deferred_scripts();
        }
    }
}

const ACROSS: [(f64, f64); 3] = [(303.0, 150.0), (303.0, 200.0), (303.0, 230.0)];
/// The square meets the drawn line of a thick stroke and none of its points.
const BESIDE: [(f64, f64); 3] = [(303.0, 150.0), (303.0, 188.0), (303.0, 150.0)];

#[test]
fn a_cut_runs_the_update_script_of_the_stroke_and_so_do_its_undo_and_redo() {
    let case = Case {
        script: format!("n = 0\n{LINE}"),
        lines: &[],
        scripts: &[("stroke1", COUNT)],
    };
    let counted = [
        "n=1 stroke1:2",
        "n=2 stroke1:1",
        "n=3 stroke1:2",
        "n=4 stroke1:1",
        "n=5 stroke1:2",
    ];
    case.check(&ACROSS, &counted);
    // every move that meets the stroke, also when it takes nothing more
    let again = [(303.0, 200.0), (303.0, 201.0), (303.0, 202.0)];
    case.check(&again, &["n=3 stroke1:2", "n=4 stroke1:1", "n=5 stroke1:2"]);

    // the undo of a later step takes back what the scripts did
    let mut app = case.app();
    rub(&mut app, &ACROSS, true);
    assert!(app.wb.undo() && app.wb.redo());
    play(&mut app.wb, &Z, 1, false);
    assert_eq!(state(&app.wb), "n=3 stroke1:2 Z(-4, 3)");
    let steps = [
        (Step::Undo, "n=0 stroke1:1"),
        (Step::Undo, "n=2 stroke1:1"),
        (Step::Redo, "n=3 stroke1:2"),
        (Step::Redo, "n=3 stroke1:2 Z(-4, 3)"),
    ];
    for (step, expected) in steps {
        play(&mut app.wb, &step, 1, false);
        assert_eq!(state(&app.wb), expected);
    }
}

/// The undo and the redo of a hit that took nothing type the definition that
/// is there, which updates the stroke once more (`updateCascadeAlgos`).
#[test]
fn a_hit_that_takes_nothing_runs_the_script_too() {
    let case = Case {
        script: format!("n = 0\n{LINE}"),
        lines: &["SetLineThickness(stroke1, 12)"],
        scripts: &[("stroke1", COUNT)],
    };
    case.check(
        &BESIDE,
        &["n=1 stroke1:1", "n=3 stroke1:1", "n=5 stroke1:1"],
    );
}

/// `deletePart` updates the stroke before the eraser deletes it, and the undo
/// types the stroke of the document that it read.
#[test]
fn the_script_of_a_stroke_runs_before_the_eraser_deletes_it() {
    let case = Case {
        script: "n = 0\nstroke1 = PenStroke((-2.1, 2), (-1.9, 2))".into(),
        lines: &[],
        scripts: &[("stroke1", COUNT)],
    };
    let path = [(300.0, 150.0), (300.0, 200.0), (300.0, 230.0)];
    case.check(&path, &["n=1", "n=2 stroke1:1", "n=1", "n=2 stroke1:1"]);

    let case = Case {
        script: format!("n = 0\nC = (-2, 3)\n{LINE}"),
        lines: &[],
        scripts: &[("stroke1", COUNT)],
    };
    let path = [150.0, 175.0, 200.0, 230.0].map(|y| (300.0, y));
    let whole = "n=2 C(-2, 3) stroke1:1";
    case.check(
        &path,
        &[
            "n=1 stroke1:2",
            whole,
            "n=1 stroke1:2",
            whole,
            "n=1 stroke1:2",
        ],
    );
}

/// A copy on the screen has a cascade of its own when it is computed
/// (`AlgoAttachCopyToView.compute`), before the one it is a part of.
#[test]
fn the_scripts_of_the_copies_of_a_stroke_run_in_the_recorded_order() {
    const HIDE: &str = "SetVisibleInView(q, 1, false)";
    const HIDE_SECOND: &str = "SetVisibleInView(r, 1, false)";
    let copy = "q = AttachCopyToView(stroke1, 1)";
    let case = Case {
        script: format!("n = 1\n{LINE}\n{copy}\nr = AttachCopyToView(q, 1)"),
        lines: &[HIDE, HIDE_SECOND],
        scripts: &[("q", ONE), ("r", TWO), ("stroke1", THREE)],
    };
    let cut = [
        "n=13122122 stroke1:2 q:2 r:2",
        "n=131221223122122 stroke1:1 q:1 r:1",
    ];
    case.check(&ACROSS, &cut);

    let case = Case {
        script: format!("n = 1\n{LINE}\n{copy}"),
        lines: &["SetLineThickness(stroke1, 12)", HIDE],
        scripts: &[("q", ONE), ("stroke1", THREE)],
    };
    let hit = [
        "n=1311 stroke1:1 q:1",
        "n=13113311 stroke1:1 q:1",
        "n=131133113311 stroke1:1 q:1",
    ];
    case.check(&BESIDE, &hit);

    // the copy itself is cut, and its command makes it whole
    let case = Case {
        script: format!("n = 1\n{LINE}\n{copy}\nr = AttachCopyToView(q, 1)"),
        lines: &["SetVisibleInView(stroke1, 1, false)", HIDE_SECOND],
        scripts: &[("q", ONE), ("r", TWO), ("stroke1", THREE)],
    };
    let cut = [
        "n=1122 stroke1:1 q:2 r:2",
        "n=11221221122 stroke1:1 q:1 r:1",
    ];
    case.check(&ACROSS, &cut);
}

/// The same holds for the copies of other objects, but for a function, whose
/// copy is no such object there.
#[test]
fn a_copy_of_any_object_tells_what_reads_it_twice() {
    let wb = |script: &str, scripts: &[(&str, &str)], line: &str| {
        let mut wb = opened(script, &[]);
        for (label, text) in scripts {
            wb.attach_script(label, "update", text).unwrap();
        }
        wb.run_line(line).unwrap();
        let Value::Number(n) = wb.construction().value(find(&wb, "n")) else {
            panic!("n is no number");
        };
        n
    };
    let point = "n = 1\nA = (1, 1)\nq = AttachCopyToView(A, 1)\nr = x(q)";
    let scripts = [("q", ONE), ("r", TWO), ("A", THREE)];
    assert_eq!(wb(point, &scripts, "SetValue(A, (2, 2))"), 131212.0);
    let segment = "n = 0\nA = (1, 1)\ns = Segment(A, (3, 3))\nq = AttachCopyToView(s, 1)";
    assert_eq!(wb(segment, &[("q", COUNT)], "SetValue(A, (2, 2))"), 2.0);
    let function = "n = 0\na = 1\nf(x) = a x\nq = AttachCopyToView(f, 1)";
    assert_eq!(wb(function, &[("q", COUNT)], "SetValue(a, 2)"), 1.0);
}

/// The pen that goes on with a stroke updates it (`addPointsToPolyLine`). Its
/// undo and redo read the XML of the stroke: once while it loads, and once
/// more with the construction.
#[test]
fn the_pen_runs_the_script_of_the_stroke_it_goes_on_with() {
    use Step::{More, Pen, Redo, Undo};
    for window in [false, true] {
        let mut wb = opened("n = 0", &[]);
        play(&mut wb, &Pen, 1, window);
        wb.attach_script("stroke1", "update", COUNT).unwrap();
        for (step, expected) in [
            (More, "n=1 stroke1:2"),
            (Undo, "n=3 stroke1:1"),
            (Redo, "n=5 stroke1:2"),
            (Undo, "n=7 stroke1:1"),
        ] {
            play(&mut wb, &step, 1, window);
            assert_eq!(state(&wb), expected, "window: {window}");
        }

        let mut wb = opened("n = 1", &[]);
        play(&mut wb, &Pen, 1, window);
        wb.run_line("q = AttachCopyToView(stroke1, 1)").unwrap();
        wb.attach_script("q", "update", ONE).unwrap();
        wb.attach_script("stroke1", "update", THREE).unwrap();
        play(&mut wb, &More, 1, window);
        assert_eq!(state(&wb), "n=1311 stroke1:2 q:2", "window: {window}");
        play(&mut wb, &Undo, 1, window);
        assert_eq!(state(&wb), "n=131131311 stroke1:1 q:1");
    }
}

/// The reference keeps a stroke for the step of the drag before it cuts it,
/// also when the script of another hit deleted it.
#[test]
fn a_script_that_deletes_a_stroke_leaves_it_in_the_step() {
    let case = Case {
        script: LINE.into(),
        lines: &[],
        scripts: &[("stroke1", "Delete(stroke1)")],
    };
    let path = [(303.0, 150.0), (303.0, 200.0), (303.0, 250.0)];
    case.check(&path, &["", "stroke1:1", "stroke1:2"]);
    let case = Case {
        script: format!("{LINE}\nstroke2 = PenStroke((-3, 2.1), (-1, 2.1))"),
        lines: &[],
        scripts: &[("stroke1", "Delete(stroke2)")],
    };
    let expected = ["stroke1:2", "stroke1:1 stroke2:1", "stroke1:2 stroke2:2"];
    case.check(&path, &expected);
    // what a script deletes is in no step: the drag holds the stroke alone
    let case = Case {
        script: format!("C = (1, 1)\n{LINE}"),
        lines: &[],
        scripts: &[("stroke1", "Delete(C)")],
    };
    let expected = ["stroke1:2", "stroke1:1", "stroke1:2", "stroke1:1"];
    case.check(&path, &expected);
}

/// The path of the recordings over an object at (2, 0) and then a stroke.
const ROUND: [(f64, f64); 5] = [
    (500.0, 270.0),
    (500.0, 300.0),
    (500.0, 330.0),
    (575.0, 330.0),
    (575.0, 300.0),
];

/// An object that a fixed cell reads becomes undefined, which is a deletion
/// for the step of the drag (`DefaultDeletionExecutor.delete`): it holds the
/// document.
#[test]
fn the_undo_of_the_eraser_brings_back_what_a_fixed_cell_reads() {
    let stroke = "stroke1 = PenStroke((3, 0), (4, 0))";
    const FIX: &str = "SetFixed(B1, true)";
    for (objects, defined, undefined, again) in [
        (
            "g: x^2 + y^2 = 4\nB1 = Radius(g)",
            "g B1=2",
            "g? B1?",
            "g? B1?",
        ),
        ("P = (2, 0)\nB1 = x(P)", "P(2, 0) B1=2", "P? B1?", "P? B1?"),
        // an object with a definition is computed again with the document
        (
            "S = Segment((2, -1), (2, 1))\nB1 = Length(S)",
            "S B1=2",
            "S? B1?",
            "S B1=2",
        ),
    ] {
        let alone = Case {
            script: objects.into(),
            lines: &[FIX],
            scripts: &[],
        };
        alone.check(&ROUND[..3], &[undefined, defined, again, defined]);
        for (lines, z) in [(&[FIX][..], ""), (&[FIX, "Z = (-4, 3)"], " Z(-4, 3)")] {
            let with = |cells: &str, runs| format!("{cells} stroke1:{runs}{z}");
            let whole = with(defined, 1);
            let steps = [with(undefined, 2), whole.clone(), with(again, 2), whole];
            let case = Case {
                script: format!("{objects}\n{stroke}"),
                lines,
                scripts: &[],
            };
            case.check(&ROUND, &steps.each_ref().map(String::as_str));
        }
    }
}

/// A fixed cell that the eraser hits, or a click with the Delete tool, stays
/// and is a step that changes nothing. The other hits go.
#[test]
fn a_fixed_cell_under_the_eraser_is_a_step() {
    let case = Case {
        script: "A1 = (2, 0)".into(),
        lines: &["SetFixed(A1, true)"],
        scripts: &[],
    };
    case.check(&ROUND[..3], &["A1(2, 0)"; 3]);
    let mut app = case.app();
    let depth = app.wb.undo_depth().0;
    let reach = crate::hit::Reach::of(&app.metrics, false);
    let press = app.press_tool(&view(), (500.0, 300.0), &reach);
    app.release_tool(press, &view(), (500.0, 300.0), &reach);
    assert_eq!(state(&app.wb), "A1(2, 0)");
    assert_eq!(app.wb.undo_depth(), (depth + 1, 0));

    // the pen's eraser takes strokes only
    let mut app = case.app();
    app.wb.begin_rub();
    app.erase_strokes_at(&view(), (500.0, 300.0), 5.0);
    app.wb.end_gesture();
    assert_eq!(app.wb.undo_depth(), (depth, 0));

    let case = Case {
        script: "A1 = (2, 0)\nA2 = (2, 0.1)\nC = (2, -0.1)".into(),
        lines: &["SetFixed(A1, true)", "SetFixed(A2, true)"],
        scripts: &[],
    };
    let whole = "A1(2, 0) A2(2, 0.1) C(2, -0.1)";
    let cells = "A1(2, 0) A2(2, 0.1)";
    case.check(&ROUND[..3], &[cells, whole, cells]);
}

/// `deletePart` takes the points of a stroke also when a fixed cell keeps it
/// from being deleted, and the undo types no new definition for a fixed cell.
#[test]
fn a_stroke_that_a_fixed_cell_keeps_loses_its_points() {
    let down = [(300.0, 150.0), (300.0, 200.0), (300.0, 230.0)];
    let copy = "stroke1 = PenStroke((-2.1, 2), (-1.9, 2))\nB1 = AttachCopyToView(stroke1, 1)";
    const HIDE: &str = "SetVisibleInView(B1, 1, false)";
    let case = Case {
        script: format!("n = 0\n{copy}"),
        lines: &[HIDE, "SetFixed(B1, true)"],
        scripts: &[("stroke1", COUNT)],
    };
    let (empty, whole) = ("n=2 stroke1? B1?", "n=2 stroke1:1 B1:1");
    case.check(&down, &[empty, whole, empty, whole]);
    // another change does not bring the points back
    let mut app = case.app();
    rub(&mut app, &down, false);
    play(&mut app.wb, &Z, 1, false);
    play(&mut app.wb, &Step::Line("Delete(Z)"), 1, false);
    assert_eq!(state(&app.wb), empty);

    let cell = |end: f64| Case {
        script: format!("n = 0\nB1 = PenStroke(({}, 2), ({end}, 2))", -4.0 - end),
        lines: &["SetFixed(B1, true)"],
        scripts: &[("B1", COUNT)],
    };
    cell(-1.0).check(&down, &["n=1 B1:2"; 3]);
    let steps = ["n=1 B1?", "n=0 B1:1", "n=1 B1?"];
    cell(-1.9).check(&down, &steps);

    let case = Case {
        script: format!("{LINE}\nB1 = AttachCopyToView(stroke1, 1)"),
        lines: &["SetVisibleInView(stroke1, 1, false)", "SetFixed(B1, true)"],
        scripts: &[],
    };
    case.check(&down, &["stroke1:1 B1:2"; 3]);
}
