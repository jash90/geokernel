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

/// `GeoBoolean.getStyleXML` writes `<checkbox fixed="true"/>` for a locked
/// box only and a new `GeoBoolean` is locked: the box that the menu freed
/// stays free in the session, has no tag in the file and opens locked.
#[test]
fn a_check_box_freed_in_the_menu_is_saved_without_its_tag_and_opens_locked() {
    let script = "p = true\nq = false\n\
                  $checkboxStyle(_70, 5, 5, true)\n$checkboxStyle(_71, 5, 35, true)";
    let mut wb = Workbench::from_script(script).unwrap();
    let id = |wb: &Workbench, label: &str| wb.construction.id(label).unwrap();
    let locked = |wb: &Workbench, label: &str| wb.construction.checkbox_style(id(wb, label)).fixed;
    wb.lock(&[id(&wb, "p")]).unwrap();
    // `q` is freed and locked again: the file names it
    wb.lock(&[id(&wb, "q")]).unwrap();
    wb.lock(&[id(&wb, "q")]).unwrap();
    wb.run_line("A = (1, 2)").unwrap();
    assert!(!locked(&wb, "p"));
    assert!(locked(&wb, "q"));

    let file = wb.export_ggb(None).unwrap();
    let xml = document(file.clone());
    assert_eq!(tags(&xml, "p").get("checkbox"), None);
    assert_eq!(tags(&xml, "q")["checkbox"][0]["fixed"], "true");
    // saving is no change of the session
    assert!(!locked(&wb, "p"));

    let mut opened = Workbench::default();
    opened.load_bytes(&file, "boxes.ggb").unwrap();
    assert!(locked(&opened, "p"));
    assert!(locked(&opened, "q"));
    let value = |wb: &Workbench, label: &str| wb.construction.value(id(wb, label));
    assert_eq!(value(&opened, "p"), Value::Bool(true));
    assert_eq!(value(&opened, "q"), Value::Bool(false));
    let before = opened.construction.checkbox_position(id(&opened, "p"));
    opened.move_checkbox(id(&opened, "p"), [200, 160]);
    assert_eq!(
        opened.construction.checkbox_position(id(&opened, "p")),
        before
    );
}

/// An element without the tag is a locked box, as a new `GeoBoolean` is. A
/// tag that says `false` is read as it is written and frees the box.
#[test]
fn a_file_frees_a_check_box_only_with_a_tag_that_says_so() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="boolean" label="p"><value val="true"/><checkbox fixed="false"/></element>
        <element type="boolean" label="q"><value val="false"/><checkbox fixed="true"/></element>
        <element type="boolean" label="s"><value val="true"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "boxes.xml").unwrap();
    let locked = |label: &str| {
        let c = &wb.construction;
        c.checkbox_style(c.id(label).unwrap()).fixed
    };
    assert!(!locked("p"));
    assert!(locked("q"));
    assert!(locked("s"));
    let written = document(wb.export_ggb(None).unwrap());
    assert_eq!(tags(&written, "s")["checkbox"][0]["fixed"], "true");
}

/// The constructor and ConsElementXMLHandler keep the lock on the object
/// separate from the lock on its position, even on a dependent boolean.
#[test]
fn the_check_box_position_does_not_read_the_general_lock() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="boolean" label="p"><value val="true"/><fixed val="true"/><checkbox fixed="false"/></element>
        <element type="numeric" label="a"><value val="2"/></element>
        <expression label="r" exp="a &gt; 3"/>
        <element type="boolean" label="r"><value val="false"/><checkbox fixed="false"/></element>
    </construction></geogebra>"#;
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "boxes.xml").unwrap();
    let position_locked = |w: &Workbench, name: &str| {
        let c = w.construction();
        c.checkbox_style(c.id(name).unwrap()).fixed
    };
    let c = w.construction();
    assert!(!c.def(c.id("r").unwrap()).is_free());
    let saved = w.export_ggb(None).unwrap();
    let output = document(saved.clone());
    let mut next = Workbench::default();
    next.load_bytes(&saved, "saved.ggb").unwrap();
    let again = document(next.export_ggb(None).unwrap());
    for name in ["p", "r"] {
        assert!(!position_locked(&w, name), "{name}");
        assert_eq!(tags(&output, name).get("checkbox"), None);
        assert!(position_locked(&next, name), "{name}");
        assert_eq!(tags(&again, name)["checkbox"][0]["fixed"], "true");
    }
}

