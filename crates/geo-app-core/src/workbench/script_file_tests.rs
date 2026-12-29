//! A `.geo` file against the archive of the same document.

use super::*;
use std::collections::BTreeMap;
use std::io::Read;

fn document(bytes: Vec<u8>) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    let mut file = zip.by_name("geogebra.xml").unwrap();
    file.read_to_string(&mut xml).unwrap();
    xml
}

fn reopened(wb: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    let script = wb.script_file().unwrap();
    assert!(script.changed.is_empty(), "{:?}", script.changed);
    again.load_bytes(script.text.as_bytes(), "a.geo").unwrap();
    again
}

type Attributes = BTreeMap<String, String>;

/// The attributes of a tag without what a script does not keep as it was:
/// the names pictures had in the archive, the membership of the 3D views,
/// and the empty places of outputs without a name.
fn attributes(name: &str, tag: &str) -> Attributes {
    let mut words = tag.split('"');
    let mut all = Attributes::new();
    while let (Some(key), Some(value)) = (words.next(), words.next()) {
        let key = key.trim_end_matches('=').split_whitespace().last();
        let key = key.unwrap_or_default().to_owned();
        let mut value = value
            .parse::<f32>()
            .map_or(value.to_owned(), |number| number.to_string());
        let picture = key == "image"
            || (name == "file" && key == "name")
            || (name == "tag" && tag.contains("barImage") && key == "value");
        if picture || (name == "output" && value.is_empty()) {
            continue;
        }
        if key == "ev" {
            match value.parse::<i32>().unwrap() & 3 {
                0 => continue,
                views => value = views.to_string(),
            }
        }
        all.insert(key, value);
    }
    all
}

/// The tags of every element and command of the construction, by the owner
/// and the name of the tag.
fn tags(xml: &str) -> BTreeMap<(String, String), Vec<Attributes>> {
    let start = xml.find("<construction").unwrap();
    let end = xml.find("</construction>").unwrap();
    let mut owner = String::new();
    let mut all = BTreeMap::<_, Vec<_>>::new();
    for part in xml[start..end].split('<').skip(2) {
        let tag = part.split('>').next().unwrap().trim_end_matches('/').trim();
        let name = tag.split_whitespace().next().unwrap_or_default();
        if tag.starts_with('/') || matches!(name, "tags" | "expression") {
            continue;
        }
        if matches!(name, "element" | "command") {
            owner = tag.to_owned();
        }
        let key = (owner.clone(), name.to_owned());
        all.entry(key).or_default().push(attributes(name, tag));
    }
    all
}

/// What the archive of `wb` says of its objects and the archive of the same
/// document from a script does not. The second one may say more: it states
/// defaults that the opened file left out.
fn lost_in_a_script(wb: &Workbench) -> Vec<String> {
    let [before, after] =
        [wb, &reopened(wb)].map(|wb| tags(&document(wb.export_ggb(None).unwrap())));
    let mut lost = Vec::new();
    for ((owner, name), values) in before {
        // The box of a dependent boolean moves in the opened document too.
        if name == "checkbox" {
            continue;
        }
        let found = after.get(&(owner.clone(), name.clone()));
        for value in values {
            let states = |found: &Attributes| value.iter().all(|(k, v)| found.get(k) == Some(v));
            if !found.is_some_and(|found| found.iter().any(states)) {
                lost.push(format!("<{owner}> {name} {value:?}: {found:?}"));
            }
        }
    }
    lost
}

/// Every file GeoGebra saved for the recordings keeps what it says of its
/// objects when the document goes through a script.
#[test]
fn recorded_files_keep_their_objects_and_look_in_a_script() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|file| file.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "xml" || e == "ggb"))
        .collect();
    paths.sort();
    assert!(paths.len() >= 400, "{}", paths.len());
    let mut lost = Vec::new();
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let mut wb = Workbench::default();
        wb.load_bytes(&std::fs::read(&path).unwrap(), &name)
            .unwrap();
        // An angle without bounds is no slider, whatever its tag says.
        let of_file = lost_in_a_script(&wb).into_iter();
        let of_file = of_file.filter(|tag| !tag.contains("> slider ") || tag.contains("\"min\""));
        lost.extend(of_file.map(|tag| format!("{name}: {tag}")));
    }
    assert!(lost.is_empty(), "{} lost:\n{}", lost.len(), lost.join("\n"));
}

#[test]
fn a_script_keeps_moves_visibility_and_the_look_of_a_new_document() {
    let mut wb = Workbench::from_script("A = (1, 2)\nB = (4, 3)\nr = 2\n").unwrap();
    for line in [
        "k = Circle(A, r)",
        "SetPointSize(B, 7)",
        "SetColor(A, \"Red\")",
        "SetCaption(k, \"koło\")",
        "SetVisibleInView(B, 1, false)",
        "SetValue(r, 3)",
    ] {
        wb.run_line(line).unwrap();
    }
    let a = wb.construction().id("A").unwrap();
    assert!(wb.move_point(a, 0.5, -1.0));
    let text = wb.script_file().unwrap().text;
    assert!(
        text.starts_with("# geokernel snapshot 1\nA = (1, 2)\n"),
        "{text}"
    );
    let again = reopened(&wb);
    assert_eq!(lost_in_a_script(&wb), Vec::<String>::new());
    assert_eq!(
        again.script_file().unwrap().text,
        text,
        "a second save is the same"
    );
}

