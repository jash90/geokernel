// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/ToolCreationDialogModel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Macro.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Making a tool of the objects of a document.

use super::{names, tool, Raw, ToolError};
use crate::archive::extract_xml;
use crate::xml::{attr, bad, numbered};
use crate::ImportError;
use geo_kernel::kernel::tools::{Tool, Tools};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

/// `<expression>`, `<command>` or `<element>` of a saved construction.
struct Piece {
    text: Range<usize>,
    content: Content,
}

enum Content {
    /// The objects named in the definition and the ones it makes.
    Definition {
        names: BTreeSet<String>,
        outputs: Vec<String>,
    },
    Element {
        label: String,
        kind: String,
        /// The points the object is placed at.
        places: BTreeSet<String>,
    },
}

/// The objects of a saved document a tool can be made of.
pub struct Draft {
    text: String,
    pieces: Vec<Piece>,
    /// Labels in construction order, with the index of the element.
    elements: Vec<(String, usize)>,
    /// The index of the definition of a label.
    definitions: BTreeMap<String, usize>,
    /// The labelled objects a label is defined with.
    parents: BTreeMap<String, BTreeSet<String>>,
}

/// Why a tool was not made.
#[derive(Clone, Debug, PartialEq)]
pub enum DraftError {
    /// `Tool.OutputNotDependent`, with the label of the output.
    NotDependent(String),
    Failed(String),
}

/// What the person says about a new tool.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Texts {
    pub command: String,
    pub name: String,
    pub help: String,
    pub icon: String,
    pub icon_data: Arc<[u8]>,
    pub show_in_toolbar: bool,
}

/// The names in a definition outside its string constants.
fn free_names(text: &str, into: &mut BTreeSet<String>) {
    for (index, part) in text.split('"').enumerate() {
        if index % 2 == 0 {
            into.extend(names(part));
        }
    }
}

impl Draft {
    /// Reads a document this program saved.
    pub fn read(ggb: &[u8]) -> Result<Self, ImportError> {
        Self::scan(extract_xml(ggb)?.into_owned())
    }

    fn scan(text: String) -> Result<Self, ImportError> {
        let mut pieces = Vec::new();
        let mut reader = Reader::from_str(&text);
        let mut inside = false;
        loop {
            let before = reader.buffer_position() as usize;
            let event = reader.read_event().map_err(bad)?;
            let (e, empty) = match &event {
                Event::Start(e) => (e, false),
                Event::Empty(e) => (e, true),
                Event::End(e) if e.name().as_ref() == "construction" => break,
                Event::Eof => break,
                _ => continue,
            };
            if !inside {
                inside = e.name().as_ref() == "construction" && !empty;
                continue;
            }
            let content = match e.name().as_ref() {
                "expression" => Some(expression(e)?),
                "command" | "element" => {
                    let content = if e.name().as_ref() == "command" {
                        Content::Definition {
                            names: BTreeSet::new(),
                            outputs: Vec::new(),
                        }
                    } else {
                        Content::Element {
                            label: attr(e, "label")?.unwrap_or_default(),
                            kind: attr(e, "type")?.unwrap_or_default(),
                            places: BTreeSet::new(),
                        }
                    };
                    Some(if empty {
                        content
                    } else {
                        children(&mut reader, content)?
                    })
                }
                _ => {
                    if !empty {
                        let name = e.to_end().into_owned();
                        reader.read_to_end(name.name()).map_err(bad)?;
                    }
                    None
                }
            };
            if matches!(&event, Event::Start(e) if e.name().as_ref() == "expression") {
                reader
                    .read_to_end(quick_xml::name::QName("expression"))
                    .map_err(bad)?;
            }
            if let Some(content) = content {
                pieces.push(Piece {
                    text: before..reader.buffer_position() as usize,
                    content,
                });
            }
        }
        let mut draft = Self {
            text,
            pieces,
            elements: Vec::new(),
            definitions: BTreeMap::new(),
            parents: BTreeMap::new(),
        };
        draft.relate();
        Ok(draft)
    }

    fn relate(&mut self) {
        for (index, piece) in self.pieces.iter().enumerate() {
            match &piece.content {
                Content::Element { label, .. } => self.elements.push((label.clone(), index)),
                Content::Definition { outputs, .. } => {
                    for output in outputs.iter().filter(|output| !output.is_empty()) {
                        self.definitions.insert(output.clone(), index);
                    }
                }
            }
        }
        let known: BTreeSet<&String> = self.elements.iter().map(|(label, _)| label).collect();
        for piece in &self.pieces {
            if let Content::Definition { names, outputs } = &piece.content {
                let mut parents: BTreeSet<String> = names
                    .iter()
                    .filter(|name| known.contains(name))
                    .cloned()
                    .collect();
                for output in outputs {
                    parents.remove(output);
                }
                for output in outputs {
                    self.parents.insert(output.clone(), parents.clone());
                }
            }
        }
    }

