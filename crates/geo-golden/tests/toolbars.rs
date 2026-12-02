//! Toolbar definitions against the recordings of the reference
//! (`tools/ggb-harness/cases/toolbars`).

use geo_app_core::toolbar::definition::{self, Custom, FIRST_CUSTOM};
use geo_import::toolbar::Toolbars;
use serde_json::Value;

fn recorded() -> Value {
    serde_json::from_str(include_str!("fixtures/toolbars.json")).unwrap()
}

fn text(value: &Value) -> Option<&str> {
    value.as_str()
}

fn modes(value: &Value) -> Vec<i32> {
    let modes = value.as_array().unwrap().iter();
    modes.map(|mode| mode.as_i64().unwrap() as i32).collect()
}

#[test]
fn the_defaults_are_those_of_the_reference() {
    let defaults = &recorded()["defaults"];
    assert_eq!(defaults["general"], definition::GENERAL);
    assert_eq!(defaults["cas"], definition::CAS);
    for perspective in defaults["perspectives"].as_array().unwrap() {
        let items = perspective["items"].as_str().unwrap();
        assert!(items == definition::GENERAL || items.is_empty(), "{items}");
        let views = perspective["views"].as_object().unwrap();
        assert!(views.values().all(Value::is_null));
    }
}

#[test]
fn definitions_are_parsed_as_by_the_reference() {
    let recorded = recorded();
    let cases = recorded["definitions"].as_array().unwrap();
    assert!(cases.len() >= 125);
    for case in cases {
        let definition = case["text"].as_str().unwrap();
        let menus = case["menus"]
            .as_array()
            .map(|menus| menus.iter().map(modes).collect::<Vec<_>>());
        assert_eq!(definition::menus(definition), menus, "{definition:?}");
        let tools = modes(&case["tools"]);
        assert_eq!(definition::modes(definition), tools, "{definition:?}");
        assert_eq!(
            definition::is_default(definition),
            case["default"].as_bool().unwrap(),
            "{definition:?}"
        );
        let added = definition::add_mode(definition, FIRST_CUSTOM + 1);
        assert_eq!(case["added"], added, "{definition:?}");
    }
}

#[test]
fn custom_tools_join_a_definition_as_in_the_reference() {
    let recorded = recorded();
    let cases = recorded["refreshed"].as_array().unwrap();
    assert!(cases.len() >= 126);
    for case in cases {
        let customs: Vec<Custom> = case["tools"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(at, tool)| Custom {
                mode: FIRST_CUSTOM + at as i32,
                shown: tool["shown"].as_bool().unwrap(),
                view: tool["view"].as_i64().map(|view| view as i32),
            })
            .collect();
        let definition = case["text"].as_str().unwrap();
        let active = case["active"].as_i64().unwrap() as i32;
        let result = definition::refresh(definition, &customs, active);
        assert_eq!(case["result"], result, "{case}");
        assert_eq!(case["all"], definition::all_tools(&customs), "{case}");
    }
}

/// The definitions a recorded perspective has; `"null"` is written by the
/// reference and is none when it reads it.
fn kept(read: &Value) -> (Option<&str>, Vec<(i32, &str)>) {
    let some = |value| text(value).filter(|text| *text != "null");
    let views = read["views"].as_object().unwrap().iter();
    let mut views: Vec<_> = views
        .filter_map(|(id, value)| Some((id.parse().unwrap(), some(value)?)))
        .collect();
    views.sort_unstable();
    (some(&read["items"]), views)
}

fn ours(toolbars: &Toolbars) -> (Option<&str>, Vec<(i32, &str)>) {
    let mut panels: Vec<_> = toolbars.panels().collect();
    panels.sort_unstable();
    (toolbars.general(), panels)
}

fn archive(xml: &str) -> Vec<u8> {
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("geogebra.xml", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

#[test]
fn files_keep_their_definitions() {
    let recorded = recorded();
    let files = recorded["files"].as_array().unwrap();
    assert!(files.len() >= 57);
    for file in files {
        let id = file["id"].as_str().unwrap();
        let xml = file["xml"].as_str().unwrap();
        let bytes = archive(xml);
        let mut wb = geo_app_core::workbench::Workbench::default();
        wb.load_bytes(&bytes, "a.ggb").unwrap();
        let none = (None, Vec::new());
        let read = match &file["read"] {
            Value::Null => none.clone(),
            read => kept(read),
        };
        assert_eq!(ours(wb.toolbars()), read, "{id}");
        let saved = wb.export_ggb(None).unwrap();
        let mut again = geo_app_core::workbench::Workbench::default();
        again.load_bytes(&saved, "a.ggb").unwrap();
        let reloaded = match &file["reloaded"] {
            Value::Null => none,
            reloaded => kept(reloaded),
        };
        assert_eq!(ours(again.toolbars()), reloaded, "{id}");
    }
}
