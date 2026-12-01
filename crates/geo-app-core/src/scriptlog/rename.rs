//! Cells that move to other addresses, with everything the journal says
//! about them.

use std::collections::BTreeSet;
use std::sync::Arc;

use geo_kernel::script::saved::Property;
use geo_kernel::spreadsheet::{
    edit_line, is_fill_line, move_references, stored_input, Address, MAX_INPUT_BYTES,
};
use geo_kernel::Construction;

use super::{split_comment, Entry, Log, Op, VisibilityCondition};

impl Log {
    /// Moves the cells. `to` gives the new address of a cell that moves, and
    /// no two cells may get the same one. The addresses of a range stay.
    pub(crate) fn move_cells(
        &self,
        to: &dyn Fn(Address) -> Option<Address>,
    ) -> Result<Log, String> {
        let mut log = self.clone();
        log.ops = Default::default();
        for op in self.ops.items() {
            let mut op = op.clone();
            match &mut op {
                Op::Define(entry) => move_entry(entry, to)?,
                Op::Set { label, .. }
                | Op::Freeze { label, .. }
                | Op::EquationStyle { label, .. } => move_label(label, to),
                Op::MovePoints(points) => {
                    for (label, ..) in points {
                        move_label(label, to);
                    }
                }
                Op::TextProperties(line) => *line = move_references(line, to)?.into(),
                Op::SavedProperty(property) => move_property(property, to)?,
                Op::KeptLabels | Op::ResetInequalityHelpers(_) => {}
            }
            log.ops.push(op);
        }
        log.protocol = self.protocol.relabelled(|label| moved(label, to));
        log.hidden = Default::default();
        for label in self.hidden.iter() {
            log.hidden.insert(moved(label, to));
        }
        log.conditions = Arc::new(
            self.conditions
                .iter()
                .map(|(label, condition)| {
                    Ok((
                        moved(label, to),
                        VisibilityCondition {
                            source: move_references(&condition.source, to)?,
                            boolean: moved(&condition.boolean, to),
                        },
                    ))
                })
                .collect::<Result<_, String>>()?,
        );
        log.traces = Arc::new(
            self.traces
                .iter()
                .map(|(label, trace)| (moved(label, to), trace.clone()))
                .collect(),
        );
        Ok(log)
    }

    /// Removes many cells, and the objects that depend on them, at once.
    /// Every cell must be the only object of its line.
    pub(crate) fn remove_cells(
        &mut self,
        cells: &[String],
        c: &Construction,
    ) -> Result<(), String> {
        let mut labels: BTreeSet<String> = cells.iter().cloned().collect();
        let mut pending: Vec<_> = cells.iter().filter_map(|label| c.id(label)).collect();
        let mut seen = BTreeSet::new();
        let mut budget = 4_000_000usize;
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            labels.insert(c.label(id).to_owned());
            for child in c.direct_dependents(id) {
                budget = budget.checked_sub(1).ok_or("too many dependents")?;
                if !c.spreadsheet_watch_only(child, id, &mut budget)? {
                    pending.push(child);
                }
            }
        }
        // A line that makes several objects goes with any of them.
        for entry in self.entries() {
            if entry.labels.len() > 1 && entry.labels.iter().any(|l| labels.contains(l)) {
                labels.extend(entry.labels.iter().cloned());
            }
        }
        let mut defined = BTreeSet::new();
        let repeated: BTreeSet<&str> = self
            .entries()
            .flat_map(|entry| entry.labels.iter().map(String::as_str))
            .filter(|&label| !defined.insert(label))
            .collect();
        let compacted = self.compact_removed_inputs(c, &labels, &repeated);
        if let Some(compacted) = compacted {
            self.ops = compacted;
        }
        self.drop_labels(&labels);
        self.removed.extend(labels);
        Ok(())
    }
}

pub(crate) fn moved(label: &str, to: &dyn Fn(Address) -> Option<Address>) -> String {
    Address::parse(label)
        .and_then(to)
        .map_or_else(|| label.to_owned(), Address::label)
}

fn move_label(label: &mut String, to: &dyn Fn(Address) -> Option<Address>) {
    if let Some(next) = Address::parse(label).and_then(to) {
        *label = next.label();
    }
}

