// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/util/CopyPasteD.java
//   source/shared/common/src/main/java/org/geogebra/common/util/CopyPaste.java
//   source/shared/common/src/main/java/org/geogebra/common/util/InternalClipboard.java (addAlgosDependentFromInside)
//   source/shared/common/src/main/java/org/geogebra/common/main/App.java (deleteSelectedObjects)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The object clipboard: copies of construction objects with what they
//! need, and the edits of several objects as one undo step.
//!
//! A copy holds the part of the journal that makes the copied objects, so
//! that a paste is journaled, saved and undone like any other change. The
//! reference keeps the XML of the same objects.

use super::{UndoState, Workbench};
use crate::scriptlog::clip::{index_label, rename_text, Clip, Names};
use crate::scriptlog::{brace_twin, is_internal, Entry, Log};
use crate::views::ViewId;
use geo_import::export::{ObjectStyle, SliderAnimation};
use geo_kernel::kernel::{ConicIntersectionOrder, DrawingStyle};
use geo_kernel::script::saved::Property;
use geo_kernel::script::{boundary_slot_owner, split_call};
use geo_kernel::spreadsheet::Address;
use geo_kernel::{Id, Kind};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// Copied objects (`CopyPasteD`). The windows share it, so it outlives the
/// document it was copied from.
#[derive(Clone, Debug)]
pub struct Clipboard {
    clip: Clip,
    /// The copied objects in the order in which a paste labels them.
    labels: Vec<String>,
    /// The selected objects in the order they were selected, when that is
    /// not their order in `labels`; empty otherwise. A paste gives them
    /// their names first, in this order (`CopyPaste.handleLabels` walks the
    /// labels in the order of the selection, while the XML and so the new
    /// objects are in construction order).
    reservation: Vec<String>,
    /// Copied with the others, but not shown by the copies.
    hide: BTreeSet<String>,
    /// The other outputs of the copied lines, in the order of the copy: a
    /// paste gives their copies the labels of the originals and the
    /// originals new ones (`GeoElement.setLabel` of an output whose label
    /// is taken).
    siblings: Vec<String>,
    /// Free numbers that were not selected: a paste into the state that was
    /// copied refers to them instead of copying them
    /// (`removeFreeNonselectedGeoNumerics`).
    shared: BTreeSet<String>,
    /// What each copied object reads.
    reads: HashMap<String, BTreeSet<String>>,
    /// Original point steps, before any clipboard labels change.
    point_steps: Vec<(String, String)>,
    styles: Vec<(Arc<str>, Arc<ObjectStyle>)>,
    offsets: Vec<(String, (f64, f64))>,
    animations: Vec<(String, SliderAnimation)>,
    /// Step and speed are presentation references. Copying a slider alone
    /// leaves the input in the source document.
    steps: Vec<(String, String)>,
    speeds: Vec<(String, String)>,
    /// Endpoints that refer to objects outside the selection or already
    /// deleted in the source. Paste resolves them in the destination.
    detached_bounds: Vec<(String, [Option<String>; 2])>,
    /// The order of the pairs of tangents, among those of conics.
    tangents: Vec<(String, ConicIntersectionOrder)>,
    /// The graphics views of the objects that are not in the first one only.
    views: Vec<(String, u8)>,
    /// The view the copy was made in.
    view: ViewId,
    /// The undo position the copy was made at.
    source: u64,
    /// It has scripts that the user had not allowed in its document.
    asks_for_scripts: bool,
}

impl Clipboard {
    /// The labels of everything the copy holds.
    pub fn labels(&self) -> &[String] {
        &self.labels
    }

    /// Makes a paste reserve the names of the copied objects of `selected`
    /// in the order of `selected`, the order of the selection
    /// (`CopyPasteD.beforeSavingToXML` and `CopyPaste.handleLabels`).
    /// `labels()` and the order of the pasted objects stay as they are.
    /// Labels the copy does not hold are skipped, and nothing is kept when
    /// the order is the one of `labels()` already.
    pub(crate) fn reserve_in_selection_order(&mut self, selected: &[String]) {
        let place: HashMap<&str, usize> = self
            .labels
            .iter()
            .enumerate()
            .map(|(at, label)| (label.as_str(), at))
            .collect();
        let mut seen = BTreeSet::new();
        let mut order = Vec::new();
        let mut ascending = true;
        for label in selected {
            let Some(&at) = place.get(label.as_str()) else {
                continue;
            };
            if !seen.insert(at) {
                continue;
            }
            ascending &= order.last().is_none_or(|&last| last < at);
            order.push(at);
        }
        let reservation = if ascending {
            Vec::new()
        } else {
            order
                .into_iter()
                .map(|at| self.labels[at].clone())
                .collect()
        };
        self.reservation = reservation;
    }

    fn restore_slider_inputs(
        &self,
        c: &mut geo_kernel::Construction,
        log: &mut Log,
        names: &Names,
        fresh: &Names,
    ) -> Result<(), String> {
        let input = |source: &str| {
            (fresh.is_empty() || rename_text(source, fresh) == source)
                .then(|| rename_text(source, names))
        };
        // The temporary construction used to build the clipboard
        // freezes references to unselected objects. The XML reader
        // resolves them only after all destination labels are known.
        for (original, _) in &self.detached_bounds {
            let Some(label) = names.get(original) else {
                continue;
            };
            let Some(id) = c.id(label) else { continue };
            if c.appearance(id).detached_slider.is_none() {
                continue;
            }
            let mut style = c.appearance(id).clone();
            style.detached_slider = None;
            let edit = Property::Appearance {
                label: label.clone(),
                style: Box::new(style),
            };
            edit.apply(c)?;
            log.record_saved_property(edit);
        }
        for (original, source) in &self.steps {
            let Some(label) = names.get(original) else {
                continue;
            };
            let Some(id) = c.id(label).filter(|&id| c.has_slider_bounds(id)) else {
                continue;
            };
            let step = input(source);
            let property = match step {
                Some(step) if c.numeric_value(&step).is_some_and(|n| !n.is_nan()) => {
                    if c.slider_step_source(id) == Some(step.as_str()) {
                        continue;
                    }
                    Property::SliderStepText {
                        label: label.clone(),
                        step,
                    }
                }
                _ => Property::SliderIncrement {
                    label: label.clone(),
                    step: None,
                },
            };
            property.apply(c)?;
            log.record_saved_property(property);
        }
        for (original, source) in &self.speeds {
            let Some(label) = names.get(original) else {
                continue;
            };
            let Some(id) = c.id(label).filter(|&id| c.has_slider_bounds(id)) else {
                continue;
            };
            let mut source = input(source).unwrap_or_else(|| "1".into());
            let speed = c.numeric_value(&source).unwrap_or_else(|| {
                // A missing label has no speed object. An expression
                // of the wrong kind reads as an undefined number.
                if geo_kernel::expr::names_missing_object(c, &source) {
                    source = "1".into();
                    1.
                } else {
                    source = "NaN".into();
                    f64::NAN
                }
            });
            if c.slider_speed_source(id).as_deref() == Some(&source) {
                continue;
            }
            let mut style = c.appearance(id).clone();
            let mut playback = super::properties::playback(c, id, None);
            playback.speed = speed;
            style.playback = Some(playback);
            let saved = style.saved_animation.get_or_insert(
                geo_kernel::kernel::appearance::SavedAnimation {
                    step: None,
                    speed: None,
                    mode: playback.mode,
                    playing: playback.playing,
                },
            );
            saved.speed = Some(source);
            let property = Property::Appearance {
                label: label.clone(),
                style: Box::new(style),
            };
            property.apply(c)?;
            log.record_saved_property(property);
        }
        // Read endpoints last. An unresolved label leaves the copied
        // number without that endpoint, even for an active slider.
        for (original, detached) in &self.detached_bounds {
            let Some(label) = names.get(original) else {
                continue;
            };
            let Some(id) = c.id(label).filter(|&id| c.has_slider_bounds(id)) else {
                continue;
            };
            if detached.iter().all(Option::is_none) {
                continue;
            }
            let mut bounds = c.slider_bound_sources(id);
            for (end, source) in bounds.iter_mut().zip(detached) {
                if let Some(text) = source {
                    // AlgebraProcessor.evaluateToNumeric returns null for
                    // a missing name, but a GeoNumeric(NaN) for a point,
                    // text or list. Only a missing end gets the default
                    // interval when the visible slider is read again.
                    *end = input(text).and_then(|s| {
                        // A GeoBoolean is a GeoNumberValue too, named
                        // or as an expression: it bounds by 0 or 1.
                        if c.numeric_value(&s).is_some() || c.is_boolean_slider_endpoint(&s) {
                            Some(s)
                        } else {
                            (!geo_kernel::expr::names_missing_object(c, &s))
                                .then(|| "NaN".to_owned())
                        }
                    });
                }
            }
            let edit = Property::SliderBounds {
                label: label.clone(),
                bounds,
            };
            edit.apply(c)?;
            log.record_saved_property(edit);
        }
        Ok(())
    }
}

