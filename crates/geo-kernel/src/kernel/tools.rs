// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Macro.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/MacroManager.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/MacroProcessor.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/TestGeo.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Custom tools (macros): the tools of a document and the scope their
//! bodies run in. A call makes the objects of the body anonymously in the
//! same construction; see `script::tools`.

use super::appearance::Channel;
use super::{Construction, Id, Kind, ProtocolEntry};
use crate::kernel::control::{decode_text, encode_text};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

/// Tools of a document.
pub const MAX_TOOLS: usize = 1_000;
/// Lines of the body of a tool.
pub const MAX_BODY_LINES: usize = 10_000;
/// Inputs or outputs of a tool.
pub const MAX_PORTS: usize = 1_000;
/// Bytes of a tool as it is saved.
pub const MAX_TOOL_BYTES: usize = 8 << 20;
/// Bytes of all tools of a document.
pub const MAX_TOOLS_BYTES: usize = 64 << 20;
/// Bytes of the icon of a tool.
pub const MAX_ICON_BYTES: usize = 2 << 20;

/// What an input of a tool takes (`TestGeo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputTest {
    Point,
    Number,
    Angle,
    Boolean,
    Text,
    Line,
    Segment,
    Ray,
    Vector,
    Conic,
    ConicPart,
    Function,
    FunctionNVar,
    ImplicitCurve,
    Curve,
    List,
    Polygon,
    PolyLine,
    Locus,
    PenStroke,
    Image,
    Button,
    InputBox,
}

const TESTS: [(InputTest, &str); 23] = [
    (InputTest::Point, "point"),
    (InputTest::Number, "numeric"),
    (InputTest::Angle, "angle"),
    (InputTest::Boolean, "boolean"),
    (InputTest::Text, "text"),
    (InputTest::Line, "line"),
    (InputTest::Segment, "segment"),
    (InputTest::Ray, "ray"),
    (InputTest::Vector, "vector"),
    (InputTest::Conic, "conic"),
    (InputTest::ConicPart, "conicpart"),
    (InputTest::Function, "function"),
    (InputTest::FunctionNVar, "functionnvar"),
    (InputTest::ImplicitCurve, "implicitpoly"),
    (InputTest::Curve, "curvecartesian"),
    (InputTest::List, "list"),
    (InputTest::Polygon, "polygon"),
    (InputTest::PolyLine, "polyline"),
    (InputTest::Locus, "locus"),
    (InputTest::PenStroke, "penstroke"),
    (InputTest::Image, "image"),
    (InputTest::Button, "button"),
    (InputTest::InputBox, "textfield"),
];

impl InputTest {
    /// The test of an input of the element type `kind` of a file
    /// (`TestGeo.getSpecificTest`).
    pub fn from_xml(kind: &str) -> Option<Self> {
        TESTS
            .iter()
            .find(|(_, name)| *name == kind)
            .map(|(test, _)| *test)
    }