fn move_entry(entry: &mut Entry, to: &dyn Fn(Address) -> Option<Address>) -> Result<(), String> {
    if is_fill_line(&entry.line) {
        return Err("a fill command keeps its range".into());
    }
    let line = entry.line.clone();
    let (body, comment) = split_comment(&line);
    let edit = body
        .split_once('=')
        .and_then(|(name, source)| Some((Address::parse(name.trim())?, stored_input(source)?)));
    let mut next = match edit {
        Some((address, input)) => {
            let input = move_input(&input, to)?;
            edit_line(to(address).unwrap_or(address), &input)
        }
        None => {
            // The colon of `A1: x = 2` starts no range.
            let label = body
                .split_once(':')
                .filter(|(name, _)| entry.labels.iter().any(|l| l == name.trim()));
            match label {
                Some((name, rest)) => {
                    format!("{}:{}", moved(name.trim(), to), move_references(rest, to)?)
                }
                None => move_references(body, to)?,
            }
        }
    };
    if let Some(comment) = comment {
        if !next.ends_with(' ') {
            next.push(' ');
        }
        next.push_str(comment);
    }
    entry.line = next;
    for label in &mut entry.labels {
        move_label(label, to);
    }
    Ok(())
}

fn move_input(input: &str, to: &dyn Fn(Address) -> Option<Address>) -> Result<String, String> {
    let Some(formula) = input.strip_prefix('=') else {
        return Ok(input.to_owned());
    };
    // A formula that does not read is an undefined cell.
    let next = move_references(formula, to).unwrap_or_else(|_| formula.to_owned());
    if next.len() >= MAX_INPUT_BYTES {
        return Err("a formula gets too long".into());
    }
    Ok(format!("={next}"))
}

fn move_property(
    property: &mut Property,
    to: &dyn Fn(Address) -> Option<Address>,
) -> Result<(), String> {
    let source = |source: &mut Option<String>| {
        if let Some(text) = source {
            *text = move_references(text, to)?;
        }
        Ok::<_, String>(())
    };
    match property {
        Property::CellInput { label, input } => {
            move_label(label, to);
            *input = move_input(input, to)?;
        }
        Property::SliderBounds { label, bounds } => {
            move_label(label, to);
            bounds.iter_mut().try_for_each(source)?;
        }
        Property::SliderAnimation {
            label,
            speed_source,
            step_source,
            ..
        } => {
            move_label(label, to);
            source(speed_source)?;
            source(step_source)?;
        }
        Property::Appearance { label, style } => {
            move_label(label, to);
            style.dynamic.channels.iter_mut().try_for_each(source)?;
            for (tag, key) in super::NAMED_FILE_TAGS {
                let attributes = style.file_tags.get_mut(*tag).into_iter().flatten();
                for (_, value) in attributes.filter(|(name, _)| name == key) {
                    *value = move_references(value, to)?;
                }
            }
            if let Some(saved) = style.saved_animation.as_mut() {
                source(&mut saved.step)?;
                source(&mut saved.speed)?;
            }
        }
        Property::DrawingStyle { label, .. }
        | Property::EquationForm { label, .. }
        | Property::TextRounding { label, .. }
        | Property::ClosestCircleAngle { label, .. }
        | Property::OutlyingIntersections { label, .. }
        | Property::RegularVertex { label, .. }
        | Property::TurtleCoords { label, .. }
        | Property::PathPoint { label, .. }
        | Property::SliderLabel { label, .. }
        | Property::SliderIncrement { label, .. }
        | Property::SliderStepText { label, .. }
        | Property::SliderStyle { label, .. }
        | Property::InputBoxStyle { label, .. }
        | Property::CheckboxStyle { label, .. }
        | Property::ObjectScripts { label, .. }
        | Property::SliderRandom { label, .. } => move_label(label, to),
        Property::ImageAsset { .. }
        | Property::Tool(_)
        | Property::NumberRounding(_)
        | Property::ResetCircleRecords
        | Property::ResetArcRecords
        | Property::ResetTransposeFlags
        | Property::ResetTransformOutputs
        | Property::ResetDistributionCaches
        | Property::ResetTextBoxes => {}
    }
    Ok(())
}
