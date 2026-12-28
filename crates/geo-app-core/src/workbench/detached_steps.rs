//! A point increment or slider input stays attached to its owner
//! when another object is removed. Desktop keeps the last value until the
//! next XML read. Only the expression is part of the saved appearance.

use super::{BTreeMap, Construction, Kind, Log, Property, Workbench};
use geo_kernel::expr::{self, point_increment_value};

impl Workbench {
    pub(super) fn restore_after_removal(&mut self, log: Log) -> Result<(), String> {
        self.restore_accepted(log, false, None, &[], None, |w, c, kept| {
            c.keep_function_calls_on_delete(&w.construction);
            // Deleting an input is not a request for fresh draws.
            // Replaying the final slider position can have redrawn its
            // readers even after their earlier recorded random values.
            for (prev, values) in w.construction.random_roots() {
                let label = w.construction.label(prev);
                if values.is_empty()
                    || label.is_empty()
                    || crate::scriptlog::is_internal_label(label)
                {
                    continue;
                }
                let Some(id) = c.id(label) else { continue };
                if c.random_root_values(id)
                    .is_some_and(|current| current != values)
                    && c.set_random_root_values(id, &values, true)
                {
                    kept.record_saved_property(Property::RandomValues {
                        label: label.to_owned(),
                        values,
                    });
                }
            }
            expr::with_evaluation_budget(expr::MAX_EVALUATION_WORK, || w.detach_inputs(c, kept))
        })
    }

    fn detach_inputs(&mut self, c: &mut Construction, kept: &mut Log) -> Result<(), String> {
        let old = &self.construction;
        let sources: Vec<_> = old
            .ids()
            .filter(|&id| old.kind(id) == Kind::Point)
            .filter_map(|id| {
                let label = old.label(id);
                let next = c.id(label).filter(|&p| c.kind(p) == Kind::Point)?;
                let text = self.file_tag(id, "incrementY", "val")?;
                Some((label, next, text))
            })
            .collect();
        let mut removed = BTreeMap::new();
        for entry in self.log.entries() {
            for label in &entry.labels {
                if c.id(label).is_some() {
                    continue;
                }
                let parameter = entry
                    .line
                    .split_once('=')
                    .and_then(|(head, _)| head.trim().strip_suffix(')')?.split_once('('))
                    .map(|(_, var)| var.trim());
                removed.insert(label.as_str(), (entry.rhs(), parameter));
            }
        }
        if removed.is_empty() {
            return Ok(());
        }
        Self::detach_sliders(old, c, kept, &removed)?;
        let mut frozen = Vec::new();
        for (label, id, text) in sources {
            let Some(source) = expr::detached_point_step(old, c, text, &removed) else {
                continue;
            };
            let Some(value) = self
                .detached_steps
                .get(label)
                .copied()
                .or_else(|| old.vertical_increment(old.id(label)?, text))
            else {
                continue;
            };
            if point_increment_value(c, &source).is_none() {
                continue;
            }
            let mut style = c.appearance(id).clone();
            style
                .file_tags
                .insert("incrementY".to_owned(), vec![("val".to_owned(), source)]);
            if !self.fit_appearance(label, &mut style)
                || c.set_appearance(id, style.clone()).is_err()
            {
                continue;
            }
            kept.record_saved_property(Property::Appearance {
                label: label.to_owned(),
                style: Box::new(style),
            });
            frozen.push((label.to_owned(), value));
        }
        self.detached_steps.extend(frozen);
        Ok(())
    }

