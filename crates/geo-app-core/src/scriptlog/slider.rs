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
            && !inputs(before, slider)
                .into_iter()
                .any(|input| gone.contains(before.label(input)))
    })
}

/// The value that `source` had as a constant of the same kind: it makes the
/// slider a number or an angle.
fn constant(source: &str, value: Option<f64>, before: &Construction) -> String {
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
        if reads_removed(source, gone)
            && !end.is_some_and(|end| reads_another(source, end, gone, before))
        {
            let value = before.numeric_value(source);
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
                Property::SliderStepText { step, .. } => keep(step, None),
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

impl Log {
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
        Ok(())
    }
}
