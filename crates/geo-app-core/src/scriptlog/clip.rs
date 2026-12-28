// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/CopyPaste.java (handleLabels)
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Construction.java (getIndexLabel)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! A part of a journal that can be replayed at the end of another one.
//!
//! [`Log::clip`] takes the lines, moves and properties of a set of objects
//! out of a journal, [`Log::with_clip`] appends them under other labels.
//! Both walk the journal once.

mod pictures;
mod scripts;

use super::*;
use geo_kernel::script::saved::Property;
use geo_kernel::spreadsheet::input_formula;
pub(crate) use pictures::Pictures;

/// The objects of a copy: what a journal says about them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Clip {
    ops: Vec<Op>,
    hidden: Vec<String>,
    conditions: Vec<(String, VisibilityCondition)>,
    /// The first outputs of the commands that can make more outputs later.
    growing: BTreeSet<String>,
    /// The texts, whose input in a cell names no object.
    texts: BTreeSet<String>,
    /// The custom tools the lines run, with the tools those run.
    tools: Vec<Arc<Tool>>,
    /// An inserted file: its scripts name the new labels.
    scripts: bool,
    /// Whether an object of the copy has a GGB script.
    pub(crate) has_ggbscripts: bool,
}

/// The new label of every copied object. An object that is not in the map
/// is not copied: a line that reads it refers to the original.
pub(crate) type Names = HashMap<String, String>;

/// A name no journal line contains.
const PLACEHOLDER: &str = "CLIPBOARDmagicSTRING";

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\'')
}

/// The end of the label that starts at `at`: word characters and the
/// subscripts in braces (`A_{12}`).
fn label_end(text: &str, at: usize) -> usize {
    let mut end = at;
    while let Some(c) = text[end..].chars().next() {
        if is_word(c) {
            end += c.len_utf8();
        } else if c == '{' && text[at..end].ends_with('_') {
            match text[end..].find('}') {
                Some(close) => end += close + 1,
                None => break,
            }
        } else {
            break;
        }
    }
    end
}

/// The new name of `word`, which may be written in its other indexed form
/// (`A_1` for the object `A_{1}`).
fn new_name<'a>(word: &str, names: &'a Names) -> Option<&'a str> {
    if let Some(name) = names.get(word) {
        return Some(name);
    }
    let (base, index) = word.split_once('_')?;
    let other = match index.strip_prefix('{').and_then(|i| i.strip_suffix('}')) {
        Some(inner) => format!("{base}_{inner}"),
        None if index.chars().count() == 1 => format!("{base}_{{{index}}}"),
        None => return None,
    };
    names.get(&other).map(String::as_str)
}

/// `text` with its labels renamed, outside the quoted strings; `keep` names
/// the words that are no reference here (a bound variable).
fn rename_labels(text: &str, names: &Names, keep: &dyn Fn(&str) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let bound = Bound::new(text);
    let (mut quoted, mut escaped) = (false, false);
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        if !quoted && is_word(c) {
            let end = label_end(text, at);
            let word = &text[at..end];
            match new_name(word, names).filter(|_| {
                !keep(word)
                    && !bound.binds(word, at)
                    && !geo_kernel::bound::square_command(word, &text[end..])
            }) {
                Some(name) => out.push_str(name),
                None => out.push_str(word),
            }
            at = end;
            continue;
        }
        if escaped {
            escaped = false;
        } else if quoted && c == '\\' {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        }
        out.push(c);
        at += c.len_utf8();
    }
    out
}

/// The corner points of an image definition are encoded (see
/// `geo_kernel::script::image`).
fn rename_corners(rhs: &str, names: &Names) -> Result<String, String> {
    let mut out = String::with_capacity(rhs.len());
    let mut parts = rhs.split("point(");
    out.push_str(parts.next().unwrap_or_default());
    for part in parts {
        let (encoded, rest) = part.split_once(')').ok_or("invalid image corner")?;
        let source = rename_labels(&decode_text(encoded)?, names, &|_| false);
        out.push_str(&format!("point({}){rest}", encode_text(&source)));
    }
    Ok(out)
}

