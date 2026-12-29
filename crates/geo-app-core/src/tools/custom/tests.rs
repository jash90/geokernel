use crate::app::App;
use crate::hit::Reach;
use crate::interact::ViewTransform;
use crate::tools::{Outcome, Tool};
use crate::view::Camera;
use crate::workbench::Workbench;
use geo_import::tools::draft::Texts;
use geo_kernel::Value;

fn t() -> ViewTransform {
    Camera {
        cx: 0.0,
        cy: 0.0,
        xscale: 50.0,
        yscale: 50.0,
    }
    .transform(800.0, 600.0)
}

/// An app with a tool made of `lines`, then the objects of `document`.
fn app(lines: &[&str], inputs: &[&str], outputs: &[&str], document: &[&str]) -> App {
    let mut wb = Workbench::default();
    for line in lines {
        wb.run_line(line).unwrap();
    }
    let owned = |labels: &[&str]| labels.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
    let texts = Texts {
        command: "Own".into(),
        name: "Own tool".into(),
        show_in_toolbar: true,
        ..Texts::default()
    };
    let draft = wb.tool_draft().unwrap();
    let tool = draft
        .create(&owned(inputs), &owned(outputs), &texts, wb.custom_tools())
        .unwrap();
    let mut wb = Workbench::default();
    wb.add_custom_tool(tool).unwrap();
    for line in document {
        wb.run_line(line).unwrap();
    }
    let uid = wb.custom_tools()[0].uid;
    let mut app = App::new(wb, None);
    app.select_tool(Tool::Custom(uid));
    app
}

fn click(app: &mut App, x: f64, y: f64) {
    let reach = Reach::of(&app.metrics, false);
    let pos = t().world_to_screen(x, y);
    let press = app.press_tool(&t(), pos, &reach);
    app.release_tool(press, &t(), pos, &reach);
}

fn answer(app: &mut App, value: f64) -> Outcome {
    let c = app.wb.construction();
    let outcome = app.tool.finish_number(value, &|l| c.id(l).is_some());
    app.apply_outcome(outcome.clone());
    outcome
}

const MIDDLE: [&str; 3] = ["A = (0, 0)", "B = (4, 2)", "C = Midpoint(A, B)"];

#[test]
fn a_loaded_tool_registers_layers_before_its_first_output() {
    let mut app = app(
        &[
            "A = (0, 0)",
            "B = (4, 2)",
            "C = Midpoint(A, B)",
            "SetLayer(C, 9)",
            "D = Midpoint(A, C)",
        ],
        &["A", "B"],
        &["D"],
        &["P = (-2, 1)", "Q = (2, 1)"],
    );
    click(&mut app, -2.0, 1.0);
    click(&mut app, 2.0, 1.0);
    let check = |wb: &Workbench, stage| {
        let c = wb.construction();
        for label in ["P", "Q"] {
            assert_eq!(c.drawing_style(c.id(label).unwrap()).layer, 8);
        }
        let output = wb
            .object_ids()
            .find(|&id| c.construction_source(id) == Some("Own(P, Q)"))
            .unwrap();
        assert_eq!(c.drawing_style(output).layer, 9, "{stage}");
    };
    check(&app.wb, "live");
    check(
        &Workbench::from_script(&app.wb.snapshot_text()).unwrap(),
        "snapshot",
    );
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&app.wb.export_ggb(None).unwrap(), "tool-layers.ggb")
        .unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    check(&reopened, "reopened");
}

#[test]
fn a_tool_looks_up_cells_in_its_own_construction() {
    let mut app = app(
        &["n = 1", "A1 = 2", "m = Cell(n, 1)"],
        &["n", "A1"],
        &["m"],
        &["A1 = 100", "p = 1", "q = 4"],
    );
    app.set_input_draft("v = Own(p, q)".into());
    app.submit_input();
    assert_eq!(app.input_error, None);
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&app.wb.export_ggb(None).unwrap(), "tool-cell.ggb")
        .unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    for mut wb in [app.wb, reopened] {
        let c = wb.construction();
        let v = c.id("v").unwrap();
        let q = c.id("q").unwrap();
        assert_eq!(c.value(v), Value::Number(4.0));
        wb.set_number(q, 7.0);
        assert_eq!(wb.construction().value(v), Value::Number(7.0));
    }
}

