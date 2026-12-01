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
