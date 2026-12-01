//! Steps, breakpoints and the element order through undo, deletion, saving
//! and opening again.

use super::*;
use geo_import::protocol::ProtocolOptions;

const FIVE: &str = "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\ns = Segment(A, B)\nM = Midpoint(A, C)\n";

fn workbench(script: &str) -> Workbench {
    Workbench::from_script(script).unwrap()
}

fn id(w: &Workbench, label: &str) -> Id {
    w.construction().id(label).unwrap()
}

fn order(w: &Workbench) -> String {
    let c = w.construction();
    let labels: Vec<&str> = c.protocol_elements().map(|id| c.label(id)).collect();
    labels.join(" ")
}

fn number(w: &Workbench, label: &str) -> f64 {
    match w.construction().value(id(w, label)) {
        geo_kernel::kernel::Value::Number(x) => x,
        other => panic!("{other:?}"),
    }
}

/// The document after saving and opening it as a `.ggb`.
fn reopened(w: &Workbench) -> Workbench {
    let mut next = Workbench::default();
    next.load_bytes(&w.export_ggb(None).unwrap(), "saved.ggb")
        .unwrap();
    next
}

/// The document after writing and reading its journal text.
fn restored(w: &Workbench) -> Workbench {
    let mut next = Workbench::default();
    assert!(next.restore_text(&w.snapshot_text()).unwrap().is_empty());
    next
}

#[test]
fn objects_after_the_step_are_hidden_and_leaving_shows_them_again() {
    let mut w = workbench(FIVE);
    w.selected = Some(id(&w, "M"));
    let depth = w.undo_depth();
    assert!(w.set_construction_step(1));
    let shown = |w: &Workbench| -> Vec<String> {
        let c = w.construction();
        w.object_ids()
            .filter(|&id| w.is_visible(id))
            .map(|id| c.label(id).to_owned())
            .collect()
    };
    assert_eq!(shown(&w), ["A", "B"]);
    assert_eq!(w.selected, None);
    assert_eq!(w.undo_depth(), depth, "a step is no undo step");
    assert!(w.leave_construction_steps());
    assert_eq!(shown(&w).len(), 5);
    assert!(!w.set_construction_step(5) && !w.set_construction_step(-2));
    // The step changes nothing that is saved about the objects.
    let whole = w.export_ggb(None).unwrap();
    w.set_construction_step(0);
    assert_eq!(w.export_ggb(None).unwrap(), whole);
    assert!(w.snapshot_text().lines().all(|line| !line.starts_with('$')));
}

#[test]
fn an_object_made_at_a_step_stays_there_through_every_rebuild() {
    let mut w = workbench(FIVE);
    w.set_construction_step(1);
    w.run_line("D = (1, 1)").unwrap();
    w.run_line("k = ConstructionStep(D)").unwrap();
    assert_eq!(order(&w), "A B D k C s M");
    assert_eq!(w.construction_step(), 3);
    assert_eq!(number(&w, "k"), 3.0);
    let check = |w: &Workbench, what: &str| {
        assert_eq!(order(w), "A B D k C s M", "{what}");
        assert_eq!(number(w, "k"), 3.0, "{what}");
    };
    assert!(w.undo() && w.undo());
    assert_eq!(order(&w), "A B C s M");
    assert!(w.redo() && w.redo());
    check(&w, "redo");
    check(&restored(&w), "journal");
    check(&reopened(&w), "file");
    assert!(w.delete(id(&w, "M")));
    assert_eq!(order(&w), "A B D k C s");
    assert_eq!(number(&w, "k"), 3.0);
    assert!(w.undo());
    check(&w, "undo of a deletion");
}

#[test]
fn rebuilds_that_are_no_undo_keep_the_step() {
    let mut w = workbench(FIVE);
    w.set_construction_step(2);
    assert!(w.delete(id(&w, "B")));
    assert_eq!((order(&w).as_str(), w.construction_step()), ("A C M", 1));
    w.begin_tool_use();
    w.run_tool_lines(&["P = (1, 1)".into()]).unwrap();
    assert!(w.cancel_tool_use());
    assert_eq!((order(&w).as_str(), w.construction_step()), ("A C M", 1));
    w.begin_gesture();
    let a = id(&w, "A");
    assert!(w.move_point(a, 1.0, 1.0));
    w.cancel_gesture();
    assert_eq!(w.construction_step(), 1);
    assert!(w.undo());
    assert_eq!(w.construction_step(), 4, "undo ends at the last step");
}