    pub fn xml_name(self) -> &'static str {
        TESTS
            .iter()
            .find(|(test, _)| *test == self)
            .map_or("", |(_, name)| name)
    }

    /// Whether an object of this kind is an input (`TestGeo.check`).
    pub fn accepts(self, kind: Kind) -> bool {
        match self {
            Self::Point => kind == Kind::Point,
            Self::Number => matches!(kind, Kind::Number | Kind::Angle),
            Self::Angle => kind == Kind::Angle,
            Self::Boolean => kind == Kind::Boolean,
            Self::Text => kind == Kind::Text,
            Self::Line => matches!(kind, Kind::Line | Kind::Segment | Kind::Ray),
            Self::Segment => kind == Kind::Segment,
            Self::Ray => kind == Kind::Ray,
            Self::Vector => kind == Kind::Vector,
            Self::Conic => {
                matches!(kind, Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector)
            }
            Self::ConicPart => matches!(kind, Kind::Arc | Kind::Sector),
            Self::Function => kind == Kind::Function,
            Self::FunctionNVar => kind == Kind::FunctionNVar,
            Self::ImplicitCurve => kind == Kind::ImplicitCurve,
            Self::Curve => kind == Kind::Curve,
            Self::List => kind == Kind::List,
            Self::Polygon => kind == Kind::Polygon,
            Self::PolyLine => kind == Kind::PolyLine,
            Self::Locus => kind == Kind::Locus,
            Self::PenStroke => kind == Kind::PenStroke,
            Self::Image => kind == Kind::Image,
            Self::Button => kind == Kind::Button,
            Self::InputBox => kind == Kind::InputBox,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolInput {
    pub label: String,
    pub test: InputTest,
    /// The type as the help text names it.
    pub type_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolOutput {
    pub label: String,
    /// Hidden in the tool, so hidden in every document that runs it.
    pub hidden: bool,
    /// The type as the help text names it.
    pub type_name: String,
    pub look: OutputLook,
}

/// What shows and colours an output: expressions over the objects of the
/// tool, empty for none (`GeoElement.setAdvancedVisualStyleCopy`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutputLook {
    pub condition: String,
    /// Red, green, blue and opacity of a dynamic colour.
    pub channels: [String; 4],
    /// The colour space of the channels.
    pub space: u8,
    /// For a tool of 3.2 or older, which copies the condition and the colour
    /// once (`AlgoMacro.createOutputObjects`): their values in the saved
    /// construction of the tool, the condition as 1 or 0 and then the four
    /// channels, empty for none. Empty for a newer tool.
    pub initial: Vec<String>,
}

impl OutputLook {
    fn is_empty(&self) -> bool {
        self.condition.is_empty() && self.channels.iter().all(String::is_empty)
    }

    fn bytes(&self) -> usize {
        self.condition.len()
            + self.channels.iter().map(String::len).sum::<usize>()
            + self.initial.iter().map(|v| v.len() + 1).sum::<usize>()
    }

    /// The saved colour space, followed by the initial values.
    fn space_field(&self) -> String {
        let mut field = self.space.to_string();
        for value in &self.initial {
            field.push(';');
            field.push_str(value);
        }
        field
    }

    fn parse_space_field(field: &str) -> Option<(u8, Vec<String>)> {
        let mut parts = field.split(';');
        let space = parts.next()?.parse().ok()?;
        let initial: Vec<String> = parts.map(str::to_owned).collect();
        (initial.is_empty() || initial.len() == 5).then_some((space, initial))
    }
}

/// The last run of a tool of 3.2 or older: its construction keeps the
/// inputs of that run (`AlgoMacro.compute`).
#[derive(Clone, Debug)]
pub(super) struct LastRun {
    start: usize,
    depth: usize,
    inputs: Arc<[Id]>,
    outputs: Arc<[Id]>,
}

/// The [`OutputLook`] of the output of a run.
pub(crate) struct RunLook {
    condition: Option<Channel>,
    pub(super) channels: [Option<Channel>; 4],
    pub(super) space: u8,
}

/// A custom tool.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tool {
    /// The command that runs it.
    pub command: String,
    pub name: String,
    pub help: String,
    /// The image of the button, an entry of the archive.
    pub icon: String,
    /// The bytes of the image, empty when there are none.
    pub icon_data: Arc<[u8]>,
    pub show_in_toolbar: bool,
    /// Whether outputs take the captions (and the style) of the tool.
    pub copy_captions: bool,
    pub view: Option<i32>,
    pub inputs: Vec<ToolInput>,
    pub outputs: Vec<ToolOutput>,
    /// The definitions of the objects between inputs and outputs.
    pub body: Vec<String>,
    /// The tools the body runs, by the names it uses.
    pub uses: Vec<(String, u32)>,
    /// The saved construction of the tool, as it was read.
    pub xml: Arc<str>,
    /// Names the tool through renaming and reordering; set when registered.
    pub uid: u32,
}

impl Tool {
    /// `Macro.getNeededTypesString`.
    pub fn needed_types(&self) -> String {
        let types: Vec<&str> = self.inputs.iter().map(|i| i.type_name.as_str()).collect();
        types.join(", ")
    }

    /// `Macro.toString`: the syntax of the command.
    pub fn syntax(&self) -> String {
        let mut out = format!("{}[", self.command);
        for (i, input) in self.inputs.iter().enumerate() {
            out.push_str(if i == 0 { " <" } else { ", <" });
            out.push_str(&input.type_name);
            out.push('>');
        }
        out.push_str(" ]");
        out
    }

    /// `Macro.getToolHelp`: the text of the button.
    pub fn help_text(&self) -> String {
        if self.help.is_empty() {
            self.syntax()
        } else {
            self.help.clone()
        }
    }

    /// What the tool takes of [`MAX_TOOLS_BYTES`].
    pub fn bytes(&self) -> usize {
        self.xml.len()
            + self.icon_data.len()
            + self.body.iter().map(String::len).sum::<usize>()
            + self.outputs.iter().map(|o| o.look.bytes()).sum::<usize>()
            + 256
    }

    fn fields(&self) -> Vec<String> {
        let mut fields = vec![
            self.command.clone(),
            self.name.clone(),
            self.help.clone(),
            self.icon.clone(),
            self.show_in_toolbar.to_string(),
            self.copy_captions.to_string(),
            self.view.map(|v| v.to_string()).unwrap_or_default(),
            self.uid.to_string(),
            self.inputs.len().to_string(),
            self.outputs.len().to_string(),
            self.uses.len().to_string(),
            self.xml.to_string(),
            hex(&self.icon_data),
        ];
        for input in &self.inputs {
            fields.push(input.label.clone());
            fields.push(input.test.xml_name().to_owned());
            fields.push(input.type_name.clone());
        }
        for output in &self.outputs {
            fields.push(output.label.clone());
            fields.push(output.hidden.to_string());
            fields.push(output.type_name.clone());
            fields.push(output.look.condition.clone());
            fields.extend(output.look.channels.iter().cloned());
            fields.push(output.look.space_field());
        }
        for (name, uid) in &self.uses {
            fields.push(name.clone());
            fields.push(uid.to_string());
        }
        fields.extend(self.body.iter().cloned());
        fields
    }

    /// Reads the directive that [`fmt::Display`] writes.
    pub fn parse(line: &str) -> Option<Result<Self, String>> {
        let body = line.strip_prefix("$tool(")?;
        Some((|| {
            let text = body.strip_suffix(')').ok_or("unfinished tool")?;
            if text.len() > 8 * MAX_TOOL_BYTES {
                return Err("the tool is too large".to_string());
            }
            Self::from_fields(&decode_text(text)?).ok_or_else(|| "invalid saved tool".into())
        })())
    }

    fn from_fields(text: &str) -> Option<Self> {
        let mut rest = text;
        let mut next = || -> Option<String> {
            let (length, tail) = rest.split_once(':')?;
            let length: usize = length.parse().ok()?;
            let field = tail.get(..length)?;
            rest = tail.get(length..)?;
            Some(field.to_owned())
        };
        let mut tool = Tool {
            command: next()?,
            name: next()?,
            help: next()?,
            icon: next()?,
            show_in_toolbar: next()?.parse().ok()?,
            copy_captions: next()?.parse().ok()?,
            view: match next()?.as_str() {
                "" => None,
                view => Some(view.parse().ok()?),
            },
            uid: next()?.parse().ok()?,
            ..Tool::default()
        };
        let inputs: usize = next()?.parse().ok()?;
        let outputs: usize = next()?.parse().ok()?;
        let uses: usize = next()?.parse().ok()?;
        if inputs > MAX_PORTS || outputs > MAX_PORTS || uses > MAX_TOOLS {
            return None;
        }
        tool.xml = next()?.into();
        tool.icon_data = unhex(&next()?)?.into();
        for _ in 0..inputs {
            tool.inputs.push(ToolInput {
                label: next()?,
                test: InputTest::from_xml(&next()?)?,
                type_name: next()?,
            });
        }
        for _ in 0..outputs {
            let (label, hidden, type_name) = (next()?, next()?.parse().ok()?, next()?);
            let (condition, channels) = (next()?, [next()?, next()?, next()?, next()?]);
            let (space, initial) = OutputLook::parse_space_field(&next()?)?;
            tool.outputs.push(ToolOutput {
                label,
                hidden,
                type_name,
                look: OutputLook {
                    condition,
                    channels,
                    space,
                    initial,
                },
            });
        }
        for _ in 0..uses {
            tool.uses.push((next()?, next()?.parse().ok()?));
        }
        while let Some(line) = next() {
            if tool.body.len() >= MAX_BODY_LINES {
                return None;
            }
            tool.body.push(line);
        }
        rest.is_empty().then_some(tool)
    }
}

impl fmt::Display for Tool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = String::new();
        for field in self.fields() {
            text.push_str(&field.len().to_string());
            text.push(':');
            text.push_str(&field);
        }
        write!(f, "$tool({})", encode_text(&text))
    }
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        text.push(DIGITS[usize::from(byte >> 4)] as char);
        text.push(DIGITS[usize::from(byte & 15)] as char);
    }
    text
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || text.len() > 2 * MAX_ICON_BYTES {
        return None;
    }
    let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let (pairs, _) = text.as_bytes().as_chunks::<2>();
    pairs
        .iter()
        .map(|pair| Some(digit(pair[0])? << 4 | digit(pair[1])?))
        .collect()
}

