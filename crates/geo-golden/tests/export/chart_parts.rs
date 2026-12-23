//! The styles of single bars and slices after a snapshot, read by the
//! reference: the files of the saved topic `chart-parts`.

use super::{archive, oracle_command, review_workbench, saved_review_file, Scratch};
use geo_app_core::workbench::Workbench;
use serde_json::Value;
use std::fs;

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_part_styles_a_snapshot_kept() {
    let scratch = Scratch::new("chart-parts");
    let cases: Vec<String> = (1..=12)
        .map(|case| format!("saved-chart-parts-{case:03}"))
        .collect();
    for case in &cases {
        let extension = match case.as_str() {
            "saved-chart-parts-002" | "saved-chart-parts-007" => "ggb",
            _ => "xml",
        };
        let source = saved_review_file(&format!("{case}.{extension}"));
        let wb = review_workbench(&source);
        let mut back = Workbench::default();
        assert!(back.restore_text(&wb.snapshot_text()).unwrap().is_empty());
        let source = if geo_import::archive::is_zip(&source) {
            source
        } else {
            archive(&source, None)
        };
        let export = back.export_ggb(None).unwrap();
        for (name, bytes) in [("source", source), ("export", export)] {
            fs::write(scratch.0.join(format!("{case}-{name}.ggb")), bytes).unwrap();
        }
    }
    let result = oracle_command(&["--element-tags"], &scratch.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut styled = 0;
    for case in &cases {
        // The archive names its pictures anew: the hashes compare them.
        let read = |name: &str| {
            let file = scratch.0.join(format!("{case}-{name}.ggb.snapshot"));
            let snapshot: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
            let elements = snapshot["reloadedTags"].as_object().unwrap().clone();
            let tags: Vec<_> = elements
                .into_iter()
                .map(|(label, mut tags)| {
                    let mut tags = tags["tags/tag"].take();
                    for tag in tags.as_array_mut().into_iter().flatten() {
                        if tag["key"] == "barImage" {
                            tag["value"] = Value::Null;
                        }
                    }
                    (label, tags)
                })
                .collect();
            (tags, snapshot["chartRasterHashes"].clone())
        };
        let (source, export) = (read("source"), read("export"));
        assert_eq!(source, export, "{case}");
        styled += source.0.iter().filter(|(_, tags)| tags.is_array()).count();
    }
    assert!(styled >= 24, "{styled}");
}
