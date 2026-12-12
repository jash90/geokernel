//! Compares custom tools with what `harness.sh macros` recorded from the
//! reference's `Macro`, `AlgoMacro` and `MacroManager`
//! (tools/ggb-harness/cases/macros).

use geo_app_core::app::App;
use geo_app_core::tool_dialog::{Creation, Made};
use geo_app_core::workbench::Workbench;
use geo_golden::compare::compare_construction_object;
use geo_golden::model::expected_from_json;
use geo_kernel::Kind;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Recording {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    tools: Vec<RecordedTool>,
    steps: Vec<Vec<serde_json::Value>>,
    states: Vec<State>,
    xml: Option<String>,
}

#[derive(Deserialize)]
struct RecordedTool {
    #[serde(default)]
    build: Vec<String>,
    inputs: Option<Vec<String>>,
    #[serde(default)]
    outputs: Vec<String>,
    offered_inputs: Option<Vec<String>>,
    #[serde(default)]
    offered_outputs: Vec<String>,
    #[serde(default)]
    chosen_inputs: Vec<String>,
    #[serde(default)]
    chosen_outputs: Vec<String>,
    failed: Option<Vec<String>>,
    xml: Option<String>,
    saved: Option<String>,
    needed: Option<String>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct State {
    objects: BTreeMap<String, Object>,
    tools: Vec<String>,
    after: usize,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Object {
    value: serde_json::Value,
    visible: bool,
    layer: i32,
    caption: String,
    definition: String,
    /// The saved condition and dynamic colour, when there are any.
    #[serde(default)]
    styled: Vec<String>,
    shown: Option<bool>,
    color: Option<String>,
}

/// The recording, with the version that the desktop application says it has
/// where the headless one names another.
fn recording() -> Recording {
    let text = include_str!("fixtures/macros.json");
    serde_json::from_str(&text.replace("GeoGebra 6.0.936.0-a", "GeoGebra 5.4.936.0-d")).unwrap()
}

fn file(tools: &[RecordedTool]) -> String {
    let saved = tools
        .iter()
        .filter_map(|tool| tool.saved.as_deref().or(tool.xml.as_deref()));
    let mut text = String::from("<geogebra format=\"5.0\">\n");
    saved.for_each(|xml| text.push_str(xml));
    text.push_str("</geogebra>");
    text
}

fn word(step: &[serde_json::Value], at: usize) -> &str {
    step[at].as_str().unwrap()
}

fn step(wb: &mut Workbench, step: &[serde_json::Value]) -> Result<(), String> {
    let id = |wb: &Workbench, label: &str| {
        wb.construction()
            .id(label)
            .ok_or_else(|| format!("no object {label}"))
    };
    match word(step, 0) {
        "run" => {
            let line = word(step, 1);
            match line.starts_with("Set") || line.contains("ToolImage") {
                true => wb.run_command(line)?,
                false => wb.run_line(line)?,
            }
        }
        "move" => {
            let (x, y) = (step[2].as_f64().unwrap(), step[3].as_f64().unwrap());
            let id = id(wb, word(step, 1))?;
            if !wb.construction().value(id).is_defined() {
                return wb.run_line(&format!("{} = ({x}, {y})", word(step, 1)));
            }
            wb.begin_gesture();
            wb.move_point(id, x, y);
            wb.end_gesture();
        }
        "set" => {
            let id = id(wb, word(step, 1))?;
            let value = step[2].as_f64().unwrap();
            if !wb.construction().value(id).is_defined() {
                return wb.run_line(&format!("{} = {value}", word(step, 1)));
            }
            wb.set_number(id, value);
        }
        // the port has no undefined free object: it is defined as one
        "undefine" => {
            let id = id(wb, word(step, 1))?;
            let value = match wb.construction().kind(id) {
                Kind::Point => "(?, ?)",
                _ => "?",
            };
            wb.run_line(&format!("{} = {value}", word(step, 1)))?;
        }
        "delete" => {
            let id = id(wb, word(step, 1))?;
            if !wb.delete(id) {
                return Err("not deleted".into());
            }
        }
        "undo" => drop(wb.undo()),
        "redo" => drop(wb.redo()),
        "update" => {}
        "reload" => {
            let bytes = wb.export_ggb(None).map_err(|e| e.to_string())?;
            let mut again = Workbench::from_script("").unwrap();
            again.load_bytes(&bytes, "again.ggb")?;
            *wb = again;
        }
        "tool-delete" => {
            let used = wb.delete_custom_tools(&[word(step, 1).to_owned()]);
            if let Some(tool) = used.first() {
                return Err(format!("{}: {}", tool.name, tool.needed_types()));
            }
        }
        "tool-rename" => {
            let name = word(step, 2).to_owned();
            wb.edit_custom_tool(word(step, 1), |tool| tool.command = name)?;
        }
        other => panic!("{other}"),
    }
    Ok(())
}

/// The braces of an index say nothing: `A_1` and `A_{1}` are one label.
fn plain(label: &str) -> String {
    label.replace(['{', '}'], "")
}

/// The tags of the saved object with a condition or a dynamic colour.
fn styled(wb: &Workbench, label: &str) -> Vec<String> {
    let bytes = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let start = xml.find(&format!("label=\"{label}\">")).unwrap();
    xml[start..]
        .lines()
        .take_while(|line| !line.contains("</element>"))
        .filter(|line| line.contains("<condition ") || line.contains(" dynamic"))
        .map(|line| line.trim().to_owned())
        .collect()
}

/// Whether the colour is the recorded `rgba(r,g,b,a)`.
fn same_color(wb: &Workbench, id: geo_kernel::kernel::Id, recorded: &str) -> bool {
    let palette = wb.palette();
    let color = palette.color(id);
    let numbers = recorded.trim_start_matches("rgba(");
    let channels = numbers.split(',').take(3);
    [color.r, color.g, color.b]
        .iter()
        .zip(channels)
        .all(|(&own, other)| other.parse::<u8>() == Ok(own))
}

fn differences(wb: &Workbench, state: &State) -> Vec<String> {
    let mut found = Vec::new();
    let c = wb.construction();
    let own: BTreeMap<String, _> = wb
        .object_ids()
        .chain(c.ids().filter(|&id| c.is_named_blank_cell(id)))
        .filter(|&id| !c.label(id).starts_with('\0'))
        .map(|id| (plain(c.label(id)), id))
        .collect();
    for (label, object) in &state.objects {
        let Some(id) = own.get(&plain(label)).copied().or_else(|| {
            // A rejected equation can reserve an empty cell without giving
            // it a dependent object or an algebra row.
            c.id(label).filter(|&id| c.is_blank_cell(id))
        }) else {
            found.push(format!("{label} is missing"));
            continue;
        };
        match expected_from_json(&object.value) {
            Ok(expected) => {
                if let Err(why) = compare_construction_object(&expected, c, id) {
                    found.push(format!("{label}: {why}"));
                }
            }
            Err(why) => found.push(format!("{label}: {why}")),
        }
        let called = state
            .tools
            .iter()
            .any(|tool| object.definition.starts_with(&format!("{tool}(")));
        if called {
            // The headless document does not show a number.
            let number = matches!(object.value["type"].as_str(), Some("number" | "boolean"));
            let visible = object.shown.unwrap_or(object.visible);
            if !number && wb.is_visible(id) != visible {
                found.push(format!("{label}: visible {}", !visible));
            }
            if !object.styled.is_empty() {
                let own = styled(wb, c.label(id));
                if own != object.styled {
                    found.push(format!("{label}: {own:?}, not {:?}", object.styled));
                }
            }
            if let Some(color) = &object.color {
                if !same_color(wb, id, color) {
                    found.push(format!("{label}: not {color}"));
                }
            }
            let saved = wb.saved_style(c.label(id));
            let caption = saved.map_or("", |style| style.caption.as_str());
            if caption != object.caption {
                found.push(format!("{label}: caption {caption}"));
            }
            let layer = i32::from(c.drawing_style(id).layer);
            if layer != object.layer {
                found.push(format!("{label}: layer {layer}, not {}", object.layer));
            }
            let source = c.construction_source(id).unwrap_or_default();
            let spaceless = |text: &str| text.replace([' ', '*'], "");
            if spaceless(source) != spaceless(&object.definition) {
                found.push(format!("{label}: {source}, not {}", object.definition));
            }
        }
    }
    for label in own.keys() {
        if !state.objects.keys().any(|other| plain(other) == *label) {
            found.push(format!("{label} is not recorded"));
        }
    }
    let tools: Vec<&str> = wb
        .custom_tools()
        .iter()
        .map(|tool| tool.command.as_str())
        .collect();
    if tools != state.tools {
        found.push(format!("tools {tools:?}, not {:?}", state.tools));
    }
    found
}

/// The recorded cases that differ, with the reason.
const GAPS: &[(&str, &str)] = &[];

#[test]
fn a_tool_can_move_above_a_tool_it_uses_and_the_export_loads_both() {
    let data = recording();
    let case = data
        .cases
        .iter()
        .find(|case| case.id == "macro-delete-used")
        .unwrap();
    let mut wb = Workbench::default();
    assert!(wb
        .open_custom_tools(file(&case.tools).as_bytes())
        .unwrap()
        .is_empty());
    wb.move_custom_tools(&["Quarter".into()], true).unwrap();
    assert_eq!(wb.custom_tools()[0].command, "Quarter");
    wb.run_line("A = (0, 0)").unwrap();
    wb.run_line("B = (8, 4)").unwrap();
    wb.run_line("Q = Quarter(A, B)").unwrap();
    let c = wb.construction();
    assert_eq!(
        c.value(c.id("Q").unwrap()),
        geo_kernel::Value::Point { x: 2.0, y: 1.0 }
    );

    let bytes = wb.save_custom_tools(&["Quarter".into()]).unwrap();
    let mut reopened = Workbench::default();
    assert!(reopened.open_custom_tools(&bytes).unwrap().is_empty());
    assert_eq!(reopened.custom_tools()[0].command, "Mid");
    assert_eq!(reopened.custom_tools()[1].command, "Quarter");
}

#[test]
fn deleting_an_unused_tool_resets_the_construction_history() {
    let data = recording();
    let case = data
        .cases
        .iter()
        .find(|case| case.id == "macro-delete-used")
        .unwrap();
    let mut wb = Workbench::default();
    assert!(wb
        .open_custom_tools(file(&case.tools).as_bytes())
        .unwrap()
        .is_empty());
    wb.run_line("A = (0, 0)").unwrap();
    assert!(wb.can_undo());
    assert!(wb.delete_custom_tools(&["Quarter".into()]).is_empty());
    assert_eq!(wb.undo_depth(), (0, 0));
    assert!(wb.construction().id("A").is_some());
    assert!(wb.custom_tool("Quarter").is_none());
}

fn picture(_: geo_app_core::toolbar::Item) -> Option<Vec<u8>> {
    geo_kernel::kernel::image::encode_png(1, 1, &[1, 2, 3])
}

fn replay(case: &Case) -> Vec<String> {
    let mut found = Vec::new();
    let mut wb = Workbench::from_script("").unwrap();
    wb.set_scripts_allowed(true);
    wb.tool_pictures = Some(picture);
    match wb.open_custom_tools(file(&case.tools).as_bytes()) {
        Ok(notes) => found.extend(notes.into_iter().map(|note| format!("note: {note}"))),
        Err(why) => found.push(format!("tools: {why}")),
    }
    let made = case.tools.iter().filter(|t| t.text.is_some());
    for (recorded, tool) in made.zip(wb.custom_tools().iter()) {
        if recorded.needed.as_deref() != Some(&tool.needed_types()) {
            found.push(format!(
                "needs {}, not {:?}",
                tool.needed_types(),
                recorded.needed
            ));
        }
        let arguments = |text: &str| text.split_once('[').map(|(_, args)| args.to_owned());
        if recorded.text.as_deref().and_then(arguments) != arguments(&tool.syntax()) {
            found.push(format!("syntax {}, not {:?}", tool.syntax(), recorded.text));
        }
    }
    let mut states = case.states.iter();
    for (index, line) in case.steps.iter().enumerate() {
        let result = step(&mut wb, line);
        let state = states.as_slice().first().filter(|s| s.after == index);
        let Some(state) = state else {
            if let Err(why) = result {
                found.push(format!("step {index} {line:?}: {why}"));
            }
            continue;
        };
        states.next();
        if result.is_err() != state.error.is_some() {
            found.push(format!("step {index}: {result:?}, not {:?}", state.error));
        }
        for difference in differences(&wb, state) {
            found.push(format!("step {index} {line:?}: {difference}"));
        }
    }
    found
}

#[test]
fn tools_agree_with_the_recording() {
    let recording = recording();
    let mut wrong = Vec::new();
    for case in &recording.cases {
        let found = replay(case);
        let gap = GAPS.iter().find(|(id, _)| *id == case.id);
        match (found.is_empty(), gap) {
            (true, Some(_)) => wrong.push(format!("{} agrees now", case.id)),
            (false, None) => {
                wrong.push(format!("{}:\n    {}", case.id, found.join("\n    ")));
            }
            _ => {}
        }
    }
    assert!(
        wrong.is_empty(),
        "{} cases:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_redefined_tool_output_keeps_its_condition_using_inline_geometry() {
    let data = recording();
    let case = data
        .cases
        .iter()
        .find(|c| c.id == "macro-condition")
        .unwrap();
    let tools = file(&case.tools).replace("x(A) &lt; 1", "Distance(C, A) &lt; 3");
    let mut wb = Workbench::default();
    wb.open_custom_tools(tools.as_bytes()).unwrap();
    for line in ["A = (0, 0)", "B = (4, 2)", "M = (0, 1)", "M = Sty(A, B)"] {
        wb.run_line(line).unwrap();
    }
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "condition.ggb")
        .unwrap();
    for mut wb in [wb, reopened] {
        let c = wb.construction();
        let m = c.id("M").unwrap();
        let b = c.id("B").unwrap();
        assert_eq!(c.tool_condition(m), Some(true));
        wb.begin_gesture();
        wb.move_point(b, 10.0, 2.0);
        wb.end_gesture();
        assert_eq!(wb.construction().tool_condition(m), Some(false));
    }
}

#[test]
fn clearing_a_macro_cell_removes_its_other_outputs_and_their_dependents() {
    let data = recording();
    let case = data
        .cases
        .iter()
        .find(|c| c.id == "macro-cell-list")
        .unwrap();
    let mut wb = Workbench::default();
    wb.open_custom_tools(file(&case.tools).as_bytes()).unwrap();
    for line in [
        "A1 = (0, 0)",
        "A2 = (4, 2)",
        "B1 = Two(A1, A2)",
        "p = x(B1)",
        "q = x(C1)",
    ] {
        wb.run_line(line).unwrap();
    }
    assert!(wb.run_line("{B2, C2} = Two[A1, A2]").is_err());
    for label in ["B2", "C2"] {
        let c = wb.construction();
        assert!(c.is_blank_cell(c.id(label).unwrap()));
    }

    let c1 = geo_kernel::spreadsheet::Address::parse("C1").unwrap();
    wb.delete_cells(c1, c1, false).unwrap();
    for label in ["B1", "C1", "p", "q"] {
        assert!(wb.construction().id(label).is_none(), "{label}");
    }
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "cleared.ggb")
        .unwrap();
    for label in ["B1", "C1", "p", "q"] {
        assert!(reopened.construction().id(label).is_none(), "{label}");
    }
    assert!(wb.undo());
    wb.edit_spreadsheet_cell(c1, "").unwrap();
    for label in ["B1", "C1", "p", "q"] {
        assert!(wb.construction().id(label).is_none(), "{label}");
    }
}

/// The commands, expressions and elements of a saved construction.
#[test]
fn images_of_tools_are_saved_as_recorded() {
    let recording = recording();
    let case = recording
        .cases
        .iter()
        .find(|c| c.id == "macro-tool-image-icon");
    let case = case.unwrap();
    let mut wb = Workbench::from_script("").unwrap();
    wb.set_scripts_allowed(true);
    wb.tool_pictures = Some(picture);
    for line in &case.steps {
        let _ = step(&mut wb, line);
    }
    let bytes = wb.export_ggb(None).unwrap();
    let own = geo_import::archive::extract_xml(&bytes).unwrap();
    let images = |xml: &str| -> Vec<Vec<String>> {
        xml.split("<element type=\"image\"")
            .skip(1)
            .map(|element| {
                element
                    .split("</element>")
                    .next()
                    .unwrap_or_default()
                    .lines()
                    .filter(|l| {
                        ["label=", "<startPoint", "<tooltipMode"]
                            .iter()
                            .any(|t| l.contains(t))
                    })
                    .filter(|l| !l.contains("<show"))
                    .map(|l| l.trim().to_owned())
                    .collect()
            })
            .collect()
    };
    assert_eq!(images(&own), images(case.xml.as_deref().unwrap()));
    let count = images(&own).len();
    let mut again = Workbench::default();
    again.load_bytes(&bytes, "again.ggb").unwrap();
    assert_eq!(again.construction().images().len(), count);
}

fn pieces(xml: &str) -> Vec<String> {
    let attribute = |line: &str, name: &str| {
        let (_, rest) = line.split_once(&format!(" {name}=\""))?;
        rest.split('"').next().map(plain)
    };
    let mut found = Vec::new();
    for line in xml.lines().map(str::trim) {
        if line.starts_with("<command") {
            found.push(attribute(line, "name").unwrap_or_default());
        } else if line.starts_with("<expression") {
            found.push(format!("{}=", attribute(line, "label").unwrap_or_default()));
        } else if line.starts_with("<element") {
            found.push(attribute(line, "label").unwrap_or_default());
        }
    }
    found
}

/// What differs when the tool is made here of the objects it was made of.
fn made(tool: &RecordedTool, earlier: &str) -> Result<Vec<String>, String> {
    use geo_import::tools::draft::{DraftError, Texts};
    let mut found = Vec::new();
    let mut wb = Workbench::from_script("").unwrap();
    wb.set_scripts_allowed(true);
    let file = format!("<geogebra>{earlier}</geogebra>");
    wb.open_custom_tools(file.as_bytes())?;
    for line in &tool.build {
        match line.starts_with("Set") {
            true => wb.run_command(line)?,
            false => wb.run_line(line)?,
        }
    }
    let draft = wb.tool_draft()?;
    let label = |label: &String| -> String {
        let spelled = draft.labels().find(|own| plain(own) == plain(label));
        spelled.unwrap_or(label).to_owned()
    };
    let sorted = |labels: &[String]| {
        let mut labels: Vec<String> = labels.iter().map(|l| plain(l)).collect();
        labels.sort();
        labels
    };
    let own_labels: Vec<String> = draft.labels().map(str::to_owned).collect();
    let has: Vec<String> = own_labels
        .iter()
        .filter(|l| draft.has_children(l))
        .cloned()
        .collect();
    let made: Vec<String> = own_labels
        .iter()
        .filter(|l| draft.is_dependent(l))
        .cloned()
        .collect();
    if let Some(offered) = &tool.offered_inputs {
        if sorted(offered) != sorted(&has) {
            found.push(format!("offers {has:?}, not {offered:?}"));
        }
        if sorted(&tool.offered_outputs) != sorted(&made) {
            found.push(format!("offers {made:?}, not {:?}", tool.offered_outputs));
        }
    }
    let outputs: Vec<String> = tool
        .outputs
        .iter()
        .map(label)
        .filter(|l| draft.is_dependent(l))
        .collect();
    let inputs: Vec<String> = match &tool.inputs {
        None => draft.default_inputs(&outputs),
        Some(inputs) => inputs
            .iter()
            .map(label)
            .filter(|l| draft.has_children(l))
            .collect(),
    };
    let plains = |labels: &[String]| labels.iter().map(|l| plain(l)).collect::<Vec<_>>();
    if plains(&inputs) != plains(&tool.chosen_inputs) {
        found.push(format!("inputs {inputs:?}, not {:?}", tool.chosen_inputs));
    }
    if plains(&outputs) != plains(&tool.chosen_outputs) {
        found.push(format!(
            "outputs {outputs:?}, not {:?}",
            tool.chosen_outputs
        ));
    }
    let texts = Texts {
        command: "New".into(),
        name: "New".into(),
        ..Texts::default()
    };
    match (
        draft.create(&inputs, &outputs, &texts, wb.custom_tools()),
        &tool.failed,
    ) {
        (Err(DraftError::NotDependent(label)), Some(shown)) => {
            if !shown
                .iter()
                .any(|text| text.ends_with(&format!(" {label}")))
            {
                found.push(format!("{label} is not dependent, not {shown:?}"));
            }
        }
        (Err(_), Some(_)) => {}
        (Ok(_), Some(shown)) => found.push(format!("made, not {shown:?}")),
        (Err(why), None) => found.push(format!("{why:?}")),
        (Ok(own), None) => {
            let saved = tool.saved.as_deref().unwrap_or_default();
            // a free object is saved here without an expression
            let kept = |xml: &str| -> Vec<String> {
                let mut kept = pieces(xml);
                kept.retain(|piece| {
                    let free = |l: &&String| !draft.is_dependent(l);
                    let label = piece.strip_suffix('=').unwrap_or_default();
                    !own_labels.iter().filter(free).any(|l| plain(l) == label)
                });
                // the element of a helper object without a name
                kept.retain(|piece| !piece.is_empty());
                kept.sort();
                kept
            };
            let (own_pieces, saved) = (kept(&own.xml), kept(saved));
            if own_pieces != saved {
                let own = own_pieces;
                found.push(format!("{own:?}, not {saved:?}"));
            }
            if Some(own.needed_types()) != tool.needed {
                found.push(format!("{}, not {:?}", own.needed_types(), tool.needed));
            }
        }
    }
    Ok(found)
}

#[test]
fn tools_are_made_of_objects_as_recorded() {
    let text = include_str!("fixtures/macros.json");
    let recording: Recording = serde_json::from_str(text).unwrap();
    let mut found = BTreeMap::new();
    let mut count = 0;
    for case in &recording.cases {
        let mut earlier = String::new();
        for tool in &case.tools {
            if !tool.build.is_empty() {
                count += 1;
                let differences = made(tool, &earlier).unwrap_or_else(|why| vec![why]);
                if !differences.is_empty() {
                    found.insert(case.id.as_str(), differences);
                }
            }
            earlier.push_str(
                tool.saved
                    .as_deref()
                    .or(tool.xml.as_deref())
                    .unwrap_or_default(),
            );
        }
    }
    println!("{count} tools, {} differ", found.len());
    for (id, differences) in &found {
        println!("{id}: {}", differences.join("; "));
    }
    let expected: Vec<&str> = MADE_GAPS.iter().map(|(id, _)| *id).collect();
    assert_eq!(found.into_keys().collect::<Vec<_>>(), expected);
}

/// The tools that are made otherwise, with the reason, by case.
const MADE_GAPS: &[(&str, &str)] = &[
    (
        "macro-intersect-both",
        "the points of a typed Intersect get other labels",
    ),
    (
        "macro-intersect-line-moves",
        "the points of a typed Intersect get other labels",
    ),
    (
        "macro-polygon",
        "a typed Polygon without labels has no labelled sides",
    ),
    (
        "macro-polygon-regular",
        "the points of a regular polygon are not inputs of its sides",
    ),
    (
        "macro-polyline-output",
        "the command has only its other name, PolyLine",
    ),
];

/// Opens the files of `dir` in the reference.
fn opened(dir: &std::path::Path) -> std::process::Output {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_owned();
    let (script, dir) = match std::env::var_os("GEOKERNEL_EXPORT_CONTAINER") {
        Some(_) => {
            let inside = dir.strip_prefix(&root).unwrap();
            (
                "linux-x86_64.sh",
                std::path::Path::new("/geokernel").join(inside),
            )
        }
        None => ("harness.sh", dir.to_owned()),
    };
    std::process::Command::new(root.join("tools/ggb-harness").join(script))
        .args(["macros", "--open"])
        .arg(dir)
        .output()
        .expect("run the Java harness")
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn the_reference_opens_saved_tools() {
    let recording = recording();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let dir = root
        .canonicalize()
        .unwrap()
        .join(format!("geokernel-tools-oracle-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut documents: Vec<(_, _, Vec<String>, _)> = Vec::new();
    for case in &recording.cases {
        if GAPS.iter().any(|(id, _)| *id == case.id) {
            continue;
        }
        let mut wb = Workbench::from_script("").unwrap();
        wb.open_custom_tools(file(&case.tools).as_bytes()).unwrap();
        let all: Vec<_> = wb
            .custom_tools()
            .iter()
            .map(|t| t.command.clone())
            .collect();
        if all.is_empty() {
            continue;
        }
        let ggt = wb.save_custom_tools(&all).unwrap();
        // the lines of the script that make objects, on tools read back
        let mut again = Workbench::from_script("").unwrap();
        again.open_custom_tools(&ggt).unwrap();
        let mut lines = Vec::new();
        for line in case.steps.iter().take_while(|s| word(s, 0) == "run") {
            let text = word(line, 1);
            if !text.starts_with("Set") && again.run_line(text).is_ok() {
                lines.push(text);
            }
        }
        let name = case.id.replace('/', "-");
        let path = |extension: &str| dir.join(format!("{name}.{extension}"));
        std::fs::write(path("ggt"), &ggt).unwrap();
        std::fs::write(path("ggt.txt"), lines.join("\n")).unwrap();
        std::fs::write(path("ggb"), again.export_ggb(None).unwrap()).unwrap();
        let lines = lines.into_iter().map(str::to_owned).collect();
        documents.push((path("ggt"), path("ggb"), lines, again));
    }
    // a tool with the name the dialog proposes
    let mut wb = Workbench::from_script("A = (1, 2)\nB = (3, 5)\nM = Midpoint(A, B)\n").unwrap();
    let mut app = App::new(std::mem::take(&mut wb), None);
    let id = app.wb.construction().id("M");
    app.select_only(id);
    assert_eq!(Creation::new(&app).unwrap().finish(&mut app), Made::Done);
    let command = app.wb.custom_tools()[0].command.clone();
    let line = format!("N = {command}(A, M)");
    app.wb.run_line(&line).unwrap();
    let path = |extension: &str| dir.join(format!("proposed.{extension}"));
    let ggt = app.wb.save_custom_tools(&[command]).unwrap();
    std::fs::write(path("ggt"), ggt).unwrap();
    let lines = format!("A = (1, 2)\nB = (3, 5)\nM = Midpoint(A, B)\n{line}");
    std::fs::write(path("ggt.txt"), &lines).unwrap();
    std::fs::write(path("ggb"), app.wb.export_ggb(None).unwrap()).unwrap();
    let lines = lines.lines().map(str::to_owned).collect();
    documents.push((path("ggt"), path("ggb"), lines, app.wb));
    let output = opened(&dir);
    let mut wrong = Vec::new();
    let (mut count, mut objects) = (0, 0);
    if output.status.success() {
        for (ggt, ggb, lines, wb) in &documents {
            // the tools as the reference saves them
            let saved = std::fs::read(format!("{}.saved", ggt.display())).unwrap();
            let mut again = Workbench::from_script("").unwrap();
            let notes = again.open_custom_tools(&saved).unwrap();
            let mut found: Vec<_> = notes.into_iter().map(|n| format!("note: {n}")).collect();
            for line in lines {
                found.extend(again.run_line(line).err());
            }
            let state = std::fs::read(format!("{}.state", ggt.display())).unwrap();
            found.extend(differences(
                &again,
                &serde_json::from_slice(&state).unwrap(),
            ));
            if !found.is_empty() {
                wrong.push(format!("{} back: {}", ggt.display(), found.join("\n    ")));
            }
            for file in [ggt, ggb] {
                count += 1;
                let saved = std::fs::read(format!("{}.state", file.display())).unwrap();
                let state: State = serde_json::from_slice(&saved).unwrap();
                objects += state.objects.len();
                let mut found = differences(wb, &state);
                found.extend(state.error);
                if !found.is_empty() {
                    let name = file.file_name().unwrap().to_string_lossy();
                    wrong.push(format!("{name}:\n    {}", found.join("\n    ")));
                }
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        wrong.is_empty(),
        "{} of {count}:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(count > 100 && objects > 400, "{count} {objects}");
}
