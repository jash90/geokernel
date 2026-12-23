use super::super::{Origin, Origins};
use super::reads::{label_of, texts};
use super::{failure, merge_node, push, rewrite, ExportError, Node, Replaced};
use geo_kernel::spreadsheet::Address;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

fn construction<'a>(root: &'a Node<'a>) -> Option<&'a Node<'a>> {
    root.children
        .iter()
        .find(|node| node.name == "construction")
}

fn outputs<'a>(node: &'a Node<'a>) -> impl Iterator<Item = &'a str> {
    let labels = node
        .children
        .iter()
        .find(|child| node.name == "command" && child.name == "output")
        .into_iter()
        .flat_map(|output| output.attributes.values().map(String::as_str));
    let identity = matches!(node.name.as_str(), "element" | "expression")
        .then(|| node.identity())
        .flatten();
    labels.chain(identity).filter(|label| !label.is_empty())
}

/// The names a definition reads; `labels` are those of the document.
fn inputs(node: &Node<'_>, labels: &BTreeSet<&str>) -> BTreeSet<String> {
    let mut read = BTreeSet::new();
    let mut add = |parent: Option<&Node<'_>>, node: &Node<'_>, only: Option<&str>| {
        let Ok(()) = texts::<std::convert::Infallible>(parent, node, |text, _| {
            if only.is_none_or(|key| key == text.key) {
                let names = text.names.iter();
                read.extend(names.map(|&(_, name)| label_of(name, labels).0.into_owned()));
            }
            Ok(())
        });
    };
    match node.name.as_str() {
        "command" => {
            if let Some(input) = node.children.iter().find(|child| child.name == "input") {
                add(Some(node), input, None);
            }
        }
        "expression" => add(None, node, Some("exp")),
        _ => {}
    }
    read
}

/// The names an original document takes before the merge: `defs` where an
/// object is defined, `refs` where it is read. They differ for an object that
/// another one replaced: its readers follow, its own definition goes.
struct Renames<'a> {
    original: BTreeSet<&'a str>,
    defs: BTreeMap<String, String>,
    refs: BTreeMap<String, String>,
    /// Why each text cannot take its new name, by the number in `captured`.
    captures: RefCell<Vec<String>>,
}

/// The original and the baseline with the current labels; `None` for one that
/// stays as it is.
#[derive(Default)]
pub(super) struct Relabelled {
    pub source: Option<String>,
    pub base: Option<String>,
    captures: Vec<String>,
}

const CAPTURED: &str = "geokernelCaptured_{";

impl Relabelled {
    /// Why `saved` cannot be written: a text that is still in it has a local
    /// variable of the name an object it reads got.
    pub fn captured_in(&self, saved: &str) -> Option<&str> {
        let numbers = saved.split(CAPTURED).skip(1);
        numbers
            .filter_map(|text| text.split_once('}')?.0.parse::<usize>().ok())
            .find_map(|number| self.captures.get(number).map(String::as_str))
    }
}

/// Gives the objects of the original and the baseline their current labels,
/// so that a renamed object is no deletion and the native commands that read
/// it follow. A native object whose label the editor uses now gets a free one,
/// and so does an object whose label went to another one.
pub(super) fn relabel(
    source: &Node<'_>,
    base: &Node<'_>,
    changed: &Node<'_>,
    origins: &Origins,
) -> Result<Relabelled, ExportError> {
    let (Some(original), Some(known), Some(edited)) = (
        construction(source).map(labels),
        construction(base).map(labels),
        construction(changed).map(labels),
    ) else {
        return Ok(Relabelled::default());
    };
    let current = origins
        .values()
        .filter_map(Origin::label)
        .collect::<BTreeSet<_>>();
    let mut used = [&original, &known, &edited, &current]
        .into_iter()
        .flatten()
        .map(|label| (*label).to_owned())
        .collect::<BTreeSet<_>>();
    let mut suffix = 1;
    let mut free = || loop {
        let name = format!("Native_{{{suffix}}}");
        suffix += 1;
        if used.insert(name.clone()) {
            return name;
        }
    };
    let mut defs = BTreeMap::new();
    let mut refs = BTreeMap::new();
    for &label in original.union(&known) {
        let native = original.contains(label);
        let (def, reference) = match origins.get(label) {
            Some(Origin::Kept(name)) if name == label => continue,
            // Only the baseline has the label, for an output the original
            // leaves without one: the new name is an edit to write.
            Some(Origin::Kept(_)) if !native => (free(), String::new()),
            Some(Origin::Kept(name)) => (name.clone(), name.clone()),
            Some(Origin::Replaced(name)) => (free(), name.clone()),
            Some(Origin::Freed(_) | Origin::Gone) => {
                let name = free();
                (name.clone(), name)
            }
            None if !known.contains(label)
                && (edited.contains(label) || current.contains(label)) =>
            {
                let name = free();
                (name.clone(), name)
            }
            None => continue,
        };
        defs.insert(label.to_owned(), def);
        if native {
            refs.insert(label.to_owned(), reference);
        }
    }
    let names = Renames {
        original,
        defs,
        refs,
        captures: RefCell::default(),
    };
    Ok(Relabelled {
        source: names.apply(source)?,
        base: names.apply(base)?,
        captures: names.captures.into_inner(),
    })
}

