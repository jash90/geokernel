//! The style tags of a saved file against the ones GeoGebra wrote.

use super::template_tests::recorded;
use super::*;
use std::collections::BTreeMap;
use std::io::Read;

/// The tags of an element by name. Opacities of 32 bits count as rounded.
type Tags = BTreeMap<String, Vec<BTreeMap<String, String>>>;

fn document(bytes: Vec<u8>) -> String {
    if !bytes.starts_with(b"PK") {
        return String::from_utf8(bytes).unwrap();
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    let mut file = zip.by_name("geogebra.xml").unwrap();
    file.read_to_string(&mut xml).unwrap();
    xml
}

fn recorded_file(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let read = |kind| std::fs::read(format!("{dir}/{name}.{kind}"));
    document(read("xml").or_else(|_| read("ggb")).unwrap())
}

fn saved(wb: &Workbench) -> String {
    document(wb.export_ggb(None).unwrap())
}

fn tags(xml: &str, label: &str) -> Tags {
    let mut tags = Tags::new();
    let start = xml
        .match_indices("<element ")
        .find(|(at, _)| {
            let head = xml[*at..].split('>').next().unwrap();
            head.contains(&format!(" label=\"{label}\""))
        })
        .unwrap_or_else(|| panic!("{label}"));
    let element = xml[start.0..].split("</element>").next().unwrap();
    for tag in element.split('<').skip(2).filter(|t| !t.starts_with('/')) {
        let (name, rest) = tag.split_once(' ').unwrap_or((tag.trim(), ""));
        let mut words = rest.split('"');
        let mut attributes = BTreeMap::new();
        while let (Some(key), Some(value)) = (words.next(), words.next()) {
            let value = value
                .parse::<f32>()
                .map_or(value.to_owned(), |v| v.to_string());
            attributes.insert(key.trim_matches([' ', '=']).to_owned(), value);
        }
        // GeoGebra leaves full opacity out
        if name == "lineStyle" && attributes.get("opacity").is_some_and(|v| v == "255") {
            attributes.remove("opacity");
        }
        tags.entry(name.to_owned()).or_default().push(attributes);
    }
    tags
}

fn labels(xml: &str) -> Vec<&str> {
    let heads = xml.split("<element ").skip(1);
    let label = |head: &'_ str| {
        head.split("label=\"")
            .nth(1)?
            .split('"')
            .next()
            .map(str::len)
    };
    heads
        .filter_map(|head| {
            let from = head.find("label=\"")? + 7;
            Some(&head[from..from + label(head)?])
        })
        .collect()
}

/// The tags of these names that differ between a saved file and a recording.
fn differ(here: &str, recording: &str, label: &str, names: &[&str]) -> Vec<String> {
    let [own, there] = [here, recording].map(|xml| tags(xml, label));
    let differing = names.iter().filter(|&&n| own.get(n) != there.get(n));
    differing
        .map(|&n| format!("{label} {n} {:?} recorded {:?}", own.get(n), there.get(n)))
        .collect()
}

const NONE: Vec<String> = Vec::new();

fn after_template(before: &str) -> Workbench {
    let mut wb = recorded(before);
    wb.apply_template(&recorded("saved-template-001"), &[]);
    wb
}

/// `GeoNumeric.getStyleXML`, `GeoAngle.getStyleXML` and `XMLBuilder`: a number
/// or an angle that is not drawn is saved without its look.
#[test]
fn an_undrawn_number_is_saved_without_the_look_of_a_template() {
    for (before, name, undrawn) in [
        ("saved-styles-003", "saved-template-004", "r g b n speed t"),
        ("saved-styles-005", "saved-template-006", "r g b nums pts"),
        ("saved-template-019", "saved-template-016", "n1 m1 D1"),
        ("saved-template-017", "saved-template-018", "r"),
    ] {
        let here = saved(&after_template(before));
        let recording = recorded_file(name);
        for label in undrawn.split(' ') {
            let mut names = vec!["objColor", "layer", "labelMode", "lineStyle", "arcSize"];
            if label != "pts" {
                names.push("tooltipMode");
            }
            let left = differ(&here, &recording, label, &names);
            let left: Vec<_> = left
                .into_iter()
                // written with its default value here
                .filter(|line| !line.contains(r#"tooltipMode Some([{"val": "0"}]) recorded None"#))
                // no window and no drawing knows that a list of points has it
                .map(|line| line.replace(r#", "inverseFill": "true""#, ""))
                .filter(|line| {
                    let (own, there) = line.split_once(" recorded ").unwrap();
                    !own.ends_with(there)
                })
                .collect();
            assert_eq!(left, NONE, "{name}");
        }
    }
}

/// `GeoElement.setBasicVisualStyle`: the line of the default style as a whole,
/// with the type of its hidden parts.
#[test]
fn a_template_gives_the_line_style_as_recorded() {
    let pairs = (1..=13).map(|n| (format!("saved-styles-{n:03}"), n + 1));
    let own = [(17, 18), (19, 16)].map(|(a, b)| (format!("saved-template-{a:03}"), b));
    let mut left = Vec::new();
    for (before, n) in pairs.chain(own) {
        let wb = after_template(&before);
        let here = saved(&wb);
        let recording = recorded_file(&format!("saved-template-{n:03}"));
        for label in labels(&recording) {
            // typed after the template, or drawn here only
            if wb.construction.id(label).is_none() || ["m", "u1"].contains(&label) && n > 15 {
                continue;
            }
            let lines = differ(&here, &recording, label, &["lineStyle"]);
            left.extend(lines.iter().map(|line| format!("{n} {line}")));
        }
    }
    assert_eq!(left, NONE);
}

/// Read in the source: the number has the whole style of the default number,
/// which shows once it is a slider.
#[test]
fn an_undrawn_number_has_the_look_of_a_template() {
    use crate::properties::Field::*;
    let mut wb = after_template("saved-styles-003");
    let value = |wb: &Workbench, field| {
        let id = wb.construction.id("n").unwrap();
        wb.property_value(id, field)
    };
    let look = [
        (Color, "#0A6E3C"),
        (FillOpacity, "10"),
        (Thickness, "6"),
        (LineOpacity, "80"),
        (Tooltip, "0"),
    ];
    for (field, expected) in look {
        assert_eq!(value(&wb, field), expected, "{field:?}");
    }
    assert!(wb.undo());
    assert_eq!(value(&wb, Color), "#A8C48A");
    assert!(wb.redo());
    for (field, expected) in look {
        assert_eq!(value(&wb, field), expected, "{field:?}");
    }
}