#[test]
fn a_line_cannot_name_an_object_after_the_step() {
    let mut w = workbench(FIVE);
    w.set_construction_step(1);
    let error = w.run_line("t = Segment(A, C)").unwrap_err();
    assert!(error.contains("`C`"), "{error}");
    assert_eq!(
        (order(&w).as_str(), w.construction_step()),
        ("A B C s M", 1)
    );
    w.run_line("t = \"C\"").unwrap();
}

#[test]
fn the_variable_of_a_function_may_have_a_label_after_the_step() {
    let mut w = workbench("A = (1, 1)\nt = 5\nk = 2");
    w.set_construction_step(0);
    w.run_line("f(x, t) = x + t^2").unwrap();
    w.run_line("a = f(1, 3)").unwrap();
    assert_eq!(number(&w, "a"), 10.0);
    let error = w.run_line("g(x, t) = t + k").unwrap_err();
    assert!(error.contains("`k`"), "{error}");
    for line in ["b = f(1, t)", "Distance(A, t) == 5", "f(t) ≟ 2"] {
        let error = w.run_line(line).unwrap_err();
        assert!(error.contains("`t`"), "{line}: {error}");
    }
}

#[test]
fn breakpoints_are_undone_and_survive_saving() {
    let mut w = workbench(FIVE);
    w.toggle_breakpoint(id(&w, "B"));
    w.toggle_breakpoint(id(&w, "s"));
    assert!(w.undo());
    assert!(w.is_breakpoint(id(&w, "B")) && !w.is_breakpoint(id(&w, "s")));
    assert!(w.redo() && w.is_breakpoint(id(&w, "s")));
    w.toggle_breakpoint(id(&w, "B"));
    for again in [restored(&w), reopened(&w)] {
        assert!(again.is_breakpoint(id(&again, "s")));
        assert!(!again.is_breakpoint(id(&again, "B")));
    }
    // A breakpoint of the file can be taken away for good.
    let mut again = reopened(&w);
    again.toggle_breakpoint(id(&again, "s"));
    let last = reopened(&again);
    assert!(!last.is_breakpoint(id(&last, "s")));
    // It goes with its object and comes back with it.
    assert!(w.delete(id(&w, "s")) && w.undo());
    assert!(w.is_breakpoint(id(&w, "s")));
}

#[test]
fn a_moved_row_is_undone_and_survives_saving() {
    let mut w = workbench(FIVE);
    assert_eq!(w.protocol_range(4), Some((3, 4)));
    assert_eq!(w.protocol_range(3), Some((2, 4)));
    assert!(!w.move_protocol_element(4, 1), "M reads C");
    assert!(w.move_protocol_element(3, 2));
    assert_eq!(order(&w), "A B s C M");
    assert!(w.undo());
    assert_eq!(order(&w), "A B C s M");
    assert!(w.redo());
    assert_eq!(order(&w), "A B s C M");
    assert_eq!(order(&restored(&w)), "A B s C M");
    assert_eq!(order(&reopened(&w)), "A B s C M");
    w.run_line("Z = (9, 9)").unwrap();
    assert_eq!(order(&w), "A B s C M Z");
    assert!(w.undo());
    assert_eq!(order(&w), "A B s C M");
}

#[test]
fn the_settings_and_the_step_survive_saving() {
    let mut w = workbench(FIVE);
    let columns = [true, true, true, false, true, true, false, true];
    w.edit_protocol_settings(|settings| {
        settings.visible = Some(true);
        settings.columns = Some(columns);
        settings.options = Some(ProtocolOptions {
            use_colors: true,
            ..Default::default()
        });
        settings.navigation = Some(NavigationBar {
            views: vec![1],
            play_delay: 0.75,
            ..Default::default()
        });
    });
    w.set_construction_step(2);
    let mut again = reopened(&w);
    assert_eq!(again.construction_step(), 2);
    assert_eq!(again.protocol_columns(), columns);
    let (was, is) = (w.saved_protocol_settings(), again.saved_protocol_settings());
    assert_eq!(is.options, was.options);
    assert_eq!(is.visible, Some(true));
    let bar = is.navigation.unwrap();
    assert_eq!(
        (bar.views, bar.play_delay, bar.step),
        (vec![1], 0.75, Some(2))
    );
    // Without a bar the file holds no step.
    again.edit_protocol_settings(|settings| settings.navigation = None);
    assert_eq!(reopened(&again).construction_step(), 4);
}

#[test]
fn a_new_document_starts_with_the_settings_of_the_reference() {
    let mut w = workbench(FIVE);
    w.set_only_breakpoints(true);
    w.load_script("A = (1, 1)\n").unwrap();
    assert_eq!(w.protocol_settings(), &ProtocolSettings::default());
    assert_eq!(w.construction_step(), 0);
    w.show_protocol_column(crate::protocol::Column::Breakpoint as usize, true);
    assert!(!w.only_breakpoints());
}