    /// The labels of the document in construction order.
    pub fn labels(&self) -> impl Iterator<Item = &str> {
        self.elements.iter().map(|(label, _)| label.as_str())
    }

    fn index(&self, label: &str) -> Option<usize> {
        self.elements
            .iter()
            .find_map(|(known, index)| (known == label).then_some(*index))
    }

    /// `GeoElement.hasChildren`: an object that can be an input.
    pub fn has_children(&self, label: &str) -> bool {
        self.parents.values().any(|parents| parents.contains(label))
    }

    /// An object that can be an output: not `GeoElement.isIndependent`.
    pub fn is_dependent(&self, label: &str) -> bool {
        self.parents.get(label).is_some_and(|parents| {
            !parents.is_empty()
                || self.definitions.get(label).is_some_and(|&index| {
                    self.text[self.pieces[index].text.clone()].starts_with("<command")
                })
        })
    }

    /// Every labelled object `label` is made of.
    fn predecessors(&self, label: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut open = vec![label.to_owned()];
        while let Some(label) = open.pop() {
            for parent in self.parents.get(&label).into_iter().flatten() {
                if found.insert(parent.clone()) {
                    open.push(parent.clone());
                }
            }
        }
        found
    }

    /// The inputs the dialog proposes for `outputs`
    /// (`ToolCreationDialogModel.updateInputList`).
    pub fn default_inputs(&self, outputs: &[String]) -> Vec<String> {
        let mut free = BTreeSet::new();
        for output in outputs {
            free.extend(
                self.predecessors(output)
                    .into_iter()
                    .filter(|label| !self.is_dependent(label)),
            );
        }
        self.labels()
            .filter(|label| free.contains(*label))
            .map(str::to_owned)
            .collect()
    }

    fn add_dependent(&self, label: &str, chosen: &mut BTreeSet<usize>) {
        if let Some(&definition) = self.definitions.get(label) {
            chosen.insert(definition);
            if let Content::Definition { outputs, .. } = &self.pieces[definition].content {
                chosen.extend(outputs.iter().filter_map(|output| self.index(output)));
            }
        }
        chosen.extend(self.index(label));
    }

    /// The pieces of the tool (`Macro.initMacro`).
    fn chosen(&self, inputs: &[String], outputs: &[String]) -> Result<BTreeSet<usize>, DraftError> {
        let missing = |label: &String| DraftError::Failed(format!("unknown object `{label}`"));
        for label in inputs.iter().chain(outputs) {
            self.index(label).ok_or_else(|| missing(label))?;
        }
        let depends = |label: &str| {
            !self
                .predecessors(label)
                .is_disjoint(&inputs.iter().cloned().collect())
        };
        if let Some(output) = outputs.iter().find(|output| !depends(output)) {
            return Err(DraftError::NotDependent(output.clone()));
        }
        let mut parents = BTreeSet::new();
        for output in outputs {
            parents.extend(self.predecessors(output));
            let index = self.index(output).ok_or_else(|| missing(output))?;
            if let Content::Element { places, .. } = &self.pieces[index].content {
                for place in places.iter().filter(|place| self.index(place).is_some()) {
                    parents.insert(place.clone());
                    parents.extend(self.predecessors(place));
                }
            }
        }
        let mut chosen = BTreeSet::new();
        for parent in parents.iter().filter(|parent| depends(parent)) {
            self.add_dependent(parent, &mut chosen);
        }
        for input in inputs {
            let index = self.index(input).ok_or_else(|| missing(input))?;
            chosen.insert(index);
            let Content::Element { kind, .. } = &self.pieces[index].content else {
                continue;
            };
            let Some(&definition) = self.definitions.get(input) else {
                continue;
            };
            // these inputs keep their definition, with its own inputs
            let special = ["segment", "ray", "polygon", "function", "curvecartesian"];
            if special.contains(&kind.as_str()) {
                chosen.insert(definition);
                for parent in self.parents.get(input).into_iter().flatten() {
                    chosen.extend(self.index(parent));
                }
            } else if self.is_dependent(input) {
                chosen.remove(&definition);
            } else {
                chosen.insert(definition);
            }
        }
        for output in outputs {
            self.add_dependent(output, &mut chosen);
        }
        // a free object brings its value
        let free: Vec<usize> = chosen
            .iter()
            .filter_map(|&index| match &self.pieces[index].content {
                Content::Element { label, .. } if !self.is_dependent(label) => {
                    self.definitions.get(label).copied()
                }
                _ => None,
            })
            .collect();
        chosen.extend(free);
        self.drop_unreadable(&mut chosen);
        Ok(chosen)
    }

