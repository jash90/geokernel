// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/io/MyXMLHandler.java
//   source/shared/common/src/main/java/org/geogebra/common/io/MyXMLio.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Macro.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The custom tools of a file: `geogebra_macro.xml` of a `.ggb` or `.ggt`.

pub mod draft;

use crate::archive::{is_zip, AssetArchive};
use crate::export::ObjectStyle;
use crate::xml::{self, attr, bad, numbered, Element, Item};
use crate::{ImportError, Imported};
use geo_kernel::kernel::tools::{
    find, free_command, InputTest, OutputLook, Tool, ToolInput, ToolOutput, Tools, MAX_BODY_LINES,
    MAX_TOOLS, MAX_TOOL_BYTES,
};
use geo_kernel::kernel::{Construction, Id, Kind};
use geo_kernel::script::saved;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The entry of the tools in an archive.
pub const FILE: &str = "geogebra_macro.xml";

/// Bytes of the tools of one file.
pub const MAX_BYTES: u64 = 32 << 20;

/// What a file has of tools.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    pub tools: Vec<Arc<Tool>>,
    pub notes: Vec<String>,
}

/// `<macro>` of a file before its construction is read.
#[derive(Default)]
struct Raw {
    command: String,
    name: String,
    help: String,
    icon: String,
    show: bool,
    captions: bool,
    view: Option<i32>,
    inputs: Vec<String>,
    outputs: Vec<String>,
    xml: String,
}

fn raw_macro(e: &BytesStart) -> Result<Raw, ImportError> {
    let text = |name| attr(e, name).map(Option::unwrap_or_default);
    let command = text("cmdName")?;
    let name = text("toolName")?;
    Ok(Raw {
        // `Macro.setToolName`: a tool without a name has that of its command
        name: if name.is_empty() || name == "null" {
            command.clone()
        } else {
            name
        },
        help: text("toolHelp").map(|help| if help == "null" { String::new() } else { help })?,
        icon: text("iconFile")?,
        show: attr(e, "showInToolBar")?.is_none_or(|v| v == "true"),
        captions: attr(e, "copyCaptions")?.is_some_and(|v| v == "true"),
        view: attr(e, "viewId")?.and_then(|v| xml::java_int(&v)),
        command,
        ..Raw::default()
    })
}

/// The construction of a tool that an older version of this program saved. Its
/// files name no platform and list the parts of a clipped line from the last
/// to the first.
fn parts_along_path(xml: &str) -> String {
    const COMMAND: &str = "<command name=\"";
    let reversed = |command: &str| -> Option<String> {
        let name = command.split('"').next()?;
        if !matches!(
            name,
            "IntersectPath" | "IntersectionPaths" | "IntersectRegion"
        ) {
            return None;
        }
        let (head, tail) = command.split_once("<output ")?;
        let (tag, rest) = tail.split_once("/>")?;
        let labels: Vec<_> = tag.split('"').skip(1).step_by(2).collect();
        let segment = format!("type=\"segment\" label=\"{}\"", labels.first()?);
        let labels = labels.iter().rev().enumerate();
        let outputs: String = labels.map(|(i, l)| format!(" a{i}=\"{l}\"")).collect();
        xml.contains(&segment)
            .then(|| format!("{head}<output{outputs}/>{rest}"))
    };
    let commands = xml.split(COMMAND);
    let commands: Vec<_> = commands
        .map(|command| reversed(command).map_or(command.into(), std::borrow::Cow::Owned))
        .collect();
    commands.join(COMMAND)
}

