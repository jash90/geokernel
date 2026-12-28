//! A slider outlives the objects it reads: the reference only listens to the
//! ones at its ends (`GeoNumeric.minMaxListeners`), so a deletion leaves the
//! slider, all that reads it, and the interval and the value it had.

use super::late::inputs;
use super::{names_removed, Bound, Entry, Log, Op, Property, Setting};
use crate::describe::exact;
use geo_kernel::kernel::{Construction, Value};
use geo_kernel::script::split_call;
use std::collections::BTreeSet;

/// The arguments of a line that makes a slider.
pub(super) fn arguments(entry: &Entry) -> Option<Vec<&str>> {
    let (command, arguments) = split_call(entry.rhs())?;
    (command == "Slider").then_some(arguments)
}

fn reads_removed(source: &str, gone: &BTreeSet<String>) -> bool {
    Bound::new(source)
        .free_tokens()
        .any(|token| names_removed(token, gone))
}

/// Whether `source` is an end of the slider `label` that names a removed object
/// and reads something else: the slider was made before the object.
fn reads_another(
    source: &str,
    (label, end): (&str, usize),
    gone: &BTreeSet<String>,
    before: &Construction,
) -> bool {
    before.id(label).is_some_and(|slider| {
        before.slider_bound_sources(slider)[end].as_deref() == Some(source)
            && !slider_inputs(before, slider)
                .into_iter()
                .any(|input| gone.contains(before.label(input)))
    })
}

/// [`inputs`] with the boolean ends of the slider `id`. A GeoBoolean end
/// registers no min/max listener (`GeoNumeric.setIntervalMin` does so for
/// a GeoNumeric only), so the kernel keeps no edge to it and `reads` leaves
/// it out. The slider still names it: a copy without it or its deletion
/// loses that end like any other.
fn slider_inputs(c: &Construction, id: geo_kernel::Id) -> BTreeSet<geo_kernel::Id> {
    let mut all = inputs(c, id);
    for end in c.slider_boolean_inputs(id).into_iter().flatten() {
        // an unnamed boolean expression stands for what it reads
        if all.insert(end) && super::is_internal_label(c.label(end)) {
            all.extend(inputs(c, end));
        }
    }
    all
}

/// The 0 or 1 of the boolean at the end `end` of a slider, when `source`
/// is that end. `numeric_value` reads numeric expressions only, but the
/// reference keeps reading the removed GeoBoolean as a number.
fn boolean_end_value(
    source: &str,
    (label, end): (&str, usize),
    before: &Construction,
) -> Option<f64> {
    let slider = before.id(label)?;
    before.slider_boolean_inputs(slider)[end]?;
    (before.slider_bound_sources(slider)[end].as_deref() == Some(source))
        .then(|| before.slider_bound_values(slider)[end])
        .flatten()
}

/// The value that `source` had as a constant of the same kind: it makes the
/// slider a number or an angle.
fn constant(source: &str, value: Option<f64>, before: &Construction) -> String {
    if let Some(value) = value.filter(|v| v.is_infinite()) {
        return if value.is_sign_negative() {
            "-1 / 0"
        } else {
            "1 / 0"
        }
        .into();
    }
    let Some(value) = value.filter(|v| v.is_finite()) else {
        return "?".into();
    };
    if !geo_kernel::expr::is_angle_expression(before, source) {
        return exact(value);
    }
    let degrees = value.to_degrees();
    [(degrees * 1e9).round() / 1e9, degrees]
        .map(|degrees| format!("{}°", exact(degrees)))
        .into_iter()
        .find(|text| before.numeric_value(text) == Some(value))
        .unwrap_or_else(|| format!("{} rad", exact(value)))
}

