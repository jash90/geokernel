//! A point increment or slider input stays attached to its owner
//! when another object is removed. Desktop keeps the last value until the
//! next XML read. Only the expression is part of the saved appearance.

use super::{BTreeMap, Construction, Kind, Log, Property, Workbench};
use geo_kernel::expr::{self, point_increment_value};
use geo_kernel::kernel::appearance::DetachedSlider;
use geo_kernel::Id;

/// References from a previously deleted algorithm follow the old
/// object. Replacing a label can detach another one of its inputs.
pub(super) struct ReplacedInputs {
    target: Id,
    kind: Kind,
    free: bool,
    sliders: Vec<(Id, DetachedSlider)>,
}

fn reads_name(c: &Construction, text: &str, name: &str) -> bool {
    geo_kernel::bound::Bound::of_saved_text(text, false)
        .free_tokens()
        .any(|token| token == name || c.resolve_label(token).is_some_and(|id| c.label(id) == name))
}

impl Workbench {
    /// Capture the previous values and definitions while the name
    /// still resolves to its old object. Do not publish any edit until
    /// the redefinition succeeds.
    pub(super) fn slider_inputs_before_replacement(&self, target: Id) -> Option<ReplacedInputs> {
        let c = self.construction();
        let name = c.label(target);
        let mut sliders: Vec<_> = c
            .appearances()
            .filter_map(|(id, style)| {
                let inputs = style.detached_slider.as_deref()?;
                if id == target || !c.has_slider_track(id) {
                    return None;
                }
                let reads = inputs
                    .bounds
                    .iter()
                    .chain([&inputs.step, &inputs.speed])
                    .flatten()
                    .any(|text| reads_name(c, text, name));
                reads.then(|| (id, inputs.clone()))
            })
            .collect();
        if sliders.is_empty() {
            return None;
        }
        sliders.sort_unstable_by_key(|(id, _)| id.index());
        let definition = self.log.rhs_of(name).unwrap_or_default();
        let removed = BTreeMap::from([(name, (definition, None))]);
        expr::with_evaluation_budget(expr::MAX_EVALUATION_WORK, || {
            for (_, inputs) in &mut sliders {
                for input in inputs
                    .bounds
                    .iter_mut()
                    .chain([&mut inputs.step, &mut inputs.speed])
                {
                    if let Some(text) = input.as_deref().filter(|s| reads_name(c, s, name)) {
                        *input = expr::detached_slider_input(c, c, text, &removed)
                            .filter(|s| !reads_name(c, s, name) && c.numeric_value(s).is_some());
                    }
                }
                if inputs.step.is_none() {
                    inputs.step_label = None;
                } else if let Some(text) = inputs
                    .step_label
                    .as_deref()
                    .filter(|s| reads_name(c, s, name))
                {
                    inputs.step_label = expr::detached_slider_label(c, c, text, &removed);
                }
            }
        });
        Some(ReplacedInputs {
            target,
            kind: c.kind(target),
            free: c.def(target).is_free(),
            sliders,
        })
    }

