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
fn typed_assignment_at_an_earlier_step_uses_the_next_free_index() {
    use crate::app::App;
    use crate::protocol::StepMove;
    use geo_kernel::Value;

    let mut app = App::new(
        workbench("P = (0, 0)\nC_1 = (8, 8)\nC = (4, 4)\nk = 20\nA7 = 4"),
        None,
    );
    assert!(app.go_to_step(StepMove::First));
    app.set_input_draft("C = (2, 1)".into());
    app.submit_input();
    assert_eq!(app.input_error, None);
    assert_eq!(order(&app.wb), "P C_{2} C_1 C k A7");
    app.set_input_draft("l = Sequence(k^2, k, 1, 5)".into());
    app.submit_input();
    assert_eq!(app.input_error, None);
    for line in ["n = x(C)", "n = x(C_{1})", "n = A$7 + 1", "C"] {
        app.set_input_draft(line.into());
        app.submit_input();
        assert!(app.input_error.is_some(), "{line}");
        assert!(app.wb.construction().id("n").is_none(), "{line}");
    }

    let wb = reopened(&app.wb);
    assert_eq!(wb.file_import_losses(), (0, 0));
    assert_eq!(order(&wb), "P C_{2} l C_1 C k A7");
    let c = wb.construction();
    assert_eq!(c.value(id(&wb, "C")), Value::Point { x: 4.0, y: 4.0 });
    assert_eq!(c.value(id(&wb, "C_{2}")), Value::Point { x: 2.0, y: 1.0 });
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
fn cells_beyond_the_step_are_empty() {
    let mut w = workbench("P = (1, 1)\nA1 = 3\nB1 = A1 + 1\n");
    let cell = |w: &Workbench, label: &str| {
        w.spreadsheet_cell_text(geo_kernel::spreadsheet::Address::parse(label).unwrap())
    };
    assert!(w.set_construction_step(1));
    assert_eq!(
        (cell(&w, "A1"), cell(&w, "B1")),
        ("3".into(), String::new())
    );
    assert!(w.set_construction_step(0));
    assert_eq!(cell(&w, "A1"), "");
    assert!(w.set_construction_step(2));
    assert_eq!(cell(&w, "B1"), "4");
}

#[test]
fn breakpoints_are_undone_and_survive_saving() {
    let mut w = workbench(FIVE);
    // A breakpoint stores no checkpoint (the recording `breakpoint-undo`):
    // it waits for the next step, and an undo of that step takes it back
    // with it.
    w.toggle_breakpoint(id(&w, "B"));
    assert!(!w.undo() && w.is_breakpoint(id(&w, "B")));
    w.run_line("q = 1").unwrap();
    assert!(w.undo());
    assert!(!w.is_breakpoint(id(&w, "B")));
    assert!(w.redo() && w.is_breakpoint(id(&w, "B")));
    w.toggle_breakpoint(id(&w, "s"));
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
    // Once a later step is stored, it goes with its object and comes back
    // with it.
    w.run_line("r = 2").unwrap();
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

/// The end of a slider does not bind its place, also not in a file.
#[test]
fn a_slider_moved_above_its_end_survives_saving() {
    for (zero, end) in [("0", "k"), ("0°", "k"), ("0", "2 k"), ("0°", "2 k")] {
        let mut w = workbench("k = 2\n");
        for line in [&format!("w = Slider({zero}, {end})"), "d = 2 w"] {
            w.run_line(line).unwrap();
        }
        assert!(w.move_protocol_element(1, 0));
        assert_eq!(order(&w), "w k d");
        for mut again in [restored(&w), reopened(&w), reopened(&reopened(&w))] {
            assert_eq!(order(&again), "w k d", "Slider({zero}, {end})");
            assert!(again.set_number(id(&again, "k"), 0.5));
            again.run_line("SetValue(w, 5)").unwrap();
            let end = 0.5 * end.trim_end_matches('k').trim().parse().unwrap_or(1.0);
            assert_eq!(number(&again, "w"), end);
        }
    }
    // Nor does one typed over a number with readers move to its end.
    for line in ["a = Slider(0, k)", "d = Slider(0, k)"] {
        let mut w = workbench("a = 1\nd = 2 a\ne = d + 1\nk = 2\n");
        w.run_line(line).unwrap();
        for again in [&w, &restored(&w), &reopened(&w)] {
            assert_eq!(order(again), "a d e k", "{line}");
        }
    }
}

/// Desktop 112919f probe (clipboard, FileAppState): k=2 or k=true,
/// w=Slider(k,10), then the literal text k="abc", also after a copy and
/// paste of w. Construction.replace takes its `!oldGeo.hasChildren()`
/// branch and `copyStyleForRedefine` gives the new GeoText the flags of the
/// old object: k is hidden with its label flag set, w stays before k and
/// its minimum stays the constant it was.
#[test]
fn a_text_typed_over_a_number_or_a_boolean_keeps_its_label_flag() {
    let label_shown = |w: &Workbench| w.construction().drawing_style(id(w, "k")).show_label;
    for (start, kind, min) in [("2", Kind::Number, 2.0), ("true", Kind::Boolean, 1.0)] {
        for pasted in [false, true] {
            let at = format!("k = {start}, pasted {pasted}");
            // As in the recording, type the lines in a new window.
            // A script loaded from a file instead supplies its own flags.
            let mut w = Workbench::default();
            w.run_line(&format!("k = {start}")).unwrap();
            w.run_line("w = Slider(k, 10)").unwrap();
            assert!(!w.show_flag(id(&w, "k")), "{at}: initially hidden");
            if pasted {
                let mut clipboard = w.copy_objects(&["w".to_owned()]).unwrap().expect("a copy");
                w.paste_objects(&mut clipboard)
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
            }
            assert!(label_shown(&w), "{at}: before");
            let made = order(&w);
            assert!(made.starts_with("k w"), "{at}: {made}");
            let steps = w.undo_depth().0;
            let check = |w: &Workbench, what: &str| {
                let c = w.construction();
                let (k, slider) = (id(w, "k"), id(w, "w"));
                assert_eq!(c.kind(k), Kind::Text, "{at}: {what}");
                assert_eq!(c.text(k), Some("abc"), "{at}: {what}");
                assert!(label_shown(w), "{at}: {what}: the label flag");
                assert!(!w.show_flag(k), "{at}: {what}: the show flag");
                let order = order(w);
                assert!(
                    order.starts_with("w") && order.ends_with(" k"),
                    "{at}: {what}: {order}"
                );
                assert!(!c.reads(slider).contains(&k), "{at}: {what}");
                let bounds = c.slider_bounds(slider);
                assert!(
                    bounds[0].is_some_and(|bound| (bound - min).abs() < 1e-9)
                        && bounds[1].is_some_and(|bound| (bound - 10.0).abs() < 1e-9),
                    "{at}: {what}: {bounds:?}"
                );
            };

            w.run_line("k = \"abc\"").unwrap();
            assert_eq!(w.undo_depth().0, steps + 1, "{at}: one step");
            check(&w, "redefined");
            assert!(w.undo(), "{at}");
            assert_eq!(w.construction().kind(id(&w, "k")), kind, "{at}: undo");
            assert!(label_shown(&w), "{at}: undo");
            assert_eq!(order(&w), made, "{at}: undo");
            assert!(w.redo(), "{at}");
            check(&w, "redo");
            check(&restored(&w), "journal");
            check(&reopened(&w), "file");
            check(&reopened(&reopened(&w)), "file twice");
        }
    }
}

/// Only the flag of the old object is carried: a label that was switched
/// off stays off, a text typed over a text is set in place with the class
/// default (no label), and a vector typed over a number is no text.
#[test]
fn a_text_takes_no_label_flag_that_the_old_object_did_not_have() {
    let label_shown =
        |w: &Workbench, label: &str| w.construction().drawing_style(id(w, label)).show_label;

    let mut w = workbench("k = 2\nw = Slider(k, 10)\n");
    w.toggle_label(id(&w, "k"));
    assert!(!label_shown(&w, "k"));
    w.run_line("k = \"abc\"").unwrap();
    for (again, what) in [
        (&w, "redefined"),
        (&restored(&w), "journal"),
        (&reopened(&w), "file"),
    ] {
        assert_eq!(
            again.construction().kind(id(again, "k")),
            Kind::Text,
            "{what}"
        );
        assert!(!label_shown(again, "k"), "{what}");
    }

    let mut w = workbench("t = \"first\"\n");
    assert!(!label_shown(&w, "t"));
    w.run_line("t = \"second\"").unwrap();
    assert_eq!(w.construction().text(id(&w, "t")), Some("second"));
    assert!(!label_shown(&w, "t"));
    assert!(!label_shown(&restored(&w), "t"));

    // The vector reads the default of its own class, as before.
    let fresh = workbench("v = (1, 2)\n");
    let mut w = workbench("k = 2\nw = Slider(k, 10)\n");
    w.run_line("k = (1, 2)").unwrap();
    assert_eq!(w.construction().kind(id(&w, "k")), Kind::Vector);
    assert_eq!(
        w.construction().drawing_style(id(&w, "k")),
        fresh.construction().drawing_style(id(&fresh, "v"))
    );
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
fn protocol_colors_are_written_and_opening_uses_the_view_setting() {
    let mut w = workbench(FIVE);
    assert!(w.protocol_uses_colors());
    w.edit_protocol_settings(|settings| settings.visible = Some(true));
    let save = |w: &Workbench| w.export_ggb(None).unwrap();
    let colored = save(&w);
    let color_tag = |bytes: &[u8], value| {
        let xml = geo_import::archive::extract_xml(bytes).unwrap();
        assert!(xml.contains(&format!("<consProtocol useColors=\"{value}\"")));
    };
    color_tag(&colored, true);

    w.edit_protocol_settings(|settings| {
        settings.options.get_or_insert_default().use_colors = false
    });
    let monochrome = save(&w);
    color_tag(&monochrome, false);
    assert!(reopened(&w).protocol_uses_colors());
    w.load_bytes(&colored, "colored.ggb").unwrap();
    assert!(!w.protocol_uses_colors());
    color_tag(&save(&w), false);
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
