//! Label allocation for growing intersections, tangents and inequality vertices.

use super::boundary::{self, BoundaryDef};
use crate::algo::analysis::{AnalysisDef, RootInput};
use crate::algo::polygon::{self, Count, Outputs as PolygonOutputs, PolygonDef};
use crate::algo::{implicit::tangent::Tangent, lines::LineDef, point::PointDef};
use crate::expr::inequality;
use crate::kernel::{Construction, Def, Id};
use crate::script;
use std::collections::BTreeSet;

const SLOT_COMMAND: &str = "$boundarySlot";

#[derive(Debug)]
struct Outputs {
    first: Id,
    prefix: String,
    /// The label typed before `=`, which the first output takes again
    /// after it was freed (`AlgoGeoPointsFunction.updateLabels`).
    name: String,
    /// The object of each slot, where known.
    ids: Vec<Option<Id>>,
    dependencies: BTreeSet<Id>,
}

impl Outputs {
    /// The object of `slot`, found again if a rebuilt registry lost it.
    fn slot_id(&mut self, c: &Construction, anchor: &GrowthAnchor, slot: usize) -> Option<Id> {
        if let Some(Some(id)) = self.ids.get(slot) {
            return Some(*id);
        }
        let def = anchor.slot(slot)?;
        let id = (self.first.index() + 1..c.len())
            .map(Id)
            .find(|&id| c.def(id) == def)?;
        self.ids[slot] = Some(id);
        Some(id)
    }
}

enum GrowthAnchor {
    Intersection(BoundaryDef),
    Tangent(Tangent),
    Inequality { source: Id, owner: Id },
    PointRows(Id),
    Analysis(RootInput),
    PolygonOutputs(Id, PolygonOutputs),
    RegularPolygon { poly: Id, a: Id, b: Id, n: Count },
}

impl GrowthAnchor {
    fn of(c: &Construction, id: Id) -> Option<Self> {
        Self::from_def(id, c.def(id))
    }

    fn from_def(id: Id, def: Def) -> Option<Self> {
        match def {
            Def::IntersectBoundary(d) if d.can_grow() => Some(Self::Intersection(d)),
            Def::Lines(LineDef::ImplicitTangent(d)) if d.can_grow() => Some(Self::Tangent(d)),
            Def::Point(PointDef::InequalityVertex {
                source,
                owner,
                slot: 0,
            }) => Some(Self::Inequality { source, owner }),
            Def::Point(PointDef::Coordinates { list, slot: 0 }) => Some(Self::PointRows(list)),
            Def::Analysis(AnalysisDef::Root { input, slot: 0 }) if input.grows() => {
                Some(Self::Analysis(input))
            }
            Def::Polygon(PolygonDef::VertexAt { poly, k: 0 }) => {
                Some(Self::PolygonOutputs(poly, PolygonOutputs::Vertices))
            }
            Def::Polygon(PolygonDef::Angle {
                poly,
                k: 0,
                internal,
            }) => Some(Self::PolygonOutputs(poly, PolygonOutputs::Angles(internal))),
            Def::Polygon(PolygonDef::Regular { a, b, n }) => {
                Some(Self::RegularPolygon { poly: id, a, b, n })
            }
            _ => None,
        }
    }

    fn size(&self, c: &Construction) -> Option<usize> {
        match *self {
            Self::Intersection(d) => d.grown_size(c),
            Self::Tangent(d) => d.grown_size(c),
            Self::Inequality { source, owner } => {
                Some(inequality::vertices(c, source, owner).len())
            }
            Self::PointRows(list) => Some(crate::expr::coordinate_rows(c, list)?.len()),
            Self::Analysis(input) => Some(input.result_count(c)),
            Self::PolygonOutputs(poly, what) => Some(what.count(c, poly)),
            Self::RegularPolygon { n, .. } => polygon::regular_growth_size(c, n),
        }
    }

    /// `AlgoGeoPointsFunction.updateLabels`: a point beyond the command's
    /// own labels gets the next default point label.
    fn removes_outputs(&self) -> bool {
        match *self {
            Self::Intersection(d) => d.grows_with_default_labels(),
            Self::Analysis(input) => input.removes_outputs(),
            _ => false,
        }
    }