fn rename_property(property: &Property, names: &Names, text: bool) -> Result<Property, String> {
    let Some(label) = property.label() else {
        return Ok(property.clone());
    };
    let new = names.get(label).ok_or("missing label of a property")?;
    let words = |text: &str| rename_labels(text, names, &|word| word == PLACEHOLDER);
    let mut renamed = property_renamed(property, &renaming(label, PLACEHOLDER), true)?;
    match &mut renamed {
        Property::Appearance { style, .. } => {
            // A copied step follows copied inputs. An unselected input
            // keeps its name and resolves in the receiving construction.
            rename_point_references(style, &|word| new_name(word, names));
            for channel in style.dynamic.channels.iter_mut().flatten() {
                *channel = words(channel);
            }
        }
        Property::SliderBounds { bounds, .. } => {
            for bound in bounds.iter_mut().flatten() {
                *bound = words(bound);
            }
        }
        Property::SliderAnimation {
            speed_source,
            step_source,
            ..
        } => {
            for source in [speed_source, step_source].into_iter().flatten() {
                *source = words(source);
            }
        }
        Property::SliderStyle { style, .. } => {
            if let Some(step) = &mut style.step_expression {
                *step = words(step).into();
            }
        }
        Property::CellInput { input, .. } if input_formula(input, text).is_some() => {
            *input = words(input);
        }
        _ => {}
    }
    property_renamed(&renamed, &renaming(PLACEHOLDER, new), true)
}

/// The line of `entry` under the labels `labels`. A command with several
/// outputs names every one of them, as its automatic labels would not be
/// the new ones.
pub(super) fn renamed_line(
    entry: &Entry,
    labels: &[String],
    names: &Names,
    growing: &BTreeSet<String>,
    keep: &dyn Fn(&str) -> bool,
) -> Result<String, String> {
    // The label of a command that is not listed is in quotes.
    if let Some(line) = late::seen_line(&entry.line) {
        let seen = Entry {
            labels: entry.labels.clone(),
            line,
        };
        let line = renamed_line(&seen, labels, names, growing, keep)?;
        return Ok(late::unseen_line(&line).unwrap_or(line));
    }
    let body = split_comment(&entry.line).0;
    let split = body.find([':', '=']).unwrap_or(0);
    let rhs = body[split..].trim_start_matches([':', '=']).trim_start();
    if rhs.starts_with("$image(") {
        let [label] = labels else {
            return Err("an image has one label".into());
        };
        return Ok(format!("{label} = {}", rename_corners(rhs, names)?));
    }
    let defined: Vec<&str> = defined_labels(&entry.line).collect();
    let mut stated = defined.clone();
    stated.sort_unstable();
    let mut made: Vec<&str> = entry.labels.iter().map(String::as_str).collect();
    made.sort_unstable();
    if stated == made || made.is_empty() {
        return Ok(rename_labels(&entry.line, names, keep));
    }
    let definition = rename_labels(&entry.line[split..], names, keep);
    // The owner of growing outputs keeps its form: its slots take the
    // labels of the entry (`restore_boundary_labels`).
    if let (Some(prefix), true) = (defined.first(), growing.contains(&entry.labels[0])) {
        return Ok(format!("{prefix} {definition}"));
    }
    // Braces name the outputs in the order of their creation, but a segment
    // before its end point.
    let main = defined.first().and_then(|label| names.get(*label));
    let mut order: Vec<&String> = labels.iter().collect();
    if rhs.starts_with("Segment(") {
        order.sort_by_key(|label| Some(*label) != main);
    }
    let order: Vec<&str> = order.into_iter().map(String::as_str).collect();
    Ok(format!("{{{}}} {definition}", order.join(", ")))
}

/// Whether the first output of a command that can grow keeps the form of
/// its line. `restore_boundary_labels` reads the labels of the entry then;
/// it does not restore a regular polygon.
pub(super) fn grows_by_form(c: &Construction, id: Id) -> bool {
    geo_kernel::script::can_grow(c, id)
        && !matches!(
            c.def(id),
            Def::Polygon(geo_kernel::algo::polygon::PolygonDef::Regular { .. })
        )
}

/// The call of a custom tool with its outputs named in the order of the
/// tool, which need not be the one they were made in.
fn named_outputs(c: &Construction, entry: &Entry) -> Option<Entry> {
    let first = c.id(entry.labels.first()?)?;
    let outputs = c.tool_outputs(first)?;
    let slots: Vec<&str> = outputs.iter().map(|&id| c.label(id)).collect();
    let all = |label: &String| slots.contains(&label.as_str());
    if slots.len() != entry.labels.len() || slots.len() < 2 || !entry.labels.iter().all(all) {
        return None;
    }
    let split = entry.line.find([':', '='])?;
    Some(Entry {
        line: format!("{{{}}} {}", slots.join(", "), &entry.line[split..]),
        labels: entry.labels.clone(),
    })
}

