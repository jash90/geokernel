//! Apply Template against the files GeoGebra saved before and after it.

use super::*;
use std::collections::BTreeMap;

/// The documents before and after the template: all kinds of objects with a
/// style, the properties that one kind alone has, and all kinds as typed.
fn documents() -> Vec<(String, String)> {
    let name = |topic: &str, n: u32| format!("saved-{topic}-{n:03}");
    (1..=13)
        .map(|n| (name("styles", n), name("template", n + 1)))
        .chain(
            [(17, 18), (19, 16), (20, 21)].map(|(a, b)| (name("template", a), name("template", b))),
        )
        .collect()
}

pub(super) fn recorded(name: &str) -> Workbench {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let file = ["xml", "ggb"]
        .map(|kind| format!("{dir}/{name}.{kind}"))
        .into_iter()
        .find(|path| std::path::Path::new(path).exists())
        .unwrap();
    let mut wb = Workbench::default();
    wb.load_bytes(&std::fs::read(&file).unwrap(), &file)
        .unwrap();
    wb
}

/// The document after a save and a new start.
pub(super) fn reopened(wb: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    again
        .load_bytes(&wb.export_ggb(None).unwrap(), "file.ggb")
        .unwrap();
    again
}

/// What GeoGebra's files hold otherwise after the template: the document, the
/// objects, the property, the value here and the one recorded.
#[rustfmt::skip]
const LEFT: &[(&str, &str, Field, &str, &str)] = &[
    // The automatic colours go on from document to document in GeoGebra.
    ("05", "f", Field::Color, "#9933FF", "#666666"),
    ("05", "f2", Field::Color, "#666666", "#993300"),
    ("18", "f", Field::Color, "#C75000", "#666666"),
    // GeoGebra writes the way a number moves once a script has set it.
    ("21", "n", Field::AnimationMode, "0", "3"),
    // GeoGebra makes an input box auxiliary when it opens the file before
    // the template.
    ("08", "field", Field::Auxiliary, "false", "true"),
    // The same step, which GeoGebra writes as a number.
    ("16", "angle1", Field::AnimationStep, "2°", "0.03490658503988659"),
    // A list that is no drop-down list any more is not drawn, and GeoGebra
    // writes no visibility of its label.
    ("18", "menu", Field::ShowLabel, "false", "true"),
    ("16", "menu1", Field::ShowLabel, "false", "true"),
];

/// What a template gives and no file keeps: a colour that no one chose for the
/// number or the angle (`GeoElement.isColorSet`), and the line and the arc of an
/// angle that is not drawn.
#[rustfmt::skip]
const NOT_SAVED: &[(&str, &str, Field, &str, &str)] = &[
    // The construction algorithm recreates these drawings on read.
    ("18", "m", Field::Visible, "false", "true"),
    ("16", "u1", Field::Visible, "false", "true"),
    ("18", "m", Field::Color, "#0A6E3C", "#993300"),
    ("18", "m", Field::Thickness, "12", "4"),
    ("18", "m", Field::LineOpacity, "80", "100"),
    ("16", "u1", Field::Color, "#0A6E3C", "#993300"),
    ("16", "u1", Field::Thickness, "12", "4"),
    ("16", "u1", Field::LineOpacity, "80", "100"),
    ("04", "a a2 n", Field::Color, "#0A6E3C", "#1C1C1F"),
    ("04", "w w2 t", Field::Color, "#6E0A3C", "#006400"),
    ("08", "a", Field::Color, "#0A6E3C", "#1C1C1F"),
    ("12", "n m", Field::Color, "#0A6E3C", "#1C1C1F"),
    ("13", "n", Field::Color, "#0A6E3C", "#1C1C1F"),
    ("18", "a", Field::Color, "#0A6E3C", "#1C1C1F"),
    ("16", "a1", Field::Color, "#0A6E3C", "#1C1C1F"),
    ("16", "angle1 w1", Field::Color, "#6E0A3C", "#006400"),
    ("04", "t", Field::Thickness, "4", "5"),
    ("04", "t", Field::AngleRadius, "55", "30"),
];