    fn slot(&self, slot: usize) -> Option<Def> {
        match *self {
            Self::Intersection(d) => d.grown_slot(slot).map(Def::IntersectBoundary),
            Self::Tangent(d) => d.grown_slot(slot),
            Self::Inequality { source, owner } if slot < inequality::MAX_VERTICES => {
                Some(Def::Point(PointDef::InequalityVertex {
                    source,
                    owner,
                    slot: slot as u16,
                }))
            }
            Self::PointRows(list) if slot < crate::expr::MAX_ELEMENTS as usize => {
                Some(Def::Point(PointDef::Coordinates {
                    list,
                    slot: slot as u32,
                }))
            }
            Self::Analysis(input) => input.slot(slot),
            Self::PolygonOutputs(poly, what) if slot < crate::expr::MAX_ELEMENTS as usize => {
                Some(what.slot(poly, slot as u32))
            }
            Self::RegularPolygon { poly, a, b, n }
                if (1..2 * polygon::MAX_REGULAR_VERTICES - 1).contains(&slot) =>
            {
                let def = match slot {
                    1 | 2 => PolygonDef::RegularSide {
                        poly,
                        allocated: 0,
                        k: slot as u32 - 1,
                    },
                    slot if slot % 2 == 0 => PolygonDef::RegularSide {
                        poly,
                        allocated: 0,
                        k: slot as u32 / 2,
                    },
                    slot => PolygonDef::RegularVertex {
                        a,
                        b,
                        n,
                        k: slot as u32 / 2 + 1,
                    },
                };
                Some(Def::Polygon(def))
            }
            _ => None,
        }
    }
}

/// Tracks intersections, implicit tangents, vertices and points from lists.
/// Callers keep the definitions returned by `grow` in the same journal as
/// the edit that produced them.
#[derive(Debug, Default)]
pub struct BoundaryOutputs {
    groups: Vec<Outputs>,
    revision: u64,
    /// Slots (owner label, zero-based slot) that the script being replayed
    /// adds with its own `$boundarySlot` lines: growth stops before them.
    recorded: BTreeSet<(String, usize)>,
    /// While set, no output loses its label (see [`Self::set_deferred`]).
    deferred: bool,
}

impl BoundaryOutputs {
    /// Whether a definition can start a group of growing outputs.
    pub fn is_command(rhs: &str) -> bool {
        rhs.split_once('(').is_some_and(|(name, _)| {
            let name = name.trim();
            matches!(
                name,
                "Intersect" | "Tangent" | "Vertex" | "Corner" | "Point" | "InteriorAngles"
            ) || (name == "Angle"
                && script::split_call(rhs).is_some_and(|(_, args)| args.len() == 1))
                || (matches!(name, "Polygon" | "$regularPolygon")
                    && script::split_call(rhs)
                        .is_some_and(|(_, args)| args.len() == 3 || name == "$regularPolygon"))
                || script::is_function_analysis_command(name)
        })
    }

    /// A registry for replaying `src`, whose recorded slot lines add their
    /// outputs themselves.
    pub fn for_script(src: &str) -> Self {
        let recorded = src
            .lines()
            .filter_map(|line| {
                let (_, rhs) = script::split_comment(line).0.split_once('=')?;
                let (owner, slot) = slot_args(rhs.trim())?;
                Some((owner.to_owned(), slot))
            })
            .collect();
        Self {
            groups: Vec::new(),
            revision: 0,
            recorded,
            deferred: false,
        }
    }

    /// Leaves the removal of outputs to a later update while `deferred`: a
    /// replay of the part of a journal that a deletion rebuilt, whose
    /// replay did not free them either (the reference frees an output only
    /// when its command updates).
    pub fn set_deferred(&mut self, deferred: bool) {
        self.deferred = deferred;
    }

    /// Whether some command of the registry frees the labels of its outputs.
    pub fn frees_labels(&self, c: &Construction) -> bool {
        self.groups.iter().any(|group| {
            group.first.index() < c.len()
                && GrowthAnchor::of(c, group.first).is_some_and(|a| a.removes_outputs())
        })
    }

