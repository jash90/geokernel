//! A new definition of an object by a command with several outputs.

use super::*;
use crate::labels::next_label;
use crate::scriptlog::clip::index_label;
use geo_kernel::algo::conic_parts::ConicPartDef;
use geo_kernel::script::{exec, retained_output_index, writes_again};
use geo_kernel::spreadsheet::Address;

/// The name of the new command while the document has the old one as well.
const PROBE: &str = "Probe_";

impl Log {
    /// `line`, a new definition of `target`, with a slot for every output of
    /// its command. The journal runs it in the place of the old line, where
    /// other outputs can be defined than in the document `now`, for which
    /// `Construction.replace` chooses the labels. `None` for a command with
    /// one output, and for a cell: its outputs go into the cells to the right
    /// of it.
    /// shortcut: that is decided at the place of the old line, which can leave
    /// one without a label; `now` decides once a cell can be taken there.
    pub(crate) fn new_definition(
        &self,
        now: &mut Construction,
        target: Id,
        line: &str,
    ) -> Option<String> {
        if Address::parse(now.label(target)).is_some() || now.id(PROBE).is_some() {
            return None;
        }
        let typed = Entry {
            labels: Vec::new(),
            line: line.to_owned(),
        };
        let at = now.checkpoint();
        let made = exec(now, &format!("{PROBE} = {}", typed.rhs()));
        let made = made.ok().flatten();
        let stated = made.and_then(|made| self.redefined_line(now, target, made, &typed));
        now.rollback(at).ok()?;
        stated
    }

    /// The line `typed` for the document `c`, in which `made` is the first
    /// output of its command and `target` still has the old definition.
    fn redefined_line(
        &self,
        c: &Construction,
        target: Id,
        made: Id,
        typed: &Entry,
    ) -> Option<String> {
        // Replacing a regular side releases the entire polygon. If a
        // numeric expression reads one of the vertices it just released,
        // GeoGebra retains its last value, including on subsequent edits.
        // An expression of the original endpoints keeps its dependencies.
        use geo_kernel::algo::polygon::PolygonDef;
        if let Def::Polygon(PolygonDef::RegularSide { poly, .. }) = c.def(target) {
            if matches!(c.def(made), Def::Expr(_))
                && c.reads(made).into_iter().any(|id| {
                    c.output_owner(id) == Some(poly)
                        && matches!(c.def(id), Def::Polygon(PolygonDef::RegularVertex { .. }))
                })
            {
                if let Value::Number(v) = c.value(made) {
                    return Some(format!(
                        "{} = {}",
                        c.label(target),
                        crate::describe::exact(v)
                    ));
                }
            }
        }
        retained_output_index(c.def(made))?;
        let slots = c.output_slots(made).filter(|slots| slots.len() > 1)?;
        let label = c.label(target);
        let (at, outputs) = self.define_entry(label)?;
        let Op::Define(old) = self.ops.items()[at] else {
            return None;
        };
        // The old command stays: at most its inputs are set.
        let written = format!("{label} = {}", old.rhs());
        let same =
            |_: &Vec<Id>| writes_again(c, &written, &typed.line) || c.sets_inputs(target, made);
        if let Some(kept) = c.output_slots(target).filter(same) {
            let head = old.line.split_once('=')?.0;
            let line = format!("{head}= {}", typed.rhs());
            let entry = Entry {
                labels: Vec::new(),
                line,
            };
            return Some(slot_entry(c, &entry, &kept).line);
        }
        // The sides of a polygon read it (`GeoPolygon.createSegment`).
        let read = c.kind(target) == Kind::Polygon || c.direct_dependents(target).next().is_some();
        // Its other outputs go, with everything that reads them.
        let mut gone = BTreeSet::from([target]);
        let mut open: Vec<Id> = outputs.iter().filter_map(|label| c.id(label)).collect();
        open.retain(|&id| id != target);
        while let Some(id) = open.pop() {
            if gone.insert(id) {
                open.extend(c.direct_dependents(id));
            }
        }
        let free = |label: &str| c.id(label).is_none_or(|id| gone.contains(&id));
        let quoted = |name: &str| format!("\"{name}\"");
        let defined: Vec<bool> = slots.iter().map(|&id| c.value(id).is_defined()).collect();
        let count = defined.iter().filter(|&&defined| defined).count();
        // Unread, and the first line is not there: the plain line gives the
        // name to one that is, as in a new command.
        if !read && count > 0 && !defined[0] {
            return None;
        }
        let mut names = Vec::new();
        if read {
            // `prepareReplace`: what reads the object reads the first output
            // now, and the others get the next default names.
            let directrix = matches!(c.def(made), Def::ConicPart(ConicPartDef::Directrix { .. }));
            names.push(quoted(label));
            for (&id, defined) in slots.iter().zip(defined).skip(1) {
                let taken = |name: &str| !free(name) || names.contains(&quoted(name));
                names.push(match defined {
                    true => quoted(&next_label(c.kind(id), taken)),
                    false if directrix => quoted(label),
                    false => quoted(""),
                });
            }
        } else if count > 1 {
            // `resetLabels` labels them like the outputs of a new command.
            let mut next = HashMap::new();
            for defined in defined {
                let mut after = next.clone();
                names.push(quoted(&index_label(label, &mut after, free)));
                if defined {
                    next = after;
                }
            }
        } else {
            let other = if count == 0 {
                quoted(label)
            } else {
                String::new()
            };
            names.resize(slots.len(), other);
        }
        // The new object is the first output, and it gets the old name. A
        // command that is not listed stays so without a defined line.
        if count > 0 || c.awaited_label(target) != Some(&LateLabel::Unseen) {
            names[0] = label.to_owned();
        }
        Some(slot_line(typed, names.into_iter()))
    }
}