/// The values, the pictures and the properties that differ. Before a save
/// (`live`) neither a property that no window shows counts, nor the place of
/// a check box or an input box: in the corner it is not written, and opening
/// the file gives it the place of a new one. A file has no layer of a number
/// that is not drawn either.
pub(super) fn different(here: &Workbench, there: &Workbench, live: bool) -> Vec<String> {
    let has = |wb: &Workbench, field: Field, id| {
        let style = wb.saved_style(wb.construction.label(id));
        field.supports_with(&wb.construction, style, id)
    };
    let picture = |wb: &Workbench, id| {
        let fill = wb.construction.appearance(id).fill.as_ref();
        let name = wb.construction.image(id).map(|image| image.name.clone());
        (name, fill.and_then(|fill| fill.image.clone()))
    };
    let mut different = Vec::new();
    for id in there.construction.ids() {
        let label = there.construction.label(id);
        if label.starts_with('\0') {
            continue;
        }
        let Some(own) = here.construction.id(label) else {
            different.push(format!("{label} is missing"));
            continue;
        };
        let values = [(here, own), (there, id)]
            .map(|(wb, id)| format!("{:.9?} {:?}", wb.construction.value(id), picture(wb, id)));
        if values[0] != values[1] {
            different.push(format!("{label} {} recorded {}", values[0], values[1]));
        }
        let control = matches!(there.construction.kind(id), Kind::Boolean | Kind::InputBox);
        for &field in Field::ALL {
            let shown = has(here, field, own) || has(there, field, id);
            let skipped = match field {
                Field::SliderTrackColor => !shown,
                Field::PositionX | Field::PositionY => live && (control || !shown),
                Field::Layer => live && !(shown && has(here, Field::Condition, own)),
                _ => live && !shown,
            };
            let value = here.property_value(own, field);
            let recorded = there.property_value(id, field);
            if !skipped && value != recorded {
                different.push(line(label, field, &value, &recorded));
            }
        }
    }
    different
}

fn line(label: &str, field: Field, value: &str, recorded: &str) -> String {
    format!("{label} {field:?} {value:?} recorded {recorded:?}")
}

pub(super) const NOTHING: Vec<String> = Vec::new();

#[test]
fn a_template_leaves_every_object_as_recorded() {
    let template = recorded("saved-template-001");
    let [mut left, not_saved] = [LEFT, NOT_SAVED].map(|rows| {
        let lines = rows
            .iter()
            .flat_map(|&(n, labels, field, value, recorded)| {
                labels
                    .split(' ')
                    .map(move |label| format!("{n} {}", line(label, field, value, recorded)))
            });
        lines.collect::<Vec<String>>()
    });
    let mut all = Vec::new();
    // A script that sets a number leaves the old definition in the window,
    // with a template or without.
    let old_definition = "21 n Definition \"0\" recorded \"10\"";
    for (before, name) in documents() {
        let mut wb = recorded(&before);
        wb.set_scripts_allowed(true);
        wb.apply_template(&template, &[]);
        let there = recorded(&name);
        let n = name.trim_start_matches("saved-template-0");
        let named = |lines: Vec<String>| {
            // these were typed after the template
            let old = lines
                .into_iter()
                .filter(|line| !line.ends_with("2 is missing"));
            old.map(move |line| format!("{n} {line}"))
        };
        all.extend(named(different(&reopened(&wb), &there, false)));
        let live: Vec<String> = named(different(&wb, &there, true))
            .filter(|line| !left.contains(line) && !not_saved.contains(line))
            .filter(|line| line != old_definition)
            .collect();
        // The XML still has the template stroke. Drawing a visible
        // slider with no objColor on file read replaces it with 10/100.
        // Compare both the actual saved stroke and both live values.
        let labels: &[&str] = match n {
            "04" => &["a", "a2"],
            "08" | "18" => &["a"],
            "12" => &["n", "m"],
            "13" => &["n"],
            "16" => &["a1"],
            _ => &[],
        };
        let mut expected = Vec::new();
        if !labels.is_empty() {
            use super::saved_tag_tests::{recorded_file, saved, tags};
            let file = recorded_file(&name);
            let output = saved(&wb);
            for &label in labels {
                let reference = tags(&file, label);
                assert!(!reference.contains_key("objColor"));
                let raw = &reference["lineStyle"][0];
                assert_eq!(raw["thickness"], "12");
                assert_eq!(raw["opacity"], "204");
                let written = tags(&output, label);
                for key in ["thickness", "type", "opacity"] {
                    assert_eq!(written["lineStyle"][0][key], raw[key], "{name} {label}");
                }
                for (field, prior, after) in [
                    (Field::Thickness, "6", "5"),
                    (Field::LineOpacity, "80", "39"),
                ] {
                    expected.push(format!("{n} {}", line(label, field, prior, after)));
                }
            }
        }
        let mut live = live;
        live.sort();
        expected.sort();
        assert_eq!(live, expected, "before a save");
    }
    left.sort();
    all.sort();
    assert_eq!(all, left);
}