fn labels<'a>(construction: &'a Node<'a>) -> BTreeSet<&'a str> {
    construction.children.iter().flat_map(outputs).collect()
}

impl Renames<'_> {
    fn apply(&self, root: &Node<'_>) -> Result<Option<String>, ExportError> {
        if self.defs.is_empty() {
            return Ok(None);
        }
        rewrite(root, &|parent, node| {
            let mut replaced = Replaced::new();
            texts(parent, node, |text, binds| {
                let new = match (node.name.as_str(), text.key) {
                    ("element" | "expression", "label") | ("output", _) => {
                        self.defs.get(text.value).cloned()
                    }
                    ("input" | "group", _)
                    | (
                        _,
                        "exp" | "showObject" | "dynamicr" | "dynamicg" | "dynamicb" | "dynamica",
                    )
                    | ("animation", "step" | "speed")
                    | ("slider", "min" | "max")
                    | ("incrementY" | "dynamicCaption" | "parentLabel", "val")
                    | ("startPoint", "label")
                    | ("axis", "tickExpression")
                    | ("tableview", "xValues")
                    | ("viewId", "plane") => self.rename(text.value, &text.names, binds)?,
                    _ => None,
                };
                if let Some(new) = new {
                    replaced.insert(text.key.to_owned(), new);
                }
                Ok::<_, ExportError>(())
            })?;
            Ok(replaced)
        })
    }

    /// `source` with the names it reads replaced, unless it reads none of them.
    fn rename(
        &self,
        source: &str,
        names: &[(usize, &str)],
        binds: &dyn Fn(&str, usize) -> bool,
    ) -> Result<Option<String>, ExportError> {
        let mut result = String::new();
        let mut cursor = 0;
        for &(start, name) in names {
            let (label, primes) = label_of(name, &self.original);
            let Some(new) = self.refs.get(label.as_ref()) else {
                continue;
            };
            push(&mut result, &source[cursor..start])?;
            cursor = start + name.len();
            if binds(new, start) {
                // The definition may be gone from the file that is written.
                let mut captures = self.captures.borrow_mut();
                push(&mut result, &format!("{CAPTURED}{}}}", captures.len()))?;
                captures.push(format!("`{new}` is a variable in `{source}`"));
                continue;
            }
            let row = new.find(|c: char| c.is_ascii_digit());
            match row.filter(|_| name.contains('$') && Address::parse(new).is_some()) {
                Some(row) => {
                    let fixed = |fixed| if fixed { "$" } else { "" };
                    push(&mut result, fixed(name.starts_with('$')))?;
                    push(&mut result, &new[..row])?;
                    push(&mut result, fixed(name[1..].contains('$')))?;
                    push(&mut result, &new[row..])?;
                }
                None => push(&mut result, new)?,
            }
            push(&mut result, primes)?;
        }
        if cursor == 0 {
            return Ok(None);
        }
        push(&mut result, &source[cursor..])?;
        Ok(Some(result))
    }
}

#[derive(Clone, Copy)]
struct Record<'a> {
    source: Option<usize>,
    base: Option<&'a Node<'a>>,
    edited: &'a Node<'a>,
}

impl<'a> Record<'a> {
    fn effective(self, source: &'a [Node<'a>]) -> &'a Node<'a> {
        match (self.source, self.base) {
            (Some(i), Some(base)) if base.same(self.edited) => &source[i],
            _ => self.edited,
        }
    }
}