impl Op {
    /// The operation under the new labels, or `None` when it concerns an
    /// object that is not copied.
    fn pasted(
        &self,
        names: &Names,
        reads: &HashMap<String, BTreeSet<String>>,
        growing: &BTreeSet<String>,
        texts: &BTreeSet<String>,
    ) -> Result<Option<Op>, String> {
        let name = |label: &str| names.get(label).cloned();
        Ok(match self {
            Op::Define(entry) => {
                let labels: Option<Vec<String>> =
                    entry.labels.iter().map(|label| name(label)).collect();
                let Some(labels) = labels else {
                    return Ok(None);
                };
                if labels.is_empty() {
                    let target = geo_kernel::script::assignment_label(&entry.line);
                    if target.and_then(name).is_none() {
                        return Ok(None);
                    }
                }
                let read = entry.labels.first().and_then(|label| reads.get(label));
                // A word that names no input of the object is a variable.
                let keep = |word: &str| {
                    read.is_some_and(|read| {
                        !read.contains(word) && !entry.labels.iter().any(|label| label == word)
                    })
                };
                Some(Op::Define(Entry {
                    line: renamed_line(entry, &labels, names, growing, &keep)?,
                    labels,
                }))
            }
            Op::Set {
                label,
                to,
                ordered,
                replaced_angles: _,
            } => name(label).map(|label| Op::Set {
                label,
                to: *to,
                ordered: *ordered,
                replaced_angles: Box::default(),
            }),
            Op::MovePoints(points) => {
                let points: Vec<_> = points
                    .iter()
                    .filter_map(|(label, x, y)| Some((name(label)?, *x, *y)))
                    .collect();
                (!points.is_empty()).then_some(Op::MovePoints(points))
            }
            Op::TextProperties(line) => {
                let properties = parse_properties(line).ok_or("a recorded text directive")??;
                name(properties.label)
                    .map(|_| Op::TextProperties(rename_labels(line, names, &|_| false).into()))
            }
            Op::SavedProperty(property) => match property.as_ref() {
                Property::ImageAsset { .. } | Property::SettleConicIntersections => {
                    Some(self.clone())
                }
                property => match property.label() {
                    Some(label) if names.contains_key(label) => Some(Op::SavedProperty(Box::new(
                        rename_property(property, names, texts.contains(label))?,
                    ))),
                    _ => None,
                },
            },
            Op::EquationStyle { label, form } => name(label).map(|label| Op::EquationStyle {
                label,
                form: form.clone(),
            }),
            Op::Freeze { .. } | Op::KeptLabels | Op::ResetInequalityHelpers(_) => None,
        })
    }
}

impl Clip {
    pub(crate) fn include_tools(&mut self, tools: &[Arc<Tool>]) {
        self.tools = tools.to_vec();
    }
}