/// The end points of the side `id` of the polygon `entry` makes.
fn side_ends(c: &geo_kernel::Construction, entry: &Entry, args: &[Option<Id>], id: Id) -> Vec<Id> {
    let mut outputs: Vec<Id> = entry.labels.iter().filter_map(|l| c.id(l)).collect();
    outputs.sort_unstable();
    let of = |kind: Kind| {
        let outputs = outputs.iter().copied();
        outputs.filter(move |&id| c.kind(id) == kind)
    };
    let sides: Vec<Id> = of(Kind::Segment).collect();
    let mut vertices: Vec<Id> = of(Kind::Point).collect();
    if vertices.len() != sides.len() {
        let inputs = args.iter().flatten().copied();
        vertices = inputs
            .filter(|&id| c.kind(id) == Kind::Point)
            .chain(of(Kind::Point))
            .collect();
    }
    match sides.iter().position(|&side| side == id) {
        Some(at) if vertices.len() == sides.len() => {
            vec![vertices[at], vertices[(at + 1) % vertices.len()]]
        }
        _ => Vec::new(),
    }
}

/// The journal lines of the present objects and the objects they read.
struct Graph<'a> {
    entries: Vec<&'a Entry>,
    /// The line that makes each object, by the object's index.
    entry_of: Vec<Option<usize>>,
    /// The objects each object reads, internal ones included.
    parents: Vec<Vec<Id>>,
}

impl<'a> Graph<'a> {
    fn new(c: &geo_kernel::Construction, log: &'a Log) -> Self {
        let entries: Vec<&Entry> = log.entries().collect();
        let mut entry_of = vec![None; c.len()];
        for (at, entry) in entries.iter().enumerate() {
            for id in entry.labels.iter().filter_map(|label| c.id(label)) {
                if let Some(slot) = entry_of.get_mut(id.index()) {
                    *slot = Some(at);
                }
            }
        }
        let mut parents = vec![Vec::new(); c.len()];
        for id in c.ids() {
            for child in c.algorithm_dependents(id) {
                if let Some(list) = parents.get_mut(child.index()) {
                    list.push(id);
                }
            }
        }
        // A locus depends on what its point depends on; its line still names
        // the point and what moves it.
        for id in c.ids().filter(|&id| c.kind(id) == Kind::Locus) {
            let Some(entry) = entry_of[id.index()].map(|at: usize| entries[at]) else {
                continue;
            };
            let args = split_call(entry.rhs()).map_or(Vec::new(), |(_, args)| args);
            for arg in args.iter().filter_map(|arg| c.id(arg)) {
                if arg < id && !parents[id.index()].contains(&arg) {
                    parents[id.index()].push(arg);
                }
            }
        }
        Graph {
            entries,
            entry_of,
            parents,
        }
    }

    fn entry(&self, id: Id) -> Option<(usize, &'a Entry)> {
        let at = (*self.entry_of.get(id.index())?)?;
        Some((at, self.entries[at]))
    }

    fn parents(&self, id: Id) -> &[Id] {
        self.parents.get(id.index()).map_or(&[], Vec::as_slice)
    }

    /// The polygon of which the line of `id` made `id` a side.
    fn polygon(&self, c: &geo_kernel::Construction, id: Id) -> Option<Id> {
        if c.kind(id) != Kind::Segment {
            return None;
        }
        let (_, entry) = self.entry(id)?;
        let first = c.id(entry.labels.first()?)?;
        (c.kind(first) == Kind::Polygon).then_some(first)
    }

    /// Whether the line of `id` makes it itself, in the reference: a side
    /// comes from its polygon, a vertex of a transformed polygon from the
    /// vertex it maps.
    fn is_own_output(&self, c: &geo_kernel::Construction, id: Id) -> bool {
        let Some((_, entry)) = self.entry(id) else {
            return false;
        };
        let Some(first) = entry.labels.first().and_then(|label| c.id(label)) else {
            return false;
        };
        let makes_vertices =
            || split_call(entry.rhs()).is_some_and(|(command, _)| command.ends_with("Polygon"));
        first == id
            || c.kind(first) != Kind::Polygon
            || (c.kind(id) == Kind::Point && makes_vertices())
    }

    /// Everything `id` reads, directly or not, in creation order.
    fn predecessors(&self, id: Id, seen: &mut BTreeSet<Id>) -> Vec<Id> {
        let mut pending = self.parents(id).to_vec();
        let mut found = Vec::new();
        while let Some(parent) = pending.pop() {
            if parent != id && seen.insert(parent) {
                found.push(parent);
                pending.extend_from_slice(self.parents(parent));
            }
        }
        found.sort_unstable();
        found
    }
}

/// An insertion-ordered set of objects (`ArrayList<ConstructionElement>`).
#[derive(Default)]
struct Objects {
    list: Vec<Id>,
    set: BTreeSet<Id>,
}

impl Objects {
    fn push(&mut self, id: Id) -> bool {
        let new = self.set.insert(id);
        if new {
            self.list.push(id);
        }
        new
    }
}

impl Workbench {
    /// The state of the document a fast paste compares
    /// (`UndoManager.getCurrentUndoInfo`).
    fn clipboard_source(&self) -> u64 {
        self.undo.position()
    }

