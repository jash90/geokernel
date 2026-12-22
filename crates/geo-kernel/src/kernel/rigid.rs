//! Output removal when a rigid polygon replaces an existing vertex.

use super::{Construction, Def, Id, ProtocolEntry, Value, MAX_REDEFINITION_EDGES};
use crate::kernel::control::ControlScript;
use std::collections::{BTreeMap, BTreeSet};

const REMOVED: &str = "\0rigid-removed";

pub(super) fn removed_label(label: &str) -> bool {
    label == REMOVED
}

pub(super) struct Removal {
    owner: Id,
    objects: Vec<RemovedObject>,
    elements: Vec<RemovedElement>,
}

struct RemovedObject {
    id: Id,
    label: String,
    value: Value,
    element: ProtocolEntry,
    cell: Option<crate::spreadsheet::Address>,
    scripts: Option<Vec<ControlScript>>,
}

struct RemovedElement {
    index: usize,
    owner: Id,
    previous: Option<u32>,
    replacements: Vec<(Id, ProtocolEntry)>,
}

pub(super) struct RemovalPlan {
    owner: Id,
    objects: BTreeSet<Id>,
    elements: Vec<RemovedElement>,
}

impl Construction {
    /// Whether an archive must write the replacement definitions themselves.
    pub fn rigid_vertices_need_definitions(&self) -> bool {
        !self.rigid_removals.is_empty()
            || self.rigid_replacements.iter().any(|replacement| {
                matches!(
                    self.def(replacement.point),
                    Def::Polygon(crate::algo::polygon::PolygonDef::RigidFrameVertex {
                        offset: None,
                        ..
                    })
                )
            })
    }

    pub(super) fn plan_rigid_removal(
        &self,
        owner: Id,
        defs: &[(Id, Def)],
    ) -> Result<RemovalPlan, &'static str> {
        let points: BTreeSet<_> = defs.iter().map(|&(id, _)| id).collect();
        let mut plan = RemovalPlan {
            owner,
            objects: BTreeSet::new(),
            elements: Vec::new(),
        };
        let mut groups = BTreeMap::<Id, Vec<Id>>::new();
        for (index, entry) in self.element_of[..owner.0].iter().enumerate() {
            if let ProtocolEntry::Output(group) = *entry {
                groups
                    .entry(Id(group as usize))
                    .or_default()
                    .push(Id(index));
            }
        }

        let mut pending: Vec<_> = points.iter().copied().collect();
        let mut affected = BTreeSet::new();
        let mut remaining = MAX_REDEFINITION_EDGES;
        let mut locus_inputs = None;
        // `prepareReplace` removes the sibling outputs. `GeoElement.doRemove`
        // removes the algorithms that read a deleted output, including theirs.
        while let Some(id) = pending.pop() {
            let group = self.output_owner(id).unwrap_or(id);
            if !affected.insert(group) {
                continue;
            }
            for output in
                std::iter::once(group).chain(groups.get(&group).into_iter().flatten().copied())
            {
                if points.contains(&output) {
                    continue;
                }
                if !plan.objects.insert(output) {
                    continue;
                }
                if locus_inputs.is_none() {
                    locus_inputs = Some(self.locus_order_inputs()?);
                }
                let loci = locus_inputs
                    .as_ref()
                    .and_then(|inputs| inputs.get(&output))
                    .map_or(&[][..], Vec::as_slice);
                remaining = remaining
                    .checked_sub(self.children[output.0].len().saturating_add(loci.len()))
                    .ok_or("rigid output removal exceeds the dependency budget")?;
                pending.extend(
                    self.children[output.0]
                        .iter()
                        .chain(loci.iter().copied())
                        .filter(|child| !points.contains(child)),
                );
            }
        }
        if plan.objects.is_empty() {
            return Ok(plan);
        }
        if plan.objects.contains(&owner)
            || defs.iter().any(|&(_, def)| {
                def.parents()
                    .as_slice()
                    .iter()
                    .any(|id| plan.objects.contains(id))
            })
        {
            return Err("a rigid polygon would remove one of its vertices");
        }

