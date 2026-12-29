//! The readers of a replaced object whose commands make other outputs now.
//!
//! `Construction.replace` reads the construction again from its file. The
//! command of a reader names the outputs that it had. When it makes another
//! number of them, `LabelManager.setLabels` gives the names in order and
//! default names to the rest, and an `<element>` whose name nobody took
//! becomes a free object with the old value (`ConsElementXMLHandler`).

use super::*;
use crate::labels::next_label;
use crate::workbench::frozen_object;
use geo_kernel::script::exec;

/// The commands of one document that may be written again.
const MAX_REFITTED: usize = 64;

/// The name of a command that only counts its outputs.
const PROBE: &str = "Probe_";

fn slots(c: &Construction, before: usize, first: Id, line: &str) -> Vec<Id> {
    c.output_slots(first)
        .unwrap_or_else(|| definition_outputs(c, before, Some(first), line).collect())
}

impl Log {
    /// The journal with the lines of the readers that make other outputs than
    /// in `previous`. `None` when a replay makes the same outputs, or when a
    /// line cannot be read any more.
    pub(crate) fn refitted(&self, previous: &Construction) -> Option<Log> {
        let mut next: Option<Log> = None;
        for _ in 0..MAX_REFITTED {
            let log = next.as_ref().unwrap_or(self);
            let mut at = 0;
            if log
                .replayed_with(Some(previous), false, None, &mut at)
                .is_ok()
            {
                return next;
            }
            next = Some(log.refit(at, previous)?);
        }
        None
    }

    fn with_entry(&self, at: usize, entry: Entry) -> Log {
        let mut next = self.clone();
        next.ops = self.ops.prefix(at);
        next.ops.push(Op::Define(entry));
        for &op in &self.ops.items()[at + 1..] {
            next.ops.push(op.clone());
        }
        next
    }

    /// The journal with the entry `at`, whose replay failed, written for the
    /// outputs that it makes now.
    fn refit(&self, at: usize, previous: &Construction) -> Option<Log> {
        let ops = self.ops.items();
        let &Op::Define(entry) = ops.get(at)? else {
            return None;
        };
        let owner = previous.id(entry.labels.first()?)?;
        // The names in the `<output>` of the file.
        let old = previous.output_slots(owner);
        let names: Vec<Option<String>> = match &old {
            Some(old) => old
                .iter()
                .map(|&id| late::public_label(previous, id).map(str::to_owned))
                .collect(),
            None => entry.labels.iter().cloned().map(Some).collect(),
        };
        let mut before = self.clone();
        before.ops = self.ops.prefix(at);
        let (mut c, _) = before
            .replayed_with(Some(previous), false, None, &mut 0)
            .ok()?;
        // Some commands keep an undefined output for every name.
        if let Some(labels) = names.iter().cloned().collect::<Option<Vec<_>>>() {
            let all = Entry {
                labels,
                line: entry.line.clone(),
            };
            let start = c.checkpoint();
            let from = c.len();
            let made = all.replay(&mut c).is_ok_and(|first| {
                definition_outputs(&c, from, first, &all.line)
                    .map(|id| c.label(id))
                    .eq(all.labels.iter().map(String::as_str))
            });
            c.rollback(start).ok()?;
            if made && all != *entry {
                return Some(self.with_entry(at, all));
            }
        }
        let command = late::command(entry).into_owned();
        let start = c.checkpoint();
        let from = c.len();
        let probe = format!("{PROBE} = {command}");
        let first = exec(&mut c, &probe).ok()??;
        let made: Vec<(Kind, bool)> = slots(&c, from, first, &probe)
            .iter()
            .map(|&id| (c.kind(id), c.value(id).is_defined()))
            .collect();
        c.rollback(start).ok()?;
        let taken =
            |label: &str| c.id(label).is_some() || names.iter().flatten().any(|name| name == label);
        let line = match (made.as_slice(), names.as_slice()) {
            ([(kind, _)], [name, ..]) => {
                let name = name.clone().unwrap_or_else(|| next_label(*kind, taken));
                format!("{name} = {command}")
            }
            (_, [Some(name)]) => format!("{name} = {command}"),
            _ => {
                let same = made.len() == names.len();
                let slot = |(k, (_, defined)): (usize, &(Kind, bool))| match names.get(k) {
                    // a name of the file stays with an output that is there
                    // but undefined when every output has one
                    Some(Some(name)) if same || *defined => name.clone(),
                    Some(Some(name)) => format!("\"{name}\""),
                    _ => "\"\"".to_owned(),
                };
                let head: Vec<String> = made.iter().enumerate().map(slot).collect();
                format!("{{{}}} = {command}", head.join(", "))
            }
        };
        let from = c.len();
        let first = c
            .with_unseen_names(true, |c| exec_definition(c, &line))
            .ok()?;
        let labels: Vec<String> = definition_outputs(&c, from, first, &line)
            .map(|id| c.label(id).to_owned())
            .collect();
        if labels.is_empty() || labels == entry.labels && line == entry.line {
            return None;
        }
        let mut next = self.clone();
        next.ops = self.ops.prefix(at);
        let mut elements = vec![labels[0].clone()];
        next.ops.push(Op::Define(Entry { labels, line }));
        // The elements of the file that no output took are free objects.
        for name in names.iter().flatten() {
            if c.id(name).is_some() {
                continue;
            }
            let line = frozen_object(previous, previous.id(name)?, name)?;
            exec_definition(&mut c, &line).ok()??;
            elements.push(name.clone());
            next.ops.push(Op::Define(Entry {
                labels: vec![name.clone()],
                line,
            }));
        }
        for &op in &ops[at + 1..] {
            next.ops.push(op.clone());
        }
        next.protocol.exchange(&entry.labels, &elements);
        Some(next)
    }
}