#[test]
fn a_template_changes_the_selected_objects_only() {
    let mut wb = recorded("saved-styles-001");
    let selected = ["A", "P", "l", "s2"].map(String::from);
    wb.apply_template(&recorded("saved-template-001"), &selected);
    let there = recorded("saved-template-015");
    assert_eq!(different(&reopened(&wb), &there, false), NOTHING);
}

/// Objects typed after the template take the same styles as in the document
/// that GeoGebra saved after it.
#[test]
fn objects_typed_after_a_template_take_its_styles() {
    let mut wb = recorded("saved-template-019");
    wb.apply_template(&recorded("saved-template-001"), &[]);
    let mut there = recorded("saved-template-016");
    for line in typed_in("saved-template-016", "steps") {
        let line = line.replace('2', "3");
        wb.run_line(&line).unwrap();
        there.run_line(&line).unwrap();
    }
    let typed = |line: &String| line.split(' ').next().unwrap().ends_with('3');
    let left: Vec<String> = different(&wb, &there, true)
        .into_iter()
        .filter(typed)
        .collect();
    // the recorded document has two sliders and a function more
    assert_eq!(
        left,
        [
            line("a3", Field::PositionY, "138", "218"),
            line("angle3", Field::PositionY, "178", "258"),
            line("f3", Field::Color, "#9933FF", "#0000FF"),
        ]
    );
}