/// The `<macro>` elements of the XML of the tools.
fn scan(text: &str) -> Result<Vec<Raw>, ImportError> {
    let mut reader = Reader::from_str(text);
    let mut found: Vec<Raw> = Vec::new();
    let mut current: Option<Raw> = None;
    let mut names_platform = false;
    loop {
        let before = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(bad)?;
        let (e, empty) = match &event {
            Event::Start(e) => (e, false),
            Event::Empty(e) => (e, true),
            Event::End(e) => {
                if e.name().as_ref() == "macro" {
                    if let Some(raw) = current.take() {
                        found.push(raw);
                    }
                }
                continue;
            }
            Event::Eof => break,
            _ => continue,
        };
        match (e.name().as_ref(), &mut current) {
            ("geogebra", None) => {
                names_platform = attr(e, "platform")?.is_some() || attr(e, "version")?.is_some();
            }
            ("macro", None) if !empty => {
                if found.len() >= MAX_TOOLS {
                    return Err(ImportError::TooManyItems);
                }
                current = Some(raw_macro(e)?);
            }
            ("macroInput", Some(raw)) => raw.inputs = numbered(e, "macroInput")?,
            ("macroOutput", Some(raw)) => raw.outputs = numbered(e, "macroOutput")?,
            ("construction", Some(raw)) => {
                if !empty {
                    let name = e.to_end().into_owned();
                    reader.read_to_end(name.name()).map_err(bad)?;
                }
                let end = reader.buffer_position() as usize;
                raw.xml = text.get(before..end).unwrap_or_default().to_owned();
                if !names_platform {
                    raw.xml = parts_along_path(&raw.xml);
                }
            }
            _ => {}
        }
    }
    Ok(found)
}

/// The tools of a `.ggt` or `.ggb` archive, or of the bare XML of tools.
/// `earlier` are the tools the document has; the new ones get free names
/// and can run them.
pub fn read(bytes: &[u8], earlier: &Tools) -> Result<Library, ImportError> {
    let mut weight = 0;
    if !is_zip(bytes) {
        if bytes.len() as u64 > MAX_BYTES {
            return Err(ImportError::TooLarge);
        }
        let text = std::str::from_utf8(bytes).map_err(bad)?;
        return library(text, None, earlier, &mut weight);
    }
    let (archive, _) = AssetArchive::index(bytes);
    let text = archive.tools()?;
    if text.is_empty() {
        return Err(ImportError::MissingXml);
    }
    let text = String::from_utf8(text).map_err(bad)?;
    library(&text, Some(&archive), earlier, &mut weight)
}

/// Adds the saved tools `text` to `earlier`, charging them to `weight`.
pub(crate) fn library(
    text: &str,
    archive: Option<&AssetArchive<'_>>,
    earlier: &Tools,
    weight: &mut usize,
) -> Result<Library, ImportError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut tools: Vec<Arc<Tool>> = earlier.to_vec();
    let known = tools.len();
    let mut library = Library::default();
    let mut uid = free_uid(&tools);
    for raw in scan(text)? {
        let name = crate::convert::quote(&raw.command);
        let command = free_command(&tools, &raw.command);
        match tool(
            raw,
            command,
            uid,
            archive,
            &tools,
            weight,
            &mut library.notes,
        ) {
            Ok(tool) => {
                let mut scratch = Construction::new();
                scratch.set_tools(Arc::new(tools.clone()));
                match scratch.add_tool(Arc::new(tool)) {
                    Ok(()) => {
                        tools.clone_from(scratch.tools());
                        uid = uid.saturating_add(1);
                    }
                    Err(reason) => library.notes.push(format!("tool `{name}`: {reason}")),
                }
            }
            Err(ToolError::Tool(reason)) => {
                library.notes.push(format!("tool `{name}`: {reason}"));
            }
            Err(ToolError::File(error)) => return Err(error),
        }
    }
    library.tools = tools.split_off(known);
    Ok(library)
}

/// A number no tool of `tools` has.
pub fn free_uid(tools: &[Arc<Tool>]) -> u32 {
    let after = |tool: &Arc<Tool>| tool.uid.saturating_add(1);
    tools.iter().map(after).max().unwrap_or(0)
}

enum ToolError {
    /// The tool is left out.
    Tool(String),
    /// The file is refused.
    File(ImportError),
}

impl From<ImportError> for ToolError {
    fn from(error: ImportError) -> Self {
        match error {
            ImportError::TooLarge
            | ImportError::TooManyItems
            | ImportError::TooDeep
            | ImportError::TooManyArguments(_)
            | ImportError::AttributeTooLong => Self::File(error),
            error => Self::Tool(error.to_string()),
        }
    }
}

impl From<String> for ToolError {
    fn from(reason: String) -> Self {
        Self::Tool(reason)
    }
}

