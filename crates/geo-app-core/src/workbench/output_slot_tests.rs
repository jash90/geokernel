//! Compares the outputs of `Roots`, `Extremum` and `Intersect` on an
//! interval with what `harness.sh slots` recorded from the reference while a
//! document is edited, saved, opened again, undone and redone
//! (tools/ggb-harness/cases/slots).

use super::*;
use serde_json::Value as Json;

/// A state of the recording: the saved output slots of each of the commands
/// (`slots`), the label and the numbers of each object in construction order
/// or the label alone when the object is undefined (`objects`), the ends, the
/// step and the speed of the sliders that read a point (`inputs`), and
/// whether the line was refused (`refused`).
struct State<'a>(&'a Json);

impl State<'_> {
    fn list(&self, field: &str) -> &[Json] {
        self.0[field].as_array().map_or(&[], Vec::as_slice)
    }

    fn refused(&self) -> bool {
        self.0["refused"] == true
    }
}

fn texts(list: &Json) -> Vec<String> {
    let text = |text: &Json| plain(text.as_str().unwrap());
    list.as_array().unwrap().iter().map(text).collect()
}

/// The braces of an index say nothing: `C_1` and `C_{1}` are one label.
fn plain(text: &str) -> String {
    text.replace(['{', '}'], "")
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let (_, rest) = tag.split_once(&format!(" {name}=\""))?;
    Some(rest.split_once('"')?.0.to_owned())
}

fn saved_slots(xml: &str) -> Vec<Vec<String>> {
    const COMMANDS: [&str; 4] = ["Roots", "Root", "Extremum", "Intersect"];
    let mut lines = xml.lines();
    let mut slots = Vec::new();
    while let Some(line) = lines.next() {
        let Some(name) = attribute(line, "name").filter(|_| line.starts_with("<command ")) else {
            continue;
        };
        if !COMMANDS.contains(&name.as_str()) {
            continue;
        }
        let output = lines.find(|line| line.starts_with("<output ")).unwrap();
        let names = (0..).map_while(|at| attribute(output, &format!("a{at}")));
        slots.push(names.map(|name| plain(&name)).collect());
    }
    slots
}

/// The inputs of the slider `label` that call something, as they are saved.
fn saved_inputs(xml: &str, label: &str) -> Vec<String> {
    let element = xml.lines().skip_while(|line| {
        !line.starts_with("<element type=\"numeric\"")
            || attribute(line, "label").as_deref() != Some(label)
    });
    let mut inputs = Vec::new();
    for line in element.take_while(|line| *line != "</element>") {
        for name in ["min", "max", "step", "speed"] {
            if let Some(text) = attribute(line, name).filter(|text| text.contains('(')) {
                inputs.extend([name.to_owned(), plain(&text)]);
            }
        }
    }
    inputs
}

/// What `state` has and `w` has not, one text for each kind of difference.
/// A move in the construction protocol changes the order of `object_ids` at
/// once and that of the reference's set at the next read: until then the
/// objects are not compared in their order (`moved`).
fn differences(w: &Workbench, state: &State<'_>, moved: bool) -> Vec<String> {
    let mut found = Vec::new();
    let c = w.construction();
    let saved = w.export_ggb(None);
    let labels = |labels: Vec<String>| labels.join(" ");
    match &saved {
        Err(error) => found.push(format!("not saved: {error}")),
        Ok(bytes) => {
            let xml = geo_import::archive::extract_xml(bytes).unwrap();
            let expected: Vec<_> = state.list("slots").iter().map(texts).collect();
            let slots = saved_slots(&xml);
            if slots != expected {
                found.push(format!("slots {slots:?}, not {expected:?}"));
            }
            let expected: Vec<_> = state.list("inputs").iter().map(texts).collect();
            let sliders = c.ids().filter(|&id| c.has_slider_bounds(id));
            let inputs: Vec<_> = sliders
                .map(|id| c.label(id))
                .map(|label| [vec![label.to_owned()], saved_inputs(&xml, label)].concat())
                .filter(|inputs| inputs.len() > 1)
                .collect();
            if inputs != expected {
                found.push(format!("inputs {inputs:?}, not {expected:?}"));
            }
        }
    }
    let mut listed: Vec<String> = w.object_ids().map(|id| plain(c.label(id))).collect();
    let objects: Vec<&[Json]> = state
        .list("objects")
        .iter()
        .map(|object| object.as_array().unwrap().as_slice())
        .collect();
    let label = |object: &[Json]| plain(object[0].as_str().unwrap());
    let mut expected: Vec<String> = objects.iter().map(|object| label(object)).collect();
    if moved {
        listed.sort();
        expected.sort();
    }
    if listed != expected {
        found.push(format!(
            "objects {}, not {}",
            labels(listed),
            labels(expected)
        ));
    }
    for object in objects {
        let label = label(object);
        let Some(id) = w.object_ids().find(|&id| plain(c.label(id)) == label) else {
            continue;
        };
        let value = c.value(id);
        let numbers: Vec<f64> = match value {
            Value::Point { x, y } => vec![x, y],
            Value::Number(number) => vec![number],
            Value::Line { a, b, c } => vec![a, b, c],
            _ => Vec::new(),
        };
        let same = match &object[1..] {
            [] => !value.is_defined() || numbers.iter().any(|number| number.is_nan()),
            [Json::Bool(expected)] => value == Value::Bool(*expected),
            [Json::String(_)] => value.is_defined(),
            expected => {
                let expected: Vec<f64> = expected.iter().filter_map(|n| n.as_f64()).collect();
                expected.len() == numbers.len()
                    && expected
                        .iter()
                        .zip(&numbers)
                        .all(|(a, b)| (a - b).abs() < 1e-9)
            }
        };
        if !same {
            found.push(format!("{label} = {value:?}, not {:?}", &object[1..]));
        }
    }
    found
}