    /// A definition with an object that is neither an input nor made from
    /// one can not be read in the tool: its outputs stay what they are now,
    /// as when `Macro` reads the construction it wrote.
    fn drop_unreadable(&self, chosen: &mut BTreeSet<usize>) {
        let labels: BTreeSet<&str> = chosen
            .iter()
            .filter_map(|&index| match &self.pieces[index].content {
                Content::Element { label, .. } => Some(label.as_str()),
                Content::Definition { .. } => None,
            })
            .collect();
        chosen.retain(|&index| match &self.pieces[index].content {
            Content::Definition { outputs, .. } => outputs
                .iter()
                .filter_map(|output| self.parents.get(output))
                .flatten()
                .all(|parent| labels.contains(parent.as_str())),
            Content::Element { .. } => true,
        });
    }

    /// The construction of the tool.
    pub fn construction(
        &self,
        inputs: &[String],
        outputs: &[String],
    ) -> Result<String, DraftError> {
        let mut xml = String::from("<construction title=\"\" author=\"\" date=\"\">\n");
        for index in self.chosen(inputs, outputs)? {
            let piece = &self.pieces[index];
            let text = &self.text[piece.text.clone()];
            match &piece.content {
                // `setStartPoint(null)`
                Content::Element { label, kind, .. }
                    if kind == "vector" && inputs.contains(label) =>
                {
                    for line in text
                        .lines()
                        .filter(|l| !l.trim().starts_with("<startPoint"))
                    {
                        xml.push_str(line);
                        xml.push('\n');
                    }
                }
                _ => {
                    xml.push_str(text);
                    xml.push('\n');
                }
            }
        }
        xml.push_str("</construction>");
        Ok(xml)
    }

    /// Makes the tool of `outputs` with `inputs`. `earlier` are the tools of
    /// the document, which the new one can run.
    pub fn create(
        &self,
        inputs: &[String],
        outputs: &[String],
        texts: &Texts,
        earlier: &Tools,
    ) -> Result<Tool, DraftError> {
        if outputs.is_empty() || inputs.is_empty() {
            return Err(DraftError::Failed("no input or no output".into()));
        }
        let raw = Raw {
            command: texts.command.clone(),
            name: texts.name.clone(),
            help: texts.help.clone(),
            show: texts.show_in_toolbar,
            captions: true,
            inputs: inputs.to_vec(),
            outputs: outputs.to_vec(),
            xml: self.construction(inputs, outputs)?,
            ..Raw::default()
        };
        let uid = super::free_uid(earlier);
        let command = texts.command.clone();
        let (mut weight, mut notes) = (0, Vec::new());
        let mut tool =
            tool(raw, command, uid, None, earlier, &mut weight, &mut notes).map_err(|error| {
                match error {
                    ToolError::Tool(reason) => DraftError::Failed(reason),
                    ToolError::File(error) => DraftError::Failed(error.to_string()),
                }
            })?;
        tool.icon.clone_from(&texts.icon);
        tool.icon_data = texts.icon_data.clone();
        Ok(tool)
    }
}

fn expression(e: &BytesStart) -> Result<Content, ImportError> {
    let mut found = BTreeSet::new();
    let text = attr(e, "exp")?.unwrap_or_default();
    free_names(&text, &mut found);
    Ok(Content::Definition {
        names: found,
        outputs: vec![attr(e, "label")?.unwrap_or_default()],
    })
}

/// Reads to the end of a `<command>` or an `<element>`.
fn children(reader: &mut Reader<&[u8]>, mut content: Content) -> Result<Content, ImportError> {
    let mut depth = 1;
    while depth > 0 {
        let event = reader.read_event().map_err(bad)?;
        let e = match &event {
            Event::Start(e) => {
                depth += 1;
                e
            }
            Event::Empty(e) => e,
            Event::End(_) => {
                depth -= 1;
                continue;
            }
            Event::Eof => return Err(ImportError::MissingXml),
            _ => continue,
        };
        match (e.name().as_ref(), &mut content) {
            ("input", Content::Definition { names, .. }) => {
                for text in numbered(e, "input")? {
                    free_names(&text, names);
                }
            }
            ("output", Content::Definition { outputs, .. }) => *outputs = numbered(e, "output")?,
            ("startPoint", Content::Element { places, .. }) => {
                if let Some(text) = attr(e, "exp")? {
                    free_names(&text, places);
                }
            }
            _ => {}
        }
    }
    Ok(content)
}
