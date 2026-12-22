mod construction;

use super::{error, failure, ExportError, Origin, Origins, MAX_XML_BYTES};
use quick_xml::{
    events::{BytesStart, Event},
    Reader,
};
use std::collections::{BTreeMap, BTreeSet};

type Attributes = BTreeMap<String, String>;

struct Node<'a> {
    xml: &'a str,
    name: String,
    attributes: Attributes,
    children: Vec<Node<'a>>,
    start: usize,
    body: usize,
    close: usize,
    end: usize,
}

impl<'a> Node<'a> {
    fn new(
        xml: &'a str,
        tag: &BytesStart<'_>,
        start: usize,
        body: usize,
    ) -> Result<Self, ExportError> {
        let name = tag.name().as_ref().to_owned();
        let attributes = tag
            .attributes()
            .map(|attribute| {
                let attribute = attribute.map_err(error)?;
                let key = attribute.key.as_ref();
                let val = attribute
                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                    .map_err(error)?;
                Ok((key.to_owned(), val.into_owned()))
            })
            .collect::<Result<Attributes, ExportError>>()?;
        Ok(Self {
            xml,
            name,
            attributes,
            children: Vec::new(),
            start,
            body,
            close: body,
            end: body,
        })
    }

    fn raw(&self) -> &'a str {
        &self.xml[self.start..self.end]
    }

    /// Equal XML, whatever the order and the spelling of the attributes.
    fn same(&self, other: &Self) -> bool {
        self.raw() == other.raw()
            || self.name == other.name
                && self.attributes == other.attributes
                && self.children.len() == other.children.len()
                && if self.children.is_empty() {
                    self.xml[self.body..self.close] == other.xml[other.body..other.close]
                } else {
                    self.children
                        .iter()
                        .zip(&other.children)
                        .all(|(a, b)| a.same(b))
                }
    }

    fn identity(&self) -> Option<&str> {
        match self.name.as_str() {
            "element" | "expression" | "cell" => self.attributes.get("label").map(String::as_str),
            "command" => self
                .children
                .iter()
                .find(|child| child.name == "output")
                .and_then(|output| {
                    output
                        .attributes
                        .iter()
                        .filter(|(_, val)| !val.is_empty())
                        .min_by_key(|(key, _)| key.len())
                        .map(|(_, val)| val.as_str())
                }),
            "macro" => self.attributes.get("cmdName").map(String::as_str),
            "view" => self.attributes.get("id").map(String::as_str),
            "pane" => self.attributes.get("location").map(String::as_str),
            _ => None,
        }
    }

    fn keys(&self) -> Vec<Key<'_>> {
        let mut counts = BTreeMap::new();
        self.children
            .iter()
            .map(|child| {
                let name = child.name.as_str();
                let id = child.identity();
                let count = counts.entry((name, id)).or_insert(0);
                let key = Key {
                    name,
                    id,
                    ordinal: *count,
                };
                *count += 1;
                key
            })
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key<'a> {
    name: &'a str,
    id: Option<&'a str>,
    ordinal: usize,
}

pub(super) fn merge(
    original: &str,
    baseline: &str,
    edited: &str,
    origins: &Origins,
) -> Result<String, ExportError> {
    let unmoved = |(label, origin): (&String, &Origin)| origin.label() == Some(label.as_str());
    if baseline == edited && origins.iter().all(unmoved) {
        return Ok(original.to_owned());
    }
    let mut source = parse(original)?;
    let mut base = parse(baseline)?;
    let changed = parse(edited)?;
    let (named_source, named_base) = construction::relabel(&source, &base, &changed, origins)?;
    if let Some(xml) = &named_source {
        source = parse(xml)?;
    }
    if let Some(xml) = &named_base {
        base = parse(xml)?;
    }
    let original = source.xml;
    if source.name != base.name || base.name != changed.name {
        return Err(failure("the saved XML changed document type"));
    }
    let mut result = String::new();
    push(&mut result, &original[..source.start])?;
    merge_node(&mut result, &source, &base, &changed)?;
    push(&mut result, &original[source.end..])?;
    Ok(result)
}

