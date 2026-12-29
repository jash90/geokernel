//! The undo steps of lines typed in the input bar. The `typed-` cases of the
//! clipboard recording (geo-golden) hold what the reference does; here is
//! what the recording does not show.

use super::Workbench;
use crate::view::Camera;
use crate::views::ViewId;

const TRIANGLE: [&str; 5] = [
    "A=(0,0)",
    "B=(4,0)",
    "C=(1,3)",
    "f=Line(A,B)",
    "g=Line(B,C)",
];

/// Lines that leave the document as it is.
const UNCHANGED: [&str; 10] = [
    "SetSeed(1)",
    "SelectObjects()",
    "Pan(0,0)",
    "UpdateConstruction()",
    "Rename(C,\"C\")",
    "RunClickScript(C)",
    "RunUpdateScript(C)",
    "C",
    "ZoomIn(1)",
    "SetAxesRatio(1,1)",
];

fn triangle() -> Workbench {
    let mut w = Workbench::default();
    for line in TRIANGLE {
        w.run_line(line).unwrap();
    }
    w.set_camera(Camera::STANDARD);
    w
}

fn has(w: &Workbench, label: &str) -> bool {
    w.construction().id(label).is_some()
}

/// The show flag of every object and whether it is drawn.
fn shown(w: &Workbench) -> Vec<(bool, bool)> {
    TRIANGLE
        .iter()
        .map(|line| w.construction().id(&line[..1]).unwrap())
        .map(|id| {
            assert_eq!(w.is_visible(id), w.is_euclidian_visible(id));
            (w.show_flag(id), w.is_visible(id))
        })
        .collect()
}

#[test]
fn only_the_input_bar_stores_a_step_for_an_unchanged_document() {
    let mut w = triangle();
    w.set_scripts_allowed(true);
    let depth = w.undo_depth();
    for line in UNCHANGED {
        w.run_command(line).unwrap();
        assert_eq!(w.undo_depth(), depth, "{line}: a script line");
    }
    w.attach_script("C", "click", &UNCHANGED.join("\n"))
        .unwrap();
    let depth = w.undo_depth().0;
    w.click("C", None).unwrap();
    assert_eq!(w.undo_depth(), (depth, 0), "a click");
    w.run_command("ZoomIn(2)").unwrap();
    assert_eq!(w.undo_depth(), (depth + 1, 0), "a zoom of a script");

    for line in [
        "SetSeed()",
        "Pan(1)",
        "Rename(C)",
        "RunClickScript(nope)",
        "ShowAxes(1,2,3)",
        "SetConstructionStep(nope)",
        "ZoomIn(0)",
        "ZoomOut()",
        "SetAxesRatio(1)",
    ] {
        assert!(w.run_line(line).is_err(), "{line}");
        assert_eq!(w.undo_depth(), (depth + 1, 0), "{line}: a failed line");
    }
}

#[test]
fn a_typed_line_without_an_effect_is_a_step_and_no_journal_entry() {
    for line in [
        "C",
        "SelectObjects()",
        "SelectObjects(C)",
        "SetConstructionStep(5)",
        "Pan(0,0)",
        "Rename(C,\"C\")",
    ] {
        let mut w = triangle();
        let (depth, text) = (w.undo_depth().0, w.snapshot_text());
        w.run_line(line).unwrap();
        assert_eq!(w.undo_depth(), (depth + 1, 0), "{line}");
        assert_eq!(w.snapshot_text(), text, "{line}");
        // it forgets what was undone, as every step does
        assert!(w.undo() && w.undo(), "{line}");
        assert!(!has(&w, "g"), "{line}");
        w.run_line("C").unwrap();
        assert_eq!(w.undo_depth(), (depth, 0), "{line}");
    }
}

/// The zoom of a line starts when the line has stored its step. The standard
/// view is stored before it shows and goes with the next step.
#[test]
fn a_typed_zoom_ends_in_a_step_after_the_one_of_its_line() {
    let scale = |w: &Workbench| w.current_view().xscale / Camera::STANDARD.xscale;
    let mut w = triangle();
    let depth = w.undo_depth().0;
    w.run_line("ZoomIn(2)").unwrap();
    assert_eq!((w.undo_depth(), scale(&w)), ((depth + 2, 0), 2.0));
    for (steps, factor) in [((depth + 1, 1), 1.0), ((depth, 2), 1.0)] {
        assert!(w.undo());
        assert_eq!((w.undo_depth(), scale(&w)), (steps, factor));
        assert!(has(&w, "g"));
    }
    for (steps, factor) in [((depth + 1, 1), 1.0), ((depth + 2, 0), 2.0)] {
        assert!(w.redo());
        assert_eq!((w.undo_depth(), scale(&w)), (steps, factor));
    }

    w.run_line("ZoomIn()").unwrap();
    assert_eq!((w.undo_depth(), scale(&w)), ((depth + 4, 0), 1.0));
    w.run_line("P=(2,2)").unwrap();
    assert!(w.undo());
    assert_eq!((w.undo_depth(), scale(&w)), ((depth + 4, 1), 2.0));
    assert!(w.redo());
    assert_eq!((has(&w, "P"), scale(&w)), (true, 1.0));
}