    /// Rebuilds the registry from a definition that has already executed.
    pub fn record(&mut self, c: &Construction, line: &str, first: Id, count: usize) {
        let output = first;
        let first = c.output_owner(first).filter(|&owner| {
            matches!(c.def(owner), Def::IntersectBoundary(def) if def.interval_index() == Some(0))
        }).unwrap_or(first);
        let anchor = GrowthAnchor::of(c, first);
        let command = boundary_command(line).or_else(|| {
            // A saved command can label more outputs than are defined now.
            let (labels, rhs) = line.split_once('=')?;
            if !labels.trim().starts_with('{') || !Self::is_command(rhs.trim()) {
                return None;
            }
            match &anchor {
                Some(GrowthAnchor::PointRows(_) | GrowthAnchor::Analysis(_)) => {
                    Some((c.label(first), rhs))
                }
                Some(GrowthAnchor::RegularPolygon { .. }) => Some((c.label(first), rhs)),
                Some(GrowthAnchor::Intersection(def)) if def.grows_with_default_labels() => {
                    Some((c.label(first), rhs))
                }
                Some(GrowthAnchor::PolygonOutputs(..)) => {
                    Some((indexed_prefix(c.label(first)), rhs))
                }
                _ => None,
            }
        });
        if let Some((prefix, _)) = command {
            let lhs = line
                .split_once(['=', ':'])
                .map_or("", |(name, _)| name.trim());
            let name = if lhs.starts_with('{') || matches!(anchor, Some(GrowthAnchor::PointRows(_)))
            {
                c.former_owner_label(first).unwrap_or_else(|| {
                    if c.is_freed_output(first) {
                        ""
                    } else {
                        c.label(first)
                    }
                })
            } else {
                lhs
            };
            if count > 0 && anchor.is_some() {
                // Inline arguments are added before the first output.
                let slots = if matches!(anchor, Some(GrowthAnchor::Intersection(def)) if def.grows_with_default_labels())
                {
                    1 + c
                        .ids_from(first.index() + 1)
                        .take_while(|&id| c.output_owner(id) == Some(first))
                        .count()
                } else {
                    count.min(c.len() - first.index())
                };
                let mut ids = Vec::with_capacity(slots);
                for index in first.index()..first.index() + slots {
                    let id = Id(index);
                    let slot = match c.def(id) {
                        Def::Polygon(
                            PolygonDef::VertexAt { k, .. } | PolygonDef::Angle { k, .. },
                        ) => k as usize,
                        Def::Polygon(PolygonDef::RegularVertex { k, .. }) => 2 * k as usize - 1,
                        Def::Polygon(PolygonDef::RegularSide { k, .. }) if k < 2 => k as usize + 1,
                        Def::Polygon(PolygonDef::RegularSide { k, .. }) => 2 * k as usize,
                        _ => ids.len(),
                    };
                    ids.resize(ids.len().max(slot + 1), None);
                    ids[slot] = Some(id);
                }
                self.groups.push(Outputs {
                    first,
                    prefix: prefix.to_owned(),
                    name: name.to_owned(),
                    ids,
                    dependencies: dependencies(c, first),
                });
            }
        } else if let Some((anchor, slot)) = line
            .split_once('=')
            .and_then(|(_, rhs)| slot_args(rhs.trim()))
        {
            if let Some(owner) = slot_owner(c, anchor, slot) {
                if let Some(group) = self.groups.iter_mut().find(|group| group.first == owner) {
                    if group.ids.len() <= slot {
                        group.ids.resize(slot + 1, None);
                    }
                    // A later object may have taken the label of a freed slot.
                    let def = GrowthAnchor::of(c, owner).and_then(|a| a.slot(slot));
                    group.ids[slot] = (def == Some(c.def(output))).then_some(output);
                }
            }
        }
    }

    /// Adds outputs revealed by an edit and passes their definitions to
    /// `record`. Slots that were already labelled stay in the construction.
    pub fn grow(
        &mut self,
        c: &mut Construction,
        changed: Id,
        record: impl FnMut(&Construction, Id, &str),
    ) -> bool {
        self.grow_after(c, std::iter::once(changed), record)
    }

    /// Visits each affected group once after an edit of one or more inputs.
    /// Returns whether a label was freed (see [`Self::release_after`]).
    pub fn grow_after(
        &mut self,
        c: &mut Construction,
        changed: impl Iterator<Item = Id> + Clone,
        record: impl FnMut(&Construction, Id, &str),
    ) -> bool {
        self.update(
            c,
            |_, group| changed.clone().any(|id| group.dependencies.contains(&id)),
            Some(record),
        )
    }