pub(super) fn merge_children<'a>(
    out: &mut String,
    source: &'a Node<'a>,
    base: &'a Node<'a>,
    changed: &'a Node<'a>,
) -> Result<(), ExportError> {
    let source_keys = source.keys();
    let base_keys = base.keys();
    let changed_keys = changed.keys();
    let source_map = source_keys
        .iter()
        .copied()
        .enumerate()
        .map(|(i, key)| (key, i))
        .collect::<BTreeMap<_, _>>();
    let base_map = base_keys
        .iter()
        .copied()
        .zip(&base.children)
        .collect::<BTreeMap<_, _>>();
    let changed_map = changed_keys
        .iter()
        .copied()
        .enumerate()
        .map(|(i, key)| (key, i))
        .collect::<BTreeMap<_, _>>();
    let old_labels = base
        .children
        .iter()
        .flat_map(outputs)
        .collect::<BTreeSet<_>>();
    let new_labels = changed
        .children
        .iter()
        .flat_map(outputs)
        .collect::<BTreeSet<_>>();
    let mut deleted = old_labels
        .difference(&new_labels)
        .copied()
        .collect::<BTreeSet<_>>();
    // The lost roots of commands that still have another one.
    let mut lost = BTreeSet::new();
    let roots = roots(&changed.children);
    // A native command may have output slots that the importer skipped.
    // Remove those outputs together with their command or replaced slot.
    for (&key, &i) in &source_map {
        let Some(old) = base_map.get(&key).filter(|old| old.name == "command") else {
            continue;
        };
        let original = &source.children[i];
        let saved = |node: &'a Node<'a>| {
            node.children
                .iter()
                .find(|child| child.name == "output")
                .map(|output| &output.attributes)
        };
        let Some(original) = saved(original) else {
            continue;
        };
        let old = saved(old);
        let edited = changed_map
            .get(&key)
            .and_then(|&i| saved(&changed.children[i]));
        for (slot, label) in original {
            if !new_labels.contains(label.as_str())
                && (edited.is_none()
                    || edited.and_then(|out| out.get(slot)) != old.and_then(|out| out.get(slot)))
            {
                deleted.insert(label);
            }
        }
        let command = &source.children[i];
        let name = command.attributes.get("name").map_or("", String::as_str);
        // A redefinition with fewer outputs removes the others for good.
        let slots = slot_count(command);
        let kept = |label| roots.get(&(name, label)).is_some_and(|&now| now >= slots);
        if outputs(command).any(kept) {
            let known = outputs(command).filter(|label| old_labels.contains(label));
            lost.extend(known.filter(|label| !new_labels.contains(label)));
        }
    }
    let retained = source_keys
        .iter()
        .enumerate()
        .filter(|(_, key)| !base_map.contains_key(*key))
        .map(|(i, _)| &source.children[i])
        .collect::<Vec<_>>();
    let labels = [source, changed]
        .into_iter()
        .flat_map(|node| node.children.iter().flat_map(outputs))
        .collect::<BTreeSet<_>>();
    let reads_lost = |node: &&Node<'_>| {
        let mut read = inputs(node, &labels).into_iter();
        read.any(|label| lost.contains(label.as_str()))
    };
    // The reference keeps a root that another object reads; the construction
    // does not know of the readers in a native command.
    if !lost.is_empty() && retained.iter().any(reads_lost) {
        return Err(failure(
            "a command that cannot be read needs a root that has no label now",
        ));
    }
    remove_descendants(&retained, &labels, &mut deleted);

    let record = |i: usize| {
        let key = changed_keys[i];
        Record {
            source: source_map.get(&key).copied(),
            base: base_map.get(&key).copied(),
            edited: &changed.children[i],
        }
    };
    let in_both = |key: &&_| {
        source_map.contains_key(*key)
            && base_map.contains_key(*key)
            && changed_map.contains_key(*key)
    };
    let reordered = !base_keys
        .iter()
        .filter(in_both)
        .eq(changed_keys.iter().filter(in_both));
    let mut edits = (0..changed.children.len())
        .filter(|&i| {
            let edit = record(i);
            if reordered {
                edit.source.is_some() || edit.base.is_none_or(|old| !old.same(edit.edited))
            } else {
                edit.source.is_none() && edit.base.is_none_or(|old| !old.same(edit.edited))
            }
        })
        .peekable();

    let mut records = Vec::new();
    for (i, &key) in source_keys.iter().enumerate() {
        if !base_map.contains_key(&key) {
            let node = &source.children[i];
            if !outputs(node).any(|label| deleted.contains(label)) {
                records.push(Record {
                    source: Some(i),
                    base: None,
                    edited: node,
                });
            }
        } else if let Some(&next) = changed_map.get(&key) {
            if reordered {
                records.extend(edits.next().map(record));
            } else {
                while edits.peek().is_some_and(|&index| index < next) {
                    records.extend(edits.next().map(record));
                }
                records.push(record(next));
            }
        }
    }
    records.extend(edits.map(record));
    let order = if reordered || reads_ahead(&records, &labels) {
        definition_order(&records, &source.children, &labels)
    } else {
        (0..records.len()).collect()
    };
    write_records(out, source, &records, order)
}

/// The number of output slots of a command, with the empty ones.
fn slot_count(command: &Node<'_>) -> usize {
    let mut children = command.children.iter();
    let output = children.find(|child| child.name == "output");
    output.map_or(0, |output| output.attributes.len())
}