#[test]
fn a_tool_does_not_inherit_the_documents_intersection_order() {
    let mut app = app(
        &[
            "A = (0, 0)",
            "B = (8, 0)",
            "c = Circle(A, 5)",
            "d = Circle(B, 5)",
            "X = Intersect(c, d, 1)",
        ],
        &["c", "d"],
        &["X"],
        &[
            "A = (0, 0)",
            "B = (8, 0)",
            "c = Circle(A, 5)",
            "d = Circle(B, 5)",
            "U = Intersect(d, c, 1)",
        ],
    );
    click(&mut app, -5.0, 0.0);
    click(&mut app, 13.0, 0.0);
    let check = |wb: &Workbench| {
        let c = wb.construction();
        let u = c.id("U").unwrap();
        let own = wb
            .object_ids()
            .find(|&id| c.construction_source(id) == Some("Own(c, d)"))
            .unwrap();
        assert_eq!(c.value(u), Value::Point { x: 4.0, y: -3.0 });
        assert_eq!(c.value(own), Value::Point { x: 4.0, y: 3.0 });
    };
    check(&app.wb);
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&app.wb.export_ggb(None).unwrap(), "macro-intersection.ggb")
        .unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    check(&reopened);
}

#[test]
fn a_tool_publishes_only_its_outputs_in_the_document_graph() {
    let mut app = app(
        &[
            "A = (0, 0)",
            "B = (4, 0)",
            "M = Midpoint(A, B)",
            "R = Midpoint(M, B)",
        ],
        &["A", "B"],
        &["R"],
        &["A = (0, 0)", "B = (4, 0)", "M = (100, 100)"],
    );
    click(&mut app, 0.0, 0.0);
    click(&mut app, 4.0, 0.0);
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&app.wb.export_ggb(None).unwrap(), "macro-graph.ggb")
        .unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    for mut wb in [app.wb, reopened] {
        let c = wb.construction();
        let a = c.id("A").unwrap();
        let b = c.id("B").unwrap();
        let m = c.id("M").unwrap();
        let result = c
            .ids()
            .find(|&id| c.construction_source(id) == Some("Own(A, B)"))
            .unwrap();
        assert_eq!(c.len(), 4);
        assert_eq!(c.reads(result), [a, b]);
        assert_eq!(c.direct_dependents(a).collect::<Vec<_>>(), [result]);
        assert_eq!(c.direct_dependents(m).count(), 0);
        assert_eq!(c.value(result), Value::Point { x: 3.0, y: 0.0 });
        wb.begin_gesture();
        wb.move_point(b, 8.0, 4.0);
        wb.end_gesture();
        assert_eq!(
            wb.construction().value(result),
            Value::Point { x: 6.0, y: 3.0 }
        );
    }
}

#[test]
fn a_custom_tool_reads_an_empty_cell_before_and_after_reopening() {
    let mut app = app(
        &["a = 1", "b = 2", "n = a + b"],
        &["a", "b"],
        &["n"],
        &["A1 = 1"],
    );
    app.set_input_draft("B1 = Own(A1, A9)".into());
    app.submit_input();
    assert_eq!(app.input_error, None);
    let c = app.wb.construction();
    let blank = c.id("A9").unwrap();
    assert!(c.is_named_blank_cell(blank));
    assert_eq!(c.value(c.id("B1").unwrap()), Value::Undefined);

    let archive = app.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&archive, "tool.ggb").unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    for mut app in [app, App::new(reopened, None)] {
        app.set_input_draft("A9 = 4".into());
        app.submit_input();
        assert_eq!(app.input_error, None);
        let c = app.wb.construction();
        assert_eq!(c.value(c.id("B1").unwrap()), Value::Number(5.0));
    }
}

#[test]
fn a_macro_copies_its_look_on_successful_computation() {
    let mut app = app(
        &[
            "n = 1",
            "A = (sqrt(n), 0)",
            "SetConditionToShowObject(A, n > 0)",
            "SetDynamicColor(A, n / 8, 0, 0)",
        ],
        &["n"],
        &["A"],
        &["n = 1", "k = 2", "P = Own(n)"],
    );
    let check = |wb: &Workbench, visible, rgb| {
        let c = wb.construction();
        let point = c.id("P").unwrap();
        assert_eq!(wb.is_visible(point), visible);
        assert_eq!(c.dynamic_color(point, [0; 3]), Some(rgb));
    };
    check(&app.wb, true, [31, 0, 0]);
    app.wb
        .run_line("SetConditionToShowObject(P, false)")
        .unwrap();
    app.wb.run_line("SetDynamicColor(P, 0, 1, 0)").unwrap();
    app.wb.run_line("k = 3").unwrap();
    check(&app.wb, false, [0, 255, 0]);
    app.wb.run_line("n = -1").unwrap();
    check(&app.wb, false, [0, 255, 0]);
    app.wb.run_line("n = 4").unwrap();
    check(&app.wb, true, [127, 0, 0]);

    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&app.wb.export_ggb(None).unwrap(), "macro-style.ggb")
        .unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    check(&reopened, true, [127, 0, 0]);
}

