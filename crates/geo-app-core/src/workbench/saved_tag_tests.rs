//! The style tags of a saved file against the ones GeoGebra wrote.

use super::template_tests::{recorded, typed_in};
use super::*;
use crate::defaults;
use crate::properties::Field;
use std::collections::BTreeMap;
use std::io::Read;

/// The tags of an element by name. Opacities of 32 bits count as rounded.
pub(super) type Tags = BTreeMap<String, Vec<BTreeMap<String, String>>>;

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

pub(super) fn recorded_file(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let read = |kind| std::fs::read(format!("{dir}/{name}.{kind}"));
    document(read("xml").or_else(|_| read("ggb")).unwrap())
}

pub(super) fn saved(wb: &Workbench) -> String {
    document(wb.export_ggb(None).unwrap())
}

pub(super) fn tags(xml: &str, label: &str) -> Tags {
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

pub(super) fn labels(xml: &str) -> Vec<&str> {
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
pub(super) fn differ(here: &str, recording: &str, label: &str, names: &[&str]) -> Vec<String> {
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
    use Field::*;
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

/// Under the default styles of the program new objects take nothing.
#[test]
fn new_objects_of_the_program_have_the_same_journal() {
    let mut wb = Workbench::default();
    for line in typed_in("saved-new-look-002", "script") {
        wb.run_line(&line).unwrap();
    }
    // `b1` and `c1` replace sides of the polygon: the last line has them where
    // the recorded file has them.
    let journal = include_str!("../../tests/fixtures/new_objects.journal");
    // by lines: a checkout on Windows ends them with "\r\n"
    assert!(wb.snapshot_text().lines().eq(journal.lines()));
}

/// The default styles of case 001 of `new-look`.
pub(super) fn changed_defaults() -> Workbench {
    let mut wb = Workbench::default();
    let mut styles = (*recorded("saved-template-001").defaults).clone();
    for (kind, hidden, opacity) in [
        (defaults::LINE, "2", None),
        (defaults::SEGMENT, "2", Some("77")),
        (defaults::CONIC, "0", None),
        (defaults::SECTOR, "2", Some("133")),
        (defaults::POLYGON, "0", Some("133")),
        (defaults::LIST, "2", None),
        (defaults::NUMBER, "2", Some("133")),
    ] {
        assert!(styles.set(kind, "lineStyle", "typeHidden", hidden.into()));
        if let Some(opacity) = opacity {
            assert!(styles.set(kind, "lineStyle", "opacity", opacity.into()));
        }
    }
    wb.defaults = Arc::new(styles);
    wb
}

/// `ConstructionDefaults.setDefaultVisualStyles`: a new object has the whole
/// default style of its kind.
#[test]
fn new_objects_take_changed_default_styles() {
    let mut wb = changed_defaults();
    for line in typed_in("saved-new-look-001", "steps") {
        wb.run_line(&line).unwrap();
    }
    let recording = recorded_file("saved-new-look-001");
    let here = saved(&wb);
    let mut program = Workbench::default();
    for line in typed_in("saved-new-look-002", "script") {
        program.run_line(&line).unwrap();
    }
    let [factory, usual] = [saved(&program), recorded_file("saved-new-look-002")];
    let names = [
        "objColor",
        "bgColor",
        "layer",
        "labelMode",
        "tooltipMode",
        "trace",
        "decoration",
        "labelOffset",
        "lineStyle",
        "arcSize",
        "emphasizeRightAngle",
        "outlyingIntersections",
        "headStyle",
        "fixed",
        "selectionAllowed",
        "auxiliary",
        "checkbox",
        "pointSize",
        "pointStyle",
        "coordStyle",
        "angleStyle",
        "animation",
    ];
    let labels = labels(&recording);
    let left: Vec<_> = labels
        .iter()
        // GeoGebra took the next colour in turn from another document
        .filter(|&&label| !["T", "f1"].contains(&label))
        .flat_map(|label| {
            let usual = differ(&factory, &usual, label, &names);
            let mut left = differ(&here, &recording, label, &names);
            // what differs in the same way without changed defaults; a typed
            // Boolean value is no fixed check box there either
            // and a number typed as such is an expression only in GeoGebra
            let other = ["b1 checkbox", "n1 animation"];
            left.retain(|line| {
                !usual.contains(line) && !other.iter().any(|of| line.starts_with(of))
            });
            left
        })
        .collect();
    assert_eq!(left, NONE);
}

/// The entries of a new object go and come with it, and stay in the file.
#[test]
fn the_style_of_new_objects_is_undone_and_saved_with_them() {
    let mut wb = changed_defaults();
    let look = |wb: &Workbench| {
        let own = |label: &str| {
            let id = wb.construction.id(label).unwrap();
            wb.construction.appearance(id).clone()
        };
        (own("k"), own("n"))
    };
    let empty = wb.snapshot_text();
    wb.run_line("k: x^2 + y^2 = 9").unwrap();
    let conic = wb.snapshot_text();
    wb.run_line("n = 4").unwrap();
    let both = (wb.snapshot_text(), look(&wb));
    assert_eq!(both.1 .0.hidden_line_type, Some(0));
    assert!(both.1 .1.template_color.is_some());
    assert!(wb.undo());
    assert_eq!(wb.snapshot_text(), conic);
    assert!(wb.undo());
    assert_eq!(wb.snapshot_text(), empty);
    assert!(wb.redo() && wb.redo());
    assert_eq!((wb.snapshot_text(), look(&wb)), both);

    let first = saved(&wb);
    let mut opened = Workbench::default();
    let bytes = wb.export_ggb(None).unwrap();
    opened.load_bytes(&bytes, "new.ggb").unwrap();
    let again = saved(&opened);
    let names = ["objColor", "lineStyle", "labelMode", "layer", "auxiliary"];
    for label in ["k", "n"] {
        assert_eq!(differ(&again, &first, label, &names), NONE);
    }
}

/// The views of an object (`ev`).
pub(super) fn views(xml: &str, label: &str) -> Option<String> {
    let tags = tags(xml, label);
    tags.get("show")?[0].get("ev").cloned()
}

/// `GeoElement.getStyleXML` and `XMLBuilder.getXMLVisualTags`: a new object
/// is saved with the ends of its line, its animation and whether the 3D view
/// shows it, also when they are the usual ones.
/// `keepTypeOnTransform` is left out: with it the reference wants the ends of a
/// moved segment as outputs of the command, which a file from here does not name.
#[test]
fn new_objects_are_saved_with_the_tags_as_recorded() {
    let names = [
        "eqnStyle",
        "outlyingIntersections",
        "startStyle",
        "endStyle",
        "animation",
        "auxiliary",
        "layer",
        "labelMode",
        "arcSize",
    ];
    let mut left = Vec::new();
    for case in [
        "class-defaults-003",
        "elements-001",
        "implicit-001",
        "new-look-002",
        "slope-arrows-001",
        "strokes-001",
    ] {
        let case = format!("saved-{case}");
        let mut wb = Workbench::default();
        for line in typed_in(&case, "script") {
            wb.run_line(&line).unwrap();
        }
        let [here, recording] = [saved(&wb), recorded_file(&case)];
        for label in labels(&recording) {
            // a number typed as such is an expression only there, and the
            // step of a slider without one is written here
            if ["a", "n1", "a1"].contains(&label) {
                continue;
            }
            assert_eq!(views(&here, label), views(&recording, label), "{label}");
            let mut lines = differ(&here, &recording, label, &names);
            // of a line and of an arc left out: a form in the file stays with
            // the label when the object is defined as one of another kind
            if ["l1", "d1", "e1"].contains(&label) {
                lines.retain(|line| !line.contains(" eqnStyle None"));
            }
            left.extend(lines.iter().map(|line| format!("{case} {line}")));
        }
        let mut opened = Workbench::default();
        opened
            .load_bytes(&wb.export_ggb(None).unwrap(), "new.ggb")
            .unwrap();
        let again = saved(&opened);
        for label in labels(&recording) {
            let lines = differ(&again, &here, label, &names);
            left.extend(lines.iter().map(|line| format!("{case} opened {line}")));
        }
    }
    assert_eq!(left, NONE);
}
