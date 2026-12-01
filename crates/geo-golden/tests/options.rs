//! The default styles and the options of a document against what the
//! reference makes of the same files (`make_optionsnapshots.py`).

use geo_app_core::properties::Field;
use geo_app_core::workbench::Workbench;
use std::path::PathBuf;

fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/options")
}

fn names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory())
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            Some(name.strip_suffix(".ggb")?.to_owned())
        })
        .collect();
    names.sort();
    names
}

fn snapshot(name: &str) -> serde_json::Value {
    let path = directory().join(format!("{name}.ggb.snapshot"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The attribute `key` of the first `<tag ...>` of `xml`.
fn attribute<'a>(xml: &'a str, tag: &str, key: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{tag} "))?;
    let tag = &xml[start..start + xml[start..].find('>')?];
    let at = tag.find(&format!(" {key}=\""))? + key.len() + 3;
    Some(&tag[at..at + tag[at..].find('"')?])
}

#[test]
fn new_objects_take_the_styles_the_reference_gives_them() {
    let mut differences = Vec::new();
    let mut compared = 0;
    // the turn of the colours of functions belongs to the program: the
    // reference has it from the file before
    let mut wb = Workbench::default();
    // the headless reference has no algebra view, which automatic labels
    // follow
    wb.set_algebra_shown(false);
    for name in names() {
        let file = format!("{name}.ggb");
        wb.load_bytes(&std::fs::read(directory().join(&file)).unwrap(), &file)
            .unwrap();
        let lines = std::fs::read_to_string(directory().join(format!("{name}.txt"))).unwrap();
        for line in lines.lines() {
            wb.run_line(line)
                .unwrap_or_else(|e| panic!("{name}: {line}: {e}"));
        }
        for made in snapshot(&name)["made"].as_array().unwrap() {
            let label = made["label"].as_str().unwrap();
            let xml = made["xml"].as_str().unwrap();
            let Some(id) = wb.construction().id(label) else {
                differences.push(format!("{name}: {label} is missing"));
                continue;
            };
            let mut check = |field: Field, expected: Option<String>| {
                let Some(expected) = expected else { return };
                if !field.supports(wb.construction(), id) {
                    return;
                }
                compared += 1;
                let value = wb.property_value(id, field);
                if value != expected {
                    differences.push(format!(
                        "{name}: {label}: {field:?} is {value}, not {expected}"
                    ));
                }
            };
            let text = |tag, key| attribute(xml, tag, key).map(str::to_owned);
            let channel = |key| attribute(xml, "objColor", key)?.parse::<u8>().ok();
            let color = || {
                Some(format!(
                    "#{:02X}{:02X}{:02X}",
                    channel("r")?,
                    channel("g")?,
                    channel("b")?
                ))
            };
            check(Field::Color, color());
            check(Field::PointSize, text("pointSize", "val"));
            check(Field::Layer, text("layer", "val"));
            check(Field::ShowLabel, Some(made["labelVisible"].to_string()));
            check(Field::LabelMode, text("labelMode", "val"));
            let line = |key| attribute(xml, "lineStyle", key);
            check(Field::Thickness, line("thickness").map(str::to_owned));
            check(
                Field::LineOpacity,
                line("opacity").map(|opacity| {
                    (opacity.parse::<f64>().unwrap() * 100.0 / 255.0)
                        .round()
                        .to_string()
                }),
            );
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
    assert!(compared >= 1690, "{compared} values compared");
}

/// `App.getScriptingXML`: a document is written with the scripting flags it
/// was read with.
#[test]
fn the_scripting_flags_are_written_as_the_reference_writes_them() {
    let tag = |xml: &str| {
        let start = xml.find("<scripting ").expect("a scripting tag");
        xml[start..start + xml[start..].find("/>").unwrap()].to_owned()
    };
    let mut flagged = 0;
    for name in names() {
        let file = format!("{name}.ggb");
        let mut wb = Workbench::default();
        wb.load_bytes(&std::fs::read(directory().join(&file)).unwrap(), &file)
            .unwrap();
        let saved = geo_import::archive::extract_xml(&wb.export_ggb(None).unwrap())
            .unwrap()
            .into_owned();
        let expected = tag(snapshot(&name)["document"].as_str().unwrap());
        assert_eq!(tag(&saved), expected, "{name}");
        flagged += usize::from(expected.contains("\"true\""));
    }
    assert_eq!(flagged, 2);
}
