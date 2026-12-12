use super::{merge_node, push, rewrite, ExportError, Node};
use geo_kernel::expr::expression_names;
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

fn inputs<'a>(node: &'a Node<'a>) -> impl Iterator<Item = &'a str> {
    let args = node
        .children
        .iter()
        .find(|child| node.name == "command" && child.name == "input")
        .into_iter()
        .flat_map(|input| input.attributes.values());
    let expression = (node.name == "expression")
        .then(|| node.attributes.get("exp"))
        .flatten();
    args.chain(expression).flat_map(|arg| expression_names(arg))
}

pub(super) fn rename_collisions(
    source: &Node<'_>,
    base: &Node<'_>,
    changed: &Node<'_>,
) -> Result<Option<String>, ExportError> {
    let (Some(source), Some(base), Some(changed)) = (
        construction(source),
        construction(base),
        construction(changed),
    ) else {
        return Ok(None);
    };
    let labels = |node: &Node<'_>| {
        node.children
            .iter()
            .flat_map(outputs)
            .map(str::to_owned)
            .collect::<BTreeSet<_>>()
    };
    let original = labels(source);
    let known = labels(base);
    let edited = labels(changed);
    let mut used = &original | &edited;
    let mut names = BTreeMap::new();
    let mut suffix = 1;
    for label in original.intersection(&edited) {
        if known.contains(label) {
            continue;
        }
        let fresh = loop {
            let name = format!("Native_{{{suffix}}}");
            suffix += 1;
            if used.insert(name.clone()) {
                break name;
            }
        };
        names.insert(label.as_str(), fresh);
    }
    if names.is_empty() {
        return Ok(None);
    }
    rewrite(
        source,
        &|node, key, value| match (node.name.as_str(), key) {
            ("element" | "expression", "label") | ("output", _) => names.get(value).cloned(),
            ("input", _)
            | (_, "exp" | "showObject" | "dynamicr" | "dynamicg" | "dynamicb" | "dynamica")
            | ("animation", "step" | "speed")
            | ("verticalIncrement", "val") => rename_names(value, &names),
            _ => None,
        },
    )
}

fn rename_names(source: &str, names: &BTreeMap<&str, String>) -> Option<String> {
    let replaced = expression_names(source)
        .into_iter()
        .filter_map(|name| names.get(name).map(|replacement| (name, replacement)));
    let mut result = String::new();
    let mut cursor = 0;
    for (name, replacement) in replaced {
        let start = name.as_ptr() as usize - source.as_ptr() as usize;
        result.push_str(&source[cursor..start]);
        result.push_str(replacement);
        cursor = start + name.len();
    }
    if cursor == 0 {
        return None;
    }
    result.push_str(&source[cursor..]);
    Some(result)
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
            (Some(i), Some(base)) if base.raw() == self.edited.raw() => &source[i],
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
                edit.source.is_some() || edit.base.is_none_or(|old| old.raw() != edit.edited.raw())
            } else {
                edit.source.is_none() && edit.base.is_none_or(|old| old.raw() != edit.edited.raw())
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
    let order = if reordered {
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
    let mut dependents: BTreeMap<_, Vec<_>> = BTreeMap::new();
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
        for dependency in inputs(node).chain(owner) {
            if let Some(&at) = labels.get(dependency).filter(|&&at| at != i) {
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
