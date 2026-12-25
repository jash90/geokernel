//! The names of the pictures of a copy in the journal it joins.
//!
//! A journal numbers the pictures that no file named (`fill1`, `pic1`), each
//! document from 1. Such a name says nothing about the picture, so a copy
//! gives it up for a free one. The name a file gave the picture of an image
//! object stays: the reference has one table for those
//! (`ImageManagerD.externalImageTable`). Only a file name that looks like a
//! number of ours, `pic1` without an extension, changes too: the journal does
//! not tell the two apart.

use super::{decode_text, encode_text, Chain, Construction, Entry, Log, Names, Op};
use crate::fill::FillImage;
use geo_import::export::MAX_INSERTED_IMAGE_ASSETS;
use geo_kernel::kernel::image::RasterAsset;
use geo_kernel::script::saved::Property;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

/// What the numbered names start with.
const NUMBERED: [&str; 4] = ["fill", "pic", "icon", "export"];

fn numbered(name: &str) -> Option<&'static str> {
    NUMBERED.into_iter().find(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

fn assets<'a>(
    ops: impl IntoIterator<Item = &'a Op>,
) -> impl Iterator<Item = (&'a Arc<str>, &'a RasterAsset)> {
    ops.into_iter().filter_map(|op| match op {
        Op::SavedProperty(property) => match property.as_ref() {
            Property::ImageAsset { name, asset } => Some((name, asset.as_ref())),
            _ => None,
        },
        _ => None,
    })
}

/// Where the line of an image object names its picture, encoded.
fn name_in(line: &str) -> Option<Range<usize>> {
    let split = line.find([':', '=']).unwrap_or(0);
    let rhs = line[split..].trim_start_matches([':', '=']).trim_start();
    let rest = rhs.strip_prefix("$image(")?;
    let start = line.len() - rest.len();
    Some(start..start + rest.find(',')?)
}

/// What becomes of the pictures of a copy.
#[derive(Default)]
pub(crate) struct Pictures {
    /// The new names of those that change theirs.
    renamed: HashMap<Arc<str>, Arc<str>>,
    /// Those the journal has already, by their names in the copy.
    known: HashSet<Arc<str>>,
    /// All of them, by their names in the journal.
    brought: HashSet<Arc<str>>,
}

impl Pictures {
    /// The pictures of `copied` at the end of `log`.
    pub(super) fn new(log: &Log, copied: &[Op]) -> Result<Self, String> {
        let mut pictures = Self::default();
        let mut names = HashSet::new();
        let copied: Vec<_> = assets(copied)
            .filter(|&(name, _)| names.insert(name.as_ref()))
            .collect();
        if copied.is_empty() {
            return Ok(pictures);
        }
        let journal: Vec<_> = assets(log.ops.items()).collect();
        let mut present = HashMap::new();
        // The first numbered name of every picture, by its digest.
        let mut contents: HashMap<u64, Vec<(&RasterAsset, Arc<str>)>> = HashMap::new();
        for &(name, asset) in &journal {
            present.insert(name.as_ref(), asset);
            if numbered(name).is_some() {
                let same = contents.entry(asset.digest()).or_default();
                if !same.iter().any(|(known, _)| *known == asset) {
                    same.push((asset, name.clone()));
                }
            }
        }
        let mut next: HashMap<&str, usize> = HashMap::new();
        let mut new = Vec::new();
        for (name, asset) in copied {
            let taken = present.get(name.as_ref());
            if taken.is_some_and(|known| *known == asset) {
                pictures.known.insert(name.clone());
                pictures.brought.insert(name.clone());
                continue;
            }
            let Some(prefix) = numbered(name) else {
                if taken.is_some() {
                    return Err(format!("another image is named `{name}`"));
                }
                new.push((name.clone(), asset));
                continue;
            };
            let same = contents.entry(asset.digest()).or_default();
            if let Some((_, first)) = same.iter().find(|(known, _)| *known == asset) {
                pictures.known.insert(name.clone());
                pictures.renamed.insert(name.clone(), first.clone());
                pictures.brought.insert(first.clone());
                continue;
            }
            let mut free = name.clone();
            if taken.is_some() {
                // Every smaller number of the prefix is taken.
                let number = next.entry(prefix).or_insert(1);
                while present.contains_key(free.as_ref()) || names.contains(free.as_ref()) {
                    free = format!("{prefix}{number}").into();
                    *number += 1;
                }
                pictures.renamed.insert(name.clone(), free.clone());
            }
            same.push((asset, free.clone()));
            new.push((free, asset));
        }
        if !new.is_empty() {
            if present.len() + new.len() > MAX_INSERTED_IMAGE_ASSETS {
                return Err("too many image assets to save this construction".into());
            }
            let all = journal.iter().map(|&(name, asset)| (name, asset));
            let all = all.chain(new.iter().map(|(name, asset)| (name, *asset)));
            RasterAsset::check_archive_budget(all.map(|(name, asset)| (name.as_ref(), asset)))?;
        }
        let new = new.into_iter().map(|(name, _)| name);
        pictures.brought.extend(new);
        Ok(pictures)
    }