    fn detach_sliders(
        old: &Construction,
        c: &mut Construction,
        kept: &mut Log,
        removed: &BTreeMap<&str, (&str, Option<&str>)>,
    ) -> Result<(), String> {
        for prev in old.ids().filter(|&id| old.has_slider_track(id)) {
            let label = old.label(prev);
            let Some(id) = c.id(label).filter(|&id| c.has_slider_track(id)) else {
                continue;
            };
            let prior = old.appearance(prev).detached_slider.as_deref();
            let mut inputs = prior.cloned().unwrap_or_default();
            let affected = |text: &str| {
                geo_kernel::bound::Bound::of_saved_text(text, false)
                    .free_tokens()
                    .any(|token| {
                        removed.contains_key(token)
                            || old
                                .resolve_label(token)
                                .is_some_and(|id| removed.contains_key(old.label(id)))
                    })
            };
            let rewrite = |xml: &mut Option<String>, source: Option<&str>| {
                let Some(raw) = xml.as_deref().or(source).filter(|s| affected(s)) else {
                    return false;
                };
                let formatted = if xml.is_none() {
                    old.slider_expression_xml(raw)
                } else {
                    None
                };
                let text = formatted.as_deref().unwrap_or(raw);
                // If expansion is refused (e.g. the shared evaluation
                // budget ran out), fall back to the recorded value. A
                // previous XML string with a deleted name could attach
                // the slider to an unrelated future object.
                *xml = expr::detached_slider_input(old, c, text, removed)
                    .filter(|s| !affected(s) && c.numeric_value(s).is_some());
                true
            };
            let lost = Log::slider_lost_input(old, prev, |name| removed.contains_key(name));
            for (bound, source) in inputs.bounds.iter_mut().zip(old.slider_bound_sources(prev)) {
                if lost || bound.is_some() {
                    rewrite(bound, source.as_deref());
                }
            }
            rewrite(&mut inputs.speed, old.slider_speed_source(prev).as_deref());
            let step = old.slider_step_source(prev);
            if rewrite(&mut inputs.step, step) {
                // AnimationStepModel formats the anonymous numeric
                // operand in place. E.g. b / 2 with b = 2 k gives
                // "2k / 2" before and "(2k) / 2" after an XML read.
                let displayed = inputs.step_label.take().or_else(|| {
                    let source = step?;
                    if old.kind(prev) == Kind::Angle
                        && old.id(source).is_some_and(|id| old.def(id).is_free())
                    {
                        return None;
                    }
                    old.slider_step_label(source)
                });
                inputs.step_label =
                    displayed.and_then(|text| expr::detached_slider_label(old, c, &text, removed));
                // Replaying the Slider command with an undefined
                // third argument selects automatic stepping. This
                // increment had a value when the slider was made.
                let first_loss = inputs.step.is_some() && prior.is_none_or(|d| d.step.is_none());
                if let Some(value) = first_loss
                    .then(|| old.fixed_slider_step(prev))
                    .flatten()
                    .filter(|v| !v.is_finite())
                {
                    let step = if value.is_nan() {
                        "0 / 0"
                    } else if value.is_sign_negative() {
                        "-1 / 0"
                    } else {
                        "1 / 0"
                    };
                    let edit = Property::RetainedSliderStep {
                        label: label.to_owned(),
                        step: step.to_owned(),
                    };
                    edit.apply(c)?;
                    kept.record_saved_property(edit);
                }
                if inputs.step.is_none() {
                    inputs.step_label = None;
                }
            }
            let detached = (inputs != Default::default()).then_some(inputs);
            if c.appearance(id).detached_slider.as_deref() == detached.as_ref() {
                continue;
            }
            let mut style = c.appearance(id).clone();
            style.detached_slider = detached.map(Box::new);
            let property = Property::Appearance {
                label: label.to_owned(),
                style: Box::new(style),
            };
            property.apply(c)?;
            kept.record_saved_property(property);
        }
        Ok(())
    }

    pub(super) fn has_unread_slider_inputs(c: &Construction, id: geo_kernel::Id) -> bool {
        c.typed_slider_source(id).is_some()
            || c.inherited_scalar_drawing(id).is_some()
            || c.copied_slider_bounds(id)
                && c.slider_literal_bounds(id)
                    .into_iter()
                    .flatten()
                    .any(f64::is_infinite)
            || !c.is_free_scalar(id) && c.has_slider_bounds(id)
            || c.appearance(id).detached_slider.is_some()
            || c.slider_default_slot(id).is_some() && !c.has_slider_bounds(id)
            || c.is_free_scalar(id)
                && matches!(
                    (c.slider_bounds(id), c.value(id)),
                    ([Some(lo), hi], geo_kernel::Value::Number(v))
                        if hi.map_or(v < lo, |hi| lo > hi)
                )
    }