#[test]
fn macro_recomputation_replaces_a_condition_in_undo_and_snapshots() {
    let mut app = app(
        &["n = 1", "P = (n, 0)", "SetConditionToShowObject(P, n > 0)"],
        &["n"],
        &["P"],
        &["n = 1", "P = Own(n)"],
    );
    let wb = &mut app.wb;
    let visible = |wb: &Workbench| wb.is_visible(wb.construction().id("P").unwrap());
    wb.run_line("SetConditionToShowObject(P, false)").unwrap();
    assert!(!visible(wb));

    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 2.0));
    assert!(visible(wb));
    assert_eq!(wb.visibility_condition("P"), None);
    let saved = Workbench::from_script(&wb.snapshot_text()).unwrap();
    assert!(visible(&saved));
    assert_eq!(saved.visibility_condition("P"), None);

    assert!(wb.undo());
    assert!(!visible(wb));
    assert_eq!(wb.visibility_condition("P"), Some("false"));
    assert!(wb.redo());
    assert!(visible(wb));
    assert_eq!(wb.visibility_condition("P"), None);
}

#[test]
fn an_old_tool_copies_the_look_from_its_most_recent_computation() {
    let app = app(
        &[
            "A = (0, 0)",
            "B = (4, 2)",
            "C = Midpoint(A, B)",
            "SetConditionToShowObject(C, x(A) < 1)",
        ],
        &["A", "B"],
        &["C"],
        &[],
    );
    let mut tool = (*app.wb.custom_tools()[0]).clone();
    tool.copy_captions = false;
    let mut wb = Workbench::default();
    wb.add_custom_tool(tool).unwrap();
    for line in [
        "A = (0, 0)",
        "B = (4, 2)",
        "J = (4, 0)",
        "K = (8, 0)",
        "M = Own(A, B)",
        "N = Own(J, K)",
    ] {
        wb.run_line(line).unwrap();
    }
    let a = wb.construction().id("A").unwrap();
    assert!(wb.move_point(a, 0.5, 0.0));
    wb.run_line("P = Own(J, K)").unwrap();
    let check = |wb: &Workbench| {
        let c = wb.construction();
        assert!(wb.is_visible(c.id("P").unwrap()));
    };
    check(&wb);
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "old-macro.ggb")
        .unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    check(&reopened);
}

#[test]
fn objects_loaded_from_an_incomplete_file_can_be_made_into_a_tool() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
        <element type="point" label="B"><coords x="4" y="2" z="1"/></element>
        <command name="Midpoint"><input a0="A" a1="B"/><output a0="C"/></command>
        <element type="point" label="C"><coords x="2" y="1" z="1"/></element>
        <command name="NoSuchCommand"><input a0="A"/><output a0="X"/></command>
        <element type="point" label="X"><coords x="0" y="0" z="1"/></element>
        </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "incomplete.ggb").unwrap();
    assert_eq!(wb.file_import_losses().0, 1);
    let mut app = App::new(wb, None);
    let midpoint = app.wb.construction().id("C").unwrap();
    app.select_only(Some(midpoint));
    let mut dialog = crate::tool_dialog::Creation::new(&app).unwrap();
    assert_eq!(dialog.inputs, ["A", "B"]);
    dialog.texts.name = "Halfway".into();
    dialog.name_changed();
    assert_eq!(dialog.finish(&mut app), crate::tool_dialog::Made::Done);

    let archive = app.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&archive, "tool.ggb").unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    let mut app = App::new(reopened, None);
    app.set_input_draft("M = Halfway(A, C)".into());
    app.submit_input();
    assert_eq!(app.input_error, None);
    let c = app.wb.construction();
    assert_eq!(c.value(c.id("M").unwrap()), Value::Point { x: 1.0, y: 0.5 });
}

