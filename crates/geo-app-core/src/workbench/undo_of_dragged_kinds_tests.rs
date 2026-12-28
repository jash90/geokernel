//! Undo and redo of the drags that `undo_after_drag_tests` leaves out: of a
//! slider by its track, of texts, buttons, circles and several points, and of
//! drags next to a moved label, a turn or a command without a result. The
//! chains and their values are the ones recorded from the reference.

use super::undo_after_drag_tests::{
    check, find, opened, place, play, shown, Step, COUNT, POINTS, Z,
};
use super::{Id, TextPosition, Workbench};
use crate::interact::TextMove;
use Step::{Body, Label, Line, Number, Point, Points, Redo, Short, Turn, Undo};

/// An object `m` that the pointer moves, and where two drags take it.
struct Placed {
    script: &'static str,
    drag: fn(&mut Workbench, Id, (f64, f64)),
    place: fn(&Workbench, Id) -> (f64, f64),
    places: [(f64, f64); 2],
}

fn text_place(wb: &Workbench, id: Id) -> (f64, f64) {
    let style = wb.construction().text_presentation(id).unwrap();
    match style.position {
        TextPosition::World { x, y } | TextPosition::Screen { x, y } => (x, y),
        _ => (f64::from(style.offset[0]), f64::from(style.offset[1])),
    }
}

/// The update script of such an object does not run at undo and redo.
#[test]
fn a_slider_track_a_text_a_button_and_a_check_box_go_back_to_their_places() {
    let kinds = [
        Placed {
            script: "k = 0\nm = Slider(-5, 5, 0.1)",
            drag: |wb, id, to| wb.move_slider(id, to),
            place: |wb, id| {
                let c = wb.construction();
                c.slider_position(id, c.slider_style(id))
            },
            places: [(78.0, 120.0), (132.0, 156.0)],
        },
        Placed {
            script: "k = 0\nm = \"hello\"\n$textProperties(m, -, -, -, -, -, world, 1, 1)",
            drag: |wb, id, (x, y)| wb.move_text(id, TextMove::World { x, y }),
            place: text_place,
            places: [(2.0, 2.0), (3.0, 2.0)],
        },
        Placed {
            script: "k = 0\nm = \"hello\"\n$textProperties(m, -, -, -, -, -, screen, 100, 100)",
            drag: |wb, id, (x, y)| {
                let (x, y) = (x as i32, y as i32);
                wb.move_text(id, TextMove::Screen { x, y });
            },
            place: text_place,
            places: [(150.0, 150.0), (190.0, 150.0)],
        },
        Placed {
            script: "k = 0\nA = (1, 1)\nm = \"hello\"\n\
                     $textProperties(m, -, -, -, -, -, point, A)",
            drag: |wb, id, (x, y)| wb.move_text(id, TextMove::Offset([x as i32, y as i32])),
            place: text_place,
            places: [(50.0, -50.0), (72.0, -36.0)],
        },
        Placed {
            script: "k = 0\nm = Button(\"press\")",
            drag: |wb, id, (x, y)| wb.move_button(id, x, y, true),
            place: |wb, id| crate::widget::placement(wb.construction(), id).1,
            places: [(150.0, 150.0), (190.0, 150.0)],
        },
        Placed {
            script: "k = 0\nm = true\n$checkboxStyle(_6d, 100, 100, false)",
            drag: |wb, id, (x, y)| wb.move_checkbox(id, [x as i32, y as i32]),
            place: |wb, id| wb.construction().checkbox_position(id).unwrap(),
            places: [(150.0, 140.0), (200.0, 160.0)],
        },
        // the secondary button drags what is locked
        Placed {
            script: "k = 0\nm = true\n$checkboxStyle(_6d, 100, 100, true)",
            drag: |wb, id, (x, y)| wb.place_checkbox(id, [x as i32, y as i32]),
            place: |wb, id| wb.construction().checkbox_position(id).unwrap(),
            places: [(150.0, 140.0), (200.0, 160.0)],
        },
        Placed {
            script: "k = 0\nm = $inputBox(k, _)",
            drag: |wb, id, (x, y)| wb.drag_widget(id, x, y, true),
            place: |wb, id| crate::widget::placement(wb.construction(), id).1,
            places: [(150.0, 150.0), (190.0, 150.0)],
        },
    ];
    for kind in &kinds {
        let go = |wb: &mut Workbench, to| {
            let id = find(wb, "m");
            wb.begin_drag(Some(id));
            (kind.drag)(wb, id, to);
            wb.end_drag(Some(id), true);
        };
        let start = {
            let wb = opened(kind.script, &[]);
            (kind.place)(&wb, find(&wb, "m"))
        };
        let [first, second] = kind.places;
        let own = [first, second, first, start, first, second];
        let step = [first, first, start, start, first, first];
        for (before_a_step, places) in [(false, own), (true, step)] {
            let mut wb = opened(kind.script, &[("m", "update", COUNT)]);
            go(&mut wb, first);
            let runs = wb.construction().value(find(&wb, "k"));
            for (n, expected) in places.into_iter().enumerate() {
                match n {
                    0 => {}
                    1 if before_a_step => play(&mut wb, &Z, 1, false),
                    1 => go(&mut wb, second),
                    2 | 3 => play(&mut wb, &Undo, 1, false),
                    _ => play(&mut wb, &Redo, 1, false),
                }
                let what = format!("{}: after step {}", kind.script, n + 1);
                assert_eq!((kind.place)(&wb, find(&wb, "m")), expected, "{what}");
                let typed = before_a_step && matches!(n, 1 | 5);
                assert_eq!(wb.construction().id("Z").is_some(), typed, "{what}");
            }
            assert_eq!(wb.construction().value(find(&wb, "k")), runs);
        }
    }
}