        for group in affected {
            let siblings = groups.get(&group);
            let group_removed = plan.objects.contains(&group)
                || siblings.is_some_and(|ids| ids.iter().any(|id| plan.objects.contains(id)));
            if !group_removed {
                continue;
            }
            let ProtocolEntry::Element(index) = self.element_of[group.0] else {
                continue;
            };
            let index = index as usize;
            let replacements = std::iter::once(group)
                .chain(siblings.into_iter().flatten().copied())
                .filter(|id| points.contains(id))
                .map(|id| (id, self.element_of[id.0]))
                .collect();
            plan.elements.push(RemovedElement {
                index,
                owner: group,
                previous: index.checked_sub(1).map(|pos| self.elements[pos]),
                replacements,
            });
        }
        plan.elements.sort_unstable_by_key(|element| element.index);
        Ok(plan)
    }

    pub(super) fn remove_rigid_siblings(&mut self, plan: RemovalPlan) {
        if plan.objects.is_empty() {
            return;
        }
        let mut objects = Vec::with_capacity(plan.objects.len());
        for id in plan.objects {
            for parent in self.reads(id) {
                if let Some(children) = self.children.get_mut(parent.0) {
                    children.remove(id);
                }
            }
            let label = std::mem::replace(&mut self.labels[id.0], REMOVED.to_owned());
            self.by_label.remove(&label);
            let scripts = self.object_scripts.remove(&label);
            let cell = crate::spreadsheet::Address::parse(&label)
                .filter(|address| self.spreadsheet_slots.get(address) == Some(&id));
            if let Some(address) = cell {
                self.spreadsheet_slots.remove(&address);
            }
            let previous = self.stored_value(id);
            self.values[id.0] = self.store_point_coordinates(id.0, Value::Undefined);
            let element = std::mem::replace(&mut self.element_of[id.0], ProtocolEntry::Hidden);
            objects.push(RemovedObject {
                id,
                label,
                value: previous,
                element,
                cell,
                scripts,
            });
        }
        if let Some(first) = plan.elements.first() {
            let elements = std::mem::take(&mut self.elements);
            self.elements.reserve(elements.len());
            let mut changes = plan.elements.iter().peekable();
            let old_step = self.step;
            for (index, id) in elements.into_iter().enumerate() {
                if changes.peek().is_some_and(|change| change.index == index) {
                    let change = changes.next().expect("next removed element");
                    self.elements
                        .extend(change.replacements.iter().map(|(id, _)| id.0 as u32));
                    if index < old_step {
                        self.step = self.step - 1 + change.replacements.len();
                    }
                } else {
                    self.elements.push(id);
                }
            }
            self.reindex_elements_from(first.index);
        }
        self.label_hints
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.rigid_removals.push(Removal {
            owner: plan.owner,
            objects,
            elements: plan.elements,
        });
        self.update_protocol();
    }

    pub(super) fn restore_rigid_removals(&mut self, len: usize) {
        while self
            .rigid_removals
            .last()
            .is_some_and(|removal| removal.owner.0 >= len)
        {
            let removal = self.rigid_removals.pop().expect("rigid removal");
            for object in removal.objects {
                let id = object.id;
                self.by_label.insert(object.label.clone(), id);
                self.object_scripts.remove(&object.label);
                if let Some(scripts) = object.scripts {
                    self.object_scripts.insert(object.label.clone(), scripts);
                }
                if let Some(address) = object.cell {
                    self.spreadsheet_slots.insert(address, id);
                }
                self.labels[id.0] = object.label;
                self.element_of[id.0] = object.element;
                self.values[id.0] = self.store_point_coordinates(id.0, object.value);
                for parent in self.reads(id) {
                    if let Some(children) = self.children.get_mut(parent.0) {
                        children.insert(id);
                    }
                }
            }
            self.restore_rigid_protocol(removal.elements);
        }
    }

    fn restore_rigid_protocol(&mut self, removed: Vec<RemovedElement>) {
        if removed.is_empty() {
            return;
        }
        let mut after = BTreeMap::new();
        let mut replacements = BTreeSet::new();
        for element in removed {
            after.insert(element.previous, element.owner.0 as u32);
            for (id, entry) in element.replacements {
                self.element_of[id.0] = entry;
                replacements.insert(id.0 as u32);
            }
        }

        // A later addition can go before a deleted element when the
        // protocol is paused. Restore it after its original predecessor.
        let elements = std::mem::take(&mut self.elements);
        self.elements.reserve(elements.len() + after.len());
        let first = after.remove(&None);
        for mut next in std::iter::once(first).chain(
            elements
                .into_iter()
                .filter(|id| !replacements.contains(id))
                .map(Some),
        ) {
            while let Some(id) = next {
                self.elements.push(id);
                next = after.remove(&Some(id));
            }
        }
        debug_assert!(after.is_empty());
        self.reindex_elements_from(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::exec;

    #[test]
    fn rolling_back_rigid_vertices_restores_the_original_algorithm_outputs() {
        let mut c = Construction::new();
        for line in [
            "A = (0, 0)",
            "B = (0, 3)",
            "g = Line(A, (1, 0))",
            "c = Circle(A, 2)",
            "I = Intersect(g, c)",
            "D = I_{1} + (0, 1)",
            "U = (9, 9)",
        ] {
            exec(&mut c, line).unwrap();
        }
        let owner = c.id("I_{1}").unwrap();
        let pivot = c.id("I_{2}").unwrap();
        let reader = c.id("D").unwrap();
        c.go_to_step(c.protocol_index(owner).unwrap() as i32);
        let order: Vec<_> = c.protocol_elements().collect();
        let at = c.checkpoint();
        let step = c.step();
        exec(&mut c, "p = RigidPolygon(A, I_{2}, B)").unwrap();
        assert!(!c.exists(owner));
        assert!(!c.exists(reader));
        assert!(c.protocol_index(pivot).is_some());
        assert_eq!(c.output_owner(pivot), None);
        exec(&mut c, "I_{1} = 7").unwrap();
        c.rollback(at).unwrap();
        assert_eq!(c.id("I_{1}"), Some(owner));
        assert_eq!(c.output_owner(pivot), Some(owner));
        assert_eq!(c.id("D"), Some(reader));
        assert_eq!(c.step(), step);
        assert_eq!(c.protocol_elements().collect::<Vec<_>>(), order);
        assert!(c.children(owner).any(|id| id == reader));
        assert!(c.point(reader).is_some());
    }
}