    /// An error when an object of the copy names a picture that the copy did
    /// not bring, or one that `c`, a replay of the journal, does not have. It
    /// would show no picture, or later another one of the name.
    pub(crate) fn check(&self, c: &Construction, copied: &Names) -> Result<(), String> {
        // An image object without a picture has no name either.
        let missing = |name: &str| {
            !name.is_empty()
                && !name.starts_with(FillImage::INTERNAL_ROOT)
                && !(self.brought.contains(name) && c.has_image_asset(name))
        };
        let complete = copied.values().filter_map(|label| c.id(label)).all(|id| {
            let mut style = c.appearance(id).clone();
            let mut fills = style.image_names_mut();
            !fills.any(|name| missing(name)) && !c.image(id).is_some_and(|i| missing(&i.name))
        });
        if complete {
            Ok(())
        } else {
            Err("an image asset of the copied objects is missing".into())
        }
    }

    /// `op` with its pictures under their new names, or `None` for a picture
    /// the journal has.
    pub(super) fn renamed(&self, mut op: Op) -> Result<Option<Op>, String> {
        match &mut op {
            Op::Define(entry) if !self.renamed.is_empty() => {
                if let Some(at) = name_in(&entry.line) {
                    let name = decode_text(&entry.line[at.clone()])?;
                    if let Some(new) = self.renamed.get(name.as_str()) {
                        entry.line.replace_range(at, &encode_text(new));
                    }
                }
            }
            Op::SavedProperty(property) => match property.as_mut() {
                Property::ImageAsset { name, .. } => {
                    if self.known.contains(name) {
                        return Ok(None);
                    }
                    if let Some(new) = self.renamed.get(name) {
                        *name = new.clone();
                    }
                }
                // The paths of built-in pictures are no numbered names.
                Property::Appearance { style, .. } => {
                    for name in style.image_names_mut() {
                        if let Some(new) = self.renamed.get(name.as_str()) {
                            *name = new.to_string();
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Ok(Some(op))
    }
}

impl Log {
    /// Takes the name of the picture out of every line and look of the image
    /// objects `labels`, so that a replay does not ask for it.
    pub(crate) fn drop_pictures(&mut self, labels: &HashSet<&str>) {
        let mut ops = Chain::default();
        for op in self.ops.items() {
            let mut op = op.clone();
            match &mut op {
                Op::Define(Entry { labels: made, line }) => {
                    if matches!(made.as_slice(), [label] if labels.contains(label.as_str())) {
                        if let Some(name) = name_in(line) {
                            line.replace_range(name, &encode_text(""));
                        }
                    }
                }
                Op::SavedProperty(property) => {
                    if let Property::Appearance { label, style } = property.as_mut() {
                        if labels.contains(label.as_str()) {
                            if let Some(fill) = &mut style.fill {
                                fill.image = None;
                            }
                        }
                    }
                }
                _ => {}
            }
            ops.push(op);
        }
        self.ops = ops;
    }
}
