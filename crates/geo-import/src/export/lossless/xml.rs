mod construction;
mod reads;

use super::{error, failure, ExportError, Origin, Origins, MAX_XML_BYTES};
use quick_xml::{
    events::{BytesStart, Event},
    Reader,
};
use std::collections::{BTreeMap, BTreeSet};

const OTHER_ROOT: &str = "the saved XML changed document type";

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

    fn open_tag(&self) -> &'a str {
        &self.xml[self.start..self.body]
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
            "tag" => self.attributes.get("key").map(String::as_str),
            _ => None,
        }
    }

    /// The bar or slice a `<tag>` of a chart styles.
    fn part(&self) -> Option<&str> {
        let bar = self.attributes.get("barNumber");
        bar.filter(|_| self.name == "tag").map(String::as_str)
    }

    fn keys(&self) -> Vec<Key<'_>> {
        let mut counts = BTreeMap::new();
        let mut keys: Vec<_> = self
            .children
            .iter()
            .map(|child| {
                let name = child.name.as_str();
                let (id, part) = (child.identity(), child.part());
                let count = counts.entry((name, id, part)).or_insert(0);
                let key = Key {
                    name,
                    id,
                    part,
                    ordinal: *count,
                };
                *count += 1;
                key
            })
            .collect();
        // The reader keeps the last tag of a part, so they count from there.
        for key in keys.iter_mut().filter(|key| key.name == "tag") {
            key.ordinal = counts[&(key.name, key.id, key.part)] - 1 - key.ordinal;
        }
        keys
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key<'a> {
    name: &'a str,
    id: Option<&'a str>,
    part: Option<&'a str>,
    ordinal: usize,
}

/// Refuses an original document that [`merge`] cannot read, or whose objects
/// are not all in one construction section right under a `geogebra` root:
/// changes reach only that section.
pub(super) fn check(original: &str) -> Result<(), ExportError> {
    fn sections(node: &Node) -> usize {
        let inner: usize = node.children.iter().map(sections).sum();
        inner + usize::from(node.name == "construction")
    }
    let root = parse(original)?;
    if root.name != "geogebra" {
        return Err(failure("native file: the root is not `geogebra`"));
    }
    let direct = root.children.iter().any(|n| n.name == "construction");
    if !direct || sections(&root) != 1 {
        return Err(failure(
            "native file: not one construction section under the root",
        ));
    }
    Ok(())
}