    /// The objects that are copied with `id` and stay visible
    /// (`CopyPaste.addSubGeos`): those its command draws it through.
    fn sub_objects(&self, graph: &Graph<'_>, id: Id) -> Vec<Id> {
        let c = &self.construction;
        let Some((_, entry)) = graph.entry(id) else {
            return Vec::new();
        };
        let kind = c.kind(id);
        let rhs = entry.rhs();
        if kind == Kind::List {
            let first = match split_call(rhs) {
                Some(("Sequence", args)) if args.len() > 1 => args.first().copied(),
                Some(_) => None,
                None => rhs
                    .strip_prefix('{')
                    .and_then(|list| list.strip_suffix('}'))
                    .and_then(|list| list.split_once(','))
                    .map(|(first, _)| first.trim()),
            };
            return first.and_then(|label| c.id(label)).into_iter().collect();
        }
        let Some((command, args)) = split_call(rhs) else {
            return Vec::new();
        };
        let args: Vec<Option<Id>> = args.iter().map(|arg| c.id(arg)).collect();
        if graph.polygon(c, id).is_some() {
            return side_ends(c, entry, &args, id);
        }
        let is_point = |arg: &Option<Id>| {
            arg.is_some_and(|id| id.index() < c.len() && c.kind(id) == Kind::Point)
        };
        let points = args.iter().filter(|arg| is_point(arg)).count();
        let all_points = points == args.len();
        let named = || args.iter().flatten().copied();
        let outputs = |kinds: &[Kind]| -> Vec<Id> {
            entry
                .labels
                .iter()
                .filter_map(|label| c.id(label))
                .filter(|&output| kinds.contains(&c.kind(output)))
                .collect()
        };
        match (kind, command) {
            (Kind::Line, "Line")
            | (Kind::Segment, "Segment")
            | (Kind::Ray, "Ray")
            | (Kind::Vector, "Vector")
                if all_points && args.len() == 2 =>
            {
                named().collect()
            }
            (Kind::Polygon, "Polygon" | "RigidPolygon" | "VectorPolygon") => {
                let regular = !all_points;
                let kinds: &[Kind] = if regular {
                    &[Kind::Segment, Kind::Point]
                } else {
                    &[Kind::Segment]
                };
                let inputs = args.iter().filter(|arg| is_point(arg)).flatten().copied();
                inputs.chain(outputs(kinds)).collect()
            }
            (Kind::PolyLine, "Polyline" | "PolyLine") => args
                .iter()
                .filter(|arg| is_point(arg))
                .flatten()
                .copied()
                .collect(),
            (Kind::Circle | Kind::Conic, "Circle") if all_points => named().collect(),
            (Kind::Circle | Kind::Conic, "Circle") if args.len() == 2 => {
                args[0].filter(|_| is_point(&args[0])).into_iter().collect()
            }
            (Kind::Circle | Kind::Conic, "Ellipse" | "Hyperbola")
                if all_points && args.len() == 3 =>
            {
                named().collect()
            }
            (Kind::Circle | Kind::Conic, "Conic") if all_points && args.len() == 5 => {
                named().collect()
            }
            _ => Vec::new(),
        }
    }

    /// Copies the objects `selected` (`CopyPasteD.copyToXML`). `None` when
    /// no selected object can be copied.
    pub fn copy_objects(&self, selected: &[String]) -> Result<Option<Clipboard>, String> {
        self.copy_selection(selected, false)
    }

    /// Copies the entire construction for Insert File.
    pub fn copy_for_insert(&self) -> Result<Option<Clipboard>, String> {
        let c = &self.construction;
        let labels = self
            .object_ids()
            .map(|id| c.label(id).to_owned())
            .collect::<Vec<_>>();
        let mut clipboard = self.copy_selection(&labels, true)?;
        if let Some(clipboard) = &mut clipboard {
            clipboard.clip.include_tools(&self.log.tools);
        }
        Ok(clipboard)
    }

    /// CopyPasteD.removeFixedSliders checks isLockedPosition. A
    /// dependent number uses the object lock instead of the slider lock.
    pub(crate) fn clipboard_skips_slider(&self, id: Id) -> bool {
        let c = &self.construction;
        c.kind(id).is_number()
            && if c.def(id).is_free() {
                c.slider_style(id).fixed
            } else {
                self.fixed(id)
            }
    }

