//! Label allocation for growing intersections, tangents and inequality vertices.

use super::boundary::{self, BoundaryDef};
use crate::algo::analysis::{AnalysisDef, RootInput};
use crate::algo::polygon::{self, Count, Outputs as PolygonOutputs, PolygonDef};
use crate::algo::{implicit::tangent::Tangent, lines::LineDef, point::PointDef};
use crate::expr::inequality;
use crate::kernel::{Construction, Def, Id};
use crate::script;
use std::collections::{BTreeSet, HashMap};

const SLOT_COMMAND: &str = "$boundarySlot";

#[derive(Debug)]
struct Outputs {
    first: Id,
    prefix: String,
    /// The object of each slot, where known.
    ids: Vec<Option<Id>>,
    dependencies: BTreeSet<Id>,
    /// The slots that the last read of a file or of an undo step made, which
    /// stand together (see [`BoundaryOutputs::in_slot_order`]).
    read: usize,
    /// The names the slots take when their roots return, also from another
    /// object (`GeoElement.setLabel`): `labels` of `AlgoGeoPointsFunction`.
    /// They are the name of a typed command, for its first slot, or the names
    /// that the last read found. Any other slot takes the next default label.
    claimed: Vec<Claim>,
    /// A line put the command in the place of another one that nothing read.
    /// `AlgebraProcessor` made it while labels were suppressed, so that
    /// `updateLabels` never runs again: a new point has no label before the
    /// next read. See [`BoundaryOutputs::replace_slots`].
    silent: bool,
}

#[derive(Clone, Debug)]
struct Claim {
    slot: usize,
    /// Empty for the next default label.
    label: String,
    /// For the next update of the command alone.
    once: bool,
}

/// What the end of a read writes into the journal (see
/// [`BoundaryOutputs::end_read`]).
pub enum SlotChange {
    /// The line that gave a point its label.
    Line(Id, String),
    /// The label that a point without a root lost.
    Freed(String),
}

/// The points of a command that removes those without a root, for a replay of
/// the journal (see [`BoundaryOutputs::slot_states`]).
#[derive(Clone, Debug)]
pub struct SlotState {
    /// A label of the command.
    pub label: String,
    read: usize,
    /// The slots whose points have no label.
    freed: Vec<usize>,
    claimed: Vec<Claim>,
    silent: bool,
}

impl Outputs {
    /// The object the registry has for `slot`, if the construction still has
    /// it with the definition of that slot. Reads only; a stale entry is no
    /// object of the slot.
    fn placed(&self, c: &Construction, anchor: &GrowthAnchor, slot: usize) -> Option<Id> {
        let id = (*self.ids.get(slot)?)?;
        (id.index() < c.len() && anchor.slot(slot) == Some(c.def(id))).then_some(id)
    }