/// A recorded case.
pub(super) fn case_of(id: &str) -> serde_json::Value {
    let file = "/../../tools/ggb-harness/saved/saved.json";
    let text = std::fs::read_to_string(format!("{}{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let all: serde_json::Value = serde_json::from_str(&text).unwrap();
    let cases = all["cases"].as_array().unwrap();
    cases.iter().find(|case| case["id"] == id).unwrap().clone()
}

/// The lines that a recorded case types, in its script or in its steps.
pub(super) fn typed_in(id: &str, part: &str) -> Vec<String> {
    let case = case_of(id);
    let steps = case[part].as_array().unwrap();
    let lines = steps
        .iter()
        .filter_map(|step| step.as_str().or(step["input"].as_str()));
    lines.map(str::to_owned).collect()
}

/// The files of the images and the places of the points in GeoGebra's memory.
fn places_recorded(name: &str) -> BTreeMap<String, String> {
    let file = format!("/../../golden/ggb/saved/{name}.snapshot");
    let text = std::fs::read(format!("{}{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let all: serde_json::Value = serde_json::from_slice(&text).unwrap();
    let objects = all["objects"].as_object().unwrap().iter();
    objects
        .filter_map(|(label, object)| {
            let defined = object["defined"] == true;
            let text = match object["type"].as_str()? {
                "image" => format!("{} {defined}", object["file"].as_str()?),
                "point" => place(object["x"].as_f64().zip(object["y"].as_f64())),
                _ => return None,
            };
            Some((label.clone(), text))
        })
        .collect()
}

fn places(wb: &Workbench) -> BTreeMap<String, String> {
    let c = &wb.construction;
    c.ids()
        .filter(|&id| !c.label(id).starts_with('\0'))
        .filter_map(|id| {
            let text = match (c.kind(id), c.value(id)) {
                (Kind::Image, value) => format!("{} {}", c.image(id)?.name, value == Value::Image),
                (Kind::Point, Value::Point { x, y }) => place(Some((x, y))),
                (Kind::Point, _) => place(None),
                _ => return None,
            };
            Some((c.label(id).to_owned(), text))
        })
        .collect()
}

fn place(point: Option<(f64, f64)>) -> String {
    point.map_or("undefined".to_owned(), |(x, y)| format!("{x:.9} {y:.9}"))
}

/// The images and their moved copies lose the picture. The points on them
/// stay where they are until the file is read again, and an image without
/// a picture has no size then.
#[test]
fn points_on_an_image_stay_until_the_file_is_opened_again() {
    let steps = |wb: &Workbench| {
        let c = &wb.construction;
        let steps = c.protocol_elements().map(|id| c.label(id).to_owned());
        steps.collect::<Vec<_>>()
    };
    let mut wb = recorded("saved-template-022");
    let before = steps(&wb);
    assert_eq!(places(&wb), places_recorded("saved-template-022"));
    wb.apply_template(&recorded("saved-template-001"), &[]);
    assert_eq!(places(&wb), places_recorded("saved-template-023"));
    assert_eq!(steps(&wb), before);
    let again = reopened(&wb);
    let there = recorded("saved-template-024");
    assert_eq!(places(&again), places_recorded("saved-template-024"));
    assert_eq!(places(&there), places_recorded("saved-template-024"));
    // The recorder reads the file with the template's default styles still in
    // place, and what is free or a line takes the mark from them. A new
    // window has its own ones by then (`MyXMLioJre.readZip`).
    let marked = ["A", "B", "D", "l"];
    assert_eq!(
        different(&again, &there, false),
        marked.map(|label| line(label, Field::Auxiliary, "false", "true"))
    );
    assert_eq!(steps(&again), steps(&there));
    assert!(wb.undo());
    assert_eq!(places(&wb), places_recorded("saved-template-022"));
}

/// Read in the source: the template goes to all objects of the document,
/// also to those that the present step of the construction hides
/// (`Construction.getGeoSetWithCasCellsConstructionOrder`).
#[test]
fn a_template_reaches_the_objects_of_later_steps() {
    let template = recorded("saved-template-001");
    for name in ["saved-template-019", "saved-template-022"] {
        let [mut wb, mut early] = [name, name].map(recorded);
        assert!(early.set_construction_step(1));
        wb.apply_template(&template, &[]);
        early.apply_template(&template, &[]);
        assert_eq!(early.construction_step(), 1);
        early.go_to_last_step();
        let saved = [&wb, &early].map(|wb| wb.export_ggb(None).unwrap());
        assert!(saved[0] == saved[1], "{name}");
    }
}

#[test]
fn a_selected_copy_of_an_image_keeps_the_picture_of_its_source() {
    let mut wb = recorded("saved-template-022");
    let copies = ["r", "u"].map(String::from);
    wb.apply_template(&recorded("saved-template-001"), &copies);
    assert_eq!(places(&wb), places_recorded("saved-template-025"));
}

/// GeoGebra stores no step for a template. Here one undo takes all of it back.
#[test]
fn one_undo_takes_a_template_with_its_pictures_back() {
    let template = recorded("saved-template-001");
    for (before, _) in documents() {
        let mut wb = recorded(&before);
        wb.set_scripts_allowed(true);
        let untouched = wb.export_ggb(None).unwrap();
        wb.apply_template(&template, &[]);
        let applied = wb.export_ggb(None).unwrap();
        assert!(untouched != applied, "{before}");
        assert!(wb.undo(), "{before}");
        assert_eq!(
            different(&wb, &recorded(&before), false),
            NOTHING,
            "{before}"
        );
        assert!(wb.export_ggb(None).unwrap() == untouched, "{before} undone");
        assert!(!wb.can_undo(), "{before}");
        assert!(wb.redo(), "{before}");
        // Redo loads the construction again. A chart or slope which
        // had no show flag now has its initial drawing again. Check the
        // drawing before comparing the rest of the archive byte for byte.
        let restored = match before.as_str() {
            "saved-template-017" => Some("m"),
            "saved-template-019" => Some("u1"),
            _ => None,
        };
        if let Some(label) = restored {
            let id = wb.construction.id(label).unwrap();
            assert!(wb.is_euclidian_visible(id), "{label}");
            let opened = reopened(&wb);
            assert!(
                opened.is_euclidian_visible(opened.construction.id(label).unwrap()),
                "{label}"
            );
            // The opening construction uses the template's polygon
            // colour and numeric line width. Its opacity is 255.
            // Measured in Desktop for a BarChart, an area and a slope.
            let fields = [
                Field::Color,
                Field::Thickness,
                Field::LineOpacity,
                Field::ShowLabel,
                Field::LabelMode,
                Field::Layer,
                Field::Tooltip,
                Field::FillOpacity,
                Field::Selectable,
            ];
            assert_eq!(
                fields.map(|f| wb.property_value(id, f)),
                ["#007878", "12", "100", "true", "1", "0", "0", "10", "true"]
            );
            let c = wb.construction();
            assert_eq!(
                crate::fill::opacity(c, wb.saved_style(label), id),
                f64::from(0.1_f32)
            );
            let after = wb.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&after).unwrap();
            let body = xml
                .split_once(&format!("label=\"{label}\">"))
                .unwrap()
                .1
                .split_once("</element>")
                .unwrap()
                .0;
            assert!(
                body.contains(r#"<show object="true" label="true"/>"#),
                "{body}"
            );
            assert!(
                body.contains(r#"<objColor r="0" g="120" b="120" alpha="0.10000000149011612"/>"#),
                "{body}"
            );
            assert!(
                body.contains(
                    r#"<lineStyle type="0" thickness="12" typeHidden="1" opacity="255"/>"#
                ),
                "{body}"
            );
            assert_eq!(wb.line_opacity(id), 255);
            assert!(!wb.construction.keeps_template_color(id));
            // Normalise only the drawing tags verified above, to
            // compare the rest of the entire archive including images.
            wb.set_look(id, |look| look.off_drawing = true);
            wb.mark_template_color(id);
        }
        assert!(wb.export_ggb(None).unwrap() == applied, "{before} redone");
    }
}

/// `art` loses its picture too, which counts as no update.
#[test]
fn a_template_runs_the_update_script_of_an_image_once() {
    let mut wb = recorded("saved-styles-008");
    wb.set_scripts_allowed(true);
    wb.run_line("times = 0").unwrap();
    wb.attach_script("art", "update", "SetValue(times, times + 1)")
        .unwrap();
    let times = |wb: &Workbench| {
        let id = wb.construction.id("times").unwrap();
        wb.construction.value(id)
    };
    wb.apply_template(&recorded("saved-template-001"), &[]);
    assert_eq!(times(&wb), Value::Number(1.0));
    assert!(wb.undo());
    assert_eq!(times(&wb), Value::Number(0.0));
}

#[test]
fn a_template_runs_no_script_without_consent() {
    let mut wb = recorded("saved-template-020");
    wb.apply_template(&recorded("saved-template-001"), &[]);
    let n = wb.construction.id("n").unwrap();
    assert!(matches!(wb.construction.value(n), Value::Number(n) if n == 0.0));
}

/// No line of the journal names a picture that a template took away, also
/// not the older line of an image that was moved before.
#[test]
fn a_document_that_lost_its_pictures_can_be_changed() {
    let mut wb = recorded("saved-template-022");
    wb.run_line("SetCoords(s, 30, 40)").unwrap();
    wb.apply_template(&recorded("saved-template-001"), &[]);
    assert!(wb.undo() && wb.redo());
    let applied = wb.export_ggb(None).unwrap();
    let changes: [fn(&mut Workbench); 3] = [
        |wb| wb.run_line("Rename(s, \"c\")").map(drop).unwrap(),
        |wb| {
            let mut copied = wb.copy_objects(&["s".to_owned()]).unwrap().unwrap();
            wb.paste_objects(&mut copied).unwrap();
        },
        |wb| assert!(wb.delete(wb.construction.id("s").unwrap())),
    ];
    for change in changes {
        change(&mut wb);
        assert!(wb.export_ggb(None).unwrap() != applied);
        assert!(wb.undo());
        assert!(wb.export_ggb(None).unwrap() == applied);
    }
}

/// An image has one picture, whether its file or `SetImage` gave it. One that
/// lost it gives none to another object, and it can take a new one.
#[test]
fn pictures_set_by_a_script_around_a_template_are_as_recorded() {
    let mut wb = recorded("saved-template-026");
    wb.set_scripts_allowed(true);
    let selected = ["p", "k"].map(String::from);
    wb.apply_template(&recorded("saved-template-001"), &selected);
    for line in [
        "SetImage(q2, p)",
        "SetImage(q3, k)",
        "SetImage(q1, k)",
        "SetImage(k, o)",
        "SetImage(q4, k)",
    ] {
        wb.run_command(line).unwrap();
    }
    let there = recorded("saved-template-027");
    assert_eq!(different(&reopened(&wb), &there, false), NOTHING);
    let shown = |wb: &Workbench| {
        ["p", "k", "o"].map(|label| wb.is_visible(wb.construction.id(label).unwrap()))
    };
    assert_eq!(shown(&wb), [false, true, true]);
    // `SetImage(q4, k)` and `SetImage(k, o)` are steps of their own
    assert!(wb.undo());
    assert!(wb.undo());
    assert_eq!(shown(&wb), [false, false, true]);
    assert!(wb.redo());
    assert_eq!(shown(&wb), [false, true, true]);
    assert_eq!(shown(&reopened(&wb)), [false, true, true]);
}

/// A paste stores no step, so the undo of the template starts before it.
#[test]
fn one_undo_takes_a_paste_and_the_default_styles_of_a_template_back() {
    let template = recorded("saved-template-001");
    for scripts in [false, true] {
        let mut wb = recorded("saved-styles-001");
        wb.set_scripts_allowed(scripts);
        let before = wb.defaults().clone();
        let mut copied = wb.copy_objects(&["A".to_owned()]).unwrap().unwrap();
        wb.paste_without_checkpoint(&mut copied).unwrap();
        wb.apply_template(&template, &[]);
        let applied = wb.defaults().clone();
        assert!(applied != before);
        assert!(wb.undo());
        assert!(wb.defaults() == &before, "undone, scripts {scripts}");
        assert!(wb.redo());
        assert!(wb.defaults() == &applied, "redone, scripts {scripts}");
    }
}

/// The channels follow a new name, and the texts of the file do not.
#[test]
fn a_template_clears_dynamic_colors_that_name_a_renamed_object() {
    let mut wb = Workbench::from_script("n = 0.5\nA = (1, 1)").unwrap();
    wb.set_scripts_allowed(true);
    wb.run_command("SetDynamicColor(A, n, n / 2, 0)").unwrap();
    let mut wb = reopened(&wb);
    wb.run_line("Rename(n, \"m\")").unwrap();
    wb.apply_template(&recorded("saved-template-001"), &[]);
    let colored = |wb: &Workbench| {
        let c = wb.construction();
        c.dynamic_color(c.id("A").unwrap(), [0; 3])
    };
    assert_eq!(colored(&wb), None);
    assert_eq!(colored(&reopened(&wb)), None);
}

#[test]
fn a_template_moves_the_rows_to_the_groups_of_their_layers() {
    let mut wb = Workbench::from_script("A = (0, 0)\nB = (1, 0)\nC = (2, 0)").unwrap();
    wb.set_scripts_allowed(true);
    wb.set_option(crate::options::Opt::AlgebraSort, "2")
        .unwrap();
    wb.run_command("SetLayer(A, 3)").unwrap();
    let order = |wb: &mut Workbench| {
        wb.refresh_rows();
        let rows = wb.shown_rows().map(|row| row.label.clone());
        rows.collect::<Vec<_>>()
    };
    assert_eq!(order(&mut wb), ["B", "C", "A"]);
    wb.apply_template(&Workbench::default(), &[]);
    assert_eq!(order(&mut wb), ["A", "B", "C"]);
}

/// `GeoImage.set` gives a moved copy the picture of its source again, also one
/// that `SetImage` had given another. No later rebuild brings it back.
#[test]
fn a_copy_loses_a_picture_of_its_own_with_the_one_of_its_source() {
    let mut wb = recorded("saved-template-026");
    wb.set_scripts_allowed(true);
    for line in ["c = Translate(k, (0, 3))", "SetImage(c, o)"] {
        wb.run_command(line).unwrap();
    }
    let shown = |wb: &Workbench| wb.is_visible(wb.construction.id("c").unwrap());
    assert!(shown(&wb));
    wb.apply_template(&recorded("saved-template-001"), &["k".to_owned()]);
    assert!(!shown(&wb));
    wb.run_command("SetImage(q2, c)").unwrap();
    assert_eq!(fill_image(&wb, "q2"), None);
    wb.run_line("Z = (1, 1)").unwrap();
    assert!(wb.undo());
    assert!(!shown(&wb));
    assert!(!shown(&reopened(&wb)));
}

fn fill_image(wb: &Workbench, label: &str) -> Option<String> {
    let id = wb.construction.id(label).unwrap();
    let fill = wb.construction.appearance(id).fill.as_ref();
    fill.and_then(|fill| fill.image.clone())
}