    /// Updates growing output groups that read the construction protocol.
    pub fn grow_after_step(
        &mut self,
        c: &mut Construction,
        record: impl FnMut(&Construction, Id, &str),
    ) -> bool {
        if !c.has_protocol_readers() {
            return false;
        }
        self.update(
            c,
            |c, group| {
                group.dependencies.iter().any(|&id| {
                    matches!(
                        c.def(id),
                        Def::Measure(crate::algo::measure::MeasureDef::ConstructionStep(_))
                    )
                })
            },
            Some(record),
        )
    }

    /// Updates function-analysis groups that sample the graphics view.
    pub fn grow_after_view(
        &mut self,
        c: &mut Construction,
        record: impl FnMut(&Construction, Id, &str),
    ) -> bool {
        self.update(
            c,
            |c, group| matches!(c.def(group.first), Def::Analysis(d) if d.uses_view()),
            Some(record),
        )
    }

    /// On opening a file, an interval intersection performs the
    /// same removal pass as a root, even though its sampling interval
    /// is independent of the window. Keep outputs used by a reader.
    pub fn release_unread_intersections(&mut self, c: &mut Construction) -> bool {
        self.update(
            c,
            |c, group| matches!(c.def(group.first), Def::IntersectBoundary(def) if def.grows_with_default_labels()),
            None::<fn(&Construction, Id, &str)>,
        )
    }

    /// Only the removals of [`Self::grow_after`], for a replay whose
    /// journal gives every label a slot takes: `AlgoRoots.initPoints`
    /// removes each output from slot `max(n, 1)` on that no object reads
    /// once `n` roots remain, which frees its label. The object stays in
    /// the construction without a label; `AlgoGeoPointsFunction.updateLabels`
    /// labels it again when its slot has a root. Returns whether a label
    /// was freed.
    pub fn release_after(
        &mut self,
        c: &mut Construction,
        changed: impl Iterator<Item = Id> + Clone,
    ) -> bool {
        self.update(
            c,
            |_, group| changed.clone().any(|id| group.dependencies.contains(&id)),
            None::<fn(&Construction, Id, &str)>,
        )
    }