#[test]
fn clicks_place_points_and_run_the_tool_as_one_step() {
    let mut app = app(&MIDDLE, &["A", "B"], &["C"], &[]);
    let steps = app.wb.undo_depth().0;
    click(&mut app, 1.0, 1.0);
    assert_eq!(app.tool.picks().len(), 1);
    click(&mut app, 3.0, 2.0);
    let c = app.wb.construction();
    let id = c.id("C").unwrap();
    assert_eq!(c.value(id), Value::Point { x: 2.0, y: 1.5 });
    assert_eq!(c.construction_source(id), Some("Own(A, B)"));
    assert!(app.tool.picks().is_empty());
    assert_eq!(app.wb.undo_depth().0, steps + 1);
    assert!(app.undo());
    assert!(app.wb.construction().id("A").is_none());
    assert!(app.redo());
    assert!(app.wb.construction().id("C").is_some());
}

#[test]
fn a_second_click_on_an_input_gives_it_back() {
    let mut app = app(&MIDDLE, &["A", "B"], &["C"], &["P = (1, 1)", "Q = (3, 1)"]);
    click(&mut app, 1.0, 1.0);
    click(&mut app, 1.0, 1.0);
    assert!(app.tool.picks().is_empty());
    click(&mut app, 3.0, 1.0);
    click(&mut app, 1.0, 1.0);
    let c = app.wb.construction();
    let made: Vec<_> = c.ids().filter_map(|id| c.construction_source(id)).collect();
    assert_eq!(made, ["Own(Q, P)"]);
}

#[test]
fn only_an_object_of_the_kind_of_the_input_is_picked() {
    let lines = [
        "A = (0, 0)",
        "B = (4, 2)",
        "s = Segment(A, B)",
        "M = Midpoint(s)",
    ];
    let document = ["P = (-2, 0)", "Q = (2, 0)", "s = Segment(P, Q)"];
    let mut app = app(&lines, &["s"], &["M"], &document);
    click(&mut app, 4.0, 4.0);
    assert_eq!(app.wb.construction().protocol_elements().count(), 3);
    // the segment under its end point
    click(&mut app, 2.0, 0.0);
    let c = app.wb.construction();
    let made: Vec<_> = c.ids().filter_map(|id| c.construction_source(id)).collect();
    assert_eq!(made, ["Own(s)"]);
}

#[test]
fn numbers_and_angles_are_asked_for() {
    let lines = ["A = (0, 0)", "n = 2", "B = A + (n, 0)"];
    let mut app = app(&lines, &["A", "n"], &["B"], &["P = (1, 1)"]);
    click(&mut app, 1.0, 1.0);
    assert!(app.tool.asking().is_some_and(|request| !request.degrees));
    assert!(app.number_text.is_empty());
    assert!(matches!(answer(&mut app, 1.5), Outcome::Run(_)));
    let c = app.wb.construction();
    let id = c
        .ids()
        .find(|&id| c.construction_source(id).is_some())
        .unwrap();
    assert_eq!(c.value(id), Value::Point { x: 2.5, y: 1.0 });
    // a tool of numbers alone asks at the first click
    let lines = ["a = 1", "b = 2", "s = a + b"];
    let mut app = self::app(&lines, &["a", "b"], &["s"], &[]);
    click(&mut app, 2.0, 2.0);
    assert!(matches!(answer(&mut app, 4.0), Outcome::AskNumber(_)));
    assert!(matches!(answer(&mut app, 5.0), Outcome::Run(_)));
    let c = app.wb.construction();
    let id = c
        .ids()
        .find(|&id| c.construction_source(id).is_some())
        .unwrap();
    assert_eq!(c.value(id), Value::Number(9.0));
}

/// A custom tool keeps its picks lit until it runs, also while it asks for
/// a number (`ModeMacro.macroProcess` reads the selection).
#[test]
fn a_custom_tool_lights_its_picks_while_it_asks_for_a_number() {
    let lines = ["A = (0, 0)", "n = 2", "B = A + (n, 0)"];
    let mut app = app(&lines, &["A", "n"], &["B"], &["P = (1, 1)"]);
    let lit = |app: &App| {
        let mut ids = Vec::new();
        app.fill_selection(&mut ids);
        ids
    };
    click(&mut app, 1.0, 1.0);
    assert!(app.tool.asking().is_some());
    assert_eq!(lit(&app), [app.wb.construction().id("P").unwrap()]);
    answer(&mut app, 1.5);
    assert!(lit(&app).is_empty());
}