    fn copy_selection(
        &self,
        selected: &[String],
        inserting: bool,
    ) -> Result<Option<Clipboard>, String> {
        let c = &self.construction;
        let log = self.log.in_current_labels(c);
        let graph = Graph::new(c, &log);
        let mut objects = Objects::default();
        let chosen: BTreeSet<Id> = selected
            .iter()
            .filter_map(|label| c.id(label))
            .filter(|id| id.index() < c.len())
            .collect();
        for id in selected.iter().filter_map(|label| c.id(label)) {
            if chosen.contains(&id)
                && (inserting || !self.clipboard_skips_slider(id))
                && graph.entry(id).is_some()
            {
                objects.push(id);
            }
        }
        if objects.list.is_empty() {
            return Ok(None);
        }
        // The ends of a side: the reference reaches them as predecessors.
        let mut ends = BTreeSet::new();
        for id in objects.list.clone().into_iter().rev() {
            let side = graph.polygon(c, id).is_some();
            for sub in self.sub_objects(&graph, id) {
                if graph.entry(sub).is_some() && objects.push(sub) && side {
                    ends.insert(sub);
                }
            }
        }
        // `addPredecessorGeos`
        let shown = objects.list.len();
        let mut seen = BTreeSet::new();
        for id in objects.list.clone() {
            for predecessor in graph.predecessors(id, &mut seen) {
                objects.push(predecessor);
            }
            if let Some(polygon) = graph.polygon(c, id) {
                objects.push(polygon);
                for predecessor in graph.predecessors(polygon, &mut seen) {
                    objects.push(predecessor);
                }
            }
        }
        let read = objects.list.len();
        // The other outputs of these lines stay as they are.
        let direct: BTreeSet<usize> = objects.list[..shown]
            .iter()
            .filter(|&&id| graph.is_own_output(c, id))
            .filter_map(|&id| Some(graph.entry(id)?.0))
            .collect();
        // The lines of the objects taken so far.
        let mut taken = BTreeSet::new();
        let mut later = Vec::new();
        for &id in &objects.list {
            if let Some((at, _)) = graph.entry(id) {
                taken.insert(at);
            }
        }
        // `addAlgosDependentFromInside`: the lines that read nothing else.
        let mut checked = BTreeSet::new();
        for &id in objects.list.iter().rev() {
            for child in c.algorithm_dependents(id) {
                // Without a label the command is in no file.
                let listed = |_: &_| !c.awaits_first_label(child);
                let Some((at, entry)) = graph.entry(child).filter(listed) else {
                    continue;
                };
                if taken.contains(&at) || !checked.insert(at) {
                    continue;
                }
                let outputs: Vec<Id> = entry
                    .labels
                    .iter()
                    .filter_map(|label| c.id(label))
                    .collect();
                let inside = outputs.iter().all(|&output| {
                    graph
                        .parents(output)
                        .iter()
                        .all(|parent| objects.set.contains(parent) || outputs.contains(parent))
                });
                // AlgoDependentList has the list *members* as its
                // inputs. A literal or a computed member is an unnamed
                // object outside this selection, even if all the names
                // in its expression were copied. The same applies to a
                // command taking an anonymous list or a local iterator.
                let outside = || {
                    let rhs = entry.rhs();
                    let unnamed = |arg: &str| c.id(arg.trim()).is_none();
                    if let Some(items) = geo_kernel::expr::list_literal_elements(rhs) {
                        return items.into_iter().any(unnamed);
                    }
                    if let Some((_, args)) = split_call(rhs).filter(|(name, _)| {
                        // A+(1,2) ends with parentheses too.
                        name.chars().all(char::is_alphanumeric)
                            && geo_kernel::script::is_command_call(rhs)
                    }) {
                        return args.into_iter().any(unnamed)
                            || !geo_kernel::bound::Bound::new(rhs).is_empty();
                    }
                    geo_kernel::expr::reads_inline_command(c, child)
                };
                if inside && !outside() {
                    taken.insert(at);
                    later.push(at);
                }
            }
        }
        // A line is copied with all its outputs, a growing output with the
        // line that owns it.
        let mut lines: Vec<usize> = taken
            .iter()
            .copied()
            .filter(|at| !later.contains(at))
            .collect();
        lines.extend(later.iter().copied());
        // The other outputs of the line of a selected object: the
        // reference adds the parent algorithm of a selected object only
        // (`addPredecessorGeos`), so `addAlgosDependentFromInside` leaves
        // them out and they are written without the clipboard prefix.
        // The line of an object read on the way joins only when all it reads
        // is copied; a regular polygon also reads its number of vertices,
        // which is no object, and a side of it has an algorithm of its own,
        // which joins when its ends are copied.
        let mut siblings = BTreeSet::new();
        let copied: BTreeSet<Id> = objects.list.iter().copied().collect();
        let reads_constant = |entry: &Entry| {
            split_call(entry.rhs())
                .is_some_and(|(_, args)| args.iter().any(|arg| c.id(arg.trim()).is_none()))
        };
        let mut next = 0;
        while let Some(&at) = lines.get(next) {
            next += 1;
            let entry = graph.entries[at];
            let args: Vec<Option<Id>> = split_call(entry.rhs()).map_or(Vec::new(), |(_, args)| {
                args.iter().map(|arg| c.id(arg)).collect()
            });
            let own = objects.list[..shown].iter().any(|&id| {
                !ends.contains(&id)
                    && graph.entry(id).is_some_and(|(line, _)| line == at)
                    && graph.is_own_output(c, id)
            });
            let apart = !own && !later.contains(&at) && reads_constant(entry);
            for label in &entry.labels {
                if let Some(id) = c.id(label).filter(|id| id.index() < c.len()) {
                    if objects.push(id) {
                        let side_copied = || {
                            let ends = side_ends(c, entry, &args, id);
                            !ends.is_empty() && ends.iter().all(|end| copied.contains(end))
                        };
                        if (own && graph.is_own_output(c, id)) || (apart && !side_copied()) {
                            siblings.insert(id);
                        }
                        // What else this output reads, through a line of its own.
                        for parent in graph.predecessors(id, &mut seen) {
                            objects.push(parent);
                            if let Some((at, _)) = graph.entry(parent) {
                                if taken.insert(at) {
                                    lines.push(at);
                                }
                            }
                        }
                    }
                }
            }
            let owner = boundary_slot_owner(entry.rhs()).and_then(|label| c.id(label));
            if let Some((at, _)) = owner.and_then(|id| graph.entry(id)) {
                if taken.insert(at) {
                    lines.push(at);
                }
            }
        }

        let label = |id: &Id| c.label(*id).to_owned();
        let labelled = |id: &&Id| graph.entry(**id).is_some() && !is_internal(c, **id);
        let labels: Vec<String> = objects.list.iter().filter(labelled).map(label).collect();
        let mut hide: BTreeSet<String> = objects.list[shown..]
            .iter()
            .enumerate()
            .filter(|&(at, &id)| {
                let line = graph.entry(id).map(|(line, _)| line);
                shown + at < read || line.is_none_or(|line| !direct.contains(&line))
            })
            .map(|(_, id)| id)
            .filter(labelled)
            // What is not defined is not visible there (`GeoElement.isEuclidianVisible`).
            .filter(|&&id| self.is_visible(id) && c.value(id).is_defined())
            .map(label)
            .collect();
        // The clipboard XML has no show tag for a non-drawable list
        // or a free numeric input that has no slider.
        for id in objects.list.iter().filter(labelled) {
            let bare =
                c.kind(*id) == Kind::Number && c.def(*id).is_free() && !c.has_slider_bounds(*id);
            if !inserting && (bare || self.list_omits_show(*id)) && self.is_visible(*id) {
                hide.insert(label(id));
            }
        }
        // A hidden polygon hides its sides, the selected one with them.
        for id in objects.list.iter().filter(labelled) {
            let polygon = graph.polygon(c, *id);
            if polygon.is_some_and(|p| hide.contains(c.label(p))) && self.is_visible(*id) {
                hide.insert(label(id));
            }
        }
        let siblings = objects
            .list
            .iter()
            .filter(|id| siblings.contains(*id))
            .filter(labelled)
            .map(label)
            .collect();
        let shared = objects
            .list
            .iter()
            .filter(labelled)
            .filter(|&&id| c.kind(id).is_number() && c.def(id).is_free() && !chosen.contains(&id))
            .map(label)
            .collect();
        let copied: BTreeSet<String> = labels.iter().cloned().collect();
        // The XML contains the formula of a dependent number without
        // the transient interval that CmdSlider can attach to it.
        let clip = log
            .without_formula_sliders(c)
            .as_ref()
            .unwrap_or(&log)
            .clip(c, &copied, inserting)?;
        let asks_for_scripts =
            clip.has_ggbscripts && self.script_consent() != super::script::Consent::Allowed;
        let reads = objects
            .list
            .iter()
            .filter(labelled)
            .map(|&id| {
                let inputs = graph.reads(c, id);
                (c.label(id).to_owned(), inputs)
            })
            .collect();
        Ok(Some(Clipboard {
            clip,
            hide,
            siblings,
            shared,
            reads,
            point_steps: objects
                .list
                .iter()
                .filter(labelled)
                .filter(|&&id| !inserting && c.kind(id) == Kind::Point)
                .filter_map(|&id| {
                    Some((
                        label(&id),
                        self.file_tag(id, "incrementY", "val")?.to_owned(),
                    ))
                })
                .collect(),
            styles: self
                .file_object_styles
                .iter()
                .filter(|(label, _)| copied.contains(label.as_ref()))
                .map(|(label, style)| {
                    let mut style = style.clone();
                    if c.id(label).is_some_and(|id| c.number_off_drawing(id)) {
                        Arc::make_mut(&mut style).layer = None;
                    }
                    if !inserting && style.dynamic_color.is_some() {
                        Arc::make_mut(&mut style).dynamic_color = None;
                    }
                    (label.clone(), style)
                })
                .collect(),
            tangents: c
                .conic_intersection_order()
                .into_iter()
                .filter(|(label, _)| copied.contains(*label))
                .map(|(label, order)| (label.to_owned(), order))
                .collect(),
            offsets: labels
                .iter()
                .filter_map(|l| Some((l.clone(), *self.label_presentation.offsets.get(l)?)))
                .collect(),
            detached_bounds: labels
                .iter()
                .filter_map(|label| {
                    let id = c.id(label)?;
                    if !c.is_free_scalar(id) || !c.has_slider_track(id) {
                        return None;
                    }
                    let prior = c.appearance(id).detached_slider.as_deref();
                    let mut bounds = prior
                        .map(|inputs| inputs.bounds.clone())
                        .unwrap_or_default();
                    if Log::slider_lost_input(c, id, |name| !copied.contains(name)) {
                        for (bound, source) in bounds.iter_mut().zip(c.slider_bound_sources(id)) {
                            if bound.is_none() {
                                *bound = source.filter(|s| !c.constant_numeric_argument(s));
                            }
                        }
                    }
                    (prior.is_some() || bounds.iter().any(Option::is_some))
                        .then(|| (label.clone(), bounds))
                })
                .collect(),
            steps: labels
                .iter()
                .filter_map(|label| {
                    let id = c.id(label)?;
                    if let Some(step) = c
                        .appearance(id)
                        .detached_slider
                        .as_ref()
                        .and_then(|d| d.step.as_ref())
                    {
                        return Some((label.clone(), step.clone()));
                    }
                    let step = c.slider_step_source(id)?;
                    (c.has_slider_track(id) && !c.constant_numeric_argument(step))
                        .then(|| (label.clone(), step.to_owned()))
                })
                .collect(),
            speeds: labels
                .iter()
                .filter_map(|label| {
                    let id = c.id(label)?;
                    if !c.has_slider_track(id) {
                        return None;
                    }
                    if let Some(speed) = c
                        .appearance(id)
                        .detached_slider
                        .as_ref()
                        .and_then(|d| d.speed.as_ref())
                    {
                        return Some((label.clone(), speed.clone()));
                    }
                    let speed = c.slider_speed_source(id)?;
                    (!c.constant_numeric_argument(&speed)).then(|| (label.clone(), speed))
                })
                .collect(),
            animations: labels
                .iter()
                .filter_map(|l| {
                    Some((
                        l.clone(),
                        self.label_presentation.slider_animation.get(l)?.clone(),
                    ))
                })
                .collect(),
            views: self
                .log
                .views
                .iter()
                .filter(|(label, _)| copied.contains(*label))
                .map(|(label, views)| (label.to_owned(), views))
                .collect(),
            view: self.active_view(),
            labels,
            reservation: Vec::new(),
            source: self.clipboard_source(),
            asks_for_scripts,
        }))
    }