    /// The object of `slot`, found again if a rebuilt registry lost it.
    fn slot_id(&mut self, c: &Construction, anchor: &GrowthAnchor, slot: usize) -> Option<Id> {
        if let Some(Some(id)) = self.ids.get(slot) {
            return Some(*id);
        }
        let def = anchor.slot(slot)?;
        let id = c
            .ids_from(self.first.index() + 1)
            .find(|&id| c.def(id) == def && c.output_owner(id) == Some(self.first))?;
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
    /// Some group has slots that a read made ([`Outputs::read`]).
    read: bool,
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
            read: false,
        }
    }

    /// Makes the vacant slot `slot` (from zero) of the root command whose
    /// first point is `owner` take `label` when its root returns, until the
    /// next read. Returns whether the registry has such a slot.
    pub fn claim_label(&mut self, c: &Construction, owner: &str, slot: usize, label: &str) -> bool {
        let Some(first) = growth_owner(c, owner) else {
            return false;
        };
        let Some(anchor @ GrowthAnchor::Analysis(_)) = GrowthAnchor::of(c, first) else {
            return false;
        };
        if slot == 0
            || label.is_empty()
            || label.starts_with('\0')
            || !anchor.removes_outputs()
            || anchor.slot(slot).is_none()
        {
            return false;
        }
        let Some(group) = self.groups.iter_mut().find(|group| group.first == first) else {
            return false;
        };
        let point = group.placed(c, &anchor, slot);
        if !point.is_some_and(|id| c.is_freed_output(id)) {
            return false;
        }
        group.claimed.retain(|claim| claim.slot != slot);
        group.claimed.push(Claim {
            slot,
            label: label.to_owned(),
            once: false,
        });
        true
    }

    /// The command with the output `label` took the place of another one
    /// that nothing read, whose labels `later` its slots without a root take
    /// when their roots are there at the next update. Later ones and new
    /// points stay without a label until the next read.
    ///
    /// Reference 112919f: `Construction.replace` labels the points once
    /// (`AlgoGeoPointsFunction.resetLabels`), a point without a root when an
    /// update defines it, but `initPoints` removes it first when its root is
    /// not among those of that update.
    pub fn replace_slots(&mut self, c: &Construction, label: &str, later: Vec<(usize, String)>) {
        let Some(id) = c.id(label) else { return };
        let first = c.output_owner(id).unwrap_or(id);
        if let Some(group) = self.groups.iter_mut().find(|group| group.first == first) {
            group.silent = true;
            let once = |(slot, label)| Claim {
                slot,
                label,
                once: true,
            };
            group.claimed = later.into_iter().map(once).collect();
        }
    }

    /// What a replay of the journal that stands for no read has to keep of the
    /// commands that remove their points.
    pub fn slot_states(&self, c: &Construction) -> Vec<SlotState> {
        let groups = self.groups.iter().filter(|g| is_slot_owner(c, g.first));
        groups
            .filter_map(|group| {
                let points = || group.ids.iter().enumerate();
                let label = points().find_map(|(_, id)| {
                    let label = c.label((*id)?);
                    (!label.starts_with('\0')).then(|| label.to_owned())
                })?;
                let freed = |id: &Option<Id>| id.is_some_and(|id| c.is_freed_output(id));
                Some(SlotState {
                    label,
                    read: group.read,
                    claimed: group.claimed.clone(),
                    silent: group.silent,
                    freed: points()
                        .filter(|(_, id)| freed(id))
                        .map(|(at, _)| at)
                        .collect(),
                })
            })
            .collect()
    }

    /// Gives the commands of `c` the states of the construction before the
    /// replay: a replay after a deletion gives every point its label. `freed`
    /// gets the labels that points lost again, for the journal
    /// (`Property::FreedListPoint`): a later line can take them.
    pub fn keep_slot_states(
        &mut self,
        c: &mut Construction,
        states: &[SlotState],
        mut freed: impl FnMut(&str),
    ) -> bool {
        let mut released = false;
        for state in states {
            let Some(id) = c.id(&state.label) else {
                continue;
            };
            let first = c.output_owner(id).unwrap_or(id);
            let Some(group) = self.groups.iter_mut().find(|group| group.first == first) else {
                continue;
            };
            group.read = state.read;
            self.read |= state.read > 0;
            group.claimed.clone_from(&state.claimed);
            group.silent = state.silent;
            for &slot in &state.freed {
                let Some(&Some(id)) = group.ids.get(slot) else {
                    continue;
                };
                if !c.value(id).is_defined() && !c.is_freed_output(id) {
                    let label = c.label(id).to_owned();
                    let free = match slot {
                        0 => c.free_owner_label(id),
                        _ => c.free_output_label(id),
                    };
                    if free {
                        freed(&label);
                        released = true;
                    }
                }
            }
        }
        released
    }

    /// `AlgoGeoPointsFunction.remove` of the reference: a point without a
    /// root leaves the command, which keeps the others. Returns whether the
    /// point `id`, which nothing reads any more, was such a one.
    pub fn free_lost_point(&mut self, c: &mut Construction, id: Id) -> bool {
        self.keeps_others(c, id) && c.free_output_label(id)
    }

    /// Whether `id` is a later point without a root of a command that has
    /// another point with a label.
    pub fn keeps_others(&self, c: &Construction, id: Id) -> bool {
        let owner = c.output_owner(id).unwrap_or(id);
        let labelled = |&other: &Id| other != id && !c.label(other).starts_with('\0');
        owner != id
            && is_slot_owner(c, owner)
            && !c.value(id).is_defined()
            && self
                .groups
                .iter()
                .any(|group| group.first == owner && group.ids.iter().flatten().any(labelled))
    }

    /// `ids` (the objects in the order they were made) with the points of a
    /// root command together, in the order of its slots, where the last read
    /// made them.
    ///
    /// Reference 112919f: `Construction.getGeoSetConstructionOrder` has the
    /// objects by `ConstructionElement.ceID`, the order they were made in. A
    /// command of a file or an undo step makes a point for each of its labels
    /// at once. A point that a later change adds is the last object until the
    /// next read. Here it stays behind the objects made before it, as the
    /// journal makes it there.
    pub fn in_slot_order<'a>(
        &'a self,
        c: &'a Construction,
        ids: impl Iterator<Item = Id> + 'a,
    ) -> impl Iterator<Item = Id> + 'a {
        let read = if self.read { &self.groups[..] } else { &[] };
        let groups: Vec<Vec<Id>> = read
            .iter()
            .filter(|group| group.first.index() < c.len())
            .filter_map(|group| {
                let anchor = GrowthAnchor::of(c, group.first)?;
                let slots = 0..group.ids.len().min(group.read);
                Some(
                    slots
                        .filter_map(|at| group.placed(c, &anchor, at))
                        .collect(),
                )
            })
            .collect();
        let mut members = HashMap::new();
        for (at, group) in groups.iter().enumerate() {
            members.extend(group.iter().map(|&id| (id, at)));
        }
        let mut listed = vec![false; groups.len()];
        ids.flat_map(move |id| {
            let (one, group) = match members.get(&id) {
                None => (Some(id), Vec::new()),
                Some(&at) if std::mem::replace(&mut listed[at], true) => (None, Vec::new()),
                Some(&at) => (None, groups[at].clone()),
            };
            one.into_iter().chain(group)
        })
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
        // A file can leave the first slot empty: its hidden point is the owner
        // of the points that have a label.
        let first = c
            .output_owner(first)
            .filter(|&owner| is_slot_owner(c, owner))
            .unwrap_or(first);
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
            let named = !lhs.starts_with('{') && is_slot_owner(c, first);
            if count > 0 && anchor.is_some() {
                // Inline arguments are added before the first output.
                let slots = if is_slot_owner(c, first) {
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
                        Def::Analysis(def) => def.removable_slot().unwrap_or(ids.len()),
                        _ => ids.len(),
                    };
                    ids.resize(ids.len().max(slot + 1), None);
                    ids[slot] = Some(id);
                }
                self.groups.push(Outputs {
                    first,
                    prefix: prefix.to_owned(),
                    ids,
                    dependencies: dependencies(c, first),
                    read: 0,
                    claimed: named
                        .then(|| Claim {
                            slot: 0,
                            label: lhs.to_owned(),
                            once: false,
                        })
                        .into_iter()
                        .collect(),
                    silent: false,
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

    /// The end of a read: a file was opened, or an undo or a redo read the
    /// XML of its step. The reference updates the construction then. A point
    /// without a root that the file names and nothing reads loses its label
    /// (`AlgoRoots.initPoints`), and the first point takes the next default
    /// one when no other point keeps its label. A root without a label gets
    /// one. `record` gets the lines for the new labels and the labels that
    /// points lost, in the order of the journal. A command that finds
    /// its roots in the view waits for the frame. With `file` some labels are
    /// not those of the lines (`Construction::is_labelled_saved_slot`).
    /// Returns whether a label
    /// changed, and the first points of the commands without a labelled one,
    /// which the read did not make.
    pub fn end_read(
        &mut self,
        c: &mut Construction,
        file: bool,
        mut record: impl FnMut(SlotChange),
    ) -> (bool, Vec<Id>) {
        self.deferred = false;
        let mut gone = Vec::new();
        let in_view = |c: &Construction, first: Id| matches!(c.def(first), Def::Analysis(def) if def.searches_view());
        let mut changed = false;
        for group in &mut self.groups {
            group.claimed.clear();
            group.silent = false;
            if group.first.index() >= c.len() || !is_slot_owner(c, group.first) {
                continue;
            }
            for (slot, id) in group.ids.iter().enumerate() {
                let named =
                    |&id: &Id| !c.is_freed_output(id) && !(file && c.is_labelled_saved_slot(id));
                if let Some(id) = id.filter(named) {
                    group.claimed.push(Claim {
                        slot,
                        label: c.label(id).to_owned(),
                        once: false,
                    });
                }
            }
            let first = group.first;
            if !c.is_freed_output(first) {
                continue;
            }
            let labelled: Vec<Id> = group.ids[1..]
                .iter()
                .flatten()
                .copied()
                .filter(|&id| !c.is_freed_output(id))
                .collect();
            let lost = |&id: &Id| !c.value(id).is_defined() && !c.has_dependents(id);
            if labelled.is_empty() {
                // The reader makes no command that names no output.
                gone.push(first);
                continue;
            }
            if !labelled.iter().all(lost) {
                continue;
            }
            let label = crate::algo::polygon::default_point_label(c);
            let owner = c.label(labelled[0]).to_owned();
            if c.relabel_output(first, &label).is_ok() {
                c.mark_labelled_saved_slot(first);
                let line = format!("{label} = {SLOT_COMMAND}({owner}, 1)");
                record(SlotChange::Line(first, line));
                changed = true;
            }
        }
        // The names of saved slots are not those of the journal.
        let labelled: Vec<(Id, String)> = self
            .groups
            .iter()
            .filter(|group| group.first.index() < c.len() && is_slot_owner(c, group.first))
            .flat_map(|group| group.ids.iter().flatten())
            .filter(|&&id| !c.is_freed_output(id) && !(file && c.is_labelled_saved_slot(id)))
            .map(|&id| (id, c.label(id).to_owned()))
            .collect();
        changed |= self.update(
            c,
            |c, group| is_slot_owner(c, group.first) && in_view(c, group.first),
            None::<fn(&Construction, Id, &str)>,
        );
        self.groups.retain(|group| !gone.contains(&group.first));
        let mut grown = Vec::new();
        changed |= self.update(
            c,
            |c, group| is_slot_owner(c, group.first) && !in_view(c, group.first),
            Some(|_: &Construction, id: Id, line: &str| grown.push((id, line.to_owned()))),
        );
        // A new label can be one that a point lost.
        for (id, label) in labelled {
            if c.is_freed_output(id) {
                record(SlotChange::Freed(label));
            }
        }
        changed |= !grown.is_empty();
        for (id, line) in grown {
            c.mark_labelled_saved_slot(id);
            record(SlotChange::Line(id, line));
        }
        for group in &mut self.groups {
            let removes = group.first.index() < c.len() && is_slot_owner(c, group.first);
            group.read = if removes { group.ids.len() } else { 0 };
            self.read |= removes;
        }
        (changed, gone)
    }

    /// Finds the points without a label that have a line of their own.
    pub fn place_hidden(&mut self, c: &Construction) {
        for group in &mut self.groups {
            if group.first.index() >= c.len() || !is_slot_owner(c, group.first) {
                continue;
            }
            for id in c.ids_from(group.first.index() + 1) {
                if c.output_owner(id) != Some(group.first) || !c.is_freed_output(id) {
                    continue;
                }
                let Some(slot) = output_slot(c, id) else {
                    continue;
                };
                if group.ids.len() <= slot {
                    group.ids.resize(slot + 1, None);
                }
                group.ids[slot].get_or_insert(id);
            }
        }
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
                let claim = group.claimed.iter().find(|claim| claim.slot == slot);
                let claim = claim.map(|claim| claim.label.clone());
                if claim.is_none() && group.silent {
                    if existing.is_none() {
                        let hidden = anchor
                            .slot(slot)
                            .and_then(|def| c.add_empty_interval_slot(def, Some(group.first)).ok());
                        let Some(id) = hidden else { break };
                        group.ids.push(Some(id));
                        record(c, id, &format!("{SLOT_COMMAND}({owner}, {})", slot + 1));
                    }
                    continue;
                }
                let label = if let Some(label) = claim.filter(|label| !label.is_empty()) {
                    label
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
                        if frees {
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
            group.claimed.retain(|claim| !claim.once);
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
            // The same command can stand twice in the construction.
            c.ids_from(owner.index())
                .find(|&id| c.def(id) == def && c.output_owner(id).unwrap_or(id) == owner)
        })
}

/// For a recorded slot line `name = $boundarySlot(owner, n)` of a command
/// whose outputs free their labels, the point of that slot when it has the
/// label `name` already: the line then gives it nothing new.
///
/// A file can name a root that is lost when it is opened (`a1="B"`), and
/// the open document frees that label, so that the journal writes a slot
/// line when the root returns. A replay of the file's line gives the point
/// its label back and frees it only with the next set of an input, so the
/// slot line meets its own point under its own label. The reference undoes
/// by reading the XML of the step, where the command lists the label once
/// (`AlgoElement.getCmdOutputXML`: `a0="A" a1="B" a2="C"`) and
/// `AlgoRoots.initPoints` keeps the one point of the slot. Any other object
/// with that label is still a collision for the caller to refuse.
pub(crate) fn labelled_slot(c: &Construction, name: &str, rhs: &str) -> Option<Id> {
    if name.starts_with('\0') {
        return None;
    }
    let (def, owner) = parse_slot(c, rhs)?.ok()?;
    let id = existing_slot(c, owner, def)?;
    (c.id(name) == Some(id) && !c.is_freed_output(id)).then_some(id)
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

/// The slot of the point `id` of a command that removes the points without a
/// root.
fn output_slot(c: &Construction, id: Id) -> Option<usize> {
    match c.def(id) {
        Def::IntersectBoundary(def) => def.interval_index(),
        Def::Analysis(def) => def.removable_slot(),
        _ => None,
    }
}

/// The points of the command of `id` by their slots, when it removes the
/// points without a root (`AlgoGeoPointsFunction`).
pub fn slot_outputs(c: &Construction, id: Id) -> Option<Vec<Option<Id>>> {
    let first = c.output_owner(id).unwrap_or(id);
    if !is_slot_owner(c, first) {
        return None;
    }
    let mut slots = Vec::new();
    for id in c.ids_from(first.index()) {
        if id != first && c.output_owner(id) != Some(first) {
            continue;
        }
        let slot = output_slot(c, id)?;
        slots.resize(slots.len().max(slot + 1), None);
        slots[slot] = Some(id);
    }
    Some(slots)
}

/// Whether `rhs` is a command that removes its points without a root.
pub fn is_root_command(rhs: &str) -> bool {
    script::split_call(rhs).is_some_and(|(name, args)| {
        matches!(name, "Root" | "Roots" | "Extremum") || name == "Intersect" && args.len() == 4
    })
}

/// Runs the line `$boundarySlot(A, 4)` of a point without a label.
pub(crate) fn exec_hidden_slot(
    c: &mut Construction,
    line: &str,
) -> Option<Result<Option<Id>, String>> {
    let (def, owner) = match parse_slot(c, line)? {
        Ok(slot) => slot,
        Err(error) => return Some(Err(error)),
    };
    if existing_slot(c, owner, def).is_none() {
        if let Err(error) = c.add_empty_interval_slot(def, Some(owner)) {
            return Some(Err(error.to_string()));
        }
    }
    Some(Ok(None))
}

/// Whether `id` is the point of the first slot of a command that removes the
/// points without a root (`AlgoRoots.initPoints`).
fn is_slot_owner(c: &Construction, id: Id) -> bool {
    match c.def(id) {
        Def::IntersectBoundary(def) => def.interval_index() == Some(0),
        Def::Analysis(AnalysisDef::Root { input, slot: 0 }) => {
            input.removes_outputs() && input.grows()
        }
        _ => false,
    }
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
    let interval_owner = c
        .id(anchor)
        .and_then(|id| c.output_owner(id))
        .filter(|&id| is_slot_owner(c, id));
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
    /// hidden owner, without its label. A point without a root of a command
    /// that removes its points goes that way too, where a replay does not see
    /// why it went.
    pub fn free_list_point(&mut self, id: Id) -> Result<(), crate::kernel::Error> {
        let freed = self.exists(id)
            && if matches!(
                self.def(id),
                Def::Point(PointDef::Coordinates { slot: 0, .. })
            ) || is_slot_owner(self, id)
            {
                self.free_owner_label(id)
            } else {
                self.output_owner(id)
                    .is_some_and(|owner| is_slot_owner(self, owner))
                    && !self.value(id).is_defined()
                    && self.free_output_label(id)
            };
        freed
            .then_some(())
            .ok_or(crate::kernel::Error::UnknownObject)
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

/// Whether a slot line gives a point of a command that removes its points a
/// label again, also that of another object (`GeoElement.setLabel`).
pub(crate) fn reclaims_slot(c: &Construction, rhs: &str) -> bool {
    parse_slot(c, rhs)
        .and_then(Result::ok)
        .filter(|&(_, owner)| is_slot_owner(c, owner))
        .and_then(|(def, owner)| existing_slot(c, owner, def))
        .is_some_and(|id| c.is_freed_output(id))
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

    /// A replayed slot line of a root command names the point that has the
    /// label already (see `labelled_slot`); a label of another point of the
    /// command is refused as before.
    #[test]
    fn a_slot_line_keeps_the_label_its_own_point_has() {
        let src = "b = 10\nf(x) = sin(x)\n{A, B, C} = Roots(f, 1, b)";
        let mut c = script::load(src).unwrap();
        let point = c.id("B").unwrap();
        let before = c.value(point);
        let count = c.len();
        let kept = script::exec(&mut c, "B = $boundarySlot(A, 2)");
        assert_eq!(kept, Ok(Some(point)));
        assert_eq!(c.id("B"), Some(point));
        assert_eq!(c.len(), count);
        let (Value::Point { x: old, .. }, Value::Point { x, .. }) = (before, c.value(point)) else {
            panic!("B is undefined");
        };
        assert!((x - old).abs() < 1e-9, "{x}");
        let refused = script::exec(&mut c, "B = $boundarySlot(A, 3)").unwrap_err();
        assert!(refused.contains("cannot be replaced in place"), "{refused}");
    }

    /// The root that returns to a claimed slot takes the name, also when
    /// another object has it.
    #[test]
    fn a_claimed_label_is_taken_by_the_returning_root() {
        let line = "{R, A, B} = Roots(f, 1, b)";
        for taken in [false, true] {
            let mut c = script::load(&format!("b = 10\nf(x) = sin(x)\n{line}")).unwrap();
            let (b, first) = (c.id("b").unwrap(), c.id("R").unwrap());
            let mut groups = super::BoundaryOutputs::default();
            groups.record(&c, line, first, 3);
            assert!(!groups.claim_label(&c, "R", 2, "Z"));
            assert!(c.set_number(b, 4.).is_ok());
            assert!(groups.grow(&mut c, b, |_, _, line| panic!("{line}")));
            assert!(!groups.claim_label(&c, "R", 0, "Z"));
            assert!(!groups.claim_label(&c, "f", 2, "Z"));
            assert!(groups.claim_label(&c, "R", 2, "Z"));
            let holder = taken.then(|| script::exec(&mut c, "Z = (1, 1)").unwrap().unwrap());
            assert!(c.set_number(b, 10.).is_ok());
            let mut lines = Vec::new();
            groups.grow(&mut c, b, |_, _, line| lines.push(line.to_owned()));
            assert_eq!(
                lines,
                ["A = $boundarySlot(R, 2)", "Z = $boundarySlot(R, 3)"]
            );
            if let Some(holder) = holder {
                assert_eq!(c.label(holder), "Z_{1}");
            }
            let Value::Point { x, .. } = c.value(c.id("Z").unwrap()) else {
                panic!("Z is undefined");
            };
            // The third root as Desktop 112919f has it, 4.6e-8 beside 3 pi.
            assert!((x - 9.424778007025832).abs() < 1e-9, "{x}");
        }
    }

    /// Reference 112919f, `AlgoRoots.initPoints`: a later point stays for any
    /// entry of `getAlgoUpdateSet`, so the empty slot before a point that an
    /// object reads (`n = x(C)`) is the slot of its own root.
    #[test]
    fn an_empty_slot_before_a_point_that_an_object_reads_gets_its_own_root() {
        let line = "{A, , C} = Roots(f, 1, b)";
        let mut c = crate::kernel::Construction::new();
        // The lines of a file: they have a point for each slot.
        c.set_file_labels(true);
        for source in ["b = 4", "f(x) = sin(x)", line, "n = x(C)"] {
            script::exec(&mut c, source).unwrap();
        }
        c.end_file_slots();
        let (b, first, third) = (c.id("b").unwrap(), c.id("A").unwrap(), c.id("C").unwrap());
        assert!(c.has_dependents(third));
        assert!(!c.read_only_by_sliders(third));
        let x = |c: &crate::kernel::Construction, label: &str| match c
            .id(label)
            .map(|id| c.value(id))
        {
            Some(Value::Point { x, .. }) => x,
            _ => f64::NAN,
        };
        let roots = |c: &crate::kernel::Construction| {
            c.ids()
                .filter(|&id| {
                    matches!(c.def(id), crate::kernel::Def::Analysis(def)
                        if def.removable_slot().is_some())
                })
                .count()
        };
        let mut groups = super::BoundaryOutputs::default();
        groups.record(&c, line, first, 2);
        assert_eq!(roots(&c), 3);

        assert!(c.set_number(b, 10.).is_ok());
        let mut lines = Vec::new();
        groups.grow(&mut c, b, |_, _, line| lines.push(line.to_owned()));
        assert_eq!(lines, ["B = $boundarySlot(A, 2)"]);
        assert_eq!(roots(&c), 3);
        // The roots as Desktop 112919f has them.
        for (label, root) in [
            ("A", 3.141592653612576),
            ("B", 6.28318530725133),
            ("C", 9.424778007025832),
        ] {
            let found = x(&c, label);
            assert!((found - root).abs() < 1e-9, "{label}: {found}");
        }
        assert_eq!(c.id("C"), Some(third));

        assert!(c.set_number(b, 13.).is_ok());
        let mut lines = Vec::new();
        groups.grow(&mut c, b, |_, _, line| lines.push(line.to_owned()));
        assert_eq!(lines, ["D = $boundarySlot(A, 4)"]);
        assert_eq!(roots(&c), 4);
        let fourth = x(&c, "D");
        assert!((fourth - 12.56637061428844).abs() < 1e-9, "D: {fourth}");

        // The unread points go again, and the read one keeps its label.
        assert!(c.set_number(b, 4.).is_ok());
        let mut lines = Vec::new();
        assert!(groups.grow(&mut c, b, |_, _, line| lines.push(line.to_owned())));
        assert!(lines.is_empty(), "{lines:?}");
        assert!(c.id("B").is_none() && c.id("D").is_none());
        assert_eq!(c.id("C"), Some(third));
        assert_eq!(roots(&c), 4);
    }

    /// Reference 112919f, measured with `n = x(B)` as the only reader:
    /// `SetValue(b,2)`, save and open give `a0="" a1="B" a2=""`, and the
    /// opened file is saved with `a2=""` again, also after `SetValue(b,4)`
    /// (`a0="A" a1="B" a2=""`). `AlgoRootsPolynomial.setLabels` makes a point
    /// for each label of the line and `AlgoElement.getCmdOutputXML` writes
    /// every output. The reader made no point for the last slot, so that the
    /// file lost `a2`; the third root got a new point instead.
    #[test]
    fn a_vacant_last_slot_behind_an_empty_first_slot_keeps_its_point() {
        let line = "{, B, } = Roots(f, 1, b)";
        let mut c = crate::kernel::Construction::new();
        // The lines of a file.
        c.set_file_labels(true);
        let mut made = None;
        for source in ["b = 2", "f(x) = sin(x)", line, "n = x(B)"] {
            let id = script::exec(&mut c, source).unwrap();
            if source == line {
                made = id;
            }
        }
        c.end_file_slots();
        let (b, second) = (c.id("b").unwrap(), c.id("B").unwrap());
        assert_eq!(made, Some(second));
        let slot = |c: &crate::kernel::Construction, id: crate::Id| match c.def(id) {
            crate::kernel::Def::Analysis(def) => def.removable_slot(),
            _ => None,
        };
        let points = |c: &crate::kernel::Construction| -> Vec<crate::Id> {
            c.ids().filter(|&id| slot(c, id).is_some()).collect()
        };
        let x = |c: &crate::kernel::Construction, label: &str| match c
            .id(label)
            .map(|id| c.value(id))
        {
            Some(Value::Point { x, .. }) => x,
            _ => f64::NAN,
        };
        // The hidden first point, `B` and the point of the last slot, which
        // has no label and is an output of the first one.
        let made = points(&c);
        assert_eq!(made.len(), 3);
        let slots: Vec<_> = made.iter().map(|&id| slot(&c, id)).collect();
        assert_eq!(slots, [Some(0), Some(1), Some(2)]);
        let (first, last) = (made[0], made[2]);
        assert_eq!(made[1], second);
        assert!(c.is_freed_output(first) && c.is_freed_output(last));
        assert!(!c.is_freed_output(second));
        assert_eq!(c.output_owner(last), Some(first));
        assert_eq!(c.value(last), Value::Undefined);

        let mut groups = super::BoundaryOutputs::default();
        groups.record(&c, line, second, 1);
        // The first root returns: the last slot stays vacant, with its point.
        assert!(c.set_number(b, 4.).is_ok());
        let mut lines = Vec::new();
        groups.grow(&mut c, b, |_, _, line| lines.push(line.to_owned()));
        assert_eq!(lines, ["A = $boundarySlot(B, 1)"]);
        assert_eq!(c.id("A"), Some(first));
        assert_eq!(c.id("B"), Some(second));
        assert!(c.is_freed_output(last));
        assert_eq!(points(&c), made);

        // The third root labels the point of the last slot: no second one.
        assert!(c.set_number(b, 10.).is_ok());
        let mut lines = Vec::new();
        groups.grow(&mut c, b, |_, _, line| lines.push(line.to_owned()));
        assert_eq!(lines, ["C = $boundarySlot(A, 3)"]);
        assert_eq!(c.id("C"), Some(last));
        assert_eq!(points(&c), made);
        // The roots as Desktop 112919f has them.
        for (label, root) in [
            ("A", 3.141592653612576),
            ("B", 6.28318530725133),
            ("C", 9.424778007025832),
        ] {
            let found = x(&c, label);
            assert!((found - root).abs() < 1e-9, "{label}: {found}");
        }

        assert!(c.set_number(b, 13.).is_ok());
        let mut lines = Vec::new();
        groups.grow(&mut c, b, |_, _, line| lines.push(line.to_owned()));
        assert_eq!(lines, ["D = $boundarySlot(A, 4)"]);
        assert_eq!(points(&c).len(), 4);
        let fourth = x(&c, "D");
        assert!((fourth - 12.56637061428844).abs() < 1e-9, "D: {fourth}");

        // No root is left: only the point that `n` reads keeps its label.
        assert!(c.set_number(b, 2.).is_ok());
        let mut lines = Vec::new();
        assert!(groups.grow(&mut c, b, |_, _, line| lines.push(line.to_owned())));
        assert!(lines.is_empty(), "{lines:?}");
        assert!(c.id("A").is_none() && c.id("C").is_none() && c.id("D").is_none());
        assert_eq!(c.id("B"), Some(second));
        assert!(c.is_freed_output(first) && c.is_freed_output(last));
        assert_eq!(points(&c).len(), 4);
    }

    /// `setLabels` makes a point for each label of a file line, also for the
    /// empty ones.
    #[test]
    fn each_slot_of_a_file_line_has_a_point() {
        for (line, reader) in [
            ("{, , C} = Roots(f, 1, b)", "n = x(C)"),
            ("{, B, C} = Roots(f, 1, b)", "Q = (x(B), x(C))"),
        ] {
            let mut c = crate::kernel::Construction::new();
            c.set_file_labels(true);
            for source in ["b = 2", "f(x) = sin(x)", line, reader] {
                script::exec(&mut c, source).unwrap();
            }
            c.end_file_slots();
            let points = c
                .ids()
                .filter(|&id| {
                    matches!(c.def(id), crate::kernel::Def::Analysis(def)
                        if def.removable_slot().is_some())
                })
                .count();
            assert_eq!(points, 3, "{line}");
        }
    }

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