fn parse(xml: &str) -> Result<Node<'_>, ExportError> {
    let mut reader = Reader::from_str(xml);
    let mut stack = Vec::<Node>::new();
    let mut root = None;
    let mut nodes = 0;
    loop {
        let start = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(error)?;
        let end = reader.buffer_position() as usize;
        if matches!(event, Event::Start(_) | Event::Empty(_)) {
            nodes += 1;
            if nodes > crate::xml::MAX_ITEMS || stack.len() >= crate::xml::MAX_DEPTH {
                return Err(failure("native save exceeds the import XML limits"));
            }
        }
        let node = match event {
            Event::Start(tag) => {
                stack.push(Node::new(xml, &tag, start, end)?);
                continue;
            }
            Event::Empty(tag) => Node::new(xml, &tag, start, end)?,
            Event::End(_) => {
                let mut node = stack
                    .pop()
                    .ok_or_else(|| failure("unmatched XML end tag"))?;
                node.close = start;
                node.end = end;
                node
            }
            Event::Eof => break,
            _ => continue,
        };
        if let Some(parent) = stack.last_mut() {
            parent.children.push(node);
        } else if root.replace(node).is_some() {
            return Err(failure("native save needs a single XML root"));
        }
    }
    root.filter(|_| stack.is_empty())
        .ok_or_else(|| failure("incomplete native XML"))
}

fn merge_node(
    out: &mut String,
    source: &Node<'_>,
    base: &Node<'_>,
    changed: &Node<'_>,
) -> Result<(), ExportError> {
    if base.same(changed) {
        return push(out, source.raw());
    }
    let empty = source.body == source.end && changed.body == changed.end;
    if source.attributes == changed.attributes && (source.body == source.end) == empty {
        push(out, &source.xml[source.start..source.body])?;
    } else {
        let mut attrs = source.attributes.clone();
        for (name, old) in &base.attributes {
            if !changed.attributes.contains_key(name) && attrs.get(name) == Some(old) {
                attrs.remove(name);
            }
        }
        for (name, value) in &changed.attributes {
            if base.attributes.get(name) != Some(value) {
                attrs.insert(name.clone(), value.clone());
            }
        }
        push_tag(out, &source.name, &attrs, empty)?;
    }
    if empty {
        return Ok(());
    }

    if source.children.is_empty() && base.children.is_empty() && changed.children.is_empty() {
        let raw_body = |n: &Node<'_>| (n.body, n.close);
        let (start, end) = raw_body(base);
        let old_body = &base.xml[start..end];
        let edited_body = &changed.xml[changed.body..changed.close];
        let source_body = &source.xml[source.body..source.close];
        push(
            out,
            if old_body == edited_body {
                source_body
            } else {
                edited_body
            },
        )?;
    } else {
        merge_children(out, source, base, changed)?;
    }

    if source.close == source.end {
        push(out, "</")?;
        push(out, &source.name)?;
        push(out, ">")
    } else {
        push(out, &source.xml[source.close..source.end])
    }
}

fn merge_children(
    out: &mut String,
    source: &Node<'_>,
    base: &Node<'_>,
    changed: &Node<'_>,
) -> Result<(), ExportError> {
    if source.name == "construction" {
        return construction::merge_children(out, source, base, changed);
    }
    let source_keys = source.keys();
    let base_keys = base.keys();
    let changed_keys = changed.keys();
    let source_set = source_keys.iter().copied().collect::<BTreeSet<_>>();
    let base_map = base_keys
        .iter()
        .copied()
        .zip(&base.children)
        .collect::<BTreeMap<_, _>>();
    let changed_map = changed_keys
        .iter()
        .copied()
        .enumerate()
        .map(|(i, key)| (key, (i, &changed.children[i])))
        .collect::<BTreeMap<_, _>>();

    let mut insertions = changed_keys
        .iter()
        .enumerate()
        .filter(|(_, key)| !source_set.contains(*key))
        .filter_map(|(i, key)| {
            let node = &changed.children[i];
            base_map
                .get(key)
                .is_none_or(|old| !old.same(node))
                .then_some((i, node))
        })
        .peekable();

    let mut cursor = source.body;
    for (key, node) in source_keys.into_iter().zip(&source.children) {
        push(out, &source.xml[cursor..node.start])?;
        cursor = node.end;
        match (base_map.get(&key), changed_map.get(&key)) {
            (None, Some((_, new))) if matches!(key.name, "cell" | "macro") => {
                let empty = Node {
                    xml: "",
                    name: node.name.clone(),
                    attributes: Attributes::new(),
                    children: vec![],
                    start: 0,
                    body: 0,
                    close: 0,
                    end: 0,
                };
                merge_node(out, node, &empty, new)?;
            }
            (None, _) => push(out, node.raw())?,
            (Some(old), Some((index, new))) => {
                while insertions.peek().is_some_and(|(next, _)| next < index) {
                    let (_, inserted) = insertions.next().expect("next insertion");
                    push(out, inserted.raw())?;
                    push(out, "\n")?;
                }
                merge_node(out, node, old, new)?;
            }
            (Some(_), None) => {}
        }
    }
    for (_, inserted) in insertions {
        push(out, "\n")?;
        push(out, inserted.raw())?;
    }
    push(out, &source.xml[cursor..source.close])
}