    /// Refuses the replay `next` of a new definition of `target` when an end,
    /// the increment or the speed of a slider that read `target` as a number
    /// expression is no number expression with the new object.
    ///
    /// Desktop 112919f. `Construction.replace` builds the construction again
    /// from its XML, where these are expressions of the `<slider>` and the
    /// `<animation>` tags that are evaluated with the new object.
    /// `ExpressionNodeEvaluator.handleXcoord` throws `illegalArgument` for
    /// `x(C)` of a number or a boolean ("Illegal argument x(C=2)"), the read
    /// fails and the old construction comes back ("Redefinition failed").
    /// The replay of the journal drops such a property and goes on
    /// (`Property::restore`), which took the new definition.
    ///
    /// The texts are those the export writes, checked as the replay checks
    /// them (`Construction::numeric_value`): one that was no number
    /// expression before refuses nothing, and one that stays one
    /// (`If(IsDefined(C), 1, 0)`, `x(C)` of another point) is kept. So is the
    /// name of a boolean alone: `evaluateToNumeric` takes it as 0 or 1
    /// (`k = 2`, `Slider(k, k + 10)`, then `k = false`).
    pub(super) fn check_slider_inputs(
        &self,
        target: Id,
        next: &Construction,
    ) -> Result<(), String> {
        let old = &self.construction;
        let name = old.label(target);
        let is_boolean = next
            .id(name)
            .is_some_and(|id| next.kind(id) == Kind::Boolean);
        expr::with_evaluation_budget(expr::MAX_EVALUATION_WORK, || {
            for prev in old.ids().filter(|&id| old.has_slider_track(id)) {
                let label = old.label(prev);
                // A slider that went with the old definition reads nothing.
                if prev == target || next.id(label).is_none_or(|id| !next.kind(id).is_number()) {
                    continue;
                }
                for text in self.slider_input_texts(prev).iter().flatten() {
                    if reads_name(old, text, name)
                        && old.numeric_value(text).is_some()
                        && next.numeric_value(text).is_none()
                        && !(is_boolean && text.trim() == name)
                    {
                        return Err(format!(
                            "illegal argument `{text}`: the slider `{label}` reads `{name}`"
                        ));
                    }
                }
            }
            Ok(())
        })
    }

    /// `GeoElement.hasChildren`: an algorithm reads the object. An end, a step
    /// or a speed of a slider that is an expression with the object is one,
    /// also while the document has only its text; the name alone is none.
    pub(super) fn has_algorithm_child(&self, target: Id) -> bool {
        let c = &self.construction;
        if c.is_slider_input(target) || c.algorithm_dependents(target).next().is_some() {
            return true;
        }
        let name = c.label(target);
        c.ids()
            .filter(|&id| id != target && c.has_slider_track(id))
            .any(|id| {
                self.slider_input_texts(id)
                    .iter()
                    .flatten()
                    .any(|text| text.trim() != name && reads_name(c, text, name))
            })
    }

    /// The lower end, the upper end, the increment and the speed of the
    /// slider `prev` as the export writes them: the live expressions come
    /// before those of the file. A step the reader of a file made automatic
    /// (it was undefined then) is no text any more, as in the `<animation>`
    /// tag the reference writes after that read.
    fn slider_input_texts(&self, prev: Id) -> [Option<String>; 4] {
        let old = &self.construction;
        let label = old.label(prev);
        let file = self
            .label_presentation
            .slider_animation
            .get(label)
            .or_else(|| self.saved_style(label)?.animation.as_deref());
        let [min, max] = old.slider_bound_sources(prev);
        let step = old.slider_step_source(prev).or_else(|| {
            file.and_then(|saved| saved.step.as_deref())
                .filter(|_| !old.automatic_option(prev))
        });
        let speed = old
            .slider_speed_source(prev)
            .or_else(|| file.and_then(|saved| saved.speed.clone()));
        [min, max, step.map(str::to_owned), speed]
    }

    /// Whether `Construction.replace` of the reference moves the command of
    /// the root point `target` behind the second entry of that point before
    /// it replaces it.
    ///
    /// Desktop 112919f, measured for the third point of `Roots(f, 1, b)`
    /// that a file read without a root (`b` 2, 4 and 7), beside the speed
    /// `d = Slider(0, 5, 0.1, k x(C))` and beside the lower end
    /// `d = Slider(k x(C), 10)`. With `k` made behind the command, `C = 2`
    /// and `C = true` are refused and leave another construction
    /// ([`Self::root_detached_by_refusal`]), and `C = (3, 2)` is the typed
    /// point. With `k` made before the command, or an input that names `C`
    /// alone (`x(C)` as speed, increment or lower end), the refusal changes
    /// nothing and the typed point has no value
    /// (`unread_root_redefinition`). The reference files give the reason
    /// for the order:
    ///
    /// * `Construction.replace` calls `prepareReplace` before it takes the
    ///   XML it restores after a failure (`oldXML`), and `prepareReplace`
    ///   ends in `updateConstructionOrder(oldGeo, newGeo)`. The new object
    ///   has the index `ceList.size()`, so `oldGeo` is moved to
    ///   `min(oldGeo.getMaxConstructionIndex(), maxPredIndex)`.
    /// * For an output that is `AlgoElement.getMaxConstructionIndex`: one
    ///   less than the lowest index of the algorithms that read an output.
    ///   The number of a speed or of an end is in no construction list, so
    ///   its index is the highest index of its inputs
    ///   (`AlgoElement.getConstructionIndex`). `C` itself has the index of
    ///   the command; an input made behind the command has a higher one,
    ///   and only then is there room to move.
    /// * The point is listed a second time right behind the command
    ///   (`Construction::is_twice_listed_root`), so the move puts the
    ///   command behind that entry: the XML has the free element of `C`
    ///   before the command, and the typed coordinates are no longer read
    ///   before those of a second element.
    ///
    /// The guard is as narrow as what was measured: the point is listed
    /// twice, undefined, read by sliders only, no upper end or increment
    /// reads it, and every lower end and speed that reads it names an object
    /// made behind it that is no output of its command. Another reader, a
    /// defined point, or an input of the outputs and earlier objects alone
    /// keep what they had.
    pub(super) fn root_moved_by_later_input(&self, target: Id) -> bool {
        !self.construction.value(target).is_defined() && self.later_input_moves_root(target)
    }