#[test]
fn undoing_a_dragged_circle_runs_its_own_update_script_twice_more() {
    let count_circle = ("c", "update", "SetValue(n, n + 1)");
    let steps = [
        (Body("c", 1.0, 1.0), "k=2 n=2 A(1, 1) c"),
        (Undo, "k=3 n=5 A(0, 0) c"),
        (Redo, "k=4 n=8 A(1, 1) c"),
    ];
    let script = "k = 0\nn = 0\nA = (0, 0)\nc = Circle(A, 2)";
    check(script, &[("A", "update", COUNT), count_circle], 2, &steps);
    // the script of its radius does not run
    let steps = [
        (Body("c", 1.0, 1.0), "k=0 n=4 r=1 A(1, 1) c"),
        (Undo, "k=0 n=7 r=1 A(0, 0) c"),
        (Redo, "k=0 n=10 r=1 A(1, 1) c"),
    ];
    let script = "k = 0\nn = 0\nr = 1\nA = (0, 0)\nc = Circle(A, r)";
    check(script, &[("r", "update", COUNT), count_circle], 4, &steps);
}

/// What reads both points is updated with each of them.
#[test]
fn undoing_a_drag_of_two_points_puts_them_back_one_by_one() {
    let script = "k = 0\nm = 0\nn = 0\nA = (0, 0)\nB = (2, 0)\ns = Segment(A, B)";
    let attached = [
        ("A", "update", COUNT),
        ("B", "update", "SetValue(m, m + 1)"),
        ("s", "update", "SetValue(n, n + 1)"),
    ];
    let steps = [
        (
            Points(&["A", "B"], 1.0, 1.0),
            "k=2 m=2 n=2 A(1, 1) B(3, 1) s",
        ),
        (Undo, "k=3 m=3 n=4 A(0, 0) B(2, 0) s"),
        (Redo, "k=4 m=4 n=6 A(1, 1) B(3, 1) s"),
    ];
    check(script, &attached, 2, &steps);
}

#[test]
fn undoing_a_dragged_check_box_leaves_the_point_dragged_before_it() {
    let script = "A = (0, 0)\nm = true\n$checkboxStyle(_6d, 100, 100, false)";
    let mut wb = opened(script, &[]);
    play(&mut wb, &Point("A", 1.0, 1.0), 2, false);
    let id = find(&wb, "m");
    wb.begin_drag(Some(id));
    wb.move_checkbox(id, [150, 140]);
    wb.end_drag(Some(id), true);
    let steps = [
        (Undo, (1.0, 1.0), (100.0, 100.0)),
        (Undo, (0.0, 0.0), (100.0, 100.0)),
        (Redo, (1.0, 1.0), (100.0, 100.0)),
        (Redo, (1.0, 1.0), (150.0, 140.0)),
    ];
    for (n, (step, point, check_box)) in steps.iter().enumerate() {
        play(&mut wb, step, 2, false);
        let at = wb.construction().checkbox_position(find(&wb, "m")).unwrap();
        assert_eq!(
            (place(&wb, "A"), at),
            (*point, *check_box),
            "after step {}",
            n + 1
        );
    }
}

