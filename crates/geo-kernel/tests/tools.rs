//! Bounds and journal forms of custom tools. Their values are compared with
//! the reference by `geo-golden/tests/macros.rs`.

use geo_kernel::kernel::tools::{InputTest, Tool, ToolInput, ToolOutput};
use geo_kernel::script::exec;
use geo_kernel::{Construction, Value};
use std::sync::Arc;

fn tool(command: &str, inputs: &[(&str, InputTest)], body: &[&str], outputs: &[&str]) -> Tool {
    Tool {
        command: command.into(),
        name: command.into(),
        show_in_toolbar: true,
        copy_captions: true,
        inputs: inputs
            .iter()
            .map(|(label, test)| ToolInput {
                label: (*label).into(),
                test: *test,
                type_name: "Any".into(),
            })
            .collect(),
        outputs: outputs
            .iter()
            .map(|label| ToolOutput {
                label: (*label).into(),
                hidden: false,
                type_name: String::new(),
            })
            .collect(),
        body: body.iter().map(|line| (*line).into()).collect(),
        ..Tool::default()
    }
}

const POINTS: [(&str, InputTest); 2] = [("A", InputTest::Point), ("B", InputTest::Point)];

fn with(tools: Vec<Tool>) -> Construction {
    let mut c = Construction::new();
    for (uid, mut tool) in tools.into_iter().enumerate() {
        tool.uid = uid as u32;
        c.add_tool(Arc::new(tool)).unwrap();
    }
    exec(&mut c, "P = (0, 0)").unwrap();
    exec(&mut c, "Q = (4, 2)").unwrap();
    c
}

fn point(c: &Construction, label: &str) -> (f64, f64) {
    match c.value(c.id(label).unwrap()) {
        Value::Point { x, y } => (x, y),
        other => panic!("{label}: {other:?}"),
    }
}

#[test]
fn a_run_follows_its_inputs_and_leaves_no_names() {
    let mut c = with(vec![tool("Mid", &POINTS, &["M = Midpoint(A, B)"], &["M"])]);
    exec(&mut c, "N = Mid(P, Q)").unwrap();
    assert_eq!(point(&c, "N"), (2.0, 1.0));
    assert!(c.id("M").is_none() && c.id("A").is_none());
    let p = c.id("P").unwrap();
    c.move_point(p, 2.0, 2.0).unwrap();
    assert_eq!(point(&c, "N"), (3.0, 2.0));
    assert_eq!(c.construction_source(c.id("N").unwrap()), Some("Mid(P, Q)"));
}

#[test]
fn a_failing_run_changes_nothing() {
    let body = ["M = Midpoint(A, B)", "N = Midpoint(M, C)"];
    let mut c = with(vec![tool("Bad", &POINTS, &body, &["N"])]);
    let before = c.len();
    assert!(exec(&mut c, "N = Bad(P, Q)").is_err());
    assert!(exec(&mut c, "N = Bad(P)").is_err());
    assert!(exec(&mut c, "N = Bad(P, 3)").is_err());
    assert_eq!(c.len(), before);
    assert!(c.id("N").is_none());
}

#[test]
fn a_tool_neither_reads_nor_changes_other_objects() {
    let mut c = with(vec![
        tool("Reads", &POINTS, &["M = Midpoint(A, Q)"], &["M"]),
        tool(
            "Moves",
            &POINTS,
            &["A = (9, 9)", "M = Midpoint(A, B)"],
            &["M"],
        ),
        tool("Takes", &POINTS, &["P = Midpoint(A, B)"], &["P"]),
    ]);
    assert!(exec(&mut c, "R = Reads(P, Q)").is_err());
    assert!(exec(&mut c, "R = Moves(P, Q)").is_err());
    // a name the document has is free inside
    exec(&mut c, "R = Takes(P, Q)").unwrap();
    assert_eq!(point(&c, "P"), (0.0, 0.0));
    assert_eq!(point(&c, "R"), (2.0, 1.0));
}

#[test]
fn a_tool_does_not_run_itself() {
    let mut this = tool("Loop", &POINTS, &["M = Loop(A, B)"], &["M"]);
    this.uses = vec![("loop".into(), 0)];
    let mut c = Construction::new();
    assert!(c.add_tool(Arc::new(this.clone())).is_err());
    // without a tool to run the name is a command like any other
    this.uses.clear();
    let mut c = with(vec![this]);
    assert!(exec(&mut c, "M = Loop(P, Q)").is_err());
}

#[test]
fn doubling_tools_stop_at_the_budget() {
    let mut tools = vec![tool("T0", &POINTS, &["M = Midpoint(A, B)"], &["M"])];
    for n in 1..60u32 {
        let body = [
            format!("C = T{}(A, B)", n - 1),
            format!("M = T{}(C, B)", n - 1),
        ];
        let lines: Vec<&str> = body.iter().map(String::as_str).collect();
        let mut next = tool(&format!("T{n}"), &POINTS, &lines, &["M"]);
        next.uses = vec![(format!("t{}", n - 1), n - 1)];
        tools.push(next);
    }
    let mut c = with(tools);
    exec(&mut c, "M = T8(P, Q)").unwrap();
    let before = c.len();
    // too deep, and as many lines as powers of two
    assert!(exec(&mut c, "N = T59(P, Q)").is_err());
    assert!(exec(&mut c, "N = T15(P, Q)").is_ok() || c.len() == before);
    for n in 0..8 {
        let _ = exec(&mut c, &format!("X{n} = T12(P, Q)"));
    }
    assert!(c.len() < 100_000, "{}", c.len());
}

#[test]
fn inlined_runs_are_bounded() {
    let number = [("a", InputTest::Number)];
    let mut tools = vec![tool("H0", &number, &["b = a + a"], &["b"])];
    for n in 1..14u32 {
        let body = format!("b = H{}(a) + H{}(a)", n - 1, n - 1);
        let mut next = tool(&format!("H{n}"), &number, &[&body], &["b"]);
        next.uses = vec![(format!("h{}", n - 1), n - 1)];
        tools.push(next);
    }
    let mut c = with(tools);
    exec(&mut c, "l = Sequence(H0(k), k, 1, 3)").unwrap();
    assert!(exec(&mut c, "m = Sequence(H13(k), k, 1, 3)").is_err());
}

#[test]
fn a_saved_tool_reads_back() {
    let mut t = tool("Mid", &POINTS, &["M = Midpoint(A, B)"], &["M"]);
    t.help = "a \"text\", with (brackets)\nand lines".into();
    t.xml = "<construction>ą</construction>".into();
    t.icon = "icon.png".into();
    t.icon_data = Arc::from([0u8, 1, 254, 255]);
    t.view = Some(-1);
    t.uid = 3;
    t.uses = vec![("other".into(), 1)];
    let line = t.to_string();
    assert_eq!(Tool::parse(&line).unwrap().unwrap(), t);
    for end in 1..line.len() {
        if let Some(Ok(read)) = Tool::parse(&line[..end]) {
            panic!("{read:?}");
        }
    }
    let mut c =
        geo_kernel::script::load(&format!("{line}\nP = (0, 0)\nM = Mid(P, (2, 2))")).unwrap();
    assert_eq!(point(&c, "M"), (1.0, 1.0));
    assert!(c.add_tool(Arc::new(t)).is_err(), "the name is taken");
}
