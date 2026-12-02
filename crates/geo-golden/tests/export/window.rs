//! The bars of the window in files of the application, read by the
//! reference.

use super::Scratch;
use geo_app_core::window::{Bar, InputPlace};
use geo_app_core::workbench::Workbench;
use geo_golden::repo_root;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// What the reference reads of the files, see `LayoutSnapshot`.
fn read(files: &[(String, String)]) -> Vec<Value> {
    let scratch = Scratch::new("window");
    for (name, text) in files {
        fs::write(scratch.0.join(format!("{name}.xml")), text).unwrap();
    }
    let root = repo_root();
    let (script, path) = if std::env::var_os("GEOKERNEL_EXPORT_CONTAINER").is_some() {
        let inside = scratch.0.strip_prefix(&root).unwrap();
        ("linux-x86_64.sh", PathBuf::from("/geokernel").join(inside))
    } else {
        ("harness.sh", scratch.0.clone())
    };
    let result = Command::new(root.join("tools/ggb-harness").join(script))
        .arg("window")
        .arg(path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    files
        .iter()
        .map(|(name, _)| {
            let path = scratch.0.join(format!("{name}.xml.snapshot"));
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
        })
        .collect()
}

fn document(wb: &Workbench) -> String {
    let archive = wb.export_ggb(None).unwrap();
    super::options::entry(&archive, "geogebra.xml")
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_bars_the_application_sets() {
    let changes = [
        (Bar::Input, "false"),
        (Bar::InputPlace, "1"),
        (Bar::InputPlace, "2"),
        (Bar::Commands, "false"),
        (Bar::Toolbar, "false"),
        (Bar::ToolbarSide, "1"),
        (Bar::ToolbarSide, "2"),
        (Bar::ToolbarSide, "3"),
        (Bar::ToolbarHelp, "true"),
        // a new window has the sidebar, so hiding it is the change
        (Bar::Sidebar, "false"),
        (Bar::SidebarSide, "1"),
    ];
    let mut files = Vec::new();
    let mut expected = Vec::new();
    for arranged in [false, true] {
        for (bar, value) in changes {
            let mut wb = Workbench::default();
            if arranged {
                wb.set_perspective("AGD").unwrap();
            }
            wb.set_bar(bar, value).unwrap();
            expected.push(wb.bars());
            files.push((format!("{arranged}-{bar:?}-{value}"), document(&wb)));
        }
    }
    // nothing was said about the bars
    let mut wb = Workbench::default();
    wb.set_perspective("AGD").unwrap();
    expected.push(wb.bars());
    files.push(("untouched".into(), document(&wb)));
    for ((name, _), (read, bars)) in files.iter().zip(read(&files).iter().zip(expected)) {
        let place = match bars.input_place {
            InputPlace::Algebra => "algebraView",
            InputPlace::Top => "top",
            InputPlace::Bottom => "bottom",
        };
        let ours = json!({
            "toolbar": bars.toolbar,
            "toolbarPosition": bars.toolbar_position,
            "toolbarHelp": bars.toolbar_help,
            "toolbarItems": null,
            "input": bars.input,
            "inputCommands": bars.commands,
            "inputPosition": place,
            "dockBar": bars.sidebar,
            "dockBarEast": bars.sidebar_east,
        });
        assert_eq!(read["bars"], ours, "{name}");
        assert_eq!(read["reloaded"]["bars"], ours, "{name}");
    }
}
