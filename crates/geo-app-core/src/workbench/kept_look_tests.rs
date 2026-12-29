//! The recorded steps of `saved-kept-look-*` and `saved-copy-look-003`, played
//! here and compared with the files GeoGebra saved after them.

use super::saved_tag_tests::{changed_defaults, differ, labels, recorded_file, saved, tags, views};
use super::template_tests::{case_of, recorded, reopened};
use super::*;
use crate::properties::Field;
use serde_json::Value as Json;

const NONE: Vec<String> = Vec::new();

fn step(wb: &mut Workbench, step: &Json) {
    let text = |key: &str| step[key].as_str().unwrap().to_owned();
    let id = |wb: &Workbench, key: &str| wb.construction.id(step[key].as_str().unwrap()).unwrap();
    match step["action"].as_str().unwrap() {
        "run" => {
            wb.set_scripts_allowed(true);
            let line = text("input");
            let done = wb.run_line(&line).map(|_| ());
            done.or_else(|_| wb.run_command(&line).map(|_| ())).unwrap();
        }
        "reopen" => *wb = reopened(wb),
        "apply_template" => {
            wb.apply_template(&recorded("saved-template-001"), &[]);
        }
        "copy_style" => {
            let (source, target) = (id(wb, "from"), id(wb, "label"));
            wb.copy_visual_style(source, target);
            wb.finish_style_edits();
        }
        "style" => {
            let target = id(wb, "label");
            // the window has no colour of a number that shows nothing
            let mut set = |field: Field, value: String| {
                if field.supports(&wb.construction, target) {
                    wb.edit_property(&[text("label")], field, &value, None)
                        .unwrap();
                } else {
                    wb.set_style(target, field, &value);
                }
            };
            let number = |value: &Json| value.as_f64().unwrap();
            if let Some(rgb) = step["color"].as_array() {
                let hex = rgb.iter().map(|v| format!("{:02X}", v.as_u64().unwrap()));
                set(Field::Color, format!("#{}", hex.collect::<String>()));
            }
            if !step["alpha"].is_null() {
                let percent = (100.0 * number(&step["alpha"])).round();
                set(Field::FillOpacity, percent.to_string());
            }
            if let Some(channels) = step["dynamic_color"].as_array() {
                let fields = [
                    Field::DynamicRed,
                    Field::DynamicGreen,
                    Field::DynamicBlue,
                    Field::DynamicAlpha,
                ];
                for (field, channel) in fields.into_iter().zip(channels) {
                    set(field, channel.as_str().unwrap().to_owned());
                }
            }
            if let Some(line) = step["line"].as_array() {
                let whole = |value: &Json| value.as_i64().map(|v| v as i32);
                set(Field::Thickness, line[1].to_string());
                wb.set_look(target, |look| {
                    look.line_type = whole(&line[0]);
                    look.hidden_line_type = whole(&step["line_hidden"]);
                    look.line_opacity = whole(&step["line_opacity"]);
                });
            }
        }
        other => panic!("{other}"),
    }
}

/// The document of a recorded case, from `wb` on.
pub(super) fn played(mut wb: Workbench, name: &str, skipped: &str) -> Workbench {
    let case = case_of(name);
    for line in case["script"].as_array().unwrap() {
        wb.run_line(line.as_str().unwrap()).unwrap();
    }
    for one in case["steps"].as_array().unwrap() {
        if one["action"] != skipped {
            step(&mut wb, one);
        }
    }
    wb
}

/// What `names` hold otherwise than in the recording, for every object.
pub(super) fn left(wb: &Workbench, name: &str, names: &[&str]) -> Vec<String> {
    let [here, there] = [saved(wb), recorded_file(name)];
    let objects = labels(&there).into_iter();
    objects
        .flat_map(|label| differ(&here, &there, label, names))
        .collect()
}