    /// Pastes `clipboard` as one undo step (`CopyPasteD.pasteFromXML`) and
    /// returns the labels of the new objects. They stay where they were
    /// copied. On error nothing changes.
    pub fn paste_objects(&mut self, clipboard: &mut Clipboard) -> Result<Vec<String>, String> {
        self.outside_tool_use(|w| {
            let pasted = w.paste_into(clipboard, None)?;
            // `CopyPasteD.pasteFromXML` ends with `updateConstruction(false)`
            w.update_unsettled();
            Ok(pasted)
        })
    }

    /// Inserts a file with the chosen conflict policy as one undo step.
    pub fn insert_objects(
        &mut self,
        clipboard: &mut Clipboard,
        overwrite: bool,
    ) -> Result<Vec<String>, String> {
        self.outside_tool_use(|w| w.paste_into(clipboard, Some(overwrite)))
    }

    /// Pastes `clipboard` as Edit, Paste, Ctrl+V and Duplicate do: they
    /// store no checkpoint (`EditMenuD`, `GlobalKeyDispatcherD.handleCtrlV`,
    /// `CopyPasteD.duplicate`), so undo takes the paste back with the step
    /// before it.
    pub fn paste_without_checkpoint(
        &mut self,
        clipboard: &mut Clipboard,
    ) -> Result<Vec<String>, String> {
        let source = self.clipboard_source();
        let fast = clipboard.source == source;
        let pasted = self.without_checkpoint(|w| w.paste_objects(clipboard));
        if fast && clipboard.source != source && self.clipboard_source() == source {
            // the step the paste recorded is gone again: the state it took
            // the copy from is still the present one
            clipboard.source = source;
        }
        pasted
    }

    /// Inserts a file as the window does (`AppD.insertFile`): like a paste
    /// it stores no checkpoint.
    pub fn insert_without_checkpoint(
        &mut self,
        clipboard: &mut Clipboard,
        overwrite: bool,
    ) -> Result<Vec<String>, String> {
        self.without_checkpoint(|w| w.insert_objects(clipboard, overwrite))
    }

    /// The labels of the copies a paste makes, the copies in the order
    /// of the copy, and the originals that move to another label.
    fn paste_names(
        &self,
        clipboard: &Clipboard,
        fast: bool,
        siblings: bool,
        overwritten: &BTreeSet<String>,
        inserting: bool,
    ) -> (Names, Vec<String>, Vec<(String, String)>) {
        let c = &self.construction;
        let mut names = Names::new();
        let mut used = BTreeSet::new();
        let mut next = HashMap::new();
        let mut pasted = Vec::new();
        // A copy of another output takes the label of its original, which
        // moves to the next free index first; then the other copies take
        // theirs (`CopyPaste.handleLabels`).
        let mut moved = Vec::new();
        for label in clipboard.siblings.iter().filter(|_| siblings) {
            let Some(id) = c.id(label) else { continue };
            if fast && clipboard.shared.contains(label) {
                continue;
            }
            // Copied interval intersections take a new indexed group. The
            // original slots may still reclaim their own labels on an edit.
            if matches!(c.def(id), geo_kernel::Def::IntersectBoundary(def) if def.interval_index().is_some())
            {
                continue;
            }
            let original = c.label(id).to_owned();
            used.insert(label.clone());
            used.extend(brace_twin(label));
            let is_free = |l: &str| c.id(l).is_none() && !used.contains(l);
            let new = index_label(&original, &mut HashMap::new(), is_free);
            used.insert(new.clone());
            moved.push((original, new));
            names.insert(label.clone(), label.clone());
        }
        let reserved: BTreeSet<_> = if inserting {
            clipboard
                .labels
                .iter()
                .flat_map(|label| std::iter::once(label.clone()).chain(brace_twin(label)))
                .collect()
        } else {
            BTreeSet::new()
        };
        // `handleLabels` names the selected objects first, in the order of
        // the selection. The first pass only reserves those names; the
        // second one names the rest and lists every copy in the order of
        // `Clipboard::labels`, the order the objects are created in.
        let early = clipboard.reservation.len();
        let order = clipboard.reservation.iter().chain(&clipboard.labels);
        for (at, label) in order.enumerate() {
            let listed = at >= early;
            if fast && clipboard.shared.contains(label) {
                continue;
            }
            if let Some(new) = names.get(label) {
                if listed {
                    pasted.push(new.clone());
                }
                continue;
            }
            let is_free =
                |l: &str| (c.id(l).is_none() || overwritten.contains(l)) && !used.contains(l);
            let exact = siblings && clipboard.siblings.contains(label);
            let new = if is_free(label) && (exact || brace_twin(label).is_none_or(|l| is_free(&l)))
            {
                label.clone()
            } else {
                index_label(label, &mut next, |candidate| {
                    is_free(candidate) && !reserved.contains(candidate)
                })
            };
            used.insert(new.clone());
            names.insert(label.clone(), new.clone());
            if listed {
                pasted.push(new);
            }
        }
        (names, pasted, moved)
    }

