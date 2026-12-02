//! The definitions of toolbars the reference finds in what we save.

use super::{archive, Scratch};
use geo_app_core::dock;
use geo_app_core::workbench::Workbench;
use geo_golden::repo_root;
use geo_import::toolbar::Toolbars;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

/// What the reference has of files: the definition of the window and those
/// of the panels.
fn reference(files: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Value> {
    let root = repo_root();
    let scratch = Scratch::new("toolbars");
    for (name, bytes) in files {
        fs::write(scratch.0.join(format!("{name}.ggb")), bytes).unwrap();
    }
    let (script, path) = match std::env::var_os("GEOKERNEL_EXPORT_CONTAINER") {
        Some(_) => {
            let path = scratch.0.strip_prefix(&root).unwrap();
            (
                "linux-x86_64.sh",
                std::path::PathBuf::from("/geokernel").join(path),
            )
        }
        None => ("harness.sh", scratch.0.clone()),
    };
    let result = Command::new(root.join("tools/ggb-harness").join(script))
        .args(["toolbars", "--open"])
        .arg(path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    files
        .keys()
        .map(|name| {
            let path = scratch.0.join(format!("{name}.ggb.toolbars"));
            let read = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            (name.clone(), read)
        })
        .collect()
}

fn definitions(read: &Value) -> (Value, BTreeMap<String, Value>) {
    let null = |value: &Value| value.is_null() || value == "null";
    let items = &read["items"];
    let views = read["views"].as_object().into_iter().flatten();
    (
        if null(items) {
            Value::Null
        } else {
            items.clone()
        },
        views
            .filter(|(_, definition)| !null(definition))
            .map(|(id, definition)| (id.clone(), definition.clone()))
            .collect(),
    )
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn saved_definitions_are_those_the_reference_reads() {
    let recorded: Value = serde_json::from_str(include_str!("../fixtures/toolbars.json")).unwrap();
    let mut files = BTreeMap::new();
    let mut expected = BTreeMap::new();
    for file in recorded["files"].as_array().unwrap() {
        let id = file["id"].as_str().unwrap();
        let bytes = archive(file["xml"].as_str().unwrap().as_bytes(), None);
        let mut wb = Workbench::default();
        wb.load_bytes(&bytes, id).unwrap();
        files.insert(id.to_owned(), wb.export_ggb(None).unwrap());
        expected.insert(id.to_owned(), definitions(&file["reloaded"]));
    }
    // documents without panels of their own
    let mut own = |name: &str, general: Option<&str>, panels: &[(i32, &str)]| {
        let mut wb = Workbench::from_script("A = (1, 1)").unwrap();
        let mut toolbars = Toolbars::default();
        toolbars.set_general(general);
        for (id, definition) in panels {
            toolbars.set_panel(*id, Some(definition));
        }
        wb.set_toolbars(toolbars);
        files.insert(name.to_owned(), wb.export_ggb(None).unwrap());
        let panels = panels
            .iter()
            .map(|(id, definition)| (id.to_string(), Value::from(*definition)));
        expected.insert(name.to_owned(), (general.into(), panels.collect()));
    };
    own("own-none", None, &[]);
    own("own-general", Some("0 | 1 , 9999 | 100001"), &[]);
    own(
        "own-panels",
        None,
        &[(dock::SPREADSHEET, "0 || 2001"), (dock::CAS, "1001")],
    );
    own("own-other-panel", Some("<\"&'>"), &[(70, "0 || 2020")]);
    let read = reference(&files);
    for (name, read) in read {
        assert_eq!(definitions(&read), expected[&name], "{name}");
    }
}