impl Log {
    /// What the journal says about the objects `labels`, whose inputs are
    /// among them. Without `scripts` most of their scripts stay behind
    /// (`Kernel.setSaveScriptsToXML`), and the records of the session
    /// (frozen starts, resets) always do.
    pub(crate) fn clip(
        &self,
        c: &Construction,
        labels: &BTreeSet<String>,
        scripts: bool,
    ) -> Result<Clip, String> {
        let ops = self.ops.items();
        let mut defined = BTreeSet::new();
        let mut repeated = BTreeSet::new();
        for entry in ops.iter().filter_map(|op| match op {
            Op::Define(entry) => Some(entry),
            _ => None,
        }) {
            for label in &entry.labels {
                if !defined.insert(label.as_str()) {
                    repeated.insert(label.as_str());
                }
            }
        }
        let gone: BTreeSet<String> = defined
            .iter()
            .filter(|&&label| !labels.contains(label))
            .map(|&label| label.to_owned())
            .collect();
        let mut part = Log {
            hidden: self.hidden.clone(),
            conditions: self.conditions.clone(),
            tools: self.tools.clone(),
            ..Log::default()
        };
        // Lines of an earlier definition may read what is not copied.
        part.ops = if repeated.is_empty() {
            self.ops.clone()
        } else {
            self.compact_removed_inputs(c, &gone, &repeated)
                .unwrap_or_else(|| self.ops.clone())
        };
        // Automatic labels would follow from what else is there, so every
        // line states its labels.
        let same: Names = labels.iter().map(|l| (l.clone(), l.clone())).collect();
        let growing = self
            .entries()
            .filter_map(|entry| entry.labels.first())
            .filter(|label| labels.contains(*label))
            .filter(|label| {
                c.id(label)
                    .is_some_and(|id| id.index() < c.len() && grows_by_form(c, id))
            })
            .cloned()
            .collect();
        let text = |label: &&String| c.id(label).is_some_and(|id| c.is_independent_text(id));
        let texts = labels.iter().filter(text).cloned().collect();
        let mut stated = Chain::default();
        for op in part.ops.items() {
            let mut op = match op {
                Op::Define(entry) => named_outputs(c, entry)
                    .or_else(|| late::waiting_entry(c, entry))
                    .map(Op::Define),
                _ => None,
            }
            .unwrap_or_else(|| op.clone());
            // A copy of the reference has no name for an output without a label.
            if let Op::Define(entry) = &mut op {
                if let Some(line) = late::unnamed_line(&entry.line) {
                    entry.line = line;
                }
            }
            // The XML holds only the current layer. In particular it
            // omits the layer of a number after a reset. Replaying a
            // previous layer would raise the target's maximum forever.
            if let Op::SavedProperty(property) = &mut op {
                if let Property::DrawingStyle { label, style } = property.as_mut() {
                    if let Some(id) = c.id(label).filter(|&id| c.is_drawn_number(id)) {
                        style.layer = if c.number_off_drawing(id) {
                            0
                        } else {
                            c.drawing_style(id).layer
                        };
                    }
                }
            }
            if !scripts && !scripts::take_from(&mut op, c)? {
                continue;
            }
            if let Some(op) = op.pasted(&same, &HashMap::new(), &growing, &texts)? {
                stated.push(op);
            }
        }
        part.ops = stated;
        part.hidden.retain(|label| labels.contains(label));
        // InternalClipboard disables saveScriptsToXML. GeoElement uses
        // the same switch for visibility conditions and dynamic colours.
        // Inserting a file reads the full construction instead.
        if scripts {
            Arc::make_mut(&mut part.conditions).retain(|label, _| labels.contains(label));
        } else {
            part.conditions = Arc::default();
        }
        part.removed = gone;
        let (copy, part) = part.rebuild_with_text_anchors(Some(c))?;
        if let Some(label) = labels.iter().find(|label| copy.id(label).is_none()) {
            return Err(format!(
                "`{label}` depends on an object that cannot be copied"
            ));
        }
        Ok(Clip {
            ops: part.ops.items().into_iter().cloned().collect(),
            hidden: part.hidden.iter().cloned().collect(),
            conditions: part.conditions.as_ref().clone().into_iter().collect(),
            growing,
            texts,
            tools: part.run_tools(),
            scripts,
            has_ggbscripts: copy.has_ggbscripts(),
        })
    }

    /// The tools the lines run and the tools those run.
    fn run_tools(&self) -> Vec<Arc<Tool>> {
        let calls = |tool: &Tool| {
            self.entries()
                .any(|entry| geo_kernel::script::tools::calls_tool(&entry.line, &tool.command))
        };
        let mut tools: Vec<&Arc<Tool>> = self.tools.iter().collect();
        // A tool only runs tools with a smaller number.
        tools.sort_by_key(|tool| std::cmp::Reverse(tool.uid));
        let mut uses = BTreeSet::new();
        let mut needed = Vec::new();
        for tool in tools {
            if uses.contains(&tool.uid) || calls(tool) {
                uses.extend(tool.uses.iter().map(|(_, uid)| *uid));
                needed.push(tool.clone());
            }
        }
        needed.reverse();
        needed
    }

    /// Adds the tools of a copy that the journal does not have, under free
    /// commands, and returns the commands that changed.
    fn add_copied_tools(&mut self, copied: &[Arc<Tool>]) -> Result<Vec<(String, String)>, String> {
        // A save can write an icon under another name (`export::tools`).
        let same = |known: &Tool, tool: &Tool, uses: &[(String, u32)]| {
            known.uses == uses
                && Tool {
                    uid: tool.uid,
                    icon: tool.icon.clone(),
                    uses: tool.uses.clone(),
                    ..known.clone()
                } == *tool
        };
        let mut c = Construction::new();
        c.set_tools(self.tools.clone());
        let mut taken = self.tools.to_vec();
        taken.extend(copied.iter().cloned());
        let mut uids = HashMap::new();
        let mut renamed = Vec::new();
        for tool in copied {
            let uses: Vec<(String, u32)> = tool
                .uses
                .iter()
                .map(|(name, uid)| (name.clone(), uids.get(uid).copied().unwrap_or(*uid)))
                .collect();
            if let Some(known) = c.tools().iter().find(|known| same(known, tool, &uses)) {
                uids.insert(tool.uid, known.uid);
                continue;
            }
            let mut new = Tool::clone(tool);
            new.uses = uses;
            new.uid = geo_import::tools::free_uid(c.tools());
            if geo_kernel::kernel::tools::find(c.tools(), &tool.command).is_some() {
                new.command = geo_kernel::kernel::tools::free_command(&taken, &tool.command);
                renamed.push((tool.command.clone(), new.command.clone()));
            }
            uids.insert(tool.uid, new.uid);
            let new = Arc::new(new);
            taken.push(new.clone());
            c.add_tool(new)?;
        }
        if c.tools().len() != self.tools.len() {
            self.tools = c.tools().clone();
        }
        Ok(renamed)
    }