    /// Re-read steps against the destination after all labels are known.
    /// The Desktop XML reader skips an unresolved vertical increment.
    /// Dropping it in the journal stops a later, unrelated object from
    /// reviving it when that object takes the missing name.
    fn read_pasted_steps(
        &self,
        c: &mut geo_kernel::Construction,
        kept: &mut Log,
        styles: &super::FileObjectStyles,
        clipboard: &Clipboard,
        names: &Names,
        inserting: bool,
    ) -> Result<(), String> {
        use geo_kernel::expr::{
            point_increment_value, with_evaluation_budget, MAX_EVALUATION_WORK,
        };
        let steps = if inserting {
            &[][..]
        } else {
            &clipboard.point_steps
        };
        if steps.is_empty()
            && clipboard.steps.is_empty()
            && clipboard.speeds.is_empty()
            && clipboard.detached_bounds.is_empty()
        {
            return Ok(());
        }
        // Desktop reads the step while copied objects have temporary
        // labels. A name missing at that time must not bind to a label
        // assigned *after* reading, e.g. a copied k becoming k_{1}.
        let fresh: Names = names
            .values()
            .filter(|label| {
                self.construction.id(label).is_none()
                    && !names.contains_key(*label)
                    && brace_twin(label).is_none_or(|twin| !names.contains_key(&twin))
            })
            .map(|label| (label.clone(), String::new()))
            .collect();
        with_evaluation_budget(MAX_EVALUATION_WORK, || {
            for (original, source) in steps {
                let Some(label) = names.get(original) else {
                    continue;
                };
                let Some(id) = c.id(label).filter(|&id| c.kind(id) == Kind::Point) else {
                    continue;
                };
                let saved = styles.get(label.as_str()).map(AsRef::as_ref);
                let Some(step) = crate::properties::file_tag(c, saved, id, "incrementY", "val")
                else {
                    continue;
                };
                if (fresh.is_empty() || rename_text(source, &fresh) == *source)
                    && point_increment_value(c, step).is_some()
                {
                    continue;
                }
                let mut style = c.appearance(id).clone();
                style.file_tags.insert("incrementY".to_owned(), Vec::new());
                if !self.fit_appearance(label, &mut style) {
                    return Err("the point step exceeds the appearance limit".into());
                }
                c.set_appearance(id, style.clone())
                    .map_err(|error| error.to_string())?;
                kept.record_saved_property(Property::Appearance {
                    label: label.clone(),
                    style: Box::new(style),
                });
            }
            clipboard.restore_slider_inputs(c, kept, names, &fresh)
        })
    }

    fn paste_into(
        &mut self,
        clipboard: &mut Clipboard,
        insert: Option<bool>,
    ) -> Result<Vec<String>, String> {
        // The state that was copied keeps the numbers the copies read.
        let fast = insert.is_none()
            && clipboard.source == self.clipboard_source()
            && clipboard.view == self.active_view();
        let before = self.state(self.copy(&self.log));
        let overwritten: BTreeSet<String> = if insert == Some(true) {
            clipboard
                .labels
                .iter()
                .filter_map(|label| {
                    let id = self.construction.id(label)?;
                    (!self.construction.is_blank_cell(id))
                        .then_some(self.construction.label(id).to_owned())
                })
                .collect()
        } else {
            BTreeSet::new()
        };
        let (mut names, mut pasted, moved) = self.paste_names(
            clipboard,
            fast,
            insert.is_none(),
            &overwritten,
            insert.is_some(),
        );
        if pasted.is_empty() {
            return Ok(pasted);
        }
        let with_clip = |log: &Log, names: &Names| {
            log.with_clip(&clipboard.clip, names, &clipboard.hide, &clipboard.reads)
        };
        let (mut log, mut pictures) = if overwritten.is_empty() {
            with_clip(&self.log, &names)?
        } else {
            let mut base = self.copy(&self.log);
            if !base.remove_all(
                &overwritten,
                self.construction.frozen_line_starts(),
                &self.construction,
            ) {
                return Err("could not remove the objects to replace".into());
            }
            // The old objects are gone before the new ones come
            // (`CopyPasteD.insertFrom`): the removal would take the lines and
            // the properties of a new object of the same label with it.
            let (left, mut base) = self.replay(&base)?;
            base.forget_missing(&left);
            with_clip(&base, &names)?
        };
        // What a failure after the renaming has to put back.
        let mut unnamed = None;
        if !moved.is_empty() {
            let fresh = self.fresh_in_first_view.clone();
            if self.rename_all(&moved, None).is_ok() {
                unnamed = Some(fresh);
                (log, pictures) = with_clip(&self.log, &names)?;
            } else {
                // a line the kernel cannot read with its outputs named:
                // the originals keep their labels
                self.notice = None;
                (names, pasted, _) = self.paste_names(clipboard, fast, false, &overwritten, false);
                (log, pictures) = with_clip(&self.log, &names)?;
            }
        }
        for (label, views) in &clipboard.views {
            if let Some(new) = names.get(label) {
                log.views.set(new, *views);
            }
        }
        let mut styles = self.file_object_styles.clone();
        if !clipboard.styles.is_empty() || !overwritten.is_empty() {
            let styles = Arc::make_mut(&mut styles);
            styles.retain(|label, _| !overwritten.contains(label.as_ref()));
            for (label, style) in &clipboard.styles {
                let Some(new) = names.get(label.as_ref()) else {
                    continue;
                };
                let mut style = style.clone();
                let file_style = Arc::make_mut(&mut style);
                if let Some(preserved) = &mut file_style.preserved {
                    preserved.rename_point_references(|text| Some(rename_text(text, &names)));
                }
                let caption = &mut file_style.dynamic_caption;
                if let Some(new) = caption.as_ref().and_then(|text| names.get(text)) {
                    *caption = Some(new.clone());
                }
                styles.insert(Arc::from(new.as_str()), style);
            }
        }
        // The copies follow the current step, as a new object does.
        let mid_step = !self.construction.at_last_step();
        let shown = (self.construction.step() + 1).max(0) as usize;
        let (before_step, after_step) = {
            // The place of a replaced object goes with it.
            let new: BTreeSet<&str> = names.values().map(String::as_str).collect();
            let c = &self.construction;
            let elements: Vec<Id> = c.protocol_elements().collect();
            let (before, after) = elements.split_at(shown.min(elements.len()));
            let kept = |ids: &[Id]| -> Vec<String> {
                let labels = ids.iter().map(|&id| c.label(id));
                let kept = labels.filter(|label| !new.contains(label));
                kept.map(str::to_owned).collect()
            };
            (kept(before), kept(after))
        };
        let mut layer = self.layer_of_new_objects();
        let gesture = self.gesture.take();
        let held = styles.clone();
        let restored = self.restore_accepted(log, false, Some(styles), &[], None, |w, c, kept| {
            pictures.check(c, &names)?;
            w.read_pasted_steps(c, kept, &held, clipboard, &names, insert.is_some())
        });
        if let (Err(_), Some(fresh)) = (&restored, unnamed) {
            // The originals that moved take their labels back.
            let UndoState {
                log,
                file_object_styles,
                label_presentation,
                ..
            } = before.clone();
            if self
                .restore_presentation(log, false, file_object_styles, label_presentation)
                .is_ok()
            {
                self.fresh_in_first_view = fresh;
            }
        }
        self.gesture = gesture;
        restored?;
        let tangents = clipboard.tangents.iter();
        let tangents: Vec<_> = tangents
            .filter_map(|(label, order)| Some((names.get(label)?.clone(), *order)))
            .collect();
        self.construction.restore_tangent_order(&tangents, true);
        self.construction.restore_locus_drivers();
        for label in &overwritten {
            std::sync::Arc::make_mut(&mut self.label_presentation)
                .offsets
                .remove(label);
            std::sync::Arc::make_mut(&mut self.label_presentation)
                .slider_animation
                .remove(label);
        }
        if clipboard.asks_for_scripts {
            self.review_script_consent();
        } else {
            self.allow_present_scripts();
        }
        // A replay puts what has no written place after the object created
        // last, wherever that one was moved.
        let mut new: Vec<_> = names
            .values()
            .filter_map(|label| self.construction.id(label))
            .collect();
        new.sort_unstable();
        self.read_strokes(&new);
        if mid_step || self.log.protocol.keeps_order() {
            let c = &mut self.construction;
            let ids = |labels: &[String]| -> Vec<Id> {
                labels.iter().filter_map(|label| c.id(label)).collect()
            };
            let order = [ids(&before_step), new.clone(), ids(&after_step)].concat();
            c.arrange_protocol(&order);
            let last = new.iter().filter_map(|&id| c.protocol_index(id)).max();
            if let Some(last) = last.filter(|_| mid_step) {
                c.go_to_step(last as i32);
            }
            self.note_protocol_order(mid_step);
        }
        for (label, offset) in &clipboard.offsets {
            if let Some(new) = names.get(label) {
                std::sync::Arc::make_mut(&mut self.label_presentation)
                    .offsets
                    .insert(new.clone(), *offset);
            }
        }
        for (label, animation) in &clipboard.animations {
            if let Some(new) = names.get(label) {
                let mut animation = animation.clone();
                for text in [&mut animation.step, &mut animation.speed]
                    .into_iter()
                    .flatten()
                {
                    *text = rename_text(text, &names);
                }
                std::sync::Arc::make_mut(&mut self.label_presentation)
                    .slider_animation
                    .insert(new.clone(), animation);
            }
        }
        // XML reads the new objects in construction order. Only
        // earlier layers count towards the default of a pasted number.
        for id in new {
            if self.construction.is_drawn_number(id) {
                self.read_pasted_number(id, layer);
            }
            layer = layer
                .max(i32::from(self.construction.drawing_style(id).layer))
                .min(8);
        }
        self.record_undo(before);
        if fast {
            // The reference stores no undo step for a paste, so the next
            // paste is as fast.
            clipboard.source = self.clipboard_source();
        }
        Ok(pasted)
    }