/// `GeoNumeric.appendObjectColorXML`: only a number leaves out a colour that
/// nobody chose. The same colour chosen again counts, an opacity does not, and
/// a number defined again as another object keeps its colour in the file.
#[test]
fn an_object_defined_again_keeps_the_colour_of_a_template() {
    for name in ["saved-kept-look-001", "saved-kept-look-002"] {
        let wb = played(Workbench::default(), name, "");
        let mut lines = left(&wb, name, &["objColor"]);
        // GeoGebra hides a chart that was a number, and saves no look of it;
        // the opacity of what has no fill is another one there
        lines.retain(|line| {
            let label = line.split(' ').next().unwrap();
            label != "u" && (!["p", "q", "f"].contains(&label) || line.contains(" None"))
        });
        assert_eq!(lines, NONE, "{name}");
        let opened = reopened(&wb);
        let color = |wb: &Workbench, label: &str| {
            wb.property_value(wb.construction.id(label).unwrap(), Field::Color)
        };
        for label in ["p", "q", "f", "s"] {
            assert_eq!(color(&opened, label), color(&wb, label), "{name} {label}");
        }
    }
}

/// The colour the number has already, chosen by the tool or by a script.
#[test]
fn the_same_colour_chosen_again_is_saved() {
    let given = "#0A6E3C";
    for how in ["window", "tool", "script"] {
        let mut wb = Workbench::default();
        wb.run_line("A = (1, 2)").unwrap();
        wb.run_line("a = Slider(0, 5)").unwrap();
        wb.apply_template(&recorded("saved-template-001"), &[]);
        let ids = ["A", "a"].map(|label| wb.construction.id(label).unwrap());
        let color = |wb: &Workbench, label: &str| {
            wb.property_value(wb.construction.id(label).unwrap(), Field::Color)
        };
        assert_eq!(color(&wb, "a"), given);
        assert_ne!(color(&reopened(&wb), "a"), given, "nobody chose it");
        let mut set = |label: &str| {
            wb.edit_property(&[label.to_owned()], Field::Color, given, None)
                .unwrap();
        };
        match how {
            "window" => set("a"),
            "tool" => {
                set("A");
                wb.copy_visual_style(ids[0], ids[1]);
                wb.finish_style_edits();
            }
            _ => {
                wb.set_scripts_allowed(true);
                wb.run_command("SetColor(a, \"#0A6E3C\")").unwrap();
            }
        }
        assert_eq!(color(&reopened(&wb), "a"), given, "{how}");
        assert!(wb.undo());
        assert_ne!(color(&reopened(&wb), "a"), given, "{how} undone");
        assert!(wb.redo());
        assert_eq!(color(&reopened(&wb), "a"), given, "{how} redone");
    }
}

/// `XMLBuilder`: a dependent number defined again as a free one is no slider.
#[test]
fn a_number_that_is_free_again_stays_hidden() {
    let name = "saved-kept-look-001";
    let wb = played(Workbench::default(), name, "");
    let shown = |xml: &str| differ(xml, &recorded_file(name), "e", &["show", "slider"]);
    assert_eq!(shown(&saved(&wb)), NONE);
    assert_eq!(shown(&saved(&reopened(&wb))), NONE);

    // the same for a number made in this document
    let mut wb = Workbench::default();
    wb.run_line("a = 4").unwrap();
    wb.run_line("b = a + 1").unwrap();
    wb.apply_template(&recorded("saved-template-001"), &[]);
    wb.run_line("b = 3").unwrap();
    let c = reopened(&wb).construction;
    assert!(!c.has_slider_bounds(c.id("b").unwrap()));
}

/// `GeoElement.setBasicVisualStyle` copies the numbers of a line as they are,
/// not as the window shows them, and `setColorVisualStyle` leaves an
/// inequality the opacity of its kind.
#[test]
fn copy_visual_style_takes_the_line_as_it_is() {
    let name = "saved-kept-look-003";
    let wb = played(Workbench::default(), name, "");
    let copied = ["area", "r", "k", "h", "i", "j", "m", "o", "slope"];
    let mut lines = left(&wb, name, &["lineStyle", "objColor"]);
    lines.retain(|line| copied.contains(&line.split(' ').next().unwrap()));
    // a function of y counts as one of two variables here, without an opacity
    lines.retain(|line| !line.starts_with("j lineStyle"));
    // GeoGebra writes the opacity that the fourth channel gives now
    let channel = "\"dynamica\": \"0.4\"";
    lines.retain(|line| line.matches(channel).count() != 2);
    assert_eq!(lines, NONE);
}