    /// [`Self::root_moved_by_later_input`] without its condition on the value
    /// of the point: the order of the construction alone, which is the same
    /// for a twice listed root that has its root again
    /// ([`Self::root_copied_by_refusal`]).
    pub(super) fn later_input_moves_root(&self, target: Id) -> bool {
        let c = &self.construction;
        if !c.is_twice_listed_root(target) || !c.read_only_by_sliders(target) {
            return false;
        }
        let name = c.label(target);
        let command = c.output_owner(target).unwrap_or(target);
        let late = |text: &str| {
            expr::expression_names(text).into_iter().any(|token| {
                c.resolve_label(token).is_some_and(|input| {
                    input.index() > target.index()
                        && c.output_owner(input).unwrap_or(input) != command
                })
            })
        };
        let mut moved = false;
        for prev in c.ids().filter(|&id| id != target && c.has_slider_track(id)) {
            let [min, max, step, speed] = self.slider_input_texts(prev);
            if [max, step]
                .iter()
                .flatten()
                .any(|text| reads_name(c, text, name))
            {
                return false;
            }
            for text in [min, speed].iter().flatten() {
                if !reads_name(c, text, name) {
                    continue;
                }
                if !late(text.as_str()) {
                    return false;
                }
                moved = true;
            }
        }
        moved
    }

    /// The typed form of what `target` is after the slider check
    /// ([`Self::check_slider_inputs`]) refused `line` for it, a free point
    /// without a value, or `None` where the refusal changes nothing
    /// ([`Self::root_moved_by_later_input`]).
    ///
    /// Desktop 112919f, measured with `C = 2` and `C = true`: "Redefinition
    /// failed" both times, and the reference restores the XML it took after
    /// the move. `C` is independent and undefined, and the command stays
    /// behind it with its other points (`a0="A" a1="" a2=""` for `b = 4`,
    /// an undefined `A` for `b = 2`, `A` and `B` with their roots for
    /// `b = 7`); the speed is still `k * x(C)`. `Log::with_root_detached`
    /// writes that journal. What the read of that XML makes of the command
    /// was measured, not derived: the handler is not among the reference
    /// files.
    pub(super) fn root_detached_by_refusal(&self, target: Id, line: &str) -> Option<String> {
        if !self.root_moved_by_later_input(target) {
            return None;
        }
        // The same line `unread_root_redefinition` writes for a typed point
        // while the root is lost; it is never its own replacement.
        let free = format!("{} = $point(?, ?)", self.construction.label(target));
        (line.trim() != free).then_some(free)
    }