    /// The reference reads the definitions again from the undo file.
    /// Apply them to the staged replay: a rejected input must not
    /// replace the current document or change its journal.
    pub(super) fn read_detached_slider_inputs(
        &self,
        c: &mut Construction,
        kept: &mut Log,
    ) -> Result<(), String> {
        let ids: Vec<_> = c
            .ids()
            .filter(|&id| Self::has_unread_slider_inputs(c, id))
            .collect();
        for id in ids {
            let label = c.label(id).to_owned();
            let inherited = c.inherited_scalar_drawing(id).is_some();
            if inherited || c.typed_slider_source(id).is_some() {
                if c.typed_slider_source(id).is_some_and(|source| {
                    source == "NaN" || c.input_box_number(source).is_some_and(f64::is_nan)
                }) {
                    kept.hidden.insert(label.clone());
                }
                let edit = Property::ReadSliderDefinition {
                    label: label.clone(),
                };
                edit.apply(c)?;
                kept.record_saved_property(edit);
            }
            let shown = if kept.hidden.contains(&label) {
                None
            } else {
                c.def(id).free_scalar().map(|value| {
                    let angle = c.kind(id) == Kind::Angle;
                    geo_import::convert::extend_slider_interval(
                        value,
                        angle,
                        self.default_slider_bounds(angle),
                    )
                })
            };
            // The <show> tag supplies missing endpoints on the next
            // read, even when the pasted slider had neither min nor max.
            let omitted = c.slider_literal_bounds(id).map(|bound| {
                c.copied_slider_bounds(id)
                    && bound.is_some_and(f64::is_infinite)
                    && matches!(c.value(id),geo_kernel::Value::Number(v) if v.is_finite())
            });
            if let Some(defaults) = shown.filter(|_| {
                (inherited || c.has_slider_track(id))
                    && (!c.has_slider_bounds(id) || omitted.contains(&true))
            }) {
                let mut bounds = c.slider_bound_sources(id);
                for ((end, default), omitted) in bounds.iter_mut().zip(defaults).zip(omitted) {
                    if omitted || end.is_none() {
                        *end = Some(default.to_string());
                    }
                }
                let edit = Property::SliderBounds {
                    label: label.clone(),
                    bounds,
                };
                edit.apply(c)?;
                kept.record_saved_property(edit);
            }
            if c.appearance(id).detached_slider.is_some() {
                Self::read_slider_expressions(c, kept, id, label)?;
            }
            if let Some(edit) = geo_import::convert::slider_value_on_read(c, id, shown) {
                edit.apply(c)?;
                kept.record_saved_property(edit);
            }
        }
        Ok(())
    }

    fn read_slider_expressions(
        c: &mut Construction,
        kept: &mut Log,
        id: geo_kernel::Id,
        label: String,
    ) -> Result<(), String> {
        let mut style = c.appearance(id).clone();
        let inputs = style.detached_slider.take().expect("detached slider");
        let mut edits = Vec::new();
        if inputs.bounds.iter().any(Option::is_some) {
            let mut bounds = c.slider_bound_sources(id);
            for (end, source) in bounds.iter_mut().zip(inputs.bounds) {
                if source.is_some() {
                    *end = source;
                }
            }
            edits.push(Property::SliderBounds {
                label: label.clone(),
                bounds,
            });
        }
        if let Some(step) = inputs.step {
            // read_undo_increments will decide whether this expression
            // was absent or present and undefined. Do not select the
            // default angle step a second time here.
            edits.push(Property::RetainedSliderStep {
                label: label.clone(),
                step,
            });
        }
        if let Some(speed) = inputs.speed {
            let playback = super::properties::playback(c, id, None);
            let saved = style.saved_animation.get_or_insert(
                geo_kernel::kernel::appearance::SavedAnimation {
                    step: None,
                    speed: None,
                    mode: playback.mode,
                    playing: playback.playing,
                },
            );
            saved.speed = Some(speed);
        }
        edits.push(Property::Appearance {
            label,
            style: Box::new(style),
        });
        for edit in edits {
            edit.apply(c)?;
            kept.record_saved_property(edit);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exhausted_budget_cannot_keep_a_stale_slider_reference() {
        let mut old = Workbench::from_script("k=2\nb=2k\na=Slider(0,b,b/2,3b)").unwrap();
        old.run_line("Delete(b)").unwrap();
        let old = old.construction();
        let style = old.appearance(old.id("a").unwrap()).clone();
        assert!(style.detached_slider.is_some());
        // Replay has already frozen the three values by this point.
        let mut w = Workbench::from_script("a=Slider(0,4,2,12)").unwrap();
        let a = w.construction.id("a").unwrap();
        w.construction.set_appearance(a, style).unwrap();
        let removed = BTreeMap::from([("k", ("2", None))]);
        expr::with_evaluation_budget(0, || {
            Workbench::detach_sliders(old, &mut w.construction, &mut w.log, &removed)
        })
        .unwrap();
        assert!(w.construction.appearance(a).detached_slider.is_none());
        w.run_line("k=9").unwrap();
        let c = w.construction();
        assert_eq!(c.slider_bounds(a), [Some(0.), Some(4.)]);
        assert_eq!(c.slider_step_value(a), 2.);
        assert_eq!(c.slider_speed_value(a), 12.);
    }
}