/// `GeoPolygon.createSegment`: the sides have the lines of the polygon.
#[test]
fn a_new_polygon_takes_changed_default_styles() {
    let name = "saved-kept-look-004";
    let wb = Workbench {
        defaults: recorded("saved-template-001").defaults.clone(),
        ..Workbench::default()
    };
    let wb = played(wb, name, "default_style");
    let names = [
        "objColor",
        "lineStyle",
        "decoration",
        "tooltipMode",
        "fixed",
        "selectionAllowed",
        "outlyingIntersections",
    ];
    let mut lines = left(&wb, name, &names);
    // made before the default styles changed
    lines.retain(|line| !line.starts_with("T "));
    assert_eq!(lines, NONE);
}

/// `GeoElement.isVisibleInView3D` is asked when a locus or an implicit curve
/// is made, and does not change with the first view.
#[test]
fn a_curve_taken_out_of_the_first_view_stays_in_the_third() {
    let name = "saved-kept-look-005";
    let wb = played(Workbench::default(), name, "");
    let [here, there] = [saved(&wb), recorded_file(name)];
    for label in ["L", "i"] {
        assert_eq!(views(&here, label), views(&there, label), "{label}");
        assert_eq!(views(&there, label).as_deref(), Some("5"), "{label}");
    }
}

/// `isColorSet` goes along with a copied style, also from a point.
#[test]
fn a_copied_colour_is_saved_as_recorded() {
    for name in ["saved-copy-look-003", "saved-new-look-003"] {
        let wb = played(Workbench::default(), name, "");
        let lines = left(&wb, name, &["objColor"]);
        assert_eq!(lines, NONE, "{name}");
    }
}

/// Copy Visual Style transfers the colour choice with the channels,
/// even if the target already has an explicit colour or is a slider.
#[test]
fn copying_channels_also_copies_whether_the_number_has_a_colour() {
    let name = "saved-new-look-005";
    let wb = played(Workbench::default(), name, "");
    let file = recorded_file(name);
    let reopened = reopened(&wb);
    for label in ["n", "m", "k", "a", "b", "p", "q", "s", "t", "w", "v", "d"] {
        let c = &wb.construction;
        let x = c.appearance(c.id(label).unwrap()).dynamic.channels.clone();
        assert!(x[..3].iter().all(Option::is_some), "live {label}");
        let kept = tags(&file, label).contains_key("objColor");
        let c = &reopened.construction;
        let actual = &c.appearance(c.id(label).unwrap()).dynamic.channels;
        assert_eq!(
            *actual,
            if kept { x } else { Default::default() },
            "reopened {label}"
        );
    }
    assert_eq!(left(&wb, name, &["objColor"]), NONE);
}