/// Check boxes as the reference makes them, locked (`GeoBoolean`:
/// `checkboxFixed = true`), next to a Boolean value with a definition.
const BOXES: &str = "p = true\nq = false\na = Slider(0, 10)\nr = a > 3\n\
                     $checkboxStyle(_70, 5, 5, true)\n$checkboxStyle(_71, 5, 35, true)";

fn box_locked(wb: &Workbench, label: &str) -> bool {
    wb.construction().checkbox_style(find(wb, label)).fixed
}

fn box_place(wb: &Workbench, label: &str) -> (f64, f64) {
    wb.construction()
        .checkbox_position(find(wb, label))
        .unwrap()
}

/// `GeoBoolean.getStyleXML` writes `<checkbox fixed="true"/>` for a locked
/// box only, so the document that undo and redo read never frees one.
/// Recorded: `p` freed by `fixCheckboxCmd` is locked after undo and after redo.
#[test]
fn a_check_box_freed_in_the_menu_is_locked_after_undo_and_after_redo() {
    let mut wb = opened(BOXES, &[]);
    let p = find(&wb, "p");
    assert!(box_locked(&wb, "p"));
    wb.lock(&[p]).unwrap();
    assert!(!box_locked(&wb, "p"));
    assert!(box_locked(&wb, "q"));
    assert!(wb.undo());
    assert!(box_locked(&wb, "p"));
    assert!(wb.redo());
    assert!(box_locked(&wb, "p"));
    assert!(box_locked(&wb, "q"));
    // locked: the primary button moves it no more
    let p = find(&wb, "p");
    let before = box_place(&wb, "p");
    wb.move_checkbox(p, [200, 160]);
    assert_eq!(box_place(&wb, "p"), before);
}

/// Recorded: `p`, `q` and `r` freed together are all locked after undo and
/// after redo. The comparison r has the same position lock as p and q.
#[test]
fn check_boxes_freed_together_are_locked_after_undo_and_after_redo() {
    let mut wb = opened(BOXES, &[]);
    let ids = ["p", "q", "r"].map(|label| find(&wb, label));
    wb.lock(&ids).unwrap();
    assert_eq!(
        ["p", "q", "r"].map(|name| box_locked(&wb, name)),
        [false; 3]
    );
    assert_eq!(wb.undo_depth(), (1, 0));
    assert!(wb.undo());
    assert_eq!(["p", "q", "r"].map(|name| box_locked(&wb, name)), [true; 3]);
    assert!(wb.redo());
    assert_eq!(["p", "q", "r"].map(|name| box_locked(&wb, name)), [true; 3]);
}

/// The box stays free while the document is not read again: after a typed
/// line and after its own drag, which stores places and no document. The
/// undo of a later step reads a document, and so does its redo.
#[test]
fn a_freed_check_box_stays_free_until_a_step_reads_the_document_again() {
    let mut wb = opened(BOXES, &[]);
    wb.lock(&[find(&wb, "p")]).unwrap();
    wb.run_line("A = (1, 2)").unwrap();
    assert!(!box_locked(&wb, "p"));
    let p = find(&wb, "p");
    wb.begin_drag(Some(p));
    wb.move_checkbox(p, [150, 140]);
    wb.end_drag(Some(p), true);
    assert_eq!(box_place(&wb, "p"), (150.0, 140.0));
    assert!(!box_locked(&wb, "p"));
    wb.run_line("B = (3, 4)").unwrap();
    assert_eq!(box_place(&wb, "p"), (150.0, 140.0));
    assert!(!box_locked(&wb, "p"));
    assert!(box_locked(&wb, "q"));

    assert!(wb.undo());
    assert!(wb.construction().id("B").is_none());
    assert!(wb.construction().id("A").is_some());
    assert!(box_locked(&wb, "p"));
    while wb.redo() {}
    assert!(wb.construction().id("B").is_some());
    assert!(box_locked(&wb, "p"));
    assert!(box_locked(&wb, "q"));
    // the menu frees it again for the session
    wb.lock(&[find(&wb, "p")]).unwrap();
    assert!(!box_locked(&wb, "p"));
}