    /// The journal followed by `clip` under the labels of `names`, with the
    /// objects `hide` (old labels) hidden. `reads` gives what each copied
    /// object reads, by the old labels. A replay must pass
    /// [`Pictures::check`].
    pub(crate) fn with_clip(
        &self,
        clip: &Clip,
        names: &Names,
        hide: &BTreeSet<String>,
        reads: &HashMap<String, BTreeSet<String>>,
    ) -> Result<(Log, Pictures), String> {
        let mut log = self.clone();
        let commands = log.add_copied_tools(&clip.tools)?;
        let pictures = Pictures::new(self, &clip.ops)?;
        for op in &clip.ops {
            let Some(op) = op.pasted(names, reads, &clip.growing, &clip.texts)? else {
                continue;
            };
            if let Some(mut op) = pictures.renamed(op)? {
                if clip.scripts {
                    scripts::rename_in(&mut op, names)?;
                }
                if let Op::Define(entry) = &mut op {
                    if let Some(line) =
                        geo_kernel::script::tools::with_calls_renamed_all(&entry.line, &commands)
                    {
                        entry.line = line;
                    }
                }
                log.ops.push(op);
            }
        }
        // A copy is no object of the file the document came from, also where
        // it takes a label that an output of the file gave up.
        if !log.origins.is_empty() {
            log.note_taken(&names.values().cloned().collect::<Vec<_>>());
        }
        for label in clip.hidden.iter().chain(hide) {
            if let Some(label) = names.get(label) {
                log.hidden.insert(label.clone());
            }
        }
        let conditions = Arc::make_mut(&mut log.conditions);
        for (label, condition) in &clip.conditions {
            if let Some(label) = names.get(label) {
                conditions.insert(
                    label.clone(),
                    VisibilityCondition {
                        source: rename_labels(&condition.source, names, &|_| false),
                        boolean: names
                            .get(&condition.boolean)
                            .unwrap_or(&condition.boolean)
                            .clone(),
                    },
                );
            }
        }
        Ok((log, pictures))
    }
}

/// `Construction.getIndexLabel`: the part of `label` before its index with
/// the first free index.
pub(crate) fn index_label(
    label: &str,
    next: &mut HashMap<String, usize>,
    is_free: impl Fn(&str) -> bool,
) -> String {
    let prefix = label.split('_').next().unwrap_or_default();
    let valid = geo_kernel::script::assignment_label(&format!("{prefix} = 1"))
        .is_some_and(|name| name == prefix);
    // The parser reads these as coordinates.
    let valid = valid && !matches!(prefix, "x" | "y" | "z");
    let prefix = if valid { prefix } else { "a" };
    // Every smaller index of the prefix is taken.
    let n = next.entry(prefix.to_owned()).or_insert(1);
    loop {
        let long = format!("{prefix}_{{{n}}}");
        let free = is_free(&long) && (*n >= 10 || is_free(&format!("{prefix}_{n}")));
        *n += 1;
        if free {
            return long;
        }
    }
}

/// `text` with the copied objects under their new labels.
pub(crate) fn rename_text(text: &str, names: &Names) -> String {
    rename_labels(text, names, &|_| false)
}

impl Log {
    /// Drops what the journal keeps by label for objects that `c` no longer
    /// has, so that a new object of such a label starts without it.
    pub(crate) fn forget_missing(&mut self, c: &Construction) {
        self.keep_labels(|label| c.id(label).is_some());
    }

    /// Drops what the journal keeps by label beside its lines, except for the
    /// labels of `keep`.
    pub(super) fn keep_labels(&mut self, keep: impl Fn(&str) -> bool) {
        self.hidden.retain(|label| keep(label));
        self.protocol.breakpoints.retain(|label| keep(label));
        self.views.retain(&keep);
        Arc::make_mut(&mut self.traces).retain(|label, _| keep(label));
    }