/// The look of an opened file stays beside the journal; saving a script
/// writes it and leaves the document as it is.
#[test]
fn a_script_states_the_look_an_opened_file_gave() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><show object="true" label="true"/>
            <objColor r="10" g="20" b="30" alpha="0"/><layer val="4"/>
            <labelOffset x="12" y="-7"/><labelMode val="3"/><tooltipMode val="2"/>
            <selectionAllowed val="false"/><caption val="Wierzchołek"/>
            <pointSize val="8"/><pointStyle val="3"/><coords x="1" y="2" z="1"/></element>
        <element type="numeric" label="a"><value val="2"/><show object="true" label="true"/>
            <slider min="0" max="5" width="100" x="40" y="60" fixed="true" horizontal="true" showAlgebra="true"/>
            <animation step="0.5" speed="2" type="3" playing="false"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "a.ggb").unwrap();
    let journal = wb.snapshot_text();
    let again = reopened(&wb);
    assert_eq!(wb.snapshot_text(), journal);
    let look = again.exported_style("A").unwrap();
    assert_eq!(look.caption, "Wierzchołek");
    assert_eq!((look.point_size, look.point_style), (Some(8), Some(3)));
    assert_eq!((look.layer, look.label_mode), (Some(4), Some(3)));
    assert_eq!(
        (look.tooltip_mode, look.selection_allowed),
        (Some(2), Some(false))
    );
    let a = again.construction().id("A").unwrap();
    assert_eq!(again.label_offset(a), Some((12.0, -7.0)));
    // with the step, the speed and the direction of a slider at rest
    assert_eq!(lost_in_a_script(&wb), Vec::<String>::new());
}

/// The journal does not have the frames of an animation.
#[test]
fn a_script_has_the_values_an_animation_stopped_at() {
    let mut wb = Workbench::default();
    for line in [
        "k = Slider(0, 5, 0.1)",
        "c = Circle((0, 0), 2)",
        "P = Point(c)",
        "d = k + x(P)",
    ] {
        wb.run_line(line).unwrap();
    }
    let playing = ["k".to_owned(), "P".to_owned()];
    wb.edit_property(&playing, crate::properties::Field::Animating, "true", None)
        .unwrap();
    wb.set_animation_running(true);
    for _ in 0..60 {
        wb.animate(30.0);
    }
    wb.set_animation_running(false);
    let values = |wb: &Workbench| {
        let c = wb.construction();
        ["k", "P", "d"].map(|label| format!("{:.6?}", c.value(c.id(label).unwrap())))
    };
    let start = Workbench::from_script(&wb.snapshot_text()).unwrap();
    assert_ne!(values(&start), values(&wb), "the animation moved them");
    assert_eq!(values(&reopened(&wb)), values(&wb));
}

/// What the window draws and edits, which the tags of an archive do not
/// tell apart.
#[test]
fn a_script_states_the_look_in_the_fields_the_window_reads() {
    use crate::properties::Field;
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="boolean" label="check"><value val="true"/><show object="true" label="true"/>
            <labelMode val="0"/><caption val="Show"/></element>
        <element type="numeric" label="a"><value val="2"/><show object="true" label="true"/>
            <slider min="0" max="5" width="100" fixed="true" horizontal="true" showAlgebra="true"/>
            <bgColor r="10" g="11" b="12" alpha="255"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "a.ggb").unwrap();
    let again = reopened(&wb);
    let c = again.construction();
    let id = |label| c.id(label).unwrap();
    assert_eq!(c.appearance(id("check")).label_mode(), None);
    let track = |wb: &Workbench| wb.property_value(id("a"), Field::SliderTrackColor);
    assert_eq!(track(&wb), "#0A0B0C");
    assert_eq!(track(&again), "#0A0B0C");
    assert_eq!(c.appearance(id("a")).text_background, None);
}

/// The formula of a table names the colours of its cells, which a script
/// states after the table.
#[test]
fn a_script_draws_a_table_in_the_colours_of_its_cells() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><value val="2"/><objColor r="200" g="10" b="20" alpha="0"/></element>
        <command name="TableText"><input a0="{{a, 1}}"/><output a0="t"/></command>
        <element type="text" label="t"/>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "a.ggb").unwrap();
    let table = |wb: &Workbench| {
        let c = wb.construction();
        c.text(c.id("t").unwrap()).unwrap().to_owned()
    };
    assert!(table(&wb).contains("color"), "{}", table(&wb));
    assert_eq!(table(&reopened(&wb)), table(&wb));
}

