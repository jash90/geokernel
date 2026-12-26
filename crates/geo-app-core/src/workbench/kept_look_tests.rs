//! The recorded steps of `saved-kept-look-*` and `saved-copy-look-003`, played
//! here and compared with the files GeoGebra saved after them.

use super::saved_tag_tests::{differ, labels, recorded_file, saved};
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
fn played(mut wb: Workbench, name: &str, skipped: &str) -> Workbench {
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
fn left(wb: &Workbench, name: &str, names: &[&str]) -> Vec<String> {
    let [here, there] = [saved(wb), recorded_file(name)];
    let objects = labels(&there).into_iter();
    objects
        .flat_map(|label| differ(&here, &there, label, names))
        .collect()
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