    /// Deletes the objects `labels` as one undo step
    /// (`App.deleteSelectedObjects`); a cut also deletes the labelled
    /// inputs of their commands. A fixed spreadsheet cell stays
    /// (`GeoElement.isProtected`), and an object a fixed cell depends on
    /// becomes undefined instead (`removeOrSetUndefinedIfHasFixedDescendent`).
    pub fn delete_objects(&mut self, labels: &[String], cut: bool) -> bool {
        let labels = labels.to_vec();
        self.outside_tool_use(|w| {
            let mut gone = w.deleted_labels(&labels, cut);
            if gone.is_empty() {
                return Err(String::new());
            }
            let held: Vec<String> = gone
                .iter()
                .filter(|label| {
                    w.construction
                        .id(label)
                        .is_some_and(|id| w.holds_fixed_cell(id))
                })
                .cloned()
                .collect();
            if held.is_empty() {
                return w.delete_labels(&gone);
            }
            let group = w.begin_group();
            let mut result = Ok(());
            for label in &held {
                gone.remove(label);
                if let Some(id) = w.construction.id(label) {
                    result = result.and_then(|()| w.remove_or_set_undefined(id));
                }
            }
            if result.is_ok() && !gone.is_empty() {
                result = w.delete_labels(&gone);
            }
            w.end_group(group);
            result
        })
        .is_ok()
    }

    fn deleted_labels(&self, labels: &[String], cut: bool) -> BTreeSet<String> {
        let c = &self.construction;
        let graph = cut.then(|| Graph::new(c, &self.log));
        let palette = self.palette();
        let protected = |id: Id| {
            let fixed = c
                .appearance(id)
                .fixed
                .or_else(|| palette.imported_style(id).and_then(|style| style.fixed));
            fixed == Some(true) && Address::parse(c.label(id)).is_some()
        };
        let mut gone = BTreeSet::new();
        for id in labels.iter().filter_map(|label| c.id(label)) {
            if id.index() >= c.len() || protected(id) {
                continue;
            }
            gone.insert(c.label(id).to_owned());
            let Some(graph) = &graph else { continue };
            let Some((_, entry)) = graph.entry(id) else {
                continue;
            };
            // An input of the command is no output of it.
            for &parent in graph.parents(id) {
                if !is_internal(c, parent)
                    && !protected(parent)
                    && graph.entry(parent).is_some()
                    && !entry.labels.iter().any(|label| label == c.label(parent))
                {
                    gone.insert(c.label(parent).to_owned());
                }
            }
        }
        gone
    }

    fn delete_labels(&mut self, labels: &BTreeSet<String>) -> Result<(), String> {
        let mut snapshot = self.copy(&self.log);
        snapshot.record_random_values(&self.construction);
        let mut next = self.copy(&snapshot);
        let starts = self.construction.frozen_line_starts();
        if !next.remove_all(labels, starts, &self.construction) {
            return Err(String::new());
        }
        let before = self.state(snapshot);
        let gesture = self.gesture.take();
        let restored = self.restore_after_removal(next);
        self.gesture = gesture;
        restored?;
        self.note_change_with(|_| before);
        Ok(())
    }

    /// Shows or hides every object of `labels`, each from its own state, as
    /// one undo step (`SelectionManager.showHideSelection`): polygons last,
    /// and their sides with them (`GeoPolygon.setEuclidianVisible`).
    pub fn toggle_all_visible(&mut self, labels: &[String]) {
        let c = &self.construction;
        let polygon = |label: &&String| c.id(label).is_some_and(|id| c.kind(id) == Kind::Polygon);
        let (polygons, others): (Vec<&String>, Vec<&String>) = labels.iter().partition(polygon);
        let ordered: Vec<String> = others.into_iter().chain(polygons).cloned().collect();
        self.edit_visibility(&ordered, |w, id| !w.is_drawn_object(id));
    }

    /// Shows or hides every object of `labels`, each from its own show flag,
    /// starting at the end (`SpreadsheetContextMenu.cmdShowObject`).
    pub(crate) fn toggle_show_flags(&mut self, labels: &[String]) {
        let ordered: Vec<String> = labels.iter().rev().cloned().collect();
        self.edit_visibility(&ordered, |w, id| !w.show_flag(id));
    }