/// `op` with the values before the deletion in place of the arguments of a
/// slider that read a removed object, `None` when there is none. `open`
/// leaves the ends undefined instead: [`Log::keep_sliders`] sets them.
pub(super) fn outliving(
    op: &Op,
    gone: &BTreeSet<String>,
    before: Option<&Construction>,
    open: bool,
) -> Option<Op> {
    let before = before.filter(|_| !gone.is_empty())?;
    let mut changed = false;
    let mut keep = |source: &mut String, end: Option<(&str, usize)>| {
        // An end that Construction.replace detached (its object became
        // another class without an algorithm child) is the constant it kept:
        // the name in the line means the new object, which the slider never
        // read. A deletion, or a copy that leaves the object out, writes
        // that constant, not the value the name has now.
        let detached = end.and_then(|(label, at)| {
            let slider = before.id(label)?;
            (*before.frozen_slider_ends(slider).get(at)?)
                .then(|| before.slider_bound_sources(slider)[at].clone())
                .flatten()
        });
        if let Some(constant) = detached {
            if reads_removed(source, gone) {
                *source = constant;
                changed = true;
            }
            return;
        }
        if reads_removed(source, gone)
            && !end.is_some_and(|end| reads_another(source, end, gone, before))
        {
            let value = before
                .numeric_value(source)
                .or_else(|| boolean_end_value(source, end?, before));
            let value = value.filter(|_| end.is_none() || !open);
            *source = constant(source, value, before);
            changed = true;
        }
    };
    let op = match op {
        Op::Define(entry) => {
            let mut values: Vec<String> = arguments(entry)?.into_iter().map(Into::into).collect();
            for (i, value) in values.iter_mut().enumerate() {
                let label = entry.labels.first().filter(|_| i < 2);
                keep(value, label.map(|label| (label.as_str(), i)));
            }
            let call = format!("Slider({})", values.join(", "));
            Op::Define(Entry {
                labels: entry.labels.clone(),
                line: entry.line.replacen(entry.rhs(), &call, 1),
            })
        }
        Op::SavedProperty(property) => {
            let mut property = property.clone();
            match property.as_mut() {
                Property::SliderBounds { label, bounds } => {
                    for (i, end) in bounds.iter_mut().enumerate() {
                        end.iter_mut().for_each(|end| keep(end, Some((label, i))));
                    }
                }
                Property::SliderOptions { options, .. } => {
                    options.iter_mut().for_each(|option| keep(option, None));
                }
                Property::Appearance { label, style }
                    if before
                        .id(label)
                        .is_some_and(|id| before.has_slider_track(id)) =>
                {
                    let saved = style.saved_animation.as_mut()?;
                    for source in [&mut saved.step, &mut saved.speed].into_iter().flatten() {
                        keep(source, None);
                    }
                }
                Property::SliderStepText { step, .. }
                | Property::RetainedSliderStep { step, .. } => keep(step, None),
                Property::SliderAnimation {
                    speed_source,
                    step_source,
                    ..
                } => {
                    let sources = speed_source.iter_mut().chain(step_source);
                    sources.for_each(|source| keep(source, None));
                }
                Property::SliderStyle { style, .. } => {
                    let step = style.step_expression.as_mut()?;
                    let mut text = step.to_string();
                    keep(&mut text, None);
                    *step = text.into();
                }
                _ => return None,
            }
            Op::SavedProperty(property)
        }
        _ => return None,
    };
    changed.then_some(op)
}

/// The count at the birth of a regular polygon determines its outputs.
/// A deleted endpoint can have cut the slider earlier than this line
/// and been widened again later. Replaying only the final bound cannot
/// recover that cut. The journal stores each original vertex label,
/// separately from the vertices the polygon acquired later.
pub(super) fn polygon_count<'a>(
    entry: &Entry,
    c: &Construction,
    before: &'a Construction,
    gone: &BTreeSet<String>,
) -> Option<(&'a str, f64)> {
    use geo_kernel::algo::polygon::{regular_vertex_count, Count, PolygonDef};
    use geo_kernel::Def;

    let polygon = before.id(entry.labels.first()?)?;
    let Def::Polygon(PolygonDef::Regular {
        n: Count::Object(n),
        ..
    }) = before.def(polygon)
    else {
        return None;
    };
    let label = before.label(n);
    if !before.has_slider_bounds(n)
        || !c.has_slider_bounds(c.id(label)?)
        || !before
            .slider_bound_sources(n)
            .iter()
            .flatten()
            .any(|s| reads_removed(s, gone))
    {
        return None;
    }
    let count = 2 + entry.labels.iter().skip(1)
        .filter_map(|s| before.id(s))
        .filter(|&id| matches!(before.def(id), Def::Polygon(PolygonDef::RegularVertex { n: Count::Object(owner), .. }) if owner == n))
        .count();
    if regular_vertex_count(c, label)? == count {
        return None;
    }
    let value = match before.value(n) {
        Value::Number(v) if regular_vertex_count(before, label) == Some(count) => v,
        _ => count as f64,
    };
    Some((label, value))
}