/// The outputs of the commands whose algorithms remove a root that they do not
/// have now and that no object reads, each with the name of its command, and
/// the number of output slots the command has now.
fn roots<'a>(nodes: &'a [Node<'a>]) -> BTreeMap<(&'a str, &'a str), usize> {
    let commands = nodes.iter().filter_map(|node| {
        let name = node.attributes.get("name")?.as_str();
        matches!(name, "Root" | "Roots" | "Extremum").then_some((name, node))
    });
    commands
        .flat_map(|(name, node)| outputs(node).map(move |label| ((name, label), slot_count(node))))
        .collect()
}

/// Deleting an input deletes its dependent algorithms along with their outputs.
fn remove_descendants<'a>(
    retained: &[&'a Node<'a>],
    labels: &BTreeSet<&str>,
    deleted: &mut BTreeSet<&'a str>,
) {
    if deleted.is_empty() {
        return;
    }
    let mut dependents: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for &node in retained {
        for input in inputs(node, labels) {
            dependents.entry(input).or_default().push(node);
        }
    }
    let mut pending = deleted.iter().copied().collect::<Vec<_>>();
    while let Some(label) = pending.pop() {
        for node in dependents.remove(label).into_iter().flatten() {
            for label in outputs(node) {
                if deleted.insert(label) {
                    pending.push(label);
                }
            }
        }
    }
}

/// Whether a native record reads an object defined after it, as the readers
/// of a point do that was dropped on a later one.
fn reads_ahead(records: &[Record<'_>], labels: &BTreeSet<&str>) -> bool {
    let mut later = BTreeSet::new();
    records.iter().rev().any(|record| {
        let native = record.source.is_some() && record.base.is_none();
        let mut own = outputs(record.edited).collect::<BTreeSet<_>>();
        let ahead = native
            && inputs(record.edited, labels)
                .iter()
                .any(|label| later.contains(label.as_str()) && !own.contains(label.as_str()));
        later.append(&mut own);
        ahead
    })
}

/// Keep the edited order wherever it honours the surviving native dependencies.
fn definition_order(
    records: &[Record<'_>],
    source: &[Node<'_>],
    known: &BTreeSet<&str>,
) -> Vec<usize> {
    let mut labels = BTreeMap::new();
    for (i, record) in records.iter().enumerate() {
        let node = record.effective(source);
        for label in outputs(node) {
            if node.name == "element" {
                labels.entry(label).or_insert(i);
            } else {
                labels.insert(label, i);
            }
        }
    }
    let mut indegree = vec![0; records.len()];
    let mut uses = vec![Vec::new(); records.len()];
    for (i, record) in records.iter().enumerate() {
        let node = record.effective(source);
        let owner = (node.name == "element").then(|| node.identity()).flatten();
        for dependency in inputs(node, known)
            .into_iter()
            .chain(owner.map(str::to_owned))
        {
            if let Some(&at) = labels.get(dependency.as_str()).filter(|&&at| at != i) {
                uses[at].push(i);
                indegree[i] += 1;
            }
        }
    }
    let mut ready = indegree
        .iter()
        .enumerate()
        .filter_map(|(i, &n)| (n == 0).then_some(i))
        .collect::<BTreeSet<_>>();
    let mut order = Vec::new();
    while let Some(i) = ready.pop_first() {
        order.push(i);
        for &at in &uses[i] {
            indegree[at] -= 1;
            if indegree[at] == 0 {
                ready.insert(at);
            }
        }
    }
    if order.len() == records.len() {
        order
    } else {
        // The native XML may include expressions with unresolved or cyclic names.
        (0..records.len()).collect()
    }
}

fn write_records(
    out: &mut String,
    source: &Node<'_>,
    records: &[Record<'_>],
    order: Vec<usize>,
) -> Result<(), ExportError> {
    let kept: BTreeSet<_> = records.iter().filter_map(|record| record.source).collect();
    let mut prefixes = BTreeMap::new();
    let mut prefix = String::new();
    let mut start = source.body;
    for (i, node) in source.children.iter().enumerate() {
        push(&mut prefix, &source.xml[start..node.start])?;
        start = node.end;
        if kept.contains(&i) {
            prefixes.insert(i, std::mem::take(&mut prefix));
        }
    }
    for i in order {
        let record = records[i];
        if let Some(i) = record.source {
            push(out, &prefixes[&i])?;
            if let Some(base) = record.base {
                merge_node(out, &source.children[i], base, record.edited)?;
                continue;
            }
        } else {
            push(out, "\n")?;
        }
        push(out, record.edited.raw())?;
    }
    push(out, &prefix)?;
    push(out, &source.xml[start..source.close])
}