/// `GeoBoolean` sets `checkboxFixed = true` in its constructor: a value that
/// no style names is locked, also one with a definition and a new one.
/// Recorded: `p`, `q` and `r = a > 3` start locked.
#[test]
fn a_boolean_value_without_a_style_starts_locked_in_its_place() {
    let mut wb = opened("p = true\nq = false\na = Slider(0, 10)\nr = a > 3", &[]);
    for label in ["p", "q", "r"] {
        assert!(box_locked(&wb, label), "{label}");
    }
    wb.run_line("s = true").unwrap();
    wb.run_line("t = a < 2").unwrap();
    assert!(box_locked(&wb, "s") && box_locked(&wb, "t"));
    // the place that is set later keeps the lock
    let s = find(&wb, "s");
    wb.place_checkbox(s, [150, 140]);
    assert_eq!(box_place(&wb, "s"), (150.0, 140.0));
    assert!(box_locked(&wb, "s"));
    wb.move_checkbox(s, [200, 160]);
    assert_eq!(box_place(&wb, "s"), (150.0, 140.0));
}

/// The document that undo and redo read has `<checkbox fixed="true"/>` or no
/// tag, so it frees no box: neither one whose free style no edit touched,
/// nor a Boolean value with a definition, which the window cannot lock.
/// Recorded: `p`, `q` and `r` freed together are all locked after undo and
/// after redo.
#[test]
fn an_unedited_free_box_and_a_defined_value_are_locked_after_undo_and_redo() {
    let script = format!("{BOXES}\nm = true\n$checkboxStyle(_6d, 100, 100, false)");
    let mut wb = opened(&script, &[]);
    // the style that says so is kept in the session
    assert!(!box_locked(&wb, "m"));
    assert!(box_locked(&wb, "r"));
    let ids = ["p", "q", "r"].map(|label| find(&wb, label));
    wb.lock(&ids).unwrap();
    for label in ["p", "q", "r", "m"] {
        assert!(!box_locked(&wb, label), "{label}");
    }
    wb.run_line("A = (1, 2)").unwrap();
    for label in ["p", "q", "r", "m"] {
        assert!(!box_locked(&wb, label), "{label}: no document is read");
    }
    assert!(wb.undo());
    assert!(wb.construction().id("A").is_none());
    for label in ["p", "q", "r", "m"] {
        assert!(box_locked(&wb, label), "{label}: undo");
    }
    assert!(wb.redo());
    assert!(wb.construction().id("A").is_some());
    for label in ["p", "q", "r", "m"] {
        assert!(box_locked(&wb, label), "{label}: redo");
    }
    // the undo of the lock row itself reads the document before it
    assert!(wb.undo() && wb.undo());
    for label in ["p", "q", "r", "m"] {
        assert!(box_locked(&wb, label), "{label}: the undo of the row");
    }
    assert!(wb.redo());
    for label in ["p", "q", "r", "m"] {
        assert!(box_locked(&wb, label), "{label}: the redo of the row");
    }
    // locked: the primary button moves the unedited box no more
    let m = find(&wb, "m");
    wb.move_checkbox(m, [200, 160]);
    assert_eq!(box_place(&wb, "m"), (100.0, 100.0));
}

#[test]
fn a_point_in_a_region_goes_back_in_its_region() {
    let mut wb = opened("c = Circle((0, 0), 2)\nP = PointIn(c)", &[]);
    play(&mut wb, &Point("P", 1.0, 0.0), 1, false);
    let steps = [
        (Point("P", 0.0, 1.0), "c P(0, 1)"),
        (Point("P", -1.0, 0.0), "c P(-1, 0)"),
        (Undo, "c P(0, 1)"),
        (Undo, "c P(1, 0)"),
        (Redo, "c P(0, 1)"),
        (Redo, "c P(-1, 0)"),
    ];
    for (n, (step, expected)) in steps.iter().enumerate() {
        play(&mut wb, step, 2, false);
        assert_eq!(shown(&wb), *expected, "after step {}", n + 1);
    }
}