fn tool(
    raw: Raw,
    command: String,
    uid: u32,
    archive: Option<&AssetArchive<'_>>,
    earlier: &[Arc<Tool>],
    weight: &mut usize,
    notes: &mut Vec<String>,
) -> Result<Tool, ToolError> {
    if !is_command(&command) {
        return Err(format!(
            "`{}` is not a command name",
            crate::convert::quote(&command)
        )
        .into());
    }
    if raw.xml.len() > MAX_TOOL_BYTES {
        return Err("the tool is too large".to_string().into());
    }
    let mut doc = xml::parse_with_weight(&format!("<geogebra>{}</geogebra>", raw.xml), *weight)?;
    *weight = doc.weight;
    let mut kinds = BTreeMap::new();
    let mut max_layer = 0;
    for item in &doc.items {
        if let Item::Element(el) = item {
            kinds.insert(el.label.clone(), el.kind.clone());
            max_layer = max_layer.max(el.layer);
        }
    }
    let mut inputs = Vec::new();
    for label in &raw.inputs {
        let kind = kinds
            .get(label)
            .ok_or_else(|| format!("the input `{}` is missing", crate::convert::quote(label)))?;
        let test = InputTest::from_xml(kind)
            .ok_or_else(|| format!("an input of the type `{}`", crate::convert::quote(kind)))?;
        inputs.push(ToolInput {
            label: label.clone(),
            test,
            type_name: String::new(),
        });
    }
    let labels: BTreeSet<String> = raw.inputs.iter().cloned().collect();
    if labels.len() != raw.inputs.len()
        || raw.outputs.iter().any(|output| labels.contains(output))
        || raw.outputs.iter().collect::<BTreeSet<_>>().len() != raw.outputs.len()
    {
        return Err("an object is named twice as input or output"
            .to_string()
            .into());
    }
    // the reader of a tool does not know the document's settings
    doc.settings = crate::Settings::default();
    let (converted, kernel) =
        crate::convert::convert_tool(doc, archive, Arc::new(earlier.to_vec()), Some(&labels))?;
    for input in &mut inputs {
        input.type_name = type_name(&kernel, &input.label, input.test);
    }
    let mut outputs = Vec::new();
    for label in raw.outputs {
        let id = kernel.id(&label).ok_or_else(|| {
            converted
                .skipped
                .iter()
                .find(|s| s.label == label)
                .map_or_else(
                    || format!("the output `{}` is missing", crate::convert::quote(&label)),
                    |s| {
                        format!(
                            "the output `{}`: {}",
                            crate::convert::quote(&label),
                            s.reason
                        )
                    },
                )
        })?;
        let test = test_of(kernel.kind(id));
        let mut look = look(&converted, &label);
        if look != OutputLook::default() {
            look.initial = kernel.tool_look_values(&look);
        }
        outputs.push(ToolOutput {
            type_name: test.map_or_else(String::new, |test| type_name(&kernel, &label, test)),
            // a tool of 3.2 or older hides its angles and shows the rest
            hidden: if raw.captions {
                converted.hidden.contains(&label)
            } else {
                test == Some(InputTest::Angle)
            },
            look,
            label,
        });
    }
    let body = body(&converted.script, &labels, &outputs);
    if body.len() > MAX_BODY_LINES {
        return Err("the tool is too large".to_string().into());
    }
    let uses = uses(&body, earlier);
    let mut icon_data: Arc<[u8]> = Arc::from([]);
    if !raw.icon.is_empty() {
        match archive.map(|archive| archive.image_bytes(&raw.icon)) {
            Some(Ok(bytes)) => icon_data = bytes.into(),
            Some(Err(reason)) => notes.push(format!(
                "icon of the tool `{}`: {}",
                crate::convert::quote(&command),
                crate::convert::quote(&reason)
            )),
            None => {}
        }
    }
    Ok(Tool {
        command,
        name: raw.name,
        help: raw.help,
        icon: raw.icon,
        icon_data,
        show_in_toolbar: raw.show,
        copy_captions: raw.captions,
        view: raw.view,
        max_layer,
        inputs,
        outputs,
        body,
        uses,
        xml: raw.xml.into(),
        uid,
    })
}