/// The tools of a document, in the order of their buttons.
pub type Tools = Arc<Vec<Arc<Tool>>>;

/// The tool a list of tools has for a command (`MacroManager.getMacro`).
pub fn find<'a>(tools: &'a [Arc<Tool>], command: &str) -> Option<&'a Arc<Tool>> {
    if tools.is_empty() {
        return None;
    }
    let lower = command.to_lowercase();
    tools
        .iter()
        .find(|tool| tool.command.to_lowercase() == lower)
}

/// `name` or the first of `name1`, `name2`, ... that no tool has
/// (`MyXMLHandler.initMacro`).
pub fn free_command(tools: &[Arc<Tool>], name: &str) -> String {
    let mut command = name.to_owned();
    let mut n = 0u32;
    while find(tools, &command).is_some() {
        n += 1;
        command = format!("{name}{n}");
    }
    command
}

/// Whether the tools named `needed` by another one are registered.
fn check(tools: &[Arc<Tool>], tool: &Tool) -> Result<(), String> {
    if tools.len() >= MAX_TOOLS {
        return Err("the document has too many tools".into());
    }
    if tool.body.len() > MAX_BODY_LINES
        || tool.inputs.len() > MAX_PORTS
        || tool.outputs.len() > MAX_PORTS
        || tool.xml.len() > MAX_TOOL_BYTES
        || tools.iter().map(|t| t.bytes()).sum::<usize>() + tool.bytes() > MAX_TOOLS_BYTES
    {
        return Err(format!("the tool `{}` is too large", tool.command));
    }
    if tool.inputs.is_empty() || tool.outputs.is_empty() {
        return Err(format!(
            "the tool `{}` has no inputs or no outputs",
            tool.command
        ));
    }
    if find(tools, &tool.command).is_some() {
        return Err(format!("the tool `{}` already exists", tool.command));
    }
    if tools.iter().any(|t| t.uid == tool.uid) {
        return Err(format!("the tool `{}` is declared twice", tool.command));
    }
    // a tool can only run tools made before it, so nothing runs itself
    if tool.uses.iter().any(|(_, uid)| *uid >= tool.uid) {
        return Err(format!("the tool `{}` runs itself", tool.command));
    }
    Ok(())
}