/// The reference writes the later place of a polar point by its distance and
/// angle, and reads it again. The last digit depends on the system's sine.
#[test]
#[allow(clippy::approx_constant)]
fn a_polar_point_comes_back_from_its_distance_and_angle() {
    let mut wb = opened("P = (2; 45°)", &[]);
    let start = (1.4142135623730951, 1.414213562373095);
    let first = (2.5000000000000004, 1.9900000000000002);
    let steps = [
        (Point("P", 2.5, 1.99), (2.5, 1.99)),
        (Point("P", 1.0, 1.0), (1.0, 1.0)),
        (Undo, first),
        (Undo, start),
        (Redo, first),
        (Redo, (1.0000000000000002, 1.0)),
    ];
    for (n, (step, expected)) in steps.iter().enumerate() {
        play(&mut wb, step, 1, false);
        let (x, y) = place(&wb, "P");
        let off = (x - expected.0).abs().max((y - expected.1).abs());
        assert!(off < 1e-14, "after step {}: ({x}, {y})", n + 1);
    }
}

/// Recorded with the plain number; a slider goes the same way here.
#[test]
fn a_number_goes_back_from_drag_to_drag_and_to_what_was_typed() {
    let steps = [
        (Number("a", 2.0), "a=2"),
        (Number("a", 3.0), "a=3"),
        (Undo, "a=2"),
        (Undo, "a=0.5"),
        (Redo, "a=2"),
        (Redo, "a=3"),
    ];
    for script in ["a = 1/2", "a = Slider(-5, 5, 0.1)\na = 1/2"] {
        check(script, &[], 2, &steps);
    }
}

#[test]
fn one_undo_takes_back_a_deletion_or_a_color_and_the_drag_before_it() {
    for (line, after) in [
        ("Delete(B)", "A(1, 1)"),
        ("SetColor(A, \"red\")", "A(1, 1) B(2, 0)"),
    ] {
        let steps = [
            (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
            (Line(line), after),
            (Undo, "A(0, 0) B(2, 0)"),
            (Undo, "A(0, 0) B(2, 0)"),
            (Redo, "A(1, 1) B(2, 0)"),
            (Redo, after),
        ];
        check(POINTS, &[], 1, &steps);
    }
}

/// What stores no step keeps the redo steps, and stays at the redo.
#[test]
fn a_drag_is_done_again_after_a_moved_label_a_turn_or_a_short_drag() {
    let label = [
        (Point("B", 3.0, 1.0), "A(0, 0) B(3, 1)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Label("A", 45.0, -28.0), "A(0, 0)[45, -28] B(2, 0)"),
        (Redo, "A(0, 0)[45, -28] B(3, 1)"),
        (Undo, "A(0, 0)[45, -28] B(2, 0)"),
        (Z, "A(0, 0)[45, -28] B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Redo, "A(0, 0)[45, -28] B(2, 0) Z(-4, 3)"),
    ];
    check(POINTS, &[], 1, &label);
    let turn = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Turn("A", "B"), "A(0, 0) B(0, 2)"),
        (Redo, "A(1, 1) B(0, 2)"),
        (Undo, "A(0, 0) B(0, 2)"),
    ];
    check(POINTS, &[], 1, &turn);
    let short = [
        (Point("A", 1.0, 1.0), "A(1, 1) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Short("B"), "A(0, 0) B(2, 0)"),
        (Redo, "A(1, 1) B(2, 0)"),
        (Undo, "A(0, 0) B(2, 0)"),
        (Z, "A(0, 0) B(2, 0) Z(-4, 3)"),
        (Undo, "A(0, 0) B(2, 0)"),
    ];
    check(POINTS, &[], 1, &short);
}

#[test]
fn a_command_without_a_result_outlives_the_undo_of_another_drag() {
    let script = "E = (4, 0)\nF = (5, 1)\ng = Segment(E, F)\n\
                  c = Circle((0, 0), 2)\nP = (1, 0)\nt = Tangent(P, c)";
    for steps in [&[Undo][..], &[Undo, Redo]] {
        let mut wb = opened(script, &[]);
        play(&mut wb, &Body("g", 0.0, 1.0), 2, false);
        for step in steps {
            play(&mut wb, step, 1, false);
        }
        play(&mut wb, &Point("P", 3.0, 0.0), 2, false);
        let lines = shown(&wb).split(' ').filter(|l| l.starts_with('t')).count();
        assert_eq!(lines, 2, "{}", shown(&wb));
    }
}

#[test]
fn undo_and_redo_of_a_drag_take_an_old_notice_away() {
    let mut wb = opened(POINTS, &[]);
    play(&mut wb, &Point("A", 1.0, 1.0), 1, false);
    for step in [Undo, Redo] {
        wb.notice = Some("old".into());
        play(&mut wb, &step, 1, false);
        assert_eq!(wb.notice, None);
    }
}