    /// The coordinates of the free point that a refusal of the slider check
    /// ([`Self::check_slider_inputs`]) leaves beside the root point `target`,
    /// or `None` where the refusal changes nothing.
    ///
    /// Desktop 112919f, measured with `SetValue(b, 2)`, 4 or 7, save and
    /// reload, `SetValue(b, 10)`, then `C = 2` or `C = true`, beside the
    /// speed and the lower end `k x(C)` with `k` made behind the command:
    /// "Redefinition failed", `C` is still the third point of the command
    /// with its root, `d` still reads `C`, and a free point `C_{1}` with the
    /// coordinates of `C` stands before the command.
    ///
    /// The reason is the one of [`Self::root_moved_by_later_input`]: the
    /// point is listed twice since the file was read, `prepareReplace` moved
    /// the command behind the second entry, and the XML restored after the
    /// failure has a free element `C` with the coordinates of that time
    /// before the command. Here the command has all its roots, so
    /// `AlgoRootsPolynomial.setLabels` names its third point `C` as well and
    /// `GeoElement.setLabel` moves the object that holds the name out of the
    /// way (`doRenameLabel(getFreeLabel(...))`, an indexed label). With an
    /// undefined `C` the command had no point to name, and the free one kept
    /// the label ([`Self::root_detached_by_refusal`]).
    ///
    /// The guard is the measured one: the order of the undefined case, and a
    /// point that has finite coordinates.
    pub(super) fn root_copied_by_refusal(&self, target: Id) -> Option<(f64, f64)> {
        let geo_kernel::Value::Point { x, y } = self.construction.value(target) else {
            return None;
        };
        (x.is_finite() && y.is_finite() && self.later_input_moves_root(target)).then_some((x, y))
    }

    pub(super) fn replace_slider_inputs(&mut self, previous: ReplacedInputs) {
        let c = self.construction();
        let kind = c.kind(previous.target);
        // AlgebraProcessor sets compatible independent values in place.
        if previous.free
            && c.def(previous.target).is_free()
            && (previous.kind == kind || previous.kind.is_number() && kind.is_number())
        {
            return;
        }
        for (id, inputs) in previous.sliders {
            let mut style = self.construction.appearance(id).clone();
            let label = self.construction.label(id).to_owned();
            style.detached_slider = (inputs != DetachedSlider::default()).then(|| Box::new(inputs));
            if !self.fit_appearance(&label, &mut style) {
                style = self.construction.appearance(id).clone();
                style.detached_slider = None;
            }
            let edit = Property::Appearance {
                label,
                style: Box::new(style),
            };
            if let (Some(kept), _) = edit.restore(&mut self.construction) {
                self.log.record_saved_property(kept);
            }
        }
    }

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
            w.detach_vector_starts(c, kept);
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
            // A boolean endpoint has no min/max listener (only a GeoNumeric
            // registers one), so its change leaves the value outside the
            // interval until setIntervalMin/Max of the next XML read.
            || c.is_free_scalar(id)
                && c.slider_boolean_inputs(id).iter().any(Option::is_some)
                && matches!(
                    (c.slider_bounds(id), c.value(id)),
                    ([Some(lo), Some(hi)], geo_kernel::Value::Number(v))
                        if lo <= hi && (v < lo || v > hi)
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
        let mut inputs = style.detached_slider.take().expect("detached slider");
        // A slider on a formula has no slider or animation tags. Its
        // detached inputs survive only until this first file read.
        // Reinstalling an endpoint here would reject the entire undo:
        // SliderBounds can only be applied to a free number.
        if !c.is_free_scalar(id) {
            *inputs = Default::default();
        }
        let mut edits = Vec::new();
        // Old journals may still name an input that is no longer a
        // scalar. Keep its recorded value while reading the other
        // expressions, just as on paste.
        let readable = |s: &String| c.numeric_value(s).is_some();
        if inputs.bounds.iter().flatten().any(readable) {
            let mut bounds = c.slider_bound_sources(id);
            for (end, source) in bounds.iter_mut().zip(inputs.bounds) {
                if source.as_ref().is_some_and(readable) {
                    *end = source;
                }
            }
            edits.push(Property::SliderBounds {
                label: label.clone(),
                bounds,
            });
        }
        if let Some(step) = inputs.step.filter(readable) {
            // read_undo_increments will decide whether this expression
            // was absent or present and undefined. Do not select the
            // default angle step a second time here.
            edits.push(Property::RetainedSliderStep {
                label: label.clone(),
                step,
            });
        }
        if let Some(speed) = inputs.speed.filter(readable) {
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