    /// [`Log::remove`] for several objects at once, with the starts the
    /// removed lines froze on other lines (see [`Log::keep_frozen_start`]).
    pub(crate) fn remove_all(
        &mut self,
        wanted: &BTreeSet<String>,
        frozen: Vec<(String, f64, f64, String)>,
        c: &Construction,
    ) -> bool {
        let mut active: HashMap<&str, (usize, &Entry)> = HashMap::new();
        let mut repeated = BTreeSet::new();
        for (at, op) in self.ops.items().into_iter().enumerate() {
            let Op::Define(entry) = op else { continue };
            for label in &entry.labels {
                if active.insert(label, (at, entry)).is_some() {
                    repeated.insert(label.as_str());
                }
            }
        }
        let mut grown: Option<Vec<GrownOutputs<'_>>> = None;
        let mut labels = BTreeSet::new();
        let mut starts = Vec::new();
        let mut freed = Vec::new();
        for label in wanted {
            let entry = active.get(label.as_str());
            let Some(&(_, entry)) = entry.filter(|_| !self.line_labels.contains(label)) else {
                continue;
            };
            if self.frees_list_point(label, c, wanted) {
                freed.push(label.clone());
                continue;
            }
            let slot = boundary_slot_owner(entry.rhs()).is_some();
            let list_point = slot
                && c.id(label).is_some_and(|id| {
                    matches!(
                        c.def(id),
                        Def::Point(geo_kernel::algo::point::PointDef::Coordinates { .. })
                    )
                });
            let group = (!list_point && (slot || BoundaryOutputs::is_command(entry.rhs())))
                .then(|| {
                    grown
                        .get_or_insert_with(|| self.grown_groups())
                        .iter()
                        .find(|group| group.labels.contains(label))
                        .map(|group| group.labels.clone())
                })
                .flatten();
            labels.extend(group.unwrap_or_else(|| entry.labels.clone()));
        }
        if labels.is_empty() && freed.is_empty() || self.line_labels.come_back(c, &labels) {
            return false;
        }
        for (line, x, y, owner) in frozen {
            if let Some(&(at, entry)) = active.get(owner.as_str()) {
                if entry.labels.iter().any(|label| wanted.contains(label)) {
                    starts.push((at + 1, line, x, y));
                }
            }
        }
        starts.sort_by_key(|start| start.0);
        let cells = labels
            .iter()
            .any(|label| geo_kernel::spreadsheet::Address::parse(label).is_some());
        let mut next = self.clone();
        for (at, line, x, y) in starts.into_iter().rev() {
            next.keep_frozen_start(at, &line, x, y);
        }
        if !repeated.is_empty() || cells {
            let mut pending: Vec<_> = labels.iter().filter_map(|label| c.id(label)).collect();
            let mut visited = BTreeSet::new();
            let mut remaining = 1_000_000usize;
            while let Some(id) = pending.pop() {
                if !visited.insert(id) {
                    continue;
                }
                labels.insert(c.label(id).to_owned());
                for child in c.direct_dependents(id) {
                    let Some(left) = remaining.checked_sub(1) else {
                        return false;
                    };
                    remaining = left;
                    match c.outlives(child, id, &mut remaining) {
                        Ok(false) => pending.push(child),
                        Ok(true) => {}
                        Err(_) => return false,
                    }
                }
            }
            if let Some(compacted) = next.compact_removed_inputs(c, &labels, &repeated) {
                next.ops = compacted;
            }
        }
        next.keep_deleted_constants(&labels, c);
        next.origins = next.origins_without(&freed.iter().cloned().collect());
        for label in freed {
            next.ops
                .push(Op::SavedProperty(Box::new(Property::FreedListPoint {
                    label,
                })));
        }
        next.ops.retain(|op| match op {
            Op::Define(e) => !e.labels.iter().any(|label| labels.contains(label)),
            Op::Set { label, .. } | Op::EquationStyle { label, .. } => !labels.contains(label),
            Op::SavedProperty(property) => {
                !property.label().is_some_and(|label| labels.contains(label))
            }
            Op::Freeze { .. }
            | Op::MovePoints(_)
            | Op::TextProperties(_)
            | Op::KeptLabels
            | Op::ResetInequalityHelpers(_) => true,
        });
        next.note_removed(labels);
        *self = next;
        true
    }
}