    fn update(
        &mut self,
        c: &mut Construction,
        affected: impl Fn(&Construction, &Outputs) -> bool,
        mut record: Option<impl FnMut(&Construction, Id, &str)>,
    ) -> bool {
        let revision = c.definition_revision();
        if self.revision != revision {
            self.groups.retain(|group| group.first.index() < c.len());
            for group in &mut self.groups {
                group.dependencies = dependencies(c, group.first);
            }
            self.revision = revision;
        }
        let mut released = false;
        for group in &mut self.groups {
            if !affected(c, group) {
                continue;
            }
            let Some(anchor) = GrowthAnchor::of(c, group.first) else {
                continue;
            };
            let frees = anchor.removes_outputs();
            if (!frees || self.deferred) && record.is_none() {
                continue;
            }
            let Some(count) = anchor.size(c) else {
                continue;
            };
            let count = count
                + usize::from(
                    matches!(anchor, GrowthAnchor::PointRows(_))
                        && c.former_owner_label(group.first).is_some(),
                );
            if frees && !self.deferred {
                // With no root left, a point that another object reads keeps
                // every other point from being reset: they are all removed,
                // the first one too.
                if count == 0
                    && (0..group.ids.len()).any(|slot| {
                        group
                            .slot_id(c, &anchor, slot)
                            .is_some_and(|id| c.has_dependents(id))
                    })
                {
                    released |= c.free_owner_label(group.first);
                }
                for slot in count.max(1)..group.ids.len() {
                    if let Some(id) = group.slot_id(c, &anchor, slot) {
                        released |= c.free_output_label(id);
                    }
                }
            }
            let Some(record) = record.as_mut() else {
                continue;
            };
            if let GrowthAnchor::RegularPolygon { a, b, .. } = anchor {
                if group
                    .ids
                    .get(..2 * count - 1)
                    .is_some_and(|ids| ids.iter().all(Option::is_some))
                {
                    continue;
                }
                // AlgoPolygonRegularND labels the new points before the
                // new sides. The slots keep the same numbers through growth.
                let vertices = (2..count).map(|k| 2 * k - 1);
                let sides = (0..count).map(|k| if k < 2 { k + 1 } else { 2 * k });
                let owner = owner_name(c, group.first).to_owned();
                for slot in vertices.chain(sides) {
                    if group.ids.get(slot).is_some_and(Option::is_some)
                        || self.recorded.contains(&(owner.clone(), slot))
                    {
                        continue;
                    }
                    let Some(def) = anchor.slot(slot) else { break };
                    let label = if def.kind() == crate::Kind::Point {
                        polygon::default_point_label(c)
                    } else {
                        let Some(label) = polygon::regular_growth_side_label(c, a, b) else {
                            break;
                        };
                        label
                    };
                    let Ok(id) = c.add_output(&label, def, group.first) else {
                        break;
                    };
                    group.ids.resize(group.ids.len().max(slot + 1), None);
                    group.ids[slot] = Some(id);
                    record(
                        c,
                        id,
                        &format!("{label} = {SLOT_COMMAND}({owner}, {})", slot + 1),
                    );
                }
                continue;
            }
            let start = if frees { 0 } else { group.ids.len() };
            for slot in start..count {
                let owner = if c.is_freed_output(group.first)
                    && c.former_owner_label(group.first).is_none()
                {
                    group
                        .ids
                        .iter()
                        .flatten()
                        .find(|&&id| !c.label(id).starts_with('\0'))
                        .map_or_else(|| owner_name(c, group.first), |&id| c.label(id))
                        .to_owned()
                } else {
                    owner_name(c, group.first).to_owned()
                };
                let existing = if slot < group.ids.len() {
                    match group.slot_id(c, &anchor, slot) {
                        Some(id) if c.is_freed_output(id) => Some(id),
                        _ => continue,
                    }
                } else {
                    None
                };
                if self.recorded.contains(&(owner.clone(), slot)) {
                    break;
                }
                let label = if slot == 0 && !group.name.is_empty() {
                    if c.resolve_label(&group.name).is_some()
                        && !matches!(anchor, GrowthAnchor::Intersection(d) if d.grows_with_default_labels())
                    {
                        continue;
                    }
                    group.name.clone()
                } else if matches!(anchor, GrowthAnchor::Analysis(input) if input.is_complex()) {
                    script::index_label(c, "z")
                } else if frees
                    || matches!(
                        anchor,
                        GrowthAnchor::PointRows(_) | GrowthAnchor::Analysis(_)
                    )
                {
                    crate::algo::polygon::default_point_label(c)
                } else {
                    script::index_label(c, &group.prefix)
                };
                let id = match existing {
                    Some(id) => {
                        if slot == 0
                            && !group.name.is_empty()
                            && matches!(anchor, GrowthAnchor::Intersection(d) if d.grows_with_default_labels())
                        {
                            c.reclaim_output_label(id, &label);
                        } else if c.relabel_output(id, &label).is_err() {
                            break;
                        }
                        id
                    }
                    None => {
                        let Some(output) = anchor.slot(slot) else {
                            break;
                        };
                        let Ok(id) = c.add_output(&label, output, group.first) else {
                            break;
                        };
                        group.ids.push(Some(id));
                        id
                    }
                };
                let line = format!("{label} = {SLOT_COMMAND}({owner}, {})", slot + 1);
                record(c, id, &line);
            }
        }
        released
    }
}

/// For a recorded slot line of a command whose outputs free their labels,
/// the object of that slot if the construction has it already: the line
/// gives it its label again.
pub(crate) fn existing_slot(c: &Construction, owner: Id, def: Def) -> Option<Id> {
    GrowthAnchor::of(c, owner)
        .filter(GrowthAnchor::removes_outputs)
        .and_then(|_| {
            (owner.index()..c.len())
                .map(Id)
                .find(|&id| c.def(id) == def)
        })
}

fn dependencies(c: &Construction, first: Id) -> BTreeSet<Id> {
    const MAX_EDGES: usize = 1_000_000;
    let mut dependencies = BTreeSet::new();
    let mut remaining = MAX_EDGES;
    let mut pending = vec![first];
    while let Some(id) = pending.pop() {
        if dependencies.insert(id) {
            let reads = c.read_ids(&c.def(id));
            let Some(next) = remaining.checked_sub(reads.len()) else {
                return BTreeSet::new();
            };
            remaining = next;
            pending.extend(reads);
        }
    }
    dependencies.remove(&first);
    dependencies
}

fn boundary_command(line: &str) -> Option<(&str, &str)> {
    let (name, rhs) = line.split_once(['=', ':'])?;
    let (name, rhs) = (name.trim(), rhs.trim());
    if name.starts_with('{') || !BoundaryOutputs::is_command(rhs) {
        return None;
    }
    Some((indexed_prefix(name), rhs))
}

fn indexed_prefix(name: &str) -> &str {
    name.split('_')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("a")
}