impl Log {
    /// A slider on a dependent number has no slider tag on file. Undo
    /// reads the formula without the interval or the animation options.
    /// Only remove edits since this definition of the label.
    pub(crate) fn without_formula_sliders(&self, c: &Construction) -> Option<Log> {
        let mut names: BTreeSet<_> = c
            .ids()
            .filter(|&id| !c.is_free_scalar(id) && c.has_slider_bounds(id))
            .map(|id| c.label(id))
            .collect();
        if names.is_empty() {
            return None;
        }
        let mut log = self.clone();
        let mut changed = false;
        log.ops.update_tail(|op| {
            if let Op::Define(entry) = op {
                if entry.labels.is_empty()
                    && arguments(entry).is_some()
                    && geo_kernel::script::assignment_label(&entry.line)
                        .is_some_and(|label| names.contains(label))
                {
                    changed = true;
                    return (false, true);
                }
                for name in &entry.labels {
                    names.remove(name.as_str());
                }
            }
            (true, !names.is_empty())
        });
        changed.then_some(log)
    }

    /// Only actual bound readers lose an endpoint. A later label
    /// s12 must not shadow the product s1 * 2 in an older slider.
    pub(crate) fn slider_lost_input(
        c: &Construction,
        id: geo_kernel::Id,
        removed: impl Fn(&str) -> bool,
    ) -> bool {
        slider_inputs(c, id)
            .into_iter()
            .any(|parent| removed(c.label(parent)))
    }

    /// Gives every slider the interval and the value it had `before` the
    /// deletion of `gone`. The replay makes others where the history of a
    /// removed end cut the slider, or where a number typed over the slider
    /// widens an end that is a number now.
    pub(super) fn keep_sliders(
        &mut self,
        c: &mut Construction,
        gone: &BTreeSet<String>,
        before: &Construction,
    ) -> Result<(), String> {
        let sliders: Vec<_> = before
            .ids()
            .filter(|&id| before.is_free_scalar(id) && !gone.contains(before.label(id)))
            .filter(|&id| before.slider_bound_sources(id) != [None, None])
            .collect();
        // Backwards too: a slider can have a later one at its end.
        for &old in sliders.iter().chain(sliders.iter().rev()) {
            let label = before.label(old);
            let Some(id) = c.id(label).filter(|&id| c.is_free_scalar(id)) else {
                continue;
            };
            if !c.detached_angle_step(id)
                && before
                    .automatic_angle_expression(old)
                    .is_some_and(|source| reads_removed(source, gone))
            {
                let property = Property::DetachedAngleStep {
                    label: label.to_owned(),
                };
                property.apply(c)?;
                self.ops.push(Op::SavedProperty(Box::new(property)));
            }
            let ends = before.slider_bounds(old);
            if c.slider_bounds(id) != ends {
                let mut bounds = before.slider_bound_sources(old);
                for (source, end) in bounds.iter_mut().zip(ends) {
                    if let Some(source) = source.as_mut().filter(|s| reads_removed(s, gone)) {
                        *source = constant(source, end, before);
                    }
                }
                let label = label.to_owned();
                let property = Property::SliderBounds { label, bounds };
                property.apply(c)?;
                self.ops.push(Op::SavedProperty(Box::new(property)));
            }
            if c.value(id) != before.value(old) {
                if let Value::Number(value) = before.value(old) {
                    if value.is_finite()
                        && (matches!(ends, [Some(lo), None] if value < lo)
                            || matches!(ends, [None, Some(hi)] if value > hi))
                    {
                        let property = Property::RetainedSliderValue {
                            label: label.to_owned(),
                            value,
                        };
                        property.apply(c)?;
                        self.record_saved_property(property);
                        continue;
                    }
                    // reversed ends cut each of them to the other one
                    let value = match ends {
                        [Some(min), Some(max)] if min > max && value == max => min,
                        [Some(min), Some(max)] if min > max => max,
                        _ => value,
                    };
                    c.set_number(id, value)
                        .map_err(|e| format!("`{label}`: {e}"))?;
                    self.record_set(label, Setting::Number(value));
                } else {
                    let label = label.to_owned();
                    let property = Property::UndefinedValue { label };
                    property.apply(c)?;
                    self.ops.push(Op::SavedProperty(Box::new(property)));
                }
            }
        }
        // The value restoration above can have cleared the definition
        // the next file read uses to select the class of this slider.
        for old in sliders {
            let Some(source) = before.typed_slider_source(old) else {
                continue;
            };
            let label = before.label(old);
            let Some(id) = c
                .id(label)
                .filter(|&id| c.is_free_scalar(id) && c.has_slider_track(id))
            else {
                continue;
            };
            if c.typed_slider_source(id) != Some(source) {
                let edit = Property::RetainedSliderDefinition {
                    label: label.to_owned(),
                    source: source.to_owned(),
                };
                edit.apply(c)?;
                self.record_saved_property(edit);
            }
        }
        Ok(())
    }
}