/// The names of the objects of one run of a tool.
#[derive(Debug)]
pub(crate) struct ToolScope {
    /// Objects made before the run, which the body may only read.
    start: usize,
    prefix: String,
    inputs: HashMap<String, Id>,
    /// Names the body has for objects made before the run.
    outer: BTreeMap<Id, String>,
    uses: Vec<(String, u32)>,
    depth: usize,
}

impl Construction {
    pub fn tools(&self) -> &Tools {
        &self.tools
    }

    /// Replaces the tools of the document; the objects they made stay.
    pub fn set_tools(&mut self, tools: Tools) {
        self.tools = tools;
    }

    pub fn add_tool(&mut self, tool: Arc<Tool>) -> Result<(), String> {
        check(&self.tools, &tool)?;
        Arc::make_mut(&mut self.tools).push(tool);
        Ok(())
    }

    /// The tool a command runs here: inside a tool only those it was made
    /// with.
    pub(crate) fn tool(&self, command: &str) -> Option<Arc<Tool>> {
        if self.tools.is_empty() {
            return None;
        }
        match &self.tool_scope {
            None => find(&self.tools, command).cloned(),
            Some(scope) => {
                let lower = command.to_lowercase();
                let uid = scope.uses.iter().find(|(name, _)| *name == lower)?.1;
                self.tools.iter().find(|tool| tool.uid == uid).cloned()
            }
        }
    }