fn slot_args(rhs: &str) -> Option<(&str, usize)> {
    let (anchor, slot) = rhs
        .strip_prefix(SLOT_COMMAND)?
        .strip_prefix('(')?
        .strip_suffix(')')?
        .split_once(',')?;
    let slot = slot.trim().parse::<usize>().ok()?.checked_sub(1)?;
    Some((anchor.trim(), slot))
}

/// The first output a slot line names: the first slot names a first output
/// whose label was freed by the label it had. A later slot names the first
/// output by its label, or by the label it had once the user deleted it
/// (`AlgoPointsFromList.remove`).
fn slot_owner(c: &Construction, anchor: &str, slot: usize) -> Option<Id> {
    let interval_owner = c.id(anchor).and_then(|id| c.output_owner(id)).filter(
        |&id| matches!(c.def(id), Def::IntersectBoundary(def) if def.interval_index() == Some(0)),
    );
    if slot == 0 {
        c.freed_owner(anchor)
            .or_else(|| interval_owner.filter(|&id| c.is_freed_output(id)))
    } else {
        interval_owner.or_else(|| c.id(anchor)).or_else(|| {
            c.freed_owner(anchor)
                .filter(|&id| matches!(c.def(id), Def::Point(PointDef::Coordinates { .. })))
        })
    }
}

impl Construction {
    /// The hidden owner left after removing the first output of `Point(list)`.
    pub fn is_deleted_point_row_owner(&self, id: Id) -> bool {
        self.former_owner_label(id).is_some()
            && matches!(
                self.def(id),
                Def::Point(PointDef::Coordinates { slot: 0, .. })
            )
    }

    /// `AlgoPointsFromList.remove` of the first output while later ones
    /// stay: the point no object reads leaves the user's construction, and
    /// the command keeps computing the others. The object stays as their
    /// hidden owner, without its label.
    pub fn free_list_point(&mut self, id: Id) -> Result<(), crate::kernel::Error> {
        if !self.exists(id)
            || !matches!(
                self.def(id),
                Def::Point(PointDef::Coordinates { slot: 0, .. })
            )
            || !self.free_owner_label(id)
        {
            return Err(crate::kernel::Error::UnknownObject);
        }
        Ok(())
    }
}

/// The label slot lines give the first output `first`.
fn owner_name(c: &Construction, first: Id) -> &str {
    c.former_owner_label(first)
        .unwrap_or_else(|| c.label(first))
}

/// Frees `label` if an undefined interval root after the first slot that
/// no object reads holds it: a replay that leaves freeing to the next live
/// update (a deletion) still meets the journal lines that took such labels.
pub fn free_label_for(c: &mut Construction, label: &str) -> bool {
    let Some(id) = c.id(label) else {
        return false;
    };
    let removes = match c.def(id) {
        Def::IntersectBoundary(d) => d.is_later_interval_slot(),
        Def::Analysis(AnalysisDef::Root { input, slot }) => slot > 0 && input.removes_outputs(),
        _ => false,
    };
    removes && c.value(id) == crate::Value::Undefined && c.free_output_label(id)
}

/// For a slot line that labels a freed first output again, the label that
/// output had.
pub fn first_slot_owner(rhs: &str) -> Option<&str> {
    slot_args(rhs).and_then(|(owner, slot)| (slot == 0).then_some(owner))
}

pub(crate) fn interval_reclaim(c: &Construction, rhs: &str) -> bool {
    first_slot_owner(rhs)
        .and_then(|owner| c.freed_owner(owner))
        .is_some_and(|id| matches!(c.def(id), Def::IntersectBoundary(def) if def.grows_with_default_labels()))
}

/// The first output of a command recorded under `label`, also when its
/// label was freed.
pub fn growth_owner(c: &Construction, label: &str) -> Option<Id> {
    c.freed_owner(label).or_else(|| c.id(label))
}

/// Whether later changes can add outputs to the command whose first output
/// is `id`.
pub fn can_grow(c: &Construction, id: Id) -> bool {
    GrowthAnchor::of(c, id).is_some()
}

/// For a recorded slot definition, identifies the first output of its command.
pub fn boundary_slot_owner(rhs: &str) -> Option<&str> {
    slot_args(rhs).map(|(owner, _)| owner)
}