    /// Whether the keyboard command finds the object shown.
    fn is_drawn_object(&self, id: Id) -> bool {
        let c = &self.construction;
        self.is_euclidian_visible(id)
            && (c.kind(id) != Kind::Number || c.has_slider_bounds(id) || c.is_drawn_number(id))
    }

    /// `ContextMenuGeoElement.showObjectCmd` writes one common flag,
    /// starting at the end of the selection.
    pub(crate) fn set_menu_visibility(&mut self, labels: &[String], shown: bool) {
        let ordered: Vec<String> = labels.iter().rev().cloned().collect();
        self.edit_visibility(&ordered, |_, _| shown);
    }

    /// `show` tells whether an object gets shown.
    fn edit_visibility(&mut self, labels: &[String], show: impl Fn(&Self, Id) -> bool) {
        let c = &self.construction;
        let mut sides: HashMap<String, Vec<String>> = HashMap::new();
        for entry in self.log.entries() {
            let outputs = || entry.labels.iter().filter_map(|label| c.id(label));
            for polygon in outputs().filter(|&id| c.kind(id) == Kind::Polygon) {
                let segments = outputs()
                    .filter(|&id| c.kind(id) == Kind::Segment)
                    .map(|id| c.label(id).to_owned())
                    .collect();
                sides.insert(c.label(polygon).to_owned(), segments);
            }
        }
        // Count existing checkboxes once, even for a large selection.
        let mut checkboxes = None;
        self.edit_presentation(labels, |w, label| {
            // The keyboard command inverts each object's actual
            // visibility, even if a condition overrides its show flag.
            let shown = (w.construction.id(label)).is_none_or(|id| show(w, id));
            for target in std::iter::once(label)
                .chain(sides.get(label).into_iter().flatten().map(String::as_str))
            {
                if shown {
                    let checkbox = w
                        .construction
                        .id(target)
                        .filter(|&id| w.construction.checkbox_position(id).is_some());
                    if let Some(id) = checkbox {
                        let count = checkboxes.get_or_insert_with(|| w.visible_checkboxes(None));
                        let was_visible = w.is_visible(id);
                        if w.log.hidden.remove(target) {
                            w.position_new_checkbox(id, *count - usize::from(was_visible));
                            *count += usize::from(!was_visible && w.is_visible(id));
                        }
                    } else {
                        w.log.hidden.remove(target);
                        // A free scalar in a script can lack both the hidden
                        // flag and slider bounds. Showing it supplies the bounds.
                        w.show_slider(target);
                    }
                } else if !w.hide_shown(target) {
                    w.log.hidden.insert(target.to_owned());
                }
            }
        });
    }

    /// The labelled objects that `ids` read, directly or not, and `ids`
    /// (`GeoElement.getAllPredecessors`).
    pub fn with_ancestors(&self, ids: &[Id]) -> BTreeSet<Id> {
        let c = &self.construction;
        let graph = Graph::new(&self.construction, &self.log);
        self.closure(ids, |id| {
            let mut parents = graph.parents(id).to_vec();
            parents.extend(graph.polygon(c, id));
            parents
        })
    }

    /// The labelled objects that read `ids`, directly or not, and `ids`
    /// (`GeoElement.getAllChildren`).
    pub fn with_descendants(&self, ids: &[Id]) -> BTreeSet<Id> {
        let c = &self.construction;
        let graph = Graph::new(&self.construction, &self.log);
        let mut sides: HashMap<Id, Vec<Id>> = HashMap::new();
        for id in c.ids() {
            if let Some(polygon) = graph.polygon(c, id) {
                sides.entry(polygon).or_default().push(id);
            }
        }
        let mut seen = self.closure(ids, |id| {
            let mut children: Vec<Id> = c.algorithm_dependents(id).collect();
            children.extend(sides.get(&id).into_iter().flatten());
            children
        });
        // The other outputs of a line follow what the line reads.
        let lines: BTreeSet<usize> = ids
            .iter()
            .filter_map(|&id| Some(graph.entry(id)?.0))
            .collect();
        let selected: BTreeSet<Id> = ids.iter().copied().collect();
        for at in lines {
            let outputs: BTreeSet<Id> = graph.entries[at]
                .labels
                .iter()
                .filter_map(|label| c.id(label))
                .collect();
            let reads_seen = outputs
                .iter()
                .flat_map(|&output| graph.parents(output))
                .any(|parent| !outputs.contains(parent) && seen.contains(parent));
            if !reads_seen {
                for id in outputs.difference(&selected) {
                    seen.remove(id);
                }
            }
        }
        seen
    }

    fn closure(&self, ids: &[Id], next: impl Fn(Id) -> Vec<Id>) -> BTreeSet<Id> {
        let c = &self.construction;
        let mut seen: BTreeSet<Id> = ids
            .iter()
            .copied()
            .filter(|id| id.index() < c.len())
            .collect();
        let mut pending: Vec<Id> = seen.iter().copied().collect();
        while let Some(id) = pending.pop() {
            pending.extend(next(id).into_iter().filter(|&id| seen.insert(id)));
        }
        seen.retain(|&id| !is_internal(c, id) && !c.awaits_first_label(id));
        seen
    }

    /// Shows or hides the label of every object of `labels`
    /// (`SelectionManager.showHideSelectionLabels`), as one undo step.
    pub fn toggle_all_labels(&mut self, labels: &[String]) {
        self.edit_presentation(labels, |w, label| {
            let (log, c) = (&mut w.log, &mut w.construction);
            let Some(id) = c.id(label) else { return };
            if matches!(c.kind(id), Kind::Image | Kind::Locus | Kind::PenStroke) {
                return;
            }
            let mut style: DrawingStyle = c.drawing_style(id);
            style.show_label = !style.show_label;
            style.label_edited = true;
            c.set_drawing_style(id, style);
            log.record_saved_property(Property::DrawingStyle {
                label: label.to_owned(),
                style,
            });
        });
    }

    fn edit_presentation(&mut self, labels: &[String], mut edit: impl FnMut(&mut Self, &str)) {
        let _ = self.outside_tool_use(|w| {
            let present = |label: &&String| {
                w.construction
                    .id(label)
                    .is_some_and(|id| id.index() < w.construction.len())
            };
            let labels: Vec<&String> = labels.iter().filter(present).collect();
            if labels.is_empty() {
                return Ok(());
            }
            let before: UndoState = w.state(w.copy(&w.log));
            for label in labels {
                edit(w, label);
            }
            w.record_undo(before);
            w.version += 1;
            Ok(())
        });
    }
}

impl Graph<'_> {
    /// The labels `id` reads, seen through internal objects.
    fn reads(&self, c: &geo_kernel::Construction, id: Id) -> BTreeSet<String> {
        let mut labels = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut pending = self.parents(id).to_vec();
        // The outputs of a line read each other.
        if let Some((_, entry)) = self.entry(id) {
            for output in entry.labels.iter().filter_map(|label| c.id(label)) {
                pending.extend_from_slice(self.parents(output));
            }
        }
        while let Some(parent) = pending.pop() {
            if !seen.insert(parent) {
                continue;
            }
            if is_internal(c, parent) {
                pending.extend_from_slice(self.parents(parent));
            } else {
                labels.insert(c.label(parent).to_owned());
            }
        }
        labels
    }
}

#[cfg(test)]
mod tests;