/// `ConsElementXMLHandler` gives the `fixed` attribute of a `<checkbox>` tag
/// to its Boolean parser, which is true for the text `true` alone: a tag
/// without the attribute or with another text frees the place as `false`
/// does, also next to a general `<fixed val="true"/>` and on a Boolean value
/// with a definition. Only an element without the tag stays locked.
/// `GeoBoolean.getStyleXML` writes no tag for a free box, so each of them
/// is saved without it and opens locked (GeoGebra 112919f).
#[test]
fn a_check_box_tag_that_does_not_say_true_frees_the_position() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="boolean" label="p"><value val="true"/><checkbox/></element>
        <element type="boolean" label="q"><value val="false"/><checkbox fixed="other"/></element>
        <element type="boolean" label="s"><value val="true"/><checkbox fixed="false"/></element>
        <element type="boolean" label="u"><value val="true"/><fixed val="true"/><checkbox/></element>
        <element type="boolean" label="v"><value val="true"/><fixed val="true"/><checkbox fixed="other"/></element>
        <element type="boolean" label="k"><value val="true"/><checkbox fixed="true"/></element>
        <element type="boolean" label="m"><value val="true"/><fixed val="true"/></element>
        <element type="boolean" label="n"><value val="true"/></element>
        <element type="numeric" label="a"><value val="2"/></element>
        <expression label="r" exp="a &gt; 3"/>
        <element type="boolean" label="r"><value val="false"/><fixed val="true"/><checkbox/></element>
        <expression label="w" exp="a &gt; 1"/>
        <element type="boolean" label="w"><value val="true"/><fixed val="true"/><checkbox fixed="other"/></element>
        <expression label="d" exp="a &gt; 0"/>
        <element type="boolean" label="d"><value val="true"/><fixed val="true"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "boxes.xml").unwrap();
    let position_locked = |wb: &Workbench, label: &str| {
        let c = wb.construction();
        c.checkbox_style(c.id(label).unwrap()).fixed
    };
    let c = wb.construction();
    for label in ["r", "w", "d"] {
        assert!(!c.def(c.id(label).unwrap()).is_free(), "{label}");
    }
    let free = ["p", "q", "s", "u", "v", "r", "w"];
    let kept = ["k", "m", "n", "d"];
    for label in free {
        assert!(!position_locked(&wb, label), "{label}");
    }
    for label in kept {
        assert!(position_locked(&wb, label), "{label}");
    }
    let file = wb.export_ggb(None).unwrap();
    let written = document(file.clone());
    for label in free {
        assert_eq!(tags(&written, label).get("checkbox"), None, "{label}");
    }
    for label in kept {
        assert_eq!(
            tags(&written, label)["checkbox"][0]["fixed"],
            "true",
            "{label}"
        );
    }
    // saving is no change of the session
    for label in free {
        assert!(!position_locked(&wb, label), "{label}: after saving");
    }
    let mut opened = Workbench::default();
    opened.load_bytes(&file, "boxes.ggb").unwrap();
    for label in free.into_iter().chain(kept) {
        assert!(position_locked(&opened, label), "{label}: reopened");
    }
}

/// `ConsElementXMLHandler` reads `<checkbox fixed="false"/>` as it is written,
/// but `GeoBoolean.getStyleXML` never writes it: the box that a file freed
/// stays free in the session, is saved without the tag and opens locked.
#[test]
fn a_check_box_that_a_file_freed_is_saved_without_its_tag_and_opens_locked() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="boolean" label="p"><value val="true"/><checkbox fixed="false"/></element>
        <element type="boolean" label="q"><value val="false"/><checkbox fixed="true"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "boxes.xml").unwrap();
    let locked = |wb: &Workbench, label: &str| {
        let c = &wb.construction;
        c.checkbox_style(c.id(label).unwrap()).fixed
    };
    assert!(!locked(&wb, "p"));
    let file = wb.export_ggb(None).unwrap();
    let written = document(file.clone());
    assert_eq!(tags(&written, "p").get("checkbox"), None);
    assert_eq!(tags(&written, "q")["checkbox"][0]["fixed"], "true");
    // saving is no change of the session
    assert!(!locked(&wb, "p"));
    let mut opened = Workbench::default();
    opened.load_bytes(&file, "boxes.ggb").unwrap();
    assert!(locked(&opened, "p") && locked(&opened, "q"));
}

/// The same for a free style that no edit touched, next to new Boolean
/// values without a style and one with a definition: none is saved as free.
#[test]
fn an_unedited_free_check_box_is_saved_without_its_tag_and_opens_locked() {
    let script = "m = true\nn = false\na = Slider(0, 10)\nr = a > 3\n\
                  $checkboxStyle(_6d, 100, 100, false)";
    let mut wb = Workbench::from_script(script).unwrap();
    let id = |wb: &Workbench, label: &str| wb.construction.id(label).unwrap();
    let locked = |wb: &Workbench, label: &str| wb.construction.checkbox_style(id(wb, label)).fixed;
    assert!(!locked(&wb, "m"));
    assert!(locked(&wb, "n") && locked(&wb, "r"));
    // the row frees the value with a definition
    wb.lock(&[id(&wb, "r")]).unwrap();
    assert!(!locked(&wb, "r"));
    let file = wb.export_ggb(None).unwrap();
    let xml = document(file.clone());
    for label in ["m", "r"] {
        assert_eq!(tags(&xml, label).get("checkbox"), None, "{label}");
    }
    for label in ["m", "n", "r"] {
        let fixed = tags(&xml, label)
            .get("checkbox")
            .map(|tag| tag[0]["fixed"].clone());
        assert_ne!(fixed.as_deref(), Some("false"), "{label}");
    }
    assert!(!locked(&wb, "m") && !locked(&wb, "r"));
    let mut opened = Workbench::default();
    opened.load_bytes(&file, "boxes.ggb").unwrap();
    for label in ["m", "n", "r"] {
        assert!(locked(&opened, label), "{label}");
    }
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