    pub(crate) fn has_tools(&self) -> bool {
        !self.tools.is_empty()
    }

    /// Runs `body` with the names of one run of a tool.
    pub(crate) fn with_tool_scope<T>(
        &mut self,
        tool: &Tool,
        inputs: &[Id],
        body: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let start = self.len();
        let mut outer = BTreeMap::new();
        for &id in inputs {
            outer.insert(id, outer_label(id));
            for read in self.reads(id).into_iter().take(MAX_PORTS) {
                outer.insert(read, outer_label(read));
            }
        }
        outer.retain(|id, _| id.0 < start);
        let scope = ToolScope {
            start,
            prefix: format!("\0m{start}_{}_", self.tool_depth()),
            inputs: tool
                .inputs
                .iter()
                .map(|input| input.label.clone())
                .zip(inputs.iter().copied())
                .collect(),
            outer,
            uses: tool.uses.clone(),
            depth: self.tool_depth() + 1,
        };
        let previous = self.tool_scope.replace(Box::new(scope));
        let hints = std::mem::take(&mut *lock(&self.label_hints));
        let target = self.replacement_target.take();
        let result = body(self);
        self.replacement_target = target;
        *lock(&self.label_hints) = hints;
        self.tool_scope = previous;
        result
    }

    /// The label under which the construction keeps `label` now.
    pub(super) fn scoped_label<'a>(&self, label: &'a str) -> std::borrow::Cow<'a, str> {
        match &self.tool_scope {
            Some(scope) if !label.starts_with('\0') => format!("{}{label}", scope.prefix).into(),
            _ => label.into(),
        }
    }

    pub(super) fn scoped_id(&self, scope: &ToolScope, label: &str) -> Option<Id> {
        if label.starts_with('\0') {
            return self.by_label.get(label).copied().or_else(|| {
                let id = Id(label.strip_prefix("\0o")?.parse().ok()?);
                scope.outer.contains_key(&id).then_some(id)
            });
        }
        scope
            .inputs
            .get(label)
            .copied()
            .or_else(|| {
                self.by_label
                    .get(&format!("{}{label}", scope.prefix))
                    .copied()
            })
            .or_else(|| super::axis::lookup(label))
    }

    /// The name of an object made before the run of the tool under way.
    pub(super) fn outer_label(&self, id: Id) -> Option<&str> {
        self.tool_scope.as_ref()?.outer.get(&id).map(String::as_str)
    }

    /// Whether the body of the tool under way may not change `id`.
    pub(crate) fn outside_tool(&self, id: Id) -> bool {
        self.tool_scope
            .as_ref()
            .is_some_and(|scope| id.0 < scope.start)
    }

    /// Makes the anonymous objects `ids` the labelled outputs of one
    /// construction element.
    pub(crate) fn name_tool_outputs(&mut self, ids: &[Id], labels: &[&str]) -> Result<(), String> {
        for label in labels {
            let holder = self.resolve_label(label);
            if holder.is_some_and(|id| !ids.contains(&id)) {
                return Err(super::Error::DuplicateLabel((*label).to_string()).to_string());
            }
        }
        self.relabel_outputs(ids, labels);
        let run: Arc<[Id]> = ids.into();
        let mut shown = ids.iter().filter(|id| !self.labels[id.0].starts_with('\0'));
        let Some(&first) = shown.next() else {
            return Ok(());
        };
        let rest: Vec<Id> = shown.copied().collect();
        for &id in ids {
            self.tool_runs.insert(id, run.clone());
        }
        let label = self.labels[first.0].as_str();
        if self
            .replacement_target
            .is_some_and(|target| self.label(target) == label)
        {
            return Ok(());
        }
        let index = self.step;
        self.elements.insert(index, first.0 as u32);
        self.step += 1;
        self.element_of[first.0] = ProtocolEntry::Element(index as u32);
        self.reindex_elements_from(self.step);
        for id in rest {
            self.element_of[id.0] = ProtocolEntry::Output(first.0 as u32);
        }
        self.update_protocol();
        Ok(())
    }

    /// Keeps what shows and colours the output `id` of the run in whose scope
    /// this is called. An output of a tool run inside keeps the look it has.
    pub(crate) fn look_of_tool_output(&mut self, id: Id, look: &OutputLook) {
        if look.is_empty() || self.tool_looks.contains_key(&id) {
            return;
        }
        let number = |source: &str| match source {
            "" => None,
            source => self.prepare_color_channel(source),
        };
        let condition = match look.condition.as_str() {
            "" => None,
            source => number(&format!("If({source}, 1, 0)")),
        };
        let channels = std::array::from_fn(|i| number(&look.channels[i]));
        let run = RunLook {
            condition,
            channels,
            space: look.space,
        };
        self.tool_looks.insert(id, run);
    }

    /// The values of the condition of `look` (1 or 0) and of its channels
    /// here, empty for none.
    pub fn tool_look_values(&self, look: &OutputLook) -> Vec<String> {
        let value = |source: &str| match source {
            "" => None,
            source => self
                .prepare_color_channel(source)
                .and_then(|channel| self.channel_value(&channel)),
        };
        let condition = match look.condition.as_str() {
            "" => None,
            source => value(&format!("If({source}, 1, 0)")),
        };
        std::iter::once(condition)
            .chain(look.channels.iter().map(|source| value(source)))
            .map(|v| {
                v.filter(|v| v.is_finite())
                    .map_or_else(String::new, |v| v.to_string())
            })
            .collect()
    }

    /// The look a tool of 3.2 or older gives an output it is about to make:
    /// `AlgoMacro.createOutputObjects` copies the condition and the colour
    /// once, as the values they have in the construction of the tool. That
    /// construction keeps the inputs of the last run of the tool, or those it
    /// was saved with; here the last run is the one made last, with the
    /// values its inputs have now.
    pub(crate) fn once_look(&mut self, tool: &Tool, look: &OutputLook) -> Option<RunLook> {
        if look.is_empty() {
            return None;
        }
        // a run that was taken back leaves objects past the end
        let alive = |c: &Self, run: &LastRun| {
            run.inputs.iter().all(|id| id.0 < run.start)
                && run
                    .outputs
                    .iter()
                    .all(|id| id.0 >= run.start && id.0 < c.len())
        };
        let last = self.tool_last_runs.get(&tool.uid).cloned();
        let values = match last.filter(|run| alive(self, run)) {
            Some(run) => {
                let scope = ToolScope {
                    start: run.start,
                    prefix: format!("\0m{}_{}_", run.start, run.depth),
                    inputs: tool
                        .inputs
                        .iter()
                        .map(|input| input.label.clone())
                        .zip(run.inputs.iter().copied())
                        // the outputs have the names of the document
                        .chain(
                            tool.outputs
                                .iter()
                                .map(|output| output.label.clone())
                                .zip(run.outputs.iter().copied()),
                        )
                        .collect(),
                    outer: BTreeMap::new(),
                    uses: tool.uses.clone(),
                    depth: run.depth + 1,
                };
                let previous = self.tool_scope.replace(Box::new(scope));
                let values = self.tool_look_values(look);
                self.tool_scope = previous;
                values
            }
            None => look.initial.clone(),
        };
        let literal = |i: usize| {
            let value = values.get(i)?.parse::<f64>().ok()?;
            Some(Channel::Literal(value))
        };
        Some(RunLook {
            condition: literal(0),
            channels: std::array::from_fn(|i| literal(i + 1)),
            space: look.space,
        })
    }

    /// Keeps `look` for the output `id` of the run under way, unless a run
    /// inside gave it one.
    pub(crate) fn set_once_look(&mut self, id: Id, look: Option<RunLook>) {
        if let Some(look) = look {
            self.tool_looks.entry(id).or_insert(look);
        }
    }

    /// Forgets the last runs that started at or after `len`, which went.
    pub(super) fn discard_tool_runs_since(&mut self, len: usize) {
        self.tool_last_runs.retain(|_, run| run.start < len);
    }

    /// Notes the run of `tool` that started at `start` at the depth `depth`,
    /// with its inputs and outputs.
    pub(crate) fn note_tool_run(
        &mut self,
        tool: &Tool,
        start: usize,
        depth: usize,
        ports: [&[Id]; 2],
    ) {
        let run = LastRun {
            start,
            depth,
            inputs: ports[0].into(),
            outputs: ports[1].into(),
        };
        self.tool_last_runs.insert(tool.uid, run);
    }

    /// The look of `new` for the object it replaces: none when it reads
    /// `new` itself, which goes away.
    pub(super) fn take_tool_look(&mut self, new: Id) -> Option<RunLook> {
        let look = self.tool_looks.remove(&new)?;
        look.condition
            .iter()
            .chain(look.channels.iter().flatten())
            .all(|channel| channel.inputs().iter().all(|&input| input < new))
            .then_some(look)
    }

    /// Whether the condition of the tool that made `id` shows it; `None` for
    /// an object without one.
    pub fn tool_condition(&self, id: Id) -> Option<bool> {
        let condition = self.tool_looks.get(&id)?.condition.as_ref()?;
        Some(self.channel_value(condition) == Some(1.0))
    }

    /// The outputs of tools with a dynamic colour: the values of its channels
    /// and their colour space.
    pub fn tool_colors(&self) -> impl Iterator<Item = (Id, [Option<f64>; 4], u8)> + '_ {
        self.tool_looks.iter().filter_map(|(&id, look)| {
            let values = std::array::from_fn(|i| self.channel_value(look.channels[i].as_ref()?));
            let colored = look.channels.iter().any(Option::is_some);
            colored.then_some((id, values, look.space))
        })
    }

    /// The outputs of the run of a tool that made `id`, in the order of the
    /// tool.
    pub fn tool_outputs(&self, id: Id) -> Option<&[Id]> {
        self.tool_runs.get(&id).map(|run| &**run)
    }

    /// The label of an object outside the run of a tool (`Name` of an
    /// input): empty for one without a label.
    pub(crate) fn name_in_tool(&self, id: Id) -> Option<&str> {
        self.tool_scope.as_ref()?;
        let label = self.labels.get(id.0)?.as_str();
        Some(if label.starts_with('\0') { "" } else { label })
    }

    /// Counts the lines a run of a tool is about to execute.
    pub(crate) fn reserve_tool_lines(&mut self, lines: usize) -> Result<(), String> {
        /// Lines all runs of tools in a document execute.
        const MAX_LINES: usize = 200_000;
        let total = self.tool_lines.saturating_add(lines);
        if total > MAX_LINES {
            return Err("the custom tools of the document make too many objects".into());
        }
        self.tool_lines = total;
        Ok(())
    }

    /// How many tools run inside each other now.
    pub(crate) fn tool_depth(&self) -> usize {
        self.tool_scope.as_ref().map_or(0, |scope| scope.depth)
    }
}

fn outer_label(id: Id) -> String {
    format!("\0o{}", id.0)
}

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}