pub(super) fn rename_assets(
    xml: &str,
    names: &BTreeMap<&str, String>,
) -> Result<Option<String>, ExportError> {
    if names.is_empty() {
        return Ok(None);
    }
    let root = parse(xml)?;
    rewrite(&root, &|node, key, value| {
        let asset = match (node.name.as_str(), key) {
            ("file", "name") | ("objColor", "image") | ("macro", "iconFile") => true,
            ("tag", "value") => node
                .attributes
                .get("key")
                .is_some_and(|key| key == "barImage"),
            _ => false,
        };
        Ok(asset.then(|| names.get(value).cloned()).flatten())
    })
}

fn rewrite(
    root: &Node<'_>,
    replace: &impl Fn(&Node<'_>, &str, &str) -> Result<Option<String>, ExportError>,
) -> Result<Option<String>, ExportError> {
    fn visit(
        node: &Node<'_>,
        replace: &impl Fn(&Node<'_>, &str, &str) -> Result<Option<String>, ExportError>,
        rewritten: &mut String,
        cursor: &mut usize,
    ) -> Result<(), ExportError> {
        let mut attributes = node.attributes.clone();
        let mut changed = false;
        for (key, value) in &mut attributes {
            if let Some(new) = replace(node, key, value)? {
                *value = new;
                changed = true;
            }
        }
        if changed {
            push(rewritten, &node.xml[*cursor..node.start])?;
            push_tag(rewritten, &node.name, &attributes, node.body == node.end)?;
            *cursor = node.body;
        }
        for child in &node.children {
            visit(child, replace, rewritten, cursor)?;
        }
        Ok(())
    }

    let mut rewritten = String::new();
    let mut cursor = 0;
    visit(root, replace, &mut rewritten, &mut cursor)?;
    if cursor == 0 {
        return Ok(None);
    }
    push(&mut rewritten, &root.xml[cursor..])?;
    Ok(Some(rewritten))
}

/// Writes an opening tag. A control character stays a reference, as the
/// original has it: raw it would be no XML.
fn push_tag(
    out: &mut String,
    name: &str,
    attributes: &Attributes,
    empty: bool,
) -> Result<(), ExportError> {
    push(out, "<")?;
    push(out, name)?;
    for (key, value) in attributes {
        push(out, " ")?;
        push(out, key)?;
        push(out, "=\"")?;
        for part in value.split_inclusive(|c: char| c < ' ' || "&<>'\"".contains(c)) {
            let last = part.char_indices().next_back().expect("a nonempty part");
            let named = match last.1 {
                '&' => "&amp;",
                '<' => "&lt;",
                '>' => "&gt;",
                '\'' => "&apos;",
                '"' => "&quot;",
                c if c < ' ' => &format!("&#{};", c as u32),
                _ => {
                    push(out, part)?;
                    continue;
                }
            };
            push(out, &part[..last.0])?;
            push(out, named)?;
        }
        push(out, "\"")?;
    }
    push(out, if empty { "/>" } else { ">" })
}

fn push(buffer: &mut String, text: &str) -> Result<(), ExportError> {
    if buffer.len() as u64 + text.len() as u64 > MAX_XML_BYTES {
        return Err(failure("construction XML exceeds the import size limit"));
    }
    buffer.push_str(text);
    Ok(())
}