#[test]
fn a_dialog_expression_updates_a_custom_tool_output() {
    let lines = ["A = (0, 0)", "n = 2", "B = A + (n, 0)"];
    let mut app = app(&lines, &["A", "n"], &["B"], &["P = (1, 1)", "a = 3"]);
    click(&mut app, 1.0, 1.0);
    app.number_text = "a + 1".into();
    let value = app.tool_number_value().unwrap();
    let source = app.custom_number_source(value);
    let c = app.wb.construction();
    let outcome = app
        .tool
        .finish_number_text(value, Some(&source), &|label| c.id(label).is_some());
    assert!(matches!(outcome, Outcome::Run(_)));
    app.apply_outcome(outcome);

    let c = app.wb.construction();
    let id = c
        .ids()
        .find(|&id| c.construction_source(id) == Some("Own(P, a + 1)"))
        .unwrap();
    assert_eq!(c.value(id), Value::Point { x: 5.0, y: 1.0 });
    app.wb.run_line("a = 5").unwrap();
    assert_eq!(
        app.wb.construction().value(id),
        Value::Point { x: 7.0, y: 1.0 }
    );
}

#[test]
fn leaving_the_tool_takes_its_points_back() {
    let mut app = app(&MIDDLE, &["A", "B"], &["C"], &[]);
    click(&mut app, 1.0, 1.0);
    app.leave_tool();
    assert!(app.wb.construction().id("A").is_none());
    // a tool that was deleted is left at the next click
    let uid = app.wb.custom_tools()[0].uid;
    app.select_tool(Tool::Custom(uid));
    assert!(app.wb.delete_custom_tools(&["Own".into()]).is_empty());
    click(&mut app, 1.0, 1.0);
    assert_eq!(app.tool.tool(), Tool::Move);
    assert_eq!(app.wb.construction().protocol_elements().count(), 0);
}

/// Copies `labels` of `from` and pastes them into `to`.
fn paste(from: &Workbench, labels: &[&str], to: &mut Workbench) -> Vec<String> {
    let labels: Vec<String> = labels.iter().map(|l| (*l).to_owned()).collect();
    let mut clipboard = from.copy_objects(&labels).unwrap().unwrap();
    to.paste_objects(&mut clipboard).unwrap()
}

#[test]
fn a_copy_in_the_document_runs_the_tool_it_has() {
    let mut app = app(
        &MIDDLE,
        &["A", "B"],
        &["C"],
        &["P = (1, 1)", "M = Own(P, (3, 5))"],
    );
    let mut clipboard = app.wb.copy_objects(&["M".into()]).unwrap().unwrap();
    let pasted = app.wb.paste_objects(&mut clipboard).unwrap();
    let c = app.wb.construction();
    assert_eq!(app.wb.custom_tools().len(), 1);
    let copy = pasted.iter().find(|l| l.starts_with('M')).unwrap();
    let id = c.id(copy).unwrap();
    assert_eq!(c.value(id), Value::Point { x: 2.0, y: 3.0 });
    assert!(c.construction_source(id).unwrap().starts_with("Own("));
}

#[test]
fn a_paste_into_another_document_brings_the_tool() {
    let source = app(&MIDDLE, &["A", "B"], &["C"], &["M = Own((1, 1), (3, 5))"]).wb;
    let mut empty = Workbench::default();
    paste(&source, &["M"], &mut empty);
    assert_eq!(empty.custom_tools()[0].command, "Own");
    let c = empty.construction();
    assert_eq!(c.value(c.id("M").unwrap()), Value::Point { x: 2.0, y: 3.0 });
    // the tool stays, as tools are not part of the undo list
    assert!(empty.undo());
    assert_eq!(empty.custom_tools().len(), 1);
    assert!(empty.redo());
    assert!(empty.construction().id("M").is_some());

    // a document with another tool of that name keeps it
    let lines = ["A = (0, 0)", "B = (4, 2)", "C = Reflect(A, B)"];
    let mut other = app(&lines, &["A", "B"], &["C"], &["N = Own((1, 1), (3, 5))"]).wb;
    paste(&source, &["M"], &mut other);
    let c = other.construction();
    assert_eq!(c.value(c.id("M").unwrap()), Value::Point { x: 2.0, y: 3.0 });
    assert_eq!(c.value(c.id("N").unwrap()), Value::Point { x: 5.0, y: 9.0 });
    let commands: Vec<&str> = other
        .custom_tools()
        .iter()
        .map(|tool| tool.command.as_str())
        .collect();
    assert_eq!(commands, ["Own", "Own1"]);
}

