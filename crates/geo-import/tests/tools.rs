//! Custom tools of hostile and of damaged files.

use geo_import::tools::{is_command, read, renamed_in};
use geo_kernel::kernel::tools::Tools;

fn midpoint(command: &str, inner: &str) -> String {
    let point = |label: &str, x: f64| {
        format!("<element type=\"point\" label=\"{label}\"><coords x=\"{x}\" y=\"0\" z=\"1\"/></element>")
    };
    format!(
        "<macro cmdName=\"{command}\" toolName=\"\" toolHelp=\"\" iconFile=\"\" \
         showInToolBar=\"true\" copyCaptions=\"true\"><macroInput a0=\"A\" a1=\"B\"/>\
         <macroOutput a0=\"C\"/><construction>{}{}<command name=\"{inner}\">\
         <input a0=\"A\" a1=\"B\"/><output a0=\"C\"/></command>{}</construction></macro>",
        point("A", 0.0),
        point("B", 2.0),
        point("C", 1.0),
    )
}

fn file(tools: &[String]) -> Vec<u8> {
    format!("<geogebra format=\"5.0\">{}</geogebra>", tools.concat()).into_bytes()
}

fn commands(tools: &[std::sync::Arc<geo_kernel::kernel::tools::Tool>]) -> Vec<&str> {
    tools.iter().map(|tool| tool.command.as_str()).collect()
}

#[test]
fn a_tool_reads_and_is_written_as_it_was() {
    let text = file(&[midpoint("Mid", "Midpoint"), midpoint("Twice", "Mid")]);
    let library = read(&text, &Tools::default()).unwrap();
    assert!(library.notes.is_empty(), "{:?}", library.notes);
    assert_eq!(commands(&library.tools), ["Mid", "Twice"]);
    assert_eq!(library.tools[1].uses, [("mid".to_string(), 0)]);
    let saved = geo_import::export::tools::ggt(&library.tools).unwrap();
    let again = read(&saved, &Tools::default()).unwrap();
    assert_eq!(again, library);
    // read into a document that has them they take other names
    let more = read(&saved, &Tools::new(library.tools)).unwrap();
    assert_eq!(more.tools.len(), 2);
    assert!(more
        .tools
        .iter()
        .all(|t| !["Mid", "Twice"].contains(&t.command.as_str())));
}

#[test]
fn a_tool_that_runs_itself_is_left_out() {
    for tools in [
        vec![midpoint("Loop", "Loop")],
        vec![midpoint("One", "Two"), midpoint("Two", "One")],
    ] {
        let library = read(&file(&tools), &Tools::default()).unwrap();
        assert_eq!(library.tools.len(), 0, "{:?}", library.notes);
        assert_eq!(library.notes.len(), tools.len());
    }
}

#[test]
fn damaged_tools_are_notes_or_errors() {
    let good = midpoint("Mid", "Midpoint");
    for (bad, with) in [
        ("cmdName=\"Mid\"", "cmdName=\"\""),
        ("cmdName=\"Mid\"", "cmdName=\"a b\""),
        ("macroInput a0=\"A\"", "macroInput a0=\"Z\""),
        ("macroInput a0=\"A\"", "macroInput a0=\"B\""),
        ("macroOutput a0=\"C\"", "macroOutput a0=\"A\""),
        ("macroOutput a0=\"C\"", "macroOutput a0=\"Z\""),
        (
            "type=\"point\" label=\"A\"",
            "type=\"polyhedron\" label=\"A\"",
        ),
    ] {
        assert!(good.contains(bad));
        let text = file(&[good.replacen(bad, with, 1), midpoint("Fine", "Midpoint")]);
        let library = read(&text, &Tools::default()).unwrap();
        assert_eq!(commands(&library.tools), ["Fine"], "{with}");
        assert_eq!(library.notes.len(), 1, "{with}");
    }
    let text = file(&[good]);
    for end in (0..text.len()).step_by(7) {
        // no panic, whatever comes out
        let _ = read(&text[..end], &Tools::default());
    }
    assert!(read(b"PK\x03\x04", &Tools::default()).is_err());
}

#[test]
fn a_document_keeps_its_tools() {
    let text = file(&[midpoint("Mid", "Midpoint")]);
    let library = read(&text, &Tools::default()).unwrap();
    let mut c = geo_kernel::Construction::new();
    c.set_tools(Tools::new(library.tools.clone()));
    for line in ["P = (0, 0)", "Q = (4, 2)", "M = Mid(P, Q)"] {
        geo_kernel::script::exec(&mut c, line).unwrap();
    }
    let lines = ["P = (0, 0)", "Q = (4, 2)", "M = Mid(P, Q)"];
    let labels: Vec<[String; 1]> = lines.iter().map(|l| [l[..1].to_owned()]).collect();
    let definitions = lines
        .iter()
        .zip(&labels)
        .map(|(line, outputs)| geo_import::export::Definition { line, outputs });
    let bytes = geo_import::export::ggb(&c, definitions, &Default::default()).unwrap();
    let imported = geo_import::import(&bytes).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert_eq!(commands(&imported.tools), ["Mid"]);
    let again = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    assert_eq!(
        again.value(again.id("M").unwrap()),
        c.value(c.id("M").unwrap())
    );
}

#[test]
fn a_rename_follows_the_calls_only() {
    let xml = "<command name=\"Mid\"/><e exp=\"x(Mid(A, B)) + Mid[A, B] + Middle(A) + aMid(B)\" l=\"Mid\"/>";
    assert_eq!(
        renamed_in(xml, "Mid", "M2"),
        "<command name=\"M2\"/><e exp=\"x(M2(A, B)) + M2[A, B] + Middle(A) + aMid(B)\" l=\"Mid\"/>"
    );
    assert!(is_command("Mid_1") && !is_command("1Mid") && !is_command("Mid B"));
}