/// What shows and colours the output `label` of a tool.
fn look(converted: &Imported, label: &str) -> OutputLook {
    let condition = converted
        .conditions
        .iter()
        .find(|(owner, _)| owner == label);
    let mut look = OutputLook {
        condition: condition.map_or_else(String::new, |(_, source)| source.clone()),
        ..OutputLook::default()
    };
    let style = converted.object_styles.get(label);
    if let Some(color) = style.and_then(|style| style.dynamic_color.as_deref()) {
        look.channels = [
            color.red.clone(),
            color.green.clone(),
            color.blue.clone(),
            color.alpha.clone().unwrap_or_default(),
        ];
        look.space = color.space.clamp(0, 2) as u8;
    }
    look
}

/// How the outputs of `tool` look, in their order: what
/// `AlgoMacro.createOutputObjects` copies (`setVisualStyle`, and the caption
/// of a tool that copies captions). `None` for an output without a style.
pub fn output_styles(tool: &Tool) -> Vec<Option<ObjectStyle>> {
    let text = format!("<geogebra>{}</geogebra>", tool.xml);
    let doc = xml::parse_with_weight(&text, 0).unwrap_or_default();
    let style = |output: &ToolOutput| {
        let el = doc.items.iter().find_map(|item| match item {
            Item::Element(el) if el.label == output.label => Some(el),
            _ => None,
        })?;
        let saved = &el.object_style;
        Some(ObjectStyle {
            caption: if tool.copy_captions {
                el.caption.clone()
            } else {
                String::new()
            },
            show_label: el.label_shown,
            label_mode: saved.label_mode,
            tooltip_mode: saved.tooltip_mode,
            color: saved.color,
            alpha: saved.alpha,
            fill: saved.fill.clone(),
            line: saved.line,
            point_size: saved.point_size,
            point_style: saved.point_style,
            decoration: saved.decoration,
            ends: saved.ends,
            head_style: saved.head_style,
            arc_size: saved.arc_size,
            fixed: saved.fixed,
            auxiliary: saved.auxiliary,
            selection_allowed: saved.selection_allowed,
            emphasize_right_angle: saved.emphasize_right_angle,
            ..ObjectStyle::default()
        })
    };
    tool.outputs.iter().map(style).collect()
}