/// Saved numeric cells and algebra numbers use the same foreground
/// flag. The value of the channel may depend on a point or a number.
#[test]
fn the_colour_of_a_cell_follows_the_same_rule_as_an_algebra_number() {
    let name = "saved-new-look-006";
    let file = recorded_file(name);
    let case = case_of(name);
    let mut wb = Workbench::default();
    for line in case["script"].as_array().unwrap() {
        let line = line.as_str().unwrap();
        // Name the three outputs as recorded. The bare command
        // in the input bar currently assigns indexed names.
        if line == "Roots(f, 1, b)" {
            assert!(file.contains(r#"<output a0="A" a1="B" a2="C""#));
            wb.run_line(&format!("{{A, B, C}} = {line}")).unwrap();
        } else {
            wb.run_line(line).unwrap();
        }
    }
    for action in case["steps"].as_array().unwrap() {
        step(&mut wb, action);
    }
    let output = saved(&wb);
    let opened = reopened(&wb);
    for label in ["A1", "B1", "D1", "m", "s", "n", "k", "w"] {
        let c = &wb.construction;
        let live = c.appearance(c.id(label).unwrap()).dynamic.channels.clone();
        assert!(live[..3].iter().all(Option::is_some), "live {label}");
        let kept = label == "w";
        assert_eq!(tags(&file, label).contains_key("objColor"), kept);
        assert_eq!(
            tags(&output, label).get("objColor"),
            tags(&file, label).get("objColor"),
            "{label}"
        );
        let c = &opened.construction;
        let actual = &c.appearance(c.id(label).unwrap()).dynamic.channels;
        assert_eq!(
            *actual,
            if kept { live } else { Default::default() },
            "reopened {label}"
        );
    }
}

/// The first save cannot turn the palette fallback into an explicit
/// colour. Copying an explicitly chosen copy of that same RGB can.
#[test]
fn an_xml_read_keeps_the_difference_between_default_and_chosen_colours() {
    let name = "saved-new-look-007";
    let wb = played(Workbench::default(), name, "");
    let file = recorded_file(name);
    let output = saved(&wb);
    let read = reopened(&wb);
    for label in ["A1", "B1", "C1", "D1", "a", "s", "m", "q", "n", "p", "t"] {
        let expected = tags(&file, label);
        let kept = matches!(label, "A1" | "C1" | "s" | "q" | "p");
        assert_eq!(expected.contains_key("objColor"), kept, "reference {label}");
        assert_eq!(
            tags(&output, label).get("objColor"),
            expected.get("objColor"),
            "{label}"
        );
        let c = &read.construction;
        assert_eq!(
            c.appearance(c.id(label).unwrap()).dynamic.channels[0].is_some(),
            kept,
            "reopened {label}"
        );
    }
}

/// EuclidianDraw sets the default colour on a visible slider when
/// creating its drawing. Copying that colour now carries it along.
#[test]
fn a_reopened_slider_gets_its_colour_when_drawn() {
    let name = "saved-new-look-008";
    let wb = played(Workbench::default(), name, "");
    let file = recorded_file(name);
    let output = saved(&wb);
    for label in ["n", "a", "b", "d", "p", "q", "r", "t", "e"] {
        let expected = tags(&file, label);
        assert_eq!(
            expected.contains_key("objColor"),
            label != "n",
            "reference {label}"
        );
        let actual = tags(&output, label);
        for key in ["objColor", "lineStyle"] {
            if key == "objColor" || matches!(label, "a" | "b" | "d") {
                assert_eq!(actual.get(key), expected.get(key), "{label} {key}");
            }
        }
    }
}

#[test]
fn the_slider_drawn_after_opening_uses_the_archive_default() {
    let mut wb = Workbench::from_script("a = Slider(0, 5)\nb = Slider(0, 5)\nn = 5").unwrap();
    wb.set_default(crate::defaults::NUMBER, Field::Color, "#0A6E3C")
        .unwrap();
    wb.toggle_visible(wb.construction.id("b").unwrap());
    for name in ["a", "b"] {
        wb.copy_visual_style(
            wb.construction.id("n").unwrap(),
            wb.construction.id(name).unwrap(),
        );
        wb.finish_style_edits();
        assert!(!tags(&saved(&wb), name).contains_key("objColor"));
    }
    let mut wb = reopened(&wb);
    let b = wb.construction.id("b").unwrap();
    assert_eq!(
        wb.property_value(wb.construction.id("a").unwrap(), Field::Color),
        "#1C1C1F"
    );
    assert!(!tags(&saved(&wb), "b").contains_key("objColor"));
    wb.edit_property(&["b".into()], Field::Visible, "true", None)
        .unwrap();
    assert_eq!(wb.property_value(b, Field::Color), "#0A6E3C");
    let again = reopened(&wb);
    assert_eq!(
        again.property_value(again.construction.id("b").unwrap(), Field::Color),
        "#0A6E3C"
    );
}

fn slider_with_unpainted_track(shown: bool, ev: u8, check: bool) -> Workbench {
    let condition = if check {
        r#"<condition showObject="b"/>"#
    } else {
        ""
    };
    let xml = format!(
        r#"<geogebra format="5.0"><construction>
        <element type="boolean" label="b"><value val="false"/><show object="false" label="false"/></element>
        <element type="numeric" label="a"><value val="2"/>
        <slider min="0" max="5" width="100" x="30" y="40" fixed="true" horizontal="true" showAlgebra="true"/>
        <show object="{shown}" label="false" ev="{ev}"/>
        <lineStyle thickness="4" type="0" typeHidden="1" opacity="204"/>{condition}</element>
        </construction></geogebra>"#
    );
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "slider").unwrap();
    wb.set_default(crate::defaults::NUMBER, Field::Color, "#0A6E3C")
        .unwrap();
    wb
}

fn slider_track(wb: &Workbench) -> (bool, i32, i32) {
    let id = wb.construction.id("a").unwrap();
    (
        tags(&saved(wb), "a").contains_key("objColor"),
        wb.construction.drawing_style(id).line_thickness,
        wb.line_opacity(id),
    )
}

/// EuclidianViewCompanion.attachView notifies the new drawing of
/// existing objects. Only members shown in that view get a track.
#[test]
fn opening_a_second_view_creates_its_visible_slider_tracks_once() {
    for (shown, ev, condition, join, draws) in [
        (true, 3, false, false, true),
        (false, 3, false, false, false),
        (true, 1, false, false, false),
        (true, 3, true, false, false),
        (false, 1, false, true, true),
        (false, 3, false, true, true),
    ] {
        let mut wb = slider_with_unpainted_track(shown, ev, condition);
        if join {
            wb.set_scripts_allowed(true);
            wb.run_command("SetVisibleInView(a,2,true)").unwrap();
        }
        let case = format!("shown={shown}, ev={ev}, condition={condition}, join={join}");
        assert_eq!(slider_track(&wb), (false, 4, 204), "before {case}");
        wb.set_perspective("GD").unwrap();
        let id = wb.construction.id("a").unwrap();
        let expected = if draws {
            (true, 10, 100)
        } else {
            (false, 4, 204)
        };
        assert_eq!(slider_track(&wb), expected, "open {case}");
        if draws {
            assert_eq!(wb.property_value(id, Field::Color), "#0A6E3C");
        }
        wb.set_perspective("G").unwrap();
        wb.set_default(crate::defaults::NUMBER, Field::Color, "#123456")
            .unwrap();
        wb.set_perspective("GD").unwrap();
        assert_eq!(slider_track(&wb), expected, "again {case}");
        if draws {
            assert_eq!(wb.property_value(id, Field::Color), "#0A6E3C");
        }
    }
    let mut wb = slider_with_unpainted_track(true, 0, false);
    wb.set_perspective("GD").unwrap();
    let id = wb.construction.id("a").unwrap();
    assert_eq!(slider_track(&wb), (true, 10, 100));
    assert_eq!(wb.property_value(id, Field::Color), "#1C1C1F");
}

/// Desktop 112919f. A slider's show flag, its membership of the
/// graphics views and the creation of a drawing are separate events.
/// The second view has not been opened in these sessions.
#[test]
fn the_first_view_that_draws_an_imported_slider_initialises_its_track() {
    for (shown, ev, how, drawn, after_edit) in [
        (false, 0, "key", true, true),
        (false, 0, "menu", true, true),
        (false, 0, "layer", true, true),
        (false, 0, "condition", true, true),
        (false, 0, "first", true, true),
        (false, 0, "second", false, true),
        (false, 0, "toggle", true, true),
        (false, 3, "first", true, true),
        (false, 3, "second", false, false),
        (false, 1, "first", true, true),
        (false, 1, "second", false, false),
        (false, 3, "layer", false, false),
        (false, 1, "layer", false, false),
        (false, 3, "menu", false, false),
        (false, 1, "condition", false, false),
        (true, 3, "first", true, true),
        (true, 1, "first", true, true),
        (true, 1, "layer", false, false),
    ] {
        let mut wb = slider_with_unpainted_track(shown, ev, false);
        wb.set_scripts_allowed(true);
        let a = wb.construction.id("a").unwrap();

        let expected = |set| {
            if set {
                (true, 10, 100)
            } else {
                (false, 4, 204)
            }
        };
        let case = format!("{how} shown={shown} ev={ev}");
        assert_eq!(slider_track(&wb), expected(false), "before {case}");
        match how {
            "key" => wb.toggle_all_visible(&["a".into()]),
            "menu" => wb.set_menu_visibility(&["a".into()], true),
            "layer" => {
                wb.run_command("ShowLayer(0)").unwrap();
            }
            "condition" => {
                wb.run_command("SetConditionToShowObject(a,true)").unwrap();
            }
            "first" => {
                wb.run_command("SetVisibleInView(a,1,true)").unwrap();
            }
            "second" => {
                wb.run_command("SetVisibleInView(a,2,true)").unwrap();
            }
            "toggle" => wb.toggle_visible(a),
            _ => unreachable!(),
        }
        assert_eq!(slider_track(&wb), expected(drawn), "on {case}");
        if drawn {
            assert_eq!(wb.property_value(a, Field::Color), "#0A6E3C", "{case}");
        }
        wb.run_command("SetDynamicColor(a,0.25,0.5,0.75)").unwrap();
        assert_eq!(slider_track(&wb), expected(after_edit), "edit {case}");
        let after = reopened(&wb);
        let id = after.construction.id("a").unwrap();
        assert_eq!(
            after.construction.appearance(id).dynamic.channels[0].is_some(),
            after_edit,
            "reload {case}"
        );
    }
}

#[test]
fn the_checkbox_or_thickness_can_start_drawing_a_hidden_slider() {
    for (ev, shown, how, drawn, width) in [
        (0, false, "checkbox", true, 10),
        (0, true, "checkbox", true, 10),
        (1, false, "checkbox", false, 4),
        (3, true, "checkbox", false, 4),
        (0, false, "thickness", true, 10),
        (3, false, "thickness", false, 7),
        (0, false, "layer", false, 4),
    ] {
        let check = how == "checkbox";

        for script in [true, false] {
            if !script && how != "checkbox" {
                continue;
            }
            let mut wb = slider_with_unpainted_track(shown, ev, check);
            wb.set_scripts_allowed(script);
            let a = wb.construction.id("a").unwrap();
            let case = format!("{how} shown={shown} ev={ev} script={script}");
            assert!(
                !tags(&saved(&wb), "a").contains_key("objColor"),
                "before {case}"
            );
            if script {
                wb.run_command(match how {
                    "checkbox" => "SetValue(b,true)",
                    "thickness" => "SetLineThickness(a,7)",
                    "layer" => "SetLayer(a,1)",
                    _ => unreachable!(),
                })
                .unwrap();
            } else {
                assert!(wb.set_boolean(wb.construction.id("b").unwrap(), true));
            }
            assert_eq!(
                tags(&saved(&wb), "a").contains_key("objColor"),
                drawn,
                "on {case}"
            );
            assert_eq!(
                wb.construction.drawing_style(a).line_thickness,
                width,
                "width {case}"
            );
            assert_eq!(
                wb.line_opacity(a),
                if drawn { 100 } else { 204 },
                "opacity {case}"
            );
            if drawn {
                assert_eq!(wb.property_value(a, Field::Color), "#0A6E3C", "{case}");
            }
        }
    }
}

/// An undo step rebuilds the drawing. Restoring a hidden slider
/// leaves it uncoloured, but a visible one gets the session default.
#[test]
fn the_first_slider_drawing_and_the_checkbox_are_one_undo_step() {
    for (how, second, check) in [
        ("SetValue(b,true)", true, true),
        ("SetValue(b,true)", false, true),
        ("SetVisibleInView(a,1,true)", false, false),
        ("SetVisibleInView(a,1,true)", true, false),
        ("ShowLayer(0)", false, false),
        ("ShowLayer(0)", true, false),
        ("SetLineThickness(a,7)", false, false),
        ("key", false, false),
    ] {
        let mut wb = slider_with_unpainted_track(false, 0, check);
        wb.set_scripts_allowed(true);

        let case = format!("{how} second={second}");
        if second {
            wb.run_command("SetVisibleInView(a,2,true)").unwrap();
        }
        assert_eq!(slider_track(&wb), (false, 4, 204), "before {case}");
        if how == "key" {
            wb.toggle_all_visible(&["a".into()]);
        } else {
            wb.run_command(how).unwrap();
        }
        assert_eq!(slider_track(&wb), (true, 10, 100), "on {case}");
        assert!(wb.undo(), "{case}");
        let before = if second && !check {
            (true, 10, 100)
        } else {
            (false, 4, 204)
        };
        assert_eq!(slider_track(&wb), before, "undo {case}");
        assert!(wb.redo(), "{case}");
        assert_eq!(slider_track(&wb), (true, 10, 100), "redo {case}");
    }
}

#[test]
fn a_reopened_hidden_slider_can_be_shown_or_given_the_colour_it_displays() {
    for how in ["visible", "hidden", "window", "show", "copy"] {
        let mut wb = Workbench::from_script("a = Slider(0, 5)\nn = 5\np = 6").unwrap();
        let a = wb.construction.id("a").unwrap();
        if how != "visible" {
            wb.toggle_visible(a);
        }
        wb.copy_visual_style(wb.construction.id("n").unwrap(), a);
        wb.finish_style_edits();
        assert!(!tags(&saved(&wb), "a").contains_key("objColor"));
        let mut wb = reopened(&wb);
        let a = wb.construction.id("a").unwrap();
        let rgb = wb.property_value(a, Field::Color);
        assert_eq!(rgb, "#1C1C1F");
        assert_eq!(
            tags(&saved(&wb), "a").contains_key("objColor"),
            how == "visible",
            "before {how}"
        );
        match how {
            "visible" | "window" => wb
                .edit_property(&["a".into()], Field::Color, &rgb, None)
                .unwrap(),
            "show" => {
                wb.toggle_visible(a);
                wb.toggle_visible(a);
            }
            "copy" => {
                wb.copy_visual_style(a, wb.construction.id("p").unwrap());
                wb.finish_style_edits();
                assert!(!tags(&saved(&wb), "p").contains_key("objColor"));
            }
            _ => {}
        }
        wb.set_scripts_allowed(true);
        wb.run_command("SetDynamicColor(a,0.25,0.5,0.75)").unwrap();
        let kept = !matches!(how, "hidden" | "copy");
        assert_eq!(
            tags(&saved(&wb), "a").contains_key("objColor"),
            kept,
            "after {how}"
        );
        let after = reopened(&wb);
        let c = &after.construction;
        assert_eq!(
            c.appearance(c.id("a").unwrap()).dynamic.channels[0].is_some(),
            kept,
            "saved {how}"
        );
    }
}

/// Dynamic channels apply in the live construction. GeoNumeric writes
/// them only with a colour set by the user or by the drawing algorithm.
#[test]
fn dynamic_channels_on_a_number_follow_its_static_colour_through_the_file() {
    let name = "saved-new-look-004";
    let wb = played(Workbench::default(), name, "");
    let xml = saved(&wb);
    let reference = recorded_file(name);
    let opened = reopened(&wb);
    let channels = |doc: &Workbench, label: &str| {
        let c = &doc.construction;
        c.appearance(c.id(label).unwrap()).dynamic.channels.clone()
    };
    for label in ["n", "m", "k", "a", "b", "g", "w", "h", "p", "t", "j"] {
        let kept = !matches!(label, "n" | "m" | "j");
        let live = channels(&wb, label);
        assert!(live[..3].iter().all(Option::is_some), "live {label}");
        let expected = tags(&reference, label);
        assert_eq!(expected.contains_key("objColor"), kept, "reference {label}");
        assert_eq!(
            tags(&xml, label).get("objColor"),
            expected.get("objColor"),
            "file {label}"
        );
        assert_eq!(
            channels(&opened, label),
            if kept { live } else { Default::default() },
            "reopened {label}"
        );
    }
}

/// `GeoAngle.setBasicVisualStyle`: the interval of the default angle is not
/// for a typed angle, a slider or a computed angle, only for a measured one.
#[test]
fn a_typed_angle_keeps_its_value_under_a_changed_default_interval() {
    let mut wb = changed_defaults();
    for line in [
        "w = 200°",
        "g = w * 2",
        "s = Slider(0°, 360°, 5°)",
        "m = Angle((1, 0), (0, 0), (0, -1))",
    ] {
        wb.run_line(line).unwrap();
    }
    let value = |label: &str| {
        let c = &wb.construction;
        match c.value(c.id(label).unwrap()) {
            geo_kernel::Value::Number(value) => value.to_degrees(),
            _ => f64::NAN,
        }
    };
    for (label, degrees) in [("w", 200.0), ("g", 400.0), ("m", 90.0)] {
        assert!((value(label) - degrees).abs() < 1e-9, "{label}");
    }
    let xml = saved(&wb);
    for (label, style) in [("w", "3"), ("s", "3"), ("m", "1")] {
        assert_eq!(tags(&xml, label)["angleStyle"][0]["val"], style, "{label}");
    }
}
