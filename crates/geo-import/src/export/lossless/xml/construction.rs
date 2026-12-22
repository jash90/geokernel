use super::super::{Origin, Origins};
use super::{merge_node, push, rewrite, ExportError, Node};
use geo_kernel::expr::expression_names;
use geo_kernel::spreadsheet::Address;
use std::borrow::Cow;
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

fn inputs<'a>(node: &'a Node<'a>) -> impl Iterator<Item = Cow<'a, str>> {
    let args = node
        .children
        .iter()
        .find(|child| node.name == "command" && child.name == "input")
        .into_iter()
        .flat_map(|input| input.attributes.values());
    let expression = (node.name == "expression")
        .then(|| node.attributes.get("exp"))
        .flatten();
    args.chain(expression)
        .flat_map(|arg| names_in(arg))
        .map(plain_name)
}

/// The names an original document takes before the merge: `defs` where an
/// object is defined, `refs` where it is read. They differ for an object that
/// another one replaced: its readers follow, its own definition goes.
#[derive(Default)]
struct Renames {
    defs: BTreeMap<String, String>,
    refs: BTreeMap<String, String>,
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
) -> Result<(Option<String>, Option<String>), ExportError> {
    let (Some(original), Some(known), Some(edited)) = (
        construction(source).map(labels),
        construction(base).map(labels),
        construction(changed).map(labels),
    ) else {
        return Ok((None, None));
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
    let mut names = Renames::default();
    for &label in original.union(&known) {
        let (def, reference) = match origins.get(label) {
            Some(Origin::Kept(name)) if name == label => continue,
            Some(Origin::Kept(name)) => (name.clone(), name.clone()),
            Some(Origin::Replaced(name)) => (free(), name.clone()),
            Some(Origin::Gone) => {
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
        names.defs.insert(label.to_owned(), def);
        names.refs.insert(label.to_owned(), reference);
    }
    Ok((names.apply(source)?, names.apply(base)?))
}

fn labels<'a>(construction: &'a Node<'a>) -> BTreeSet<&'a str> {
    construction.children.iter().flat_map(outputs).collect()
}

impl Renames {
    fn apply(&self, root: &Node<'_>) -> Result<Option<String>, ExportError> {
        if self.defs.is_empty() {
            return Ok(None);
        }
        rewrite(root, &|node, key, value| match (node.name.as_str(), key) {
            ("element" | "expression", "label") | ("output", _) => {
                Ok(self.defs.get(value).cloned())
            }
            ("input" | "group", _)
            | (_, "exp" | "showObject" | "dynamicr" | "dynamicg" | "dynamicb" | "dynamica")
            | ("animation", "step" | "speed")
            | ("slider", "min" | "max")
            | ("incrementY" | "dynamicCaption" | "parentLabel", "val") => {
                rename_names(value, &self.refs)
            }
            _ => Ok(None),
        })
    }
}

/// The names `source` reads, but for the ends of a cell range: they are
/// addresses, which stay when a cell moves or goes. A command may be native
/// because its argument is beyond our parser: then every word outside the
/// quoted strings counts.
fn names_in(source: &str) -> Vec<&str> {
    let mut names = expression_names(source);
    if names.is_empty() {
        names = words_in(source);
    }
    let offset = |name: &str| name.as_ptr() as usize - source.as_ptr() as usize;
    let cell = |name: &str| Address::parse(name).is_some();
    let ranges: BTreeSet<usize> = names
        .windows(2)
        .filter(|pair| {
            cell(pair[0])
                && cell(pair[1])
                && source[offset(pair[0]) + pair[0].len()..offset(pair[1])].trim() == ":"
        })
        .flat_map(|pair| [offset(pair[0]), offset(pair[1])])
        .collect();
    names.retain(|name| !ranges.contains(&offset(name)));
    names
}

fn words_in(source: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut quoted = false;
    let mut start = None;
    let mut index = false;
    for (at, ch) in source.char_indices().chain([(source.len(), ' ')]) {
        if start.is_some() {
            let opens = ch == '{' && source[..at].ends_with('_');
            let inside = index && ch != '"';
            if opens || inside || ch.is_alphanumeric() || matches!(ch, '_' | '\'' | '$') {
                index = opens || (index && ch != '}');
                continue;
            }
            names.push(&source[start.take().expect("a started name")..at]);
            index = false;
        }
        if ch == '"' {
            quoted = !quoted;
        } else if !quoted && (ch.is_alphabetic() || ch == '$') {
            start = Some(at);
        }
    }
    names
}

/// The label an absolute cell reference such as `$A$1` names.
fn plain_name(name: &str) -> Cow<'_, str> {
    match Address::parse(name) {
        Some(address) if name.contains('$') => address.label().into(),
        _ => name.into(),
    }
}

fn rename_names(
    source: &str,
    names: &BTreeMap<String, String>,
) -> Result<Option<String>, ExportError> {
    let mut result = String::new();
    let mut cursor = 0;
    for name in names_in(source) {
        let Some(new) = names.get(plain_name(name).as_ref()) else {
            continue;
        };
        let start = name.as_ptr() as usize - source.as_ptr() as usize;
        push(&mut result, &source[cursor..start])?;
        let row = new.find(|c: char| c.is_ascii_digit());
        match row.filter(|_| name.contains('$') && Address::parse(new).is_some()) {
            Some(row) => {
                let fixed = |fixed| if fixed { "$" } else { "" };
                let (column_fixed, row_fixed) = (name.starts_with('$'), name[1..].contains('$'));
                push(&mut result, fixed(column_fixed))?;
                push(&mut result, &new[..row])?;
                push(&mut result, fixed(row_fixed))?;
                push(&mut result, &new[row..])?;
            }
            None => push(&mut result, new)?,
        }
        cursor = start + name.len();
    }
    if cursor == 0 {
        return Ok(None);
    }
    push(&mut result, &source[cursor..])?;
    Ok(Some(result))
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
    }
    let retained = source_keys
        .iter()
        .enumerate()
        .filter(|(_, key)| !base_map.contains_key(*key))
        .map(|(i, _)| &source.children[i])
        .collect::<Vec<_>>();
    remove_descendants(&retained, &mut deleted);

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
    let order = if reordered || reads_ahead(&records) {
        definition_order(&records, &source.children)
    } else {
        (0..records.len()).collect()
    };
    write_records(out, source, &records, order)
}

/// Deleting an input deletes its dependent algorithms along with their outputs.
fn remove_descendants<'a>(retained: &[&'a Node<'a>], deleted: &mut BTreeSet<&'a str>) {
    if deleted.is_empty() {
        return;
    }
    let mut dependents: BTreeMap<Cow<'_, str>, Vec<_>> = BTreeMap::new();
    for &node in retained {
        for input in inputs(node) {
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

/// Whether a native record reads an object the editor added after it, as the
/// readers of a point do that was dropped on a new one.
fn reads_ahead(records: &[Record<'_>]) -> bool {
    let mut added = BTreeSet::new();
    records.iter().rev().any(|record| {
        if record.source.is_none() {
            added.extend(outputs(record.edited));
        }
        record.source.is_some()
            && record.base.is_none()
            && inputs(record.edited).any(|label| added.contains(label.as_ref()))
    })
}

/// Keep the edited order wherever it honours the surviving native dependencies.
fn definition_order(records: &[Record<'_>], source: &[Node<'_>]) -> Vec<usize> {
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
        for dependency in inputs(node).chain(owner.map(Cow::Borrowed)) {
            if let Some(&at) = labels.get(dependency.as_ref()).filter(|&&at| at != i) {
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
