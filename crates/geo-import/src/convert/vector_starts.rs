// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/io/ConsElementXMLHandler.java (handleStartPoint)
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVector.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The start points of vectors (`<startPoint>`), read before what reads the
//! vectors: a point on a vector is saved where it is on the drawn one.

use super::{Converter, ImportError};
use crate::xml::Element;
use geo_kernel::algo::vector::{self, VectorDef};
use geo_kernel::kernel::appearance::{SavedTag, SavedTags};
use geo_kernel::kernel::Def;
use geo_kernel::script::saved::Property;
use geo_kernel::{Id, Kind};
use std::collections::BTreeMap;

/// The vectors that start at a point which comes later in the file.
#[derive(Default)]
pub(super) struct AwaitedStarts<'a> {
    /// The vectors by the names in their start point.
    named: BTreeMap<String, Vec<&'a Element>>,
}

fn tag(el: &Element) -> Option<SavedTag> {
    let saved = el.object_style.saved_tags()?;
    saved.tags.into_iter().rfind(|tag| tag.name == "startPoint")
}

fn attribute<'a>(tag: &'a SavedTag, key: &str) -> Option<&'a str> {
    let found = tag.attributes.iter().find(|[k, _]| k == key);
    found.map(|[_, value]| value.as_str())
}

fn source(tag: &SavedTag) -> Option<&str> {
    attribute(tag, "exp").or_else(|| attribute(tag, "label"))
}

impl<'a> AwaitedStarts<'a> {
    pub(super) fn is_empty(&self) -> bool {
        self.named.is_empty()
    }

    fn insert(&mut self, el: &'a Element, source: &str) {
        let words =
            source.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '\'' | '{' | '}')));
        for name in [source]
            .into_iter()
            .chain(words)
            .filter(|name| !name.is_empty())
        {
            let waiting = self.named.entry(name.to_owned()).or_default();
            if !waiting.last().is_some_and(|last| std::ptr::eq(*last, el)) {
                waiting.push(el);
            }
        }
    }
}

impl Converter {
    /// Gives the vector of `el` its start point, or notes that it waits for
    /// one (`setWaitForStartPoint`).
    pub(super) fn read_vector_start<'a>(
        &mut self,
        el: &'a Element,
        awaited: &mut AwaitedStarts<'a>,
    ) -> Result<(), ImportError> {
        if el.kind == "vector" && !self.give_vector_start(el)? {
            let tag = tag(el);
            if let Some(source) = tag.as_ref().and_then(source) {
                awaited.insert(el, source);
                self.awaited_starts.insert(el.label.clone(), Vec::new());
            }
        }
        Ok(())
    }

    /// The object `label` is there now: the vectors that wait for it get
    /// their start points.
    pub(super) fn read_awaited_starts(
        &mut self,
        label: &str,
        awaited: &mut AwaitedStarts<'_>,
    ) -> Result<(), ImportError> {
        for el in awaited.named.remove(label).unwrap_or_default() {
            self.read_awaited_start(el)?;
        }
        Ok(())
    }

    /// Everything is there.
    pub(super) fn read_last_starts(
        &mut self,
        awaited: AwaitedStarts<'_>,
    ) -> Result<(), ImportError> {
        for el in awaited.named.into_values().flatten() {
            self.read_awaited_start(el)?;
        }
        Ok(())
    }

    fn read_awaited_start(&mut self, el: &Element) -> Result<(), ImportError> {
        if !self.awaited_starts.contains_key(&el.label) || !self.give_vector_start(el)? {
            return Ok(());
        }
        // the points on the vector waited too (`waitingPointSet`)
        for (label, x, y) in self.awaited_starts.remove(&el.label).unwrap_or_default() {
            let point = self.kernel.id(&label);
            if point.is_some_and(|id| self.kernel.move_point(id, x, y).is_ok()) {
                self.out
                    .script
                    .push(format!("SetCoords({label}, {x}, {y})"));
            }
        }
        Ok(())
    }

    /// Returns false when the start point needs something that is not there.
    fn give_vector_start(&mut self, el: &Element) -> Result<bool, ImportError> {
        let vector = |id: &Id| self.kernel.kind(*id) == Kind::Vector;
        let Some((id, tag)) = self.kernel.id(&el.label).filter(vector).zip(tag(el)) else {
            return Ok(true);
        };
        let named = source(&tag).is_some();
        // A vector that a command gave a start point measures the points on
        // it from there, until all named start points are read. Coordinates
        // that `AlgoVector` replaces are no start point.
        if named && vector::has_own_start(&self.kernel, id)
            || !named && matches!(self.kernel.def(id), Def::Vector(VectorDef::Between(..)))
        {
            return Ok(true);
        }
        let old = self.kernel.appearance(id).clone();
        let before = vector::start(&self.kernel, id);
        let mut style = old.clone();
        style.saved_tags = Some(SavedTags {
            class: "vector".to_owned(),
            tags: vec![tag],
        });
        let property = Property::Appearance {
            label: el.label.clone(),
            style: Box::new(style),
        };
        property
            .apply(&mut self.kernel)
            .map_err(ImportError::Internal)?;
        let there = self.kernel.vector_anchor(id).is_some();
        if there && (named || vector::start(&self.kernel, id) != before) {
            self.out.script.push(property.to_string());
        } else {
            self.kernel
                .set_appearance(id, old)
                .map_err(ImportError::Internal)?;
        }
        Ok(there || !named)
    }

    /// What moves a point on the vector of `el` from where the file has it to
    /// where `AlgoVector` puts it: it measures the point from the start point
    /// that the file gives the vector by coordinates, and then moves this to
    /// the first point.
    pub(super) fn replaced_start_offset(&self, el: &Element) -> Option<(f64, f64)> {
        let id = self.kernel.id(&el.label)?;
        let tag = tag(el).filter(|tag| source(tag).is_none())?;
        if !matches!(self.kernel.def(id), Def::Vector(VectorDef::Between(..))) {
            return None;
        }
        let number = |key| attribute(&tag, key)?.trim().parse::<f64>().ok();
        let z = number("z").unwrap_or(1.0);
        let saved = (number("x")? / z, number("y")? / z);
        let start = vector::start(&self.kernel, id)?;
        let (dx, dy) = (start.0 - saved.0, start.1 - saved.1);
        (start != saved && dx.is_finite() && dy.is_finite()).then_some((dx, dy))
    }
}