pub(crate) fn parse_slot(c: &Construction, rhs: &str) -> Option<Result<(Def, Id), String>> {
    if !rhs.starts_with(SLOT_COMMAND) {
        return None;
    }
    Some((|| {
        let (anchor, slot) = slot_args(rhs).ok_or("invalid boundary slot")?;
        let id = slot_owner(c, anchor, slot).ok_or_else(|| {
            if slot == 0 && c.id(anchor).is_some() {
                format!("`{anchor}` has no growing output at slot 1")
            } else {
                format!("unknown object `{anchor}`")
            }
        })?;
        GrowthAnchor::of(c, id)
            .and_then(|def| def.slot(slot))
            .map(|def| (def, id))
            .ok_or_else(|| format!("`{anchor}` has no growing output at slot {}", slot + 1))
    })())
}

/// Replay a generated command with its original labels, even if deletion
/// has freed an earlier label in the same indexed series.
pub fn restore_boundary_labels(
    c: &mut Construction,
    line: &str,
    labels: &[&str],
) -> Option<Result<Option<Id>, String>> {
    let (prefix, rhs) = boundary_command(line)?;
    let (command, args) = script::split_call(rhs)?;
    if !labels.iter().all(|label| {
        label
            .strip_prefix(prefix)
            .and_then(|suffix| suffix.strip_prefix("_{"))
            .and_then(|suffix| suffix.strip_suffix('}'))
            .is_some_and(|suffix| suffix.parse::<usize>().is_ok_and(|n| n > 0))
    }) {
        return None;
    }
    if script::is_function_analysis_command(command) {
        return Some(script::exec(
            c,
            &format!("{{{}}} = {rhs}", labels.join(", ")),
        ));
    }
    if command == "Intersect"
        && args.len() == 4
        && args[..2].iter().any(|arg| {
            c.id(arg)
                .is_some_and(|id| c.kind(id) == crate::Kind::Function)
        })
    {
        return Some(script::exec(
            c,
            &format!("{{{}}} = {rhs}", labels.join(", ")),
        ));
    }
    if let Some(defs) = super::named_points(c, command, &args, labels.len()) {
        return Some(script::add_named_outputs(c, labels, defs));
    }
    if matches!(command, "Intersect" | "Tangent") {
        let defs = if command == "Intersect" {
            boundary::parse_multi(c, command, &args)?
                .into_iter()
                .map(Def::IntersectBoundary)
                .collect()
        } else {
            Tangent::multi(c, command, &args)?
        };
        return (defs.len() == labels.len()
            && defs
                .first()
                .is_some_and(|&def| GrowthAnchor::from_def(Id(c.len()), def).is_some()))
        .then(|| script::add_named_outputs(c, labels, defs));
    }
    if let Some((poly, what)) = polygon::polygon_output_source(c, command, &args) {
        return (what.count(c, poly) == labels.len()).then(|| {
            let defs = (0..labels.len() as u32)
                .map(|k| what.slot(poly, k))
                .collect();
            script::add_named_outputs(c, labels, defs)
        });
    }
    let start = c.checkpoint();
    let source = PointDef::inequality_source(c, command, &args)
        .or_else(|| PointDef::inline_inequality_source(c, command, &args))?;
    let count = inequality::preview_vertices(c, source).len().max(1);
    let result = (count == labels.len()).then(|| {
        let defs = PointDef::inequality_slots(c, source, count);
        script::add_named_outputs(c, labels, defs)
    });
    if !matches!(result, Some(Ok(_))) {
        c.discard_since(start);
    }
    result
}

#[cfg(test)]
mod tests {
    use crate::{script, Value};

    #[test]
    fn script_slider_assignments_reveal_interval_roots() {
        let src = "b = Slider(1, 13)\nb = 4\nf(x) = sin(x)\nh(x) = 0\nR = Intersect(f, h, 1, b)";
        for tail in ["\nb = 10", "\nb = 7\nA = $boundarySlot(R, 2)\nb = 10"] {
            let c = script::load(&format!("{src}{tail}")).unwrap();
            for (label, x) in [("A", 2.0), ("B", 3.0)] {
                let id = c
                    .id(label)
                    .unwrap_or_else(|| panic!("no {label} after {tail:?}"));
                let Value::Point { x: px, .. } = c.value(id) else {
                    panic!("{label} is undefined");
                };
                assert!(
                    (px - x * std::f64::consts::PI).abs() < 1e-6,
                    "{label}: {px}"
                );
            }
        }
    }
}