/// Runs a step of a case and returns whether a line was refused.
fn step(w: &mut Workbench, step: &str) -> Result<bool, String> {
    let words: Vec<&str> = step.split(' ').collect();
    match words[..] {
        ["reopen"] => {
            let bytes = w.export_ggb(None).map_err(|error| error.to_string())?;
            let mut opened = Workbench::default();
            opened.load_bytes(&bytes, "saved.ggb").unwrap();
            let losses = opened.file_import_losses();
            *w = opened;
            if losses != (0, 0) {
                return Err(format!("losses {losses:?}"));
            }
        }
        // Nothing to take back or to do again is no error in the reference.
        ["undo"] => drop(w.undo()),
        ["redo"] => drop(w.redo()),
        ["delete", label] => {
            let id = w.construction().id(label).unwrap();
            assert!(w.delete(id));
        }
        ["move", from, to] => {
            return Ok(!w.move_protocol_element(from.parse().unwrap(), to.parse().unwrap()));
        }
        _ => return Ok(w.run_line(step).is_err()),
    }
    Ok(false)
}

#[test]
fn the_outputs_of_root_commands_agree_with_the_recording() {
    let text = include_str!("../../tests/fixtures/output_slots.json");
    let recording: Json = serde_json::from_str(text).unwrap();
    let cases = recording["cases"].as_array().unwrap();
    let (mut report, mut failed) = (String::new(), 0);
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let lines_of = |field: &str| -> Vec<&str> {
            let lines = case[field].as_array().unwrap().iter();
            lines.map(|line| line.as_str().unwrap()).collect()
        };
        let mut w = Workbench::default();
        w.run_grouped(|w| {
            for line in lines_of("script") {
                w.run_line(line)
                    .unwrap_or_else(|e| panic!("{id}: {line}: {e}"));
            }
        });
        let steps = std::iter::once("the script").chain(lines_of("steps"));
        let states = case["states"].as_array().unwrap().iter().map(State);
        let mut lines = Vec::new();
        let mut moved = false;
        for (index, (name, state)) in steps.zip(states).enumerate() {
            let ran = if index == 0 {
                Ok(false)
            } else {
                step(&mut w, name)
            };
            moved =
                name.starts_with("move ") || moved && !["reopen", "undo", "redo"].contains(&name);
            let mut found = differences(&w, &state, moved);
            match ran {
                Err(error) => found.push(error),
                Ok(refused) if refused != state.refused() => {
                    found.push(format!("refused: {refused}"));
                }
                Ok(_) => {}
            }
            if !found.is_empty() {
                lines.push(format!("  {index} {name}: {}", found.join("; ")));
            }
        }
        if !lines.is_empty() {
            failed += 1;
            report.push_str(&format!(
                "{id} {:?}\n{}\n",
                lines_of("script"),
                lines.join("\n")
            ));
        }
    }
    assert!(
        report.is_empty(),
        "{failed} of {} cases differ:\n{report}",
        cases.len()
    );
}