#[test]
fn a_copy_keeps_the_outputs_of_a_call_apart() {
    let lines = [
        "A = (0, 0)",
        "B = (4, 2)",
        "C = Midpoint(A, B)",
        "D = Reflect(A, B)",
    ];
    let source = app(
        &lines,
        &["A", "B"],
        &["D", "C"],
        &["M = Own((1, 1), (3, 5))"],
    )
    .wb;
    let c = source.construction();
    let labels: Vec<String> = c
        .ids()
        .map(|id| c.label(id).to_owned())
        .filter(|l| l.starts_with('M'))
        .collect();
    assert_eq!(labels.len(), 2);
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let mut empty = Workbench::default();
    paste(&source, &labels, &mut empty);
    for label in labels {
        let copy = empty.construction();
        assert_eq!(
            copy.value(copy.id(label).unwrap()),
            c.value(c.id(label).unwrap()),
            "{label}"
        );
    }
}

/// A tool `command` made of `lines`, from the inputs A and B to the output C.
fn tool(lines: &[&str], command: &str, target: &Workbench) -> geo_kernel::kernel::tools::Tool {
    let mut wb = Workbench::default();
    for line in lines {
        wb.run_line(line).unwrap();
    }
    let texts = Texts {
        command: command.into(),
        name: command.into(),
        ..Texts::default()
    };
    wb.tool_draft()
        .unwrap()
        .create(
            &["A".to_owned(), "B".to_owned()],
            &["C".to_owned()],
            &texts,
            target.custom_tools(),
        )
        .unwrap()
}

#[test]
fn an_undo_after_chained_renames_keeps_each_call_on_its_tool() {
    let mut wb = Workbench::default();
    let mid = tool(&MIDDLE, "Mid", &wb);
    wb.add_custom_tool(mid).unwrap();
    let far = tool(
        &["A = (0, 0)", "B = (4, 2)", "C = Dilate(B, 2, A)"],
        "Far",
        &wb,
    );
    wb.add_custom_tool(far).unwrap();
    for line in [
        "A = (0, 0)",
        "B = (4, 2)",
        "P = Mid(A, B)",
        "Q = Far(A, B)",
        "k = 1",
    ] {
        wb.run_line(line).unwrap();
    }
    // Far takes a new name, then Mid takes Far's former one
    wb.edit_custom_tool("Far", |t| t.command = "Other".into())
        .unwrap();
    wb.edit_custom_tool("Mid", |t| t.command = "Far".into())
        .unwrap();
    let mut app = App::new(wb, None);
    assert!(app.undo());
    let c = app.wb.construction();
    assert!(c.id("k").is_none());
    let (p, q) = (c.id("P").unwrap(), c.id("Q").unwrap());
    assert_eq!(c.construction_source(p), Some("Far(A, B)"));
    assert_eq!(c.construction_source(q), Some("Other(A, B)"));
    assert_eq!(c.value(p), Value::Point { x: 2.0, y: 1.0 });
    assert_eq!(c.value(q), Value::Point { x: 8.0, y: 4.0 });
}

/// The look a tool gives its outputs is in no line of the journal.
#[test]
fn a_script_keeps_the_look_a_tool_gave() {
    use crate::properties::Field;
    let app = app(
        &[
            "A = (1, 1)",
            "B = (3, 2)",
            "C = Midpoint(A, B)",
            "SetColor(C, \"Red\")",
            "SetPointSize(C, 8)",
        ],
        &["A", "B"],
        &["C"],
        &["P = (0, 0)", "Q = (2, 0)", "M = Own(P, Q)"],
    );
    let script = app.wb.script_file().unwrap();
    assert!(script.changed.is_empty(), "{:?}", script.changed);
    let again = Workbench::from_script(&script.text).unwrap();
    let look = |wb: &Workbench| {
        let id = wb.construction().id("M").unwrap();
        [Field::Color, Field::PointSize, Field::Fixed].map(|field| wb.property_value(id, field))
    };
    assert_eq!(look(&app.wb)[..2], ["#FF0000", "8"]);
    assert_eq!(look(&again), look(&app.wb));
}
