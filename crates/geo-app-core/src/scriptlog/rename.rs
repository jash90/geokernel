//! Cells that move to other addresses, with everything the journal says
//! about them.

use std::collections::BTreeSet;
use std::sync::Arc;

use geo_import::export::Origin;
use geo_kernel::script::saved::Property;
use geo_kernel::spreadsheet::{
    edit_line, input_formula, is_fill_line, move_formula, stored_input, Address, MAX_INPUT_BYTES,
};
use geo_kernel::Construction;

use super::{split_comment, Entry, Log, Op, VisibilityCondition};

impl Log {
    /// Moves the cells. `to` gives the new address of a cell that moves, and
    /// no two cells may get the same one. The addresses of a range stay.
    pub(crate) fn move_cells(
        &self,
        to: &dyn Fn(Address) -> Option<Address>,
        c: &Construction,
    ) -> Result<Log, String> {
        let moves = |label: &str| moved(label, to) != label;
        if self.line_labels.iter().any(moves) {
            return Err("a cell with a label that came late keeps its place".into());
        }
        let mut log = self.clone();
        log.ops = Default::default();
        for op in self.ops.items() {
            let mut op = op.clone();
            match &mut op {
                Op::Define(entry) => move_entry(entry, to, c)?,
                Op::Set { label, .. }
                | Op::Freeze { label, .. }
                | Op::EquationStyle { label, .. } => move_label(label, to),
                Op::MovePoints(points) => {
                    for (label, ..) in points {
                        move_label(label, to);
                    }
                }
                Op::TextProperties(line) => *line = move_formula(c, line, to)?.into(),
                Op::SavedProperty(property) => move_property(c, property, to)?,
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
                            source: move_formula(c, &condition.source, to)?,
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
        // A cell that arrives where one of the file was took its label.
        let arrivals: BTreeSet<String> = self
            .entries()
            .flat_map(|entry| &entry.labels)
            .filter_map(|label| Some(moved(label, to)).filter(|new| new != label))
            .collect();
        log.origins = self.origins_with(|label| {
            let new = moved(label, to);
            if new == label && arrivals.contains(label) {
                Origin::Freed(new)
            } else {
                Origin::Kept(new)
            }
        });
        Ok(log)
    }

    /// Removes many cells, and the objects that depend on them, at once.
    /// An algorithm loses its other outputs when one of them is deleted.
    pub(crate) fn remove_cells(
        &mut self,
        cells: &[String],
        c: &Construction,
    ) -> Result<(), String> {
        let mut labels: BTreeSet<String> = cells.iter().cloned().collect();
        let mut pending: Vec<_> = cells.iter().filter_map(|label| c.id(label)).collect();
        let mut seen = BTreeSet::new();
        let owners: std::collections::BTreeMap<&str, &[String]> = self
            .entries()
            .flat_map(|entry| {
                entry
                    .labels
                    .iter()
                    .map(|label| (label.as_str(), entry.labels.as_slice()))
            })
            .collect();
        let mut groups = BTreeSet::new();
        let mut budget = 4_000_000usize;
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            labels.insert(c.label(id).to_owned());
            if let Some(group) = owners
                .get(c.label(id))
                .filter(|group| group.len() > 1 && groups.insert(group[0].as_str()))
            {
                pending.extend(group.iter().filter_map(|label| c.id(label)));
            }
            for child in c.direct_dependents(id) {
                budget = budget.checked_sub(1).ok_or("too many dependents")?;
                if !c.outlives(child, id, &mut budget)? {
                    pending.push(child);
                }
            }
        }
        if labels.iter().any(|label| self.line_labels.contains(label))
            || self.line_labels.come_back(c, &labels)
        {
            return Err("a cell with a label that came late cannot be deleted".into());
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
        self.note_removed(labels);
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

fn move_entry(
    entry: &mut Entry,
    to: &dyn Fn(Address) -> Option<Address>,
    c: &Construction,
) -> Result<(), String> {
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
            let text = c
                .id(&address.label())
                .is_some_and(|id| c.is_independent_text(id));
            let input = move_input(c, &input, to, text)?;
            edit_line(to(address).unwrap_or(address), &input)
        }
        None => {
            // The colon of `A1: x = 2` starts no range.
            let label = body
                .split_once(':')
                .filter(|(name, _)| entry.labels.iter().any(|l| l == name.trim()));
            match label {
                Some((name, rest)) => {
                    format!("{}:{}", moved(name.trim(), to), move_formula(c, rest, to)?)
                }
                // Imported $double and $slider definitions contain
                // only literals. Slider cell references live in the
                // separate bounds, increment and animation properties.
                None if entry.rhs().starts_with("$slider(")
                    || entry.rhs().starts_with("$double(") =>
                {
                    let (name, literal) = body.split_once('=').ok_or("missing number label")?;
                    format!("{} ={}", moved(name.trim(), to), literal)
                }
                None => move_formula(c, body, to)?,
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

/// The input of a cell that moves, whose cells move with it.
fn move_input(
    c: &Construction,
    input: &str,
    to: &dyn Fn(Address) -> Option<Address>,
    text: bool,
) -> Result<String, String> {
    let Some((prefix, formula)) = input_formula(input, text) else {
        return Ok(input.to_owned());
    };
    // A formula that does not read is an undefined cell.
    let next = move_formula(c, formula, to).unwrap_or_else(|_| formula.to_owned());
    if next.len() >= MAX_INPUT_BYTES {
        return Err("a formula gets too long".into());
    }
    Ok(format!("{prefix}{next}"))
}

fn move_property(
    c: &Construction,
    property: &mut Property,
    to: &dyn Fn(Address) -> Option<Address>,
) -> Result<(), String> {
    let source = |source: &mut Option<String>| {
        if let Some(text) = source {
            *text = move_formula(c, text, to)?;
        }
        Ok::<_, String>(())
    };
    match property {
        Property::ReadFrequencyTable { label }
        | Property::UndefinedValue { label }
        | Property::ReadSliderDefinition { label }
        | Property::RetainedSliderDefinition { label, .. }
        | Property::RetainedSliderValue { label, .. } => move_label(label, to),
        Property::CellInput { label, input } => {
            move_label(label, to);
            // The editor text a file saved: its object moves by its definition.
            *input = move_input(c, input, to, true)?;
        }
        Property::SliderBounds { label, bounds } => {
            move_label(label, to);
            bounds.iter_mut().try_for_each(source)?;
        }
        Property::CasSymbol {
            label, parameter, ..
        } => {
            move_label(label, to);
            move_label(parameter, to);
        }
        Property::FunctionValue { label, body, .. } => {
            move_label(label, to);
            *body = move_formula(c, body, to)?;
        }
        Property::SliderStepText { label, step } | Property::RetainedSliderStep { label, step } => {
            move_label(label, to);
            *step = move_formula(c, step, to)?;
        }
        Property::SliderStyle { label, style } => {
            move_label(label, to);
            if let Some(step) = &mut style.step_expression {
                *step = move_formula(c, step, to)?.into();
            }
        }
        Property::SliderOptions { label, options } => {
            move_label(label, to);
            for value in options {
                *value = move_formula(c, value, to)?;
            }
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
        Property::InputBoxLink { label, linked } => {
            move_label(label, to);
            move_label(linked, to);
        }
        Property::Auxiliary { labels } => {
            labels.iter_mut().for_each(|label| move_label(label, to));
        }
        Property::Update { below, drawn } => {
            below.iter_mut().for_each(|label| move_label(label, to));
            drawn
                .iter_mut()
                .for_each(|(label, _)| move_label(label, to));
        }
        Property::Appearance { label, style } => {
            move_label(label, to);
            style.dynamic.channels.iter_mut().try_for_each(source)?;
            for (tag, key) in super::NAMED_FILE_TAGS {
                let attributes = style.file_tags.get_mut(*tag).into_iter().flatten();
                for (_, value) in attributes.filter(|(name, _)| name == key) {
                    *value = move_formula(c, value, to)?;
                }
            }
            if let Some(detached) = style.detached_slider.as_mut() {
                for source in detached.sources_mut() {
                    *source = move_formula(c, source, to)?;
                }
            }
            if let Some(saved) = style.saved_animation.as_mut() {
                source(&mut saved.step)?;
                source(&mut saved.speed)?;
            }
        }
        Property::DrawingStyle { label, .. }
        | Property::NanCasResult { label, .. }
        | Property::EquationForm { label, .. }
        | Property::TextRounding { label, .. }
        | Property::CurveProjection { label, .. }
        | Property::ClosestCircleAngle { label, .. }
        | Property::EquationType { label, .. }
        | Property::ListType { label, .. }
        | Property::FirstTangent { label, .. }
        | Property::CommonTangents { label, .. }
        | Property::OutlyingIntersections { label, .. }
        | Property::ArbitraryConstant { label, .. }
        | Property::RegularVertex { label, .. }
        | Property::TurtleCoords { label, .. }
        | Property::PathPoint { label, .. }
        | Property::SliderLabel { label, .. }
        | Property::SliderIncrement { label, .. }
        | Property::DetachedAngleStep { label }
        | Property::InputBoxStyle { label, .. }
        | Property::InputBoxDraft { label, .. }
        | Property::CheckboxStyle { label, .. }
        | Property::ObjectScripts { label, .. }
        | Property::SliderRandom { label, .. }
        | Property::RandomValues { label, .. }
        | Property::FreedListPoint { label } => move_label(label, to),
        Property::ImageAsset { .. }
        | Property::Tool(_)
        | Property::NumberRounding(_)
        | Property::SamplingView(_)
        | Property::DeletedArbitraryConstant { .. }
        | Property::ResetCircleRecords
        | Property::ResetPathProjections
        | Property::ResetGraphGuards
        | Property::SettleConicIntersections
        | Property::ResetArcRecords
        | Property::ResetCommandVariables
        | Property::ResetTransposeFlags
        | Property::ResetTransformOutputs
        | Property::RestoreEmptyOutputLabels
        | Property::ResetDistributionCaches
        | Property::ResetTextBoxes => {}
    }
    Ok(())
}