/// `RunClickScript` starts the zoom of the script within the typed line.
#[test]
fn a_zoom_in_a_script_that_a_typed_line_runs_is_a_second_step() {
    let mut w = triangle();
    w.set_scripts_allowed(true);
    w.attach_script("C", "click", "SetValue(A,(1,1))\nZoomIn(2)")
        .unwrap();
    let depth = w.undo_depth().0;
    let moved = |w: &Workbench| w.construction().value(w.construction().id("A").unwrap());
    let before = moved(&w);
    w.run_line("RunClickScript(C)").unwrap();
    let after = moved(&w);
    assert_ne!(before, after);
    assert_eq!(w.undo_depth(), (depth + 2, 0));
    assert!(w.undo());
    assert_eq!((moved(&w), w.camera()), (after, Some(Camera::STANDARD)));
    assert!(w.undo());
    assert_eq!((moved(&w), w.camera()), (before, Some(Camera::STANDARD)));
}

/// Each view has timers of its own (the recording has one view).
#[test]
fn the_zooms_of_a_typed_line_belong_to_their_views() {
    let scales = |w: &mut Workbench| {
        ViewId::ALL.map(|view| {
            let camera = w.with_view(view, |w| w.current_view());
            (camera.xscale, camera.yscale)
        })
    };
    let mut w = triangle();
    w.run_line("SetPerspective(\"GD\")").unwrap();
    w.with_view(ViewId::Second, |w| w.set_camera(Camera::STANDARD));
    assert!(w.set_active_view(ViewId::First));
    let depth = w.undo_depth().0;
    let line = r#"Execute({"ZoomIn(2)","SetActiveView(2)","ZoomIn(4)","SetAxesRatio(1,2)"})"#;
    w.run_line(line).unwrap();
    assert_eq!(scales(&mut w), [(100.0, 100.0), (200.0, 25.0)]);
    assert_eq!(w.undo_depth(), (depth + 4, 0));
    let mut undone = Vec::new();
    for _ in 0..4 {
        assert!(w.undo());
        undone.push(scales(&mut w).map(|(x, _)| x));
    }
    let [first, second, line, start] = undone[..] else {
        unreachable!()
    };
    assert_eq!(first, [100.0, 200.0], "the end of the second zoom");
    assert_eq!(second[0], 100.0, "the end of the first zoom");
    assert_eq!([line, start], [[50.0; 2]; 2]);
}

#[test]
fn the_navigation_of_the_protocol_stores_no_step() {
    let mut w = triangle();
    let depth = w.undo_depth().0;
    assert!(w.set_construction_step(1));
    assert!(w.go_to_next_step());
    assert!(w.go_to_first_step());
    assert!(w.go_to_last_step());
    assert!(w.go_to_previous_step());
    assert_eq!((w.undo_depth(), w.construction_step()), ((depth, 0), 3));
    assert!(w.undo());
    assert!(!has(&w, "g"));
    assert_eq!(w.construction_step(), w.last_construction_step());
}

/// The step only decides what is drawn (`isAvailableAtConstructionStep`);
/// browsing never writes `GeoElement.euclidianVisible`.
#[test]
fn the_show_flag_does_not_depend_on_the_construction_step() {
    let mut w = triangle();
    let b = w.construction().id("B").unwrap();
    w.toggle_visible(b);
    for step in [1, -1, 3, 0, 4] {
        w.set_construction_step(step);
        let expected = |row| (row != 1, row != 1 && row <= step);
        assert_eq!(shown(&w), (0..5).map(expected).collect::<Vec<_>>());
    }
    // a flag changed after the step is stored and drawn once it is reached
    w.set_construction_step(1);
    let f = w.construction().id("f").unwrap();
    w.toggle_visible(f);
    let f = w.construction().id("f").unwrap();
    assert!(!w.show_flag(f) && !w.is_visible(f));
    w.toggle_visible(f);
    let f = w.construction().id("f").unwrap();
    assert!(w.show_flag(f) && !w.is_visible(f));
    w.set_construction_step(3);
    let f = w.construction().id("f").unwrap();
    assert!(w.show_flag(f) && w.is_visible(f));
}

#[test]
fn an_object_that_is_gone_has_no_show_flag() {
    let mut w = triangle();
    let [c, g] = ["C", "g"].map(|label| w.construction().id(label).unwrap());
    w.set_construction_step(2);
    assert!(w.show_flag(c) && w.show_flag(g) && !w.is_visible(g));
    assert!(w.delete(c));
    assert!(!has(&w, "C") && !has(&w, "g"));
    assert!(!w.show_flag(g) && !w.is_euclidian_visible(g));
    let depth = w.undo_depth();
    w.toggle_visible(g);
    assert_eq!(w.undo_depth(), depth);
}