/// Only a file can name an object `z` or after a function.
#[test]
fn a_script_keeps_the_names_that_only_a_file_gives() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="z"><value val="2"/></element>
        <element type="numeric" label="beta"><value val="3"/></element>
        <expression label="s" exp="z + beta" type="numeric"/>
        <element type="numeric" label="s"><value val="5"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "a.ggb").unwrap();
    assert_eq!(lost_in_a_script(&wb), Vec::<String>::new());
    let mut again = reopened(&wb);
    let value = |wb: &Workbench, label: &str| {
        let c = wb.construction();
        match c.value(c.id(label).unwrap()) {
            geo_kernel::Value::Number(v) => v,
            other => panic!("{other:?}"),
        }
    };
    let z = again.construction().id("z").unwrap();
    assert!(again.set_number(z, 4.0));
    assert_eq!(value(&again, "s"), 7.0);
    // a redefinition and an undo build the document from its lines again
    again.run_line("s = 2 beta").unwrap();
    assert_eq!(value(&again, "s"), 6.0);
    assert!(again.undo());
    assert_eq!((value(&again, "s"), value(&again, "z")), (7.0, 4.0));
    let mut restored = Workbench::default();
    let text = wb.script_file().unwrap().text;
    assert!(restored.restore_text(&text).unwrap().is_empty());
    assert!(
        Workbench::from_script("z = 2").is_err(),
        "typed text cannot"
    );
}

#[test]
fn a_script_of_another_version_is_not_opened() {
    let mut wb = Workbench::from_script("A = (1, 2)\n").unwrap();
    let error = wb
        .load_bytes(b"# geokernel snapshot 2\nB = (3, 4)\n", "b.geo")
        .unwrap_err();
    assert_eq!(error, "b.geo: Nieznana wersja zapisu: 2");
    assert!(wb.construction().id("A").is_some(), "the document stays");
}

/// The script has the points of the pen as they are, without the breaks and
/// the rounding of an archive, and what the eraser left of a stroke. The cut
/// of a copy is in no file, and the script says so.
#[test]
fn a_script_keeps_the_strokes_of_the_pen_and_what_the_eraser_left() {
    let mut wb = Workbench::from_script("A = (0, 0)\n").unwrap();
    for (label, points) in [
        ("stroke1", "-3, 2, 1, -1, 2.123456789, 0, 1, 1, 1, 1, 1, 0"),
        ("stroke2", "-3, 1, 1, -2.7, 1.3, 4, -1.3, 1.4, 4, -1, 1, 3"),
    ] {
        wb.run_tool_lines(&[format!("{label} = $penStrokeRaw({points})")])
            .unwrap();
        wb.end_tool_use();
        wb.store_new_stroke(wb.construction().id(label).unwrap());
    }
    let strokes = |wb: &Workbench| {
        let c = wb.construction();
        ["stroke1", "stroke2"].map(|label| {
            let id = c.id(label).unwrap();
            (
                format!("{:?}", c.stroke(id).unwrap()),
                c.appearance(id).clone(),
                c.drawing_style(id),
            )
        })
    };
    let kept = |wb: &Workbench, when: &str| {
        let again = reopened(wb);
        assert_eq!(strokes(&again), strokes(wb), "{when}");
        assert_eq!(lost_in_a_script(wb), Vec::<String>::new(), "{when}");
        let text = |wb: &Workbench| wb.script_file().unwrap().text;
        assert_eq!(text(&again), text(wb), "{when}");
    };
    kept(&wb, "drawn");
    wb.begin_rub();
    for label in ["stroke1", "stroke2"] {
        let id = wb.construction().id(label).unwrap();
        let rubbed = wb.rub_stroke(id, [-2.14, 1.0, 0.4, 1.2]);
        assert_eq!(rubbed, crate::workbench::Rubbed::Part, "{label}");
    }
    wb.end_gesture();
    kept(&wb, "cut");
    assert!(wb.undo());
    kept(&wb, "undone");

    wb.run_line("copy = AttachCopyToView(stroke1, 1)").unwrap();
    wb.run_line("held = AttachCopyToView(PenStroke((-3, 0), (-2, 0.7), (-1, 0)), 1)")
        .unwrap();
    kept(&wb, "copied");
    // in the middle, and at an end, which leaves as many points
    for (label, square) in [
        ("copy", [-2.14, 1.0, 0.4, 1.2]),
        ("copy", [-1.3, 1.0, 0.4, 1.4]),
        ("held", [-1.2, -0.2, 0.4, 0.4]),
    ] {
        let mut wb = reopened(&wb);
        let id = wb.construction().id(label).unwrap();
        wb.begin_rub();
        let rubbed = wb.rub_stroke(id, square);
        assert_eq!(rubbed, crate::workbench::Rubbed::Part, "{label}");
        wb.end_gesture();
        assert_eq!(wb.script_file().unwrap().changed, [label]);
    }
}