/// Refuses an original metadata entry that [`merge`] cannot read, or whose
/// root is not the one of `empty`.
pub(super) fn check_root(original: &str, empty: &str) -> Result<(), ExportError> {
    if parse(original)?.name != parse(empty)?.name {
        return Err(failure(OTHER_ROOT));
    }
    Ok(())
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
    let relabelled = construction::relabel(&source, &base, &changed, origins)?;
    if let Some(xml) = &relabelled.source {
        source = parse(xml)?;
    }
    if let Some(xml) = &relabelled.base {
        base = parse(xml)?;
    }
    let original = source.xml;
    if source.name != base.name || base.name != changed.name {
        return Err(failure(OTHER_ROOT));
    }
    let mut result = String::new();
    push(&mut result, &original[..source.start])?;
    merge_node(&mut result, &source, &base, &changed)?;
    push(&mut result, &original[source.end..])?;
    match relabelled.captured_in(&result) {
        Some(reason) => Err(failure(reason)),
        None => Ok(result),
    }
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
        push_merged_tag(out, source, base, changed, empty)?;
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

    let removed = |key: &Key<'_>| {
        let last = Key { ordinal: 0, ..*key };
        base_map.contains_key(&last) && !changed_map.contains_key(&last)
    };
    let mut cursor = source.body;
    for (key, node) in source_keys.into_iter().zip(&source.children) {
        push(out, &source.xml[cursor..node.start])?;
        cursor = node.end;
        match (base_map.get(&key), changed_map.get(&key)) {
            (None, Some((_, new))) if matches!(key.name, "cell" | "macro" | "tag") => {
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
            // A tag that another one of its part shadowed goes with that one.
            (None, None) if key.name == "tag" && key.ordinal > 0 && removed(&key) => {}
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
    let name = |node: &Node<'_>, key: &str, value: &str| {
        let asset = match (node.name.as_str(), key) {
            ("file", "name") | ("objColor", "image") | ("macro", "iconFile") => true,
            ("tag", "value") => node
                .attributes
                .get("key")
                .is_some_and(|key| key == "barImage"),
            _ => false,
        };
        asset.then(|| names.get(value).cloned()).flatten()
    };
    rewrite(&root, &|_, node| {
        let attributes = node.attributes.iter();
        Ok(attributes
            .filter_map(|(key, value)| Some((key.clone(), name(node, key, value)?)))
            .collect())
    })
}

/// The names the `barImage` tags of `xml` give the pictures of chart parts,
/// whether an archive entry comes with them or not.
pub(super) fn chart_pictures(xml: &str) -> Result<BTreeSet<String>, ExportError> {
    fn visit(node: &Node<'_>, names: &mut BTreeSet<String>) {
        let key = node.attributes.get("key").filter(|_| node.name == "tag");
        if key.is_some_and(|key| key == "barImage") {
            names.extend(node.attributes.get("value").cloned());
        }
        for child in &node.children {
            visit(child, names);
        }
    }
    let mut names = BTreeSet::new();
    // A document without such a tag is not read once more. A character
    // reference could spell the key in a file we did not write.
    if xml.contains("barImage") || xml.contains("&#") {
        visit(&parse(xml)?, &mut names);
    }
    Ok(names)
}

/// New attribute values by their keys.
type Replaced = Attributes;

/// `root` with the attribute values `replace` gives for a node and its parent.
fn rewrite(
    root: &Node<'_>,
    replace: &impl Fn(Option<&Node<'_>>, &Node<'_>) -> Result<Replaced, ExportError>,
) -> Result<Option<String>, ExportError> {
    fn visit(
        parent: Option<&Node<'_>>,
        node: &Node<'_>,
        replace: &impl Fn(Option<&Node<'_>>, &Node<'_>) -> Result<Replaced, ExportError>,
        rewritten: &mut String,
        cursor: &mut usize,
    ) -> Result<(), ExportError> {
        let replaced = replace(parent, node)?;
        let written = raw_attributes(node.open_tag()).filter(|_| !replaced.is_empty());
        for (key, raw) in written {
            if let Some(new) = replaced.get(key) {
                let start = node.start + (raw.as_ptr() as usize - node.raw().as_ptr() as usize);
                push(rewritten, &node.xml[*cursor..start])?;
                let quote = node.xml[..start].chars().next_back().unwrap_or('"');
                push_value(rewritten, new, quote)?;
                *cursor = start + raw.len();
            }
        }
        for child in &node.children {
            visit(Some(node), child, replace, rewritten, cursor)?;
        }
        Ok(())
    }

    let mut rewritten = String::new();
    let mut cursor = 0;
    visit(None, root, replace, &mut rewritten, &mut cursor)?;
    if cursor == 0 {
        return Ok(None);
    }
    push(&mut rewritten, &root.xml[cursor..])?;
    Ok(Some(rewritten))
}

/// The attributes of an opening tag in their order, with the values as they
/// are written, quotes excluded.
fn raw_attributes(tag: &str) -> impl Iterator<Item = (&str, &str)> {
    let name = tag.find(|c: char| c.is_ascii_whitespace());
    let mut rest = name.map_or("", |end| &tag[end..]);
    std::iter::from_fn(move || {
        let (key, value) = rest.split_once('=')?;
        let value = value.trim_ascii_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (raw, after) = value[1..].split_once(quote)?;
        rest = after;
        Some((key.trim_ascii(), raw))
    })
}

/// The opening tag of `source` with the attributes the editor changed. The
/// others keep their text and their place: the reference reads the arguments
/// of a command in the order they are written.
fn push_merged_tag(
    out: &mut String,
    source: &Node<'_>,
    base: &Node<'_>,
    changed: &Node<'_>,
    empty: bool,
) -> Result<(), ExportError> {
    let edited = |key: &str| {
        let new = changed.attributes.get(key)?;
        (base.attributes.get(key) != Some(new)).then_some(new)
    };
    let mut attributes = Vec::new();
    for (key, raw) in raw_attributes(source.open_tag()) {
        let removed = !changed.attributes.contains_key(key)
            && base.attributes.contains_key(key)
            && base.attributes.get(key) == source.attributes.get(key);
        if !removed {
            attributes.push((key, edited(key).ok_or(raw)));
        }
    }
    for (key, _) in raw_attributes(changed.open_tag()) {
        if let Some(new) = edited(key).filter(|_| !source.attributes.contains_key(key)) {
            attributes.push((key, Ok(new)));
        }
    }
    let index = |key: &str| key.strip_prefix(['a', 'l'])?.parse::<u32>().ok();
    if attributes.iter().all(|(key, _)| index(key).is_some()) {
        attributes.sort_by_key(|(key, _)| index(key));
    }
    push(out, "<")?;
    push(out, &source.name)?;
    for (key, value) in attributes {
        push(out, " ")?;
        push(out, key)?;
        // A raw value has no quote of the kind that held it.
        let quote = match value {
            Err(raw) if raw.contains('"') => "'",
            _ => "\"",
        };
        push(out, "=")?;
        push(out, quote)?;
        match value {
            Ok(new) => push_value(out, new, '"')?,
            Err(raw) => push(out, raw)?,
        }
        push(out, quote)?;
    }
    push(out, if empty { "/>" } else { ">" })
}

/// Writes an attribute value between two `quote`s. A control character stays a reference, as the
/// original has it: raw it would be no XML.
fn push_value(out: &mut String, value: &str, quote: char) -> Result<(), ExportError> {
    let start = out.len();
    let special = |c: char| c < ' ' || c == quote || "&<>".contains(c);
    for part in value.split_inclusive(special) {
        let (at, last) = part.char_indices().next_back().expect("a nonempty part");
        if special(last) {
            push(out, &part[..at])?;
            match last {
                '&' => push(out, "&amp;")?,
                '<' => push(out, "&lt;")?,
                '>' => push(out, "&gt;")?,
                '\'' => push(out, "&apos;")?,
                '"' => push(out, "&quot;")?,
                _ => push(out, &format!("&#{};", last as u32))?,
            }
        } else {
            push(out, part)?;
        }
        if out.len() - start > crate::xml::MAX_ATTRIBUTE_BYTES {
            return Err(failure(
                "construction XML attribute exceeds the import size limit",
            ));
        }
    }
    Ok(())
}

fn push(buffer: &mut String, text: &str) -> Result<(), ExportError> {
    if buffer.len() as u64 + text.len() as u64 > MAX_XML_BYTES {
        return Err(failure("construction XML exceeds the import size limit"));
    }
    buffer.push_str(text);
    Ok(())
}