/// Whether a tool can have `name` as its command.
pub fn is_command(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_alphabetic)
        && name.len() <= 256
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// The construction of a tool with the calls of the tool `from` made calls
/// of `to`.
pub fn renamed_in(xml: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(at) = rest.find(from) {
        let (before, tail) = rest.split_at(at);
        let after = &tail[from.len()..];
        let starts = !before
            .chars()
            .next_back()
            .is_some_and(|ch| ch.is_alphanumeric() || ch == '_');
        let called = starts
            && (after.starts_with(['(', '['])
                || before.ends_with("<command name=\"") && after.starts_with('"'));
        out.push_str(before);
        out.push_str(if called { to } else { from });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The lines the outputs need, without the definitions of the inputs.
fn body(script: &[String], inputs: &BTreeSet<String>, outputs: &[ToolOutput]) -> Vec<String> {
    let mut needed = BTreeSet::new();
    for output in outputs {
        needed.insert(output.label.clone());
        needed.extend(names(&output.look.condition));
        output
            .look
            .channels
            .iter()
            .for_each(|channel| needed.extend(names(channel)));
    }
    let mut kept = Vec::new();
    for line in script.iter().rev() {
        if let Some(Ok(property)) = saved::parse(line) {
            if property.label().is_some_and(|label| needed.contains(label)) {
                kept.push(line.clone());
            }
            continue;
        }
        let made = defined(line);
        if made.iter().any(|label| inputs.contains(label))
            || !made.iter().any(|label| needed.contains(label))
        {
            continue;
        }
        needed.extend(names(line));
        kept.push(line.clone());
    }
    kept.reverse();
    kept.retain(|line| {
        saved::parse(line).is_none_or(|property| {
            property.is_ok_and(|p| p.label().is_some_and(|label| !inputs.contains(label)))
        })
    });
    kept
}

/// The labels a line of the script defines or, for a directive, sets.
fn defined(line: &str) -> Vec<String> {
    let head = match line.strip_prefix('{') {
        Some(slots) => slots.split_once("} =").map_or(slots, |(head, _)| head),
        None => match line.strip_prefix('$') {
            Some(directive) => directive
                .split_once('(')
                .map_or("", |(_, args)| args.split([',', ')']).next().unwrap_or("")),
            None => {
                let end = line.find(['=', ':']).unwrap_or(0);
                let head = &line[..end];
                head.split_once('(').map_or(head, |(head, _)| head)
            }
        },
    };
    if line.starts_with('{') {
        names(head).into_iter().collect()
    } else {
        vec![head.trim().to_owned()]
    }
}

/// Every name in a line, whatever it stands for.
fn names(line: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut name = String::new();
    let mut index = false;
    for ch in line.chars().chain([' ']) {
        let part = ch.is_alphanumeric() || matches!(ch, '_' | '\'' | '\u{2032}');
        if part || (ch == '{' && name.ends_with('_')) || (ch == '}' && index) {
            index = ch == '{' || index && ch != '}';
            name.push(ch);
        } else if !name.is_empty() {
            found.insert(std::mem::take(&mut name));
            index = false;
        }
    }
    found
}

/// The tools of `earlier` a body names.
fn uses(body: &[String], earlier: &[Arc<Tool>]) -> Vec<(String, u32)> {
    if earlier.is_empty() {
        return Vec::new();
    }
    let mut found = BTreeMap::new();
    for line in body {
        for name in names(line) {
            if let Some(tool) = find(earlier, &name) {
                found.insert(name.to_lowercase(), tool.uid);
            }
        }
    }
    found.into_iter().collect()
}

fn test_of(kind: Kind) -> Option<InputTest> {
    Some(match kind {
        Kind::Point => InputTest::Point,
        Kind::Line => InputTest::Line,
        Kind::Segment => InputTest::Segment,
        Kind::Ray => InputTest::Ray,
        Kind::Circle | Kind::Conic => InputTest::Conic,
        Kind::Arc | Kind::Sector => InputTest::ConicPart,
        Kind::Number => InputTest::Number,
        Kind::Angle => InputTest::Angle,
        Kind::Vector => InputTest::Vector,
        Kind::Boolean => InputTest::Boolean,
        Kind::Function => InputTest::Function,
        Kind::FunctionNVar => InputTest::FunctionNVar,
        Kind::Text => InputTest::Text,
        Kind::Polygon => InputTest::Polygon,
        Kind::PolyLine => InputTest::PolyLine,
        Kind::List => InputTest::List,
        Kind::Locus => InputTest::Locus,
        Kind::Curve => InputTest::Curve,
        Kind::ImplicitCurve => InputTest::ImplicitCurve,
        _ => return None,
    })
}

/// `GeoElement.translatedTypeString` of an input.
fn type_name(c: &Construction, label: &str, test: InputTest) -> String {
    let id = c.id(label);
    let name = match test {
        InputTest::Point => "Point",
        InputTest::Number => "Number",
        InputTest::Angle => "Angle",
        InputTest::Boolean => "Boolean Value",
        InputTest::Text => "Text",
        InputTest::Line => "Line",
        InputTest::Segment => "Segment",
        InputTest::Ray => "Ray",
        InputTest::Vector => "Vector",
        InputTest::Conic | InputTest::ConicPart => id.map_or("Circle", |id| conic_name(c, id)),
        InputTest::Function => "Function",
        InputTest::FunctionNVar => "Multivariable Function",
        InputTest::ImplicitCurve => "Implicit Curve",
        InputTest::Curve => "Curve",
        InputTest::List => "List",
        InputTest::Polygon => match id.map(|id| c.vertices(id).count()) {
            Some(3) => "Triangle",
            Some(4) => "Quadrilateral",
            Some(5) => "Pentagon",
            Some(6) => "Hexagon",
            _ => "Polygon",
        },
        InputTest::PolyLine => "Polyline",
        InputTest::Locus => "Locus",
        InputTest::PenStroke => "PenStroke",
        InputTest::Image => "Image",
        InputTest::Button => "Button",
        InputTest::InputBox => "Input Box",
    };
    name.to_owned()
}

fn conic_name(c: &Construction, id: Id) -> &'static str {
    use geo_kernel::algo::conic_nd::ConicType;
    if c.kind(id) == Kind::Circle {
        return "Circle";
    }
    match c.conic(id).map(|data| data.ty) {
        Some(ConicType::Ellipse) => "Ellipse",
        Some(ConicType::Hyperbola) => "Hyperbola",
        Some(ConicType::Parabola) => "Parabola",
        _ => "Circle",
    }
}

/// The equation of a conic whose file has only the `<matrix>`.
pub(crate) fn conic_line(label: &str, [a, b, c, d, e, f]: [f64; 6]) -> String {
    format!(
        "{label}: ({a}) x^2 + ({b}) y^2 + ({c}) + (2 * ({d})) x y + (2 * ({e})) x \
         + (2 * ({f})) y = 0"
    )
}

/// A free object for an input that has no definition of its own in the
/// file (`Macro.initMacroConstruction` leaves a dependent input without
/// its command).
pub(crate) fn sample(el: &Element) -> Option<String> {
    let label = &el.label;
    let numbers = |texts: &[String]| -> Option<Vec<f64>> {
        texts
            .iter()
            .map(|text| text.trim().parse::<f64>().ok().filter(|v| v.is_finite()))
            .collect()
    };
    Some(match el.kind.as_str() {
        "line" => {
            let coords = numbers(el.coords.as_ref()?).unwrap_or_else(|| vec![1.0, 1.0, 0.0]);
            let [a, b, c] = coords[..] else {
                return None;
            };
            let [a, b] = if a == 0.0 && b == 0.0 {
                [1.0, 1.0]
            } else {
                [a, b]
            };
            format!("{label}: ({a}) x + ({b}) y + ({c}) = 0")
        }
        "conic" => {
            let m = el.matrix.as_ref().and_then(|m| numbers(m));
            match m.as_deref() {
                Some(&[a, b, c, d, e, f]) => conic_line(label, [a, b, c, d, e, f]),
                _ => format!("{label}: x^2 + y^2 = 1"),
            }
        }
        "conicpart" => format!("{label} = CircularArc((0, 0), (1, 0), (0, 1))"),
        "segment" => format!("{label} = Segment((0, 0), (1, 0))"),
        "ray" => format!("{label} = Ray((0, 0), (1, 0))"),
        "polygon" => format!("{label} = $polygon((0, 0), (1, 0), (0, 1))"),
        "polyline" => format!("{label} = Polyline((0, 0), (1, 0), (0, 1))"),
        "function" => format!("{label}(x) = x"),
        "functionnvar" => format!("{label}(x, y) = x + y"),
        "curvecartesian" => format!("{label} = Curve(t, t, t, 0, 1)"),
        "list" => format!("{label} = {{}}"),
        "implicitpoly" => format!("{label}: x^3 + y^3 = 1"),
        "numeric" => format!("{label} = 1"),
        "angle" => format!("{label} = 45°"),
        "point" => format!("{label} = $point(0, 0)"),
        "vector" => format!("{label} = $vector(1, 1)"),
        "text" => format!("{label} = \"\""),
        "boolean" => format!("{label} = true"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_keep_indices_and_primes() {
        let found = names("{A_{1}, B'} = Intersect(c_{12}, $arg(x))");
        for name in ["A_{1}", "B'", "Intersect", "c_{12}", "arg", "x"] {
            assert!(found.contains(name), "{name}: {found:?}");
        }
    }

    #[test]
    fn lines_know_the_labels_they_define() {
        assert_eq!(defined("M = Midpoint(A, B)"), ["M"]);
        assert_eq!(defined("f(x) = x^2"), ["f"]);
        assert_eq!(defined("g: 2x + y = 1"), ["g"]);
        assert_eq!(defined("$angleStyle(a, 1)"), ["a"]);
        assert_eq!(defined("{P, , Q} = Intersect(f, c)"), ["P", "Q"]);
    }
}
