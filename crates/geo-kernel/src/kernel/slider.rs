//! Bounds of free numeric sliders, including expressions.

use super::angle::AngleStyle;
use super::animation::next_pretty_number;
use super::{Construction, Def, Error, Id, Value};
use crate::Kind;
use std::collections::HashSet;

/// CmdSlider chooses automatic stepping once, when evaluating its
/// arguments. A live step can later become undefined without turning
/// automatic. Keep that distinction even before an animation starts.
#[derive(Clone, Debug, Default)]
pub(super) struct SliderOptions {
    pub(super) args: [Option<String>; 2],
    pub(super) automatic: bool,
    /// An automatic angle still has an anonymous dependent step
    /// after the input of that step has been removed.
    pub(super) detached_expression: bool,
    copied: bool,
    /// The private expression of a redefined slider, also while a
    /// constant or named speed has taken its place.
    pub(super) speed_slot: Option<Id>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Bound {
    Literal(f64),
    Object(Id),
    /// An endpoint that reads the slider: no edge in the dependency order,
    /// its update resolves the slider afterwards.
    Passive(Id),
}

impl Bound {
    fn read(self, c: &Construction) -> Option<f64> {
        match self {
            Self::Literal(v) => v.is_finite().then_some(v),
            Self::Object(id) | Self::Passive(id) => match c.value(id) {
                Value::Number(v) if v.is_finite() => Some(v),
                _ => None,
            },
        }
    }

    pub(super) fn dependency(self) -> Option<Id> {
        match self {
            Self::Object(id) if super::axis::get(id).is_none() => Some(id),
            _ => None,
        }
    }

    pub(super) fn exists_before(self, len: usize) -> bool {
        match self {
            Self::Object(id) | Self::Passive(id) => {
                id.index() < len || super::axis::get(id).is_some()
            }
            Self::Literal(_) => true,
        }
    }
}

impl Construction {
    /// Active lower and upper bounds. An omitted or undefined endpoint is unbounded.
    pub fn slider_bounds(&self, id: Id) -> [Option<f64>; 2] {
        if let Some(bounds) = self.saved_slider_bounds.get(&id) {
            return bounds.map(|bound| bound.and_then(|bound| bound.read(self)));
        }
        self.sliders
            .binary_search_by_key(&id.index(), |&(owner, _, _)| owner)
            .ok()
            .map_or([None; 2], |slot| {
                let (_, min, max) = self.sliders[slot];
                [Some(min), Some(max)]
            })
    }

    /// GeoNumeric copies the independent endpoints of a replacement
    /// by value. A newly entered command can still carry their definitions.
    pub fn copied_slider_bounds(&self, id: Id) -> bool {
        self.slider_animation_options
            .get(&id)
            .is_some_and(|o| o.copied)
    }

    /// Committing a new increment drops only its detached label.
    pub(crate) fn forget_detached_step(&mut self, id: Id) {
        if let Some(inputs) = self
            .appearances
            .get_mut(&id)
            .and_then(|a| a.detached_slider.as_mut())
        {
            inputs.step = None;
            inputs.step_label = None;
        }
    }

    /// The saved endpoint values or expressions used when writing a slider.
    pub fn slider_bound_sources(&self, id: Id) -> [Option<String>; 2] {
        self.saved_slider_bounds.get(&id).map_or_else(
            || self.slider_bounds(id).map(|bound| bound.map(bound_source)),
            |bounds| {
                bounds.map(|bound| {
                    bound.map(|bound| match bound {
                        Bound::Literal(v) => bound_source(v),
                        Bound::Object(id) | Bound::Passive(id) => {
                            let label = self.label(id);
                            if label.starts_with('\0') {
                                self.construction_source(id).unwrap_or(label).to_owned()
                            } else {
                                label.to_owned()
                            }
                        }
                    })
                })
            },
        )
    }

    pub(super) fn slider_upper_bound(&self, id: Id) -> Option<Bound> {
        match self.saved_slider_bounds.get(&id) {
            Some(bounds) => bounds[1],
            None => self.slider_bounds(id)[1].map(Bound::Literal),
        }
    }

    /// Whether both endpoints of the slider `id` exist, whatever their values
    /// (`OptimizerNumeric.hasBounds` checks the endpoint objects).
    pub fn has_slider_bounds(&self, id: Id) -> bool {
        if let Some(bounds) = self.saved_slider_bounds.get(&id) {
            return bounds.iter().all(Option::is_some);
        }
        self.sliders
            .binary_search_by_key(&id.index(), |&(owner, _, _)| owner)
            .is_ok()
    }

    /// A pasted slider can lose one or both endpoints when the
    /// destination lacks their inputs. Its step and speed still exist.
    pub fn has_slider_track(&self, id: Id) -> bool {
        self.slider_default_slot(id).is_some() || self.has_slider_bounds(id)
    }

    pub(super) fn remember_slider_slot(&mut self, id: Id) {
        let next = self.slider_default_slots.len();
        self.slider_default_slots.entry(id).or_insert(next);
    }

    /// The finite interval used when sampling a locus on a slider.
    pub fn slider_interval(&self, id: Id) -> Option<(f64, f64)> {
        let [min, max] = self.slider_bounds(id);
        Some((min?, max?))
    }

    /// Writes the value of the free number `id`, as a drag or a slider
    /// sample does (`GeoNumeric.setValue`).
    pub(crate) fn set_free_number(&mut self, id: Id, value: f64) {
        self.defs[id.0] = free_scalar(self.defs[id.0], value);
        self.values[id.0] = if value.is_nan() {
            Value::Undefined
        } else {
            Value::Number(value)
        };
    }

    /// Replaying a deletion must not count as a new assignment.
    /// GeoNumeric.resolveMinMax leaves the number unchanged whenever
    /// either endpoint is undefined. A later assignment still clamps.
    pub(crate) fn retain_slider_value(&mut self, id: Id, value: f64) -> Result<(), String> {
        if !self.is_free_scalar(id) || !self.has_slider_bounds(id) || !value.is_finite() {
            return Err("a retained value needs a free slider and a finite number".into());
        }
        if self.slider_interval(id).is_some() || self.clamp_slider(id, value) == value {
            // An XML read can have clipped the value to the new minimum
            // or a redefinition can have restored both ends.
            self.set_number(id, value).map_err(|e| e.to_string())?;
        } else {
            self.reset_replay_flags();
            crate::expr::forget_decimal(self, id);
            self.remove_construction_source(id);
            self.cell_inputs.remove(&id);
            self.set_free_number(id, value);
            self.set_animation_position(id, value);
            self.propagate(id);
        }
        Ok(())
    }

    pub(super) fn clamp_slider(&self, id: Id, value: f64) -> f64 {
        clamp(value, self.slider_bounds(id))
    }

    pub(crate) fn restore_slider_bounds(
        &mut self,
        id: Id,
        bounds: [Option<&str>; 2],
    ) -> Result<(), String> {
        // a free angle takes an interval too (`GeoAngle` is a `GeoNumeric`)
        let Some(value) = self.defs.get(id.index()).and_then(Def::free_scalar) else {
            return Err("slider bounds need a free number".into());
        };
        let checkpoint = self.checkpoint();
        let mut restored = [None; 2];
        for (slot, source) in restored.iter_mut().zip(bounds) {
            if let Some(source) = source {
                let mut bound = self.slider_bound(Some(id), source);
                if bound.is_err() {
                    // `a12` was `a1 * 2` when the slider `a` was typed
                    let own = self.labels[id.0].clone();
                    self.by_label.remove(&own);
                    bound = self.slider_bound(Some(id), source);
                    self.by_label.insert(own, id);
                }
                match bound {
                    Ok(bound) => *slot = Some(bound),
                    Err(error) => {
                        self.discard_since(checkpoint);
                        return Err(error);
                    }
                }
            }
        }
        // Reading a pasted slider may remove both endpoints if neither
        // expression has a meaning in the destination construction.
        if restored.iter().all(Option::is_none) && !self.has_slider_bounds(id) {
            return Err("slider has no saved endpoints".into());
        }
        let detached = self
            .appearance(id)
            .detached_slider
            .is_some()
            .then(|| self.slider_bound_sources(id));
        let old_bounds = self.slider_bounds(id);
        let old_value = match self.values[id.index()] {
            Value::Number(v) => v,
            _ => f64::NAN,
        };
        let old_parents: Vec<_> = self.slider_bound_parents(id).collect();
        let parents: Vec<_> = bound_parents(restored).collect();
        if parents
            .iter()
            .any(|&parent| self.dependency_needs_reorder(parent, id))
        {
            let result = self.locus_order_inputs().and_then(|loci| {
                self.replacement_order(&[(id, parents.clone())].into(), &loci, self.len())
            });
            match result {
                Ok(order) => {
                    self.install_replacement_order(order);
                }
                Err(error) => {
                    self.discard_since(checkpoint);
                    return Err(error.into());
                }
            }
        }
        if let Some(previous) = detached {
            if let Some(inputs) = self
                .appearances
                .get_mut(&id)
                .and_then(|a| a.detached_slider.as_mut())
            {
                for (i, end) in inputs.bounds.iter_mut().enumerate() {
                    if previous[i].as_deref() != bounds[i] {
                        *end = None;
                    }
                }
            }
        }
        for parent in old_parents {
            self.children[parent.0].remove(id);
        }
        for parent in parents {
            self.children[parent.0].insert(id);
        }
        self.saved_slider_bounds.insert(id, restored);
        if restored.iter().all(Option::is_some) {
            self.remember_slider_slot(id);
        }
        let [min, max] = self.slider_bounds(id);
        // An animation goes on from the value the bounds set last: the
        // reference sets the lower end, then the upper one, and each sets
        // the number again in an ordered interval
        // (`GeoNumeric.resolveMinMax`) or leaves it undefined in a reversed
        // one, without touching the animation.
        let mut position = None;
        if let ([Some(_), Some(old_max)], Some(min), Some(max)) = (old_bounds, min, max) {
            let mut value = old_value;
            for [lo, hi] in [[min, old_max], [min, max]] {
                if lo <= hi {
                    let from = if value.is_nan() { 1.0 } else { value };
                    value = clamp(from, [Some(lo), Some(hi)]);
                    position = Some(value);
                } else {
                    value = f64::NAN;
                }
            }
        }
        // A reversed interval leaves `position` empty: the number is then
        // undefined and the animation is not touched (`GeoNumeric.setUndefined`).
        if let Some(position) = position {
            self.set_animation_position(id, position);
        }
        if min.zip(max).is_some_and(|(min, max)| min > max) {
            self.clear_angle_sweep(id);
            self.values[id.index()] = Value::Undefined;
            self.propagate(id);
        } else if matches!(self.defs[id.0],Def::AngleObject(d) if d.is_free() && d.style!=AngleStyle::Unbounded)
            && min.is_some()
            && max.is_some()
            && old_value.is_finite()
        {
            // The XML reader installs the lower endpoint, then the
            // upper one. With two literals the second call takes the
            // sweep limited by the lower endpoint alone. A subsequent
            // update of either live bound resolves both limits again.
            let upper = if bounds
                .into_iter()
                .flatten()
                .all(|text| self.constant_numeric_argument(text))
            {
                None
            } else {
                max
            };
            let next = clamp(old_value, [min, upper]);
            self.set_number(id, next).map_err(|e| e.to_string())?;
        } else if old_value.is_finite()
            && min.is_some()
            && max.is_some()
            && clamp(value, [min, max]).to_bits() != value.to_bits()
        {
            // GeoNumeric.resolveMinMax needs two active ends. A dead
            // slider can still carry its previous definition.
            self.set_number(id, value).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub(super) fn install_redefined_slider_bounds(
        &mut self,
        id: Id,
        bounds: [Option<Bound>; 2],
        old_max: Option<Bound>,
    ) -> bool {
        let bounds = bounds.map(|bound| match bound {
            Some(Bound::Object(input)) if self.label(input).starts_with('\0') => self
                .construction_source(input)
                .and_then(|src| crate::expr::independent_number(self, src))
                .map(Bound::Literal)
                .or(bound),
            _ => bound,
        });
        let mut requires_replay = false;
        // CmdSlider sets the lower endpoint first. That can make the
        // slider undefined before the upper endpoint brings it back.
        if old_max.is_some() {
            self.saved_slider_bounds.insert(id, [bounds[0], old_max]);
            if self.update_slider_bounds(id) {
                self.propagate(id);
                requires_replay = self.last_update_requires_replay;
            }
        }
        self.saved_slider_bounds.insert(id, bounds);
        self.update_slider_bounds(id);
        requires_replay
    }

    pub(super) fn copy_redefined_slider_animation(&mut self, id: Id, replacement: SliderOptions) {
        if let Some(appearance) = self.appearances.get_mut(&id) {
            appearance.detached_slider = None;
        }
        let [step, speed] = replacement.args;
        // The intermediate anonymous expression created by CmdSlider
        // is still a child for label allocation. Only keep its removable
        // point inputs. A set bounds this by the number of outputs.
        let previous_speed = self.slider_speed_source(id);
        for text in step
            .as_deref()
            .into_iter()
            .chain(speed.as_ref().and(previous_speed.as_deref()))
        {
            self.keep_slider_inputs(text);
        }
        // GeoElement.setBasicVisualStyle copies the value of the step
        // after both endpoint cascades, even when the new command gave
        // an expression. GeoNumeric copies the automatic flag separately.
        // An existing fixed increment can have become NaN or infinite
        // since it was entered. It remains fixed until the XML read.
        let fixed = match step.as_deref() {
            Some(_) if replacement.automatic => None,
            Some(source) => self.numeric_value(source),
            None => self.fixed_slider_step(id),
        };
        if let Some(style) = self.slider_styles.get_mut(&id) {
            style.step = fixed.filter(|v| v.is_finite());
            style.step_expression = None;
        }
        let options = self.slider_animation_options.entry(id).or_default();
        options.copied = true;
        options.detached_expression = false;
        options.automatic = fixed.is_none();
        options.args[0] = fixed.map(bound_source);
        // Speed is still a live NumberValue. An animation that already
        // exists must pick up the replacement too, including after load.
        if let Some(animation) = self.animations.get_mut(&id) {
            animation.auto_step = fixed.is_none();
            if let Some(value) = fixed {
                animation.step = value;
            }
        }
        if let Some(source) = speed {
            // A refused speed leaves the previous speed and its XML
            // intact. Do not write an option the animation did not take.
            if !self.animations.contains_key(&id) || self.replace_slider_speed(id, &source).is_ok()
            {
                self.slider_animation_options.entry(id).or_default().args[1] = Some(source);
            }
        }
    }

    /// CmdSlider and AnimationStepModel evaluate a coordinate such as
    /// x(B) as an anonymous dependent number. While it exists, the output
    /// B can become undefined but cannot give up its label.
    pub fn keep_slider_inputs(&mut self, text: &str) {
        if crate::expr::plain_number(text).is_some() {
            return;
        }
        for parent in crate::expr::argument_parents(self, text) {
            if matches!(
                self.def(parent),
                Def::Analysis(super::AnalysisDef::Root { .. }) | Def::IntersectBoundary(_)
            ) {
                self.transient_slider_inputs.insert(parent);
            }
        }
    }

    /// Coalescing adjacent dialog edits must not drop an earlier
    /// speed whose anonymous number kept a removable output alive.
    pub fn speed_keeps_output(&self, id: Id) -> bool {
        !self.transient_slider_inputs.is_empty()
            && self.animation_speed_object(id).is_some_and(|object| {
                self.label(object).starts_with("\0speed")
                    && self
                        .reads(object)
                        .iter()
                        .any(|parent| self.transient_slider_inputs.contains(parent))
            })
    }

    /// The XML snapshot reconstructs only readers still used by a slider.
    /// Drop the labels held solely by an earlier, replaced expression.
    pub fn forget_transient_slider_inputs(&mut self) -> bool {
        let held = std::mem::take(&mut self.transient_slider_inputs);
        if held.is_empty() {
            return false;
        }
        let mut active = std::collections::BTreeSet::new();
        for id in self.ids().filter(|&id| self.has_slider_bounds(id)) {
            let speed = self.slider_speed_source(id);
            let sources = self
                .slider_step_source(id)
                .into_iter()
                .chain(speed.as_deref());
            for source in sources {
                if crate::expr::plain_number(source).is_none() {
                    active.extend(
                        crate::expr::argument_parents(self, source)
                            .into_iter()
                            .filter(|parent| held.contains(parent)),
                    );
                }
            }
        }
        let speeds: std::collections::BTreeSet<_> = self
            .animations
            .values()
            .filter_map(|a| a.speed_object)
            .collect();
        for input in &held {
            for object in self.children[input.0].iter() {
                if self.label(object).starts_with("\0speed")
                    && self.children[object.0].is_empty()
                    && !speeds.contains(&object)
                {
                    self.retired_speed_readers.insert(object);
                }
            }
        }
        self.transient_slider_inputs = active;
        held.into_iter().fold(false, |released, id| {
            let label = self.label(id).to_owned();
            crate::script::free_label_for(self, &label) || released
        })
    }

    /// Explicit step and speed expressions from the slider command.
    pub fn slider_animation_options(&self, id: Id) -> [Option<&str>; 2] {
        self.slider_animation_options
            .get(&id)
            .map_or([None; 2], |options| {
                options.args.each_ref().map(|arg| arg.as_deref())
            })
    }

    /// The command or editor explicitly chose the automatic increment.
    /// This overrides a fixed increment in the original file.
    pub fn automatic_option(&self, id: Id) -> bool {
        self.slider_animation_options
            .get(&id)
            .is_some_and(|o| o.automatic)
    }

    /// AnimationStepModel shows the angle for a literal or for a free
    /// number that lost its label, and a blank for a dependent object.
    pub fn detached_angle_step(&self, id: Id) -> bool {
        self.slider_animation_options
            .get(&id)
            .is_some_and(|o| o.automatic && o.detached_expression)
    }

    /// The former step no longer supplies a value, but its parent
    /// algorithm still distinguishes it from an independent literal.
    pub fn automatic_angle_expression(&self, id: Id) -> Option<&str> {
        if self.kind(id) != Kind::Angle || !self.automatic_option(id) {
            return None;
        }
        let source = self.slider_animation_options(id)[0]
            .or(self.slider_style(id).step_expression.as_deref())?;
        let name = crate::script::ungroup(source.trim());
        // The script reader represents an independent undefined
        // scalar (e.g. u = ?) as an expression with no inputs.
        if self.id(name).is_some_and(|step| {
            self.is_free_scalar(step)
                || matches!(self.def(step), Def::Expr(_)) && self.reads(step).is_empty()
        }) || self.constant_numeric_argument(source)
        {
            return None;
        }
        Some(source)
    }

    pub(crate) fn detach_automatic_angle_step(&mut self, id: Id) {
        self.set_slider_increment(id, None);
        let options = self.slider_animation_options.entry(id).or_default();
        options.args[0] = None;
        options.detached_expression = true;
    }

    /// The expression to keep on file, unless this slider was given
    /// an automatic increment. A saved style can supply the expression
    /// without any Slider command in the construction.
    pub fn slider_step_source(&self, id: Id) -> Option<&str> {
        if self.automatic_option(id) {
            return None;
        }
        self.slider_animation_options(id)[0].or(self.slider_style(id).step_expression.as_deref())
    }

    /// A replacement hides the old label while its definition is
    /// checked. Step and speed are read from the previous value. They
    /// are not parents of the definition. Expose that label only for
    /// this read, before creating the new object or checking its ends.
    pub(crate) fn slider_option_value(&mut self, name: &str, source: &str) -> Option<f64> {
        let Some(old) = self.replacement_target.filter(|&id| {
            self.label(id) == name
                && self.def(id).free_scalar().is_some()
                && self.id(name).is_none()
        }) else {
            return self.numeric_value(source);
        };
        self.by_label.insert(name.to_owned(), old);
        let value = self.numeric_value(source);
        self.by_label.remove(name);
        value
    }

    pub(crate) fn set_slider_animation_options(&mut self, id: Id, args: &[&str], automatic: bool) {
        if !args.is_empty() {
            let options = self.slider_animation_options.entry(id).or_default();
            options.automatic = automatic;
            options.detached_expression = false;
            for (option, &arg) in options.args.iter_mut().zip(args) {
                *option = Some(arg.to_owned());
            }
        }
        for arg in args {
            self.keep_slider_inputs(arg);
            self.show_named_outputs(arg);
        }
    }

    fn slider_bound(&mut self, owner: Option<Id>, source: &str) -> Result<Bound, String> {
        if matches!(crate::script::ungroup(source), "?" | "NaN") {
            return Ok(Bound::Literal(f64::NAN));
        }
        if let Some(v) = crate::expr::plain_number(source).filter(|v| !v.is_nan()) {
            return Ok(Bound::Literal(v));
        }
        if let Some(owner) = owner.filter(|&id| source == self.label(id)) {
            return Ok(Bound::Passive(owner));
        }
        let id = if let Some(id) = self.resolve_label(source) {
            id
        } else {
            let mut label = format!("\0bound{}", self.len());
            if !crate::expr::argument_object(self, source, &label, Kind::Number) {
                // a command that reads geometry in place: `Distance(A, (0, 0))`
                label = crate::script::saved_argument(self, source, 0)
                    .ok()
                    .filter(|label| label.starts_with('\0'))
                    .ok_or("endpoint is not a supported number expression")?;
            }
            let id = self.id(&label).expect("the bound was just added");
            self.remember_construction_source(id, source);
            id
        };
        // an angle endpoint, `0°`, bounds an angle slider (`GeoAngle` is a
        // `GeoNumberValue`)
        if !matches!(self.kind(id), Kind::Number | Kind::Angle) {
            return Err("endpoint is not a number".into());
        }
        let Some(owner) = owner else {
            return Ok(Bound::Object(id));
        };
        let mut seen = HashSet::new();
        let mut parents = vec![id];
        let mut remaining = super::MAX_REDEFINITION_EDGES;
        while let Some(parent) = parents.pop() {
            if parent == owner {
                // The live expression can be read during a set. A listener
                // edge here would make a cycle in the construction graph, so
                // the endpoint notifies the slider after its own update
                // (`Construction::resolve_passive_sliders`). A file's
                // endpoint pass registers it the same way
                // (`ConsElementXMLHandler.processMinMaxList`).
                return Ok(Bound::Passive(id));
            }
            if seen.insert(parent) {
                let reads = self.reads(parent);
                let endpoint_parents = self.slider_bound_parents(parent);
                remaining = remaining
                    .checked_sub(1 + reads.len())
                    .ok_or("slider endpoint exceeds the dependency budget")?;
                parents.extend(reads);
                for endpoint in endpoint_parents {
                    remaining = remaining
                        .checked_sub(1)
                        .ok_or("slider endpoint exceeds the dependency budget")?;
                    parents.push(endpoint);
                }
            }
        }
        Ok(Bound::Object(id))
    }

    /// Adds a numeric slider with live endpoint expressions (`CmdSlider`).
    /// The command transaction rolls back hidden endpoint objects on error.
    pub(crate) fn add_expression_slider(
        &mut self,
        label: &str,
        [min, max]: [&str; 2],
    ) -> Result<Id, String> {
        let owner = self.replacement_target;
        let bounds = [
            self.slider_bound(owner, min)?,
            self.slider_bound(owner, max)?,
        ];
        // `Slider(0°, 360°)` makes an angle (`CmdSlider`: an endpoint that is a
        // `GeoAngle`), with the unbounded style a free angle has.
        let angle = bounds.iter().any(|&bound| match bound {
            Bound::Object(id) | Bound::Passive(id) => self.kind(id) == Kind::Angle,
            Bound::Literal(_) => false,
        });
        let def = if angle { Def::Angle } else { Def::Number };
        let id = self.add(label, def(0.0)).map_err(|e| e.to_string())?;
        self.saved_slider_bounds.insert(id, bounds.map(Some));
        for parent in self.slider_bound_parents(id) {
            if let Some(children) = self.children.get_mut(parent.0) {
                children.insert(id);
            }
        }
        self.remember_slider_slot(id);
        self.update_slider_bounds(id);
        Ok(id)
    }

    pub(super) fn slider_bound_parents(&self, id: Id) -> impl Iterator<Item = Id> + use<> {
        bound_parents(
            self.saved_slider_bounds
                .get(&id)
                .copied()
                .unwrap_or([None; 2]),
        )
    }

    // GeoAngle.setUndefined also clears the raw sweep. This happens
    // when the endpoints cross. A direct SetValue later writes a new
    // sweep and applies the two limits in their usual order.
    fn clear_angle_sweep(&mut self, id: Id) {
        if self.kind(id) == Kind::Angle {
            self.defs[id.0] = free_scalar(self.defs[id.0], f64::NAN);
        }
    }

    /// `GeoNumeric.resolveMinMax` cascades only when the slider value changes.
    pub(super) fn update_slider_bounds(&mut self, id: Id) -> bool {
        let [Some(min), Some(max)] = self.slider_bounds(id) else {
            return false;
        };
        let old = self.values[id.0];
        let value = if min <= max {
            let from = self.number(id).unwrap_or(1.0);
            let value = match self.defs[id.0] {
                Def::AngleObject(d) if d.is_free() && d.style != AngleStyle::Unbounded => {
                    // resolveMinMax calls setValue even when the displayed
                    // number stays unchanged. XML then writes the new raw sweep.
                    self.defs[id.0] =
                        free_scalar(self.defs[id.0], AngleStyle::Anticlockwise.value(from));
                    d.style.value(from).clamp(min, max)
                }
                _ => {
                    let value = from.clamp(min, max);
                    self.defs[id.0] = free_scalar(self.defs[id.0], value);
                    value
                }
            };
            Value::Number(value)
        } else {
            self.clear_angle_sweep(id);
            Value::Undefined
        };
        // resolveMinMax calls setValue even when the displayed value
        // does not change. The next frame starts at the rounded value.
        if let Value::Number(value) = value {
            self.set_animation_position(id, value);
        }
        if old.identical(&value) {
            return false;
        }
        crate::expr::forget_decimal(self, id);
        self.values[id.0] = value;
        true
    }

    /// The endpoints of the slider `id` that are fixed numbers: `None` for
    /// an endpoint that names an object or an expression, or is missing.
    pub fn slider_literal_bounds(&self, id: Id) -> [Option<f64>; 2] {
        match self.saved_slider_bounds.get(&id) {
            Some(bounds) => bounds.map(|bound| match bound {
                Some(Bound::Literal(value)) => Some(value),
                _ => None,
            }),
            None => self
                .sliders
                .binary_search_by_key(&id.index(), |&(owner, ..)| owner)
                .ok()
                .map_or([None; 2], |slot| {
                    let (_, min, max) = self.sliders[slot];
                    [Some(min), Some(max)]
                }),
        }
    }

    /// The endpoints of the slider `id` that read no object, with their
    /// values: a number, or an unnamed expression such as `0°` or `pi`
    /// (`SliderModel`: `!isLabelSet() && isIndependent()`).
    pub fn slider_constant_bounds(&self, id: Id) -> [Option<f64>; 2] {
        let Some(bounds) = self.saved_slider_bounds.get(&id) else {
            return self.slider_literal_bounds(id);
        };
        bounds.map(|bound| match bound? {
            Bound::Literal(value) => Some(value),
            Bound::Object(object) | Bound::Passive(object)
                if self.label(object).starts_with('\0') && self.reads(object).is_empty() =>
            {
                match self.value(object) {
                    Value::Number(value) => Some(value),
                    _ => None,
                }
            }
            _ => None,
        })
    }

    /// `GeoNumeric.extendMinMax` with `setMaxFrom` and `setMinFrom`: a value
    /// assigned to a slider widens its literal interval to contain it, to
    /// the next 2, 5 or 10 times a power of ten (to zero when that number
    /// would cross it). An endpoint that names an object or an expression is
    /// not changeable and stays.
    pub(super) fn extend_slider_bounds(&mut self, id: Id, value: f64) {
        if let Some(bounds) = self.saved_slider_bounds.get_mut(&id) {
            for (end, bound) in bounds.iter_mut().enumerate() {
                if let Some(Bound::Literal(v)) = *bound {
                    *bound = Some(Bound::Literal(if end == 0 {
                        extended_min(v, value)
                    } else {
                        extended_max(v, value)
                    }));
                }
            }
            return;
        }
        if let Ok(slot) = self
            .sliders
            .binary_search_by_key(&id.0, |&(owner, ..)| owner)
        {
            let (owner, min, max) = self.sliders[slot];
            self.sliders[slot] = (owner, extended_min(min, value), extended_max(max, value));
        }
    }

    /// Forgets that `id` is a slider: its bounds, its placement, animation
    /// and style. `Construction.replace` installs an object redefined without
    /// a slider in the label's place. The edges from its endpoints stay:
    /// `redefine` drops those the new definition does not read.
    pub(super) fn forget_slider(&mut self, id: Id) {
        if let Some(appearance) = self.appearances.get_mut(&id) {
            appearance.detached_slider = None;
        }
        self.saved_slider_bounds.remove(&id);
        if let Ok(slot) = self
            .sliders
            .binary_search_by_key(&id.0, |&(owner, ..)| owner)
        {
            self.sliders.remove(slot);
        }
        self.slider_default_slots.remove(&id);
        self.slider_animation_options.remove(&id);
        self.slider_styles.remove(&id);
        self.slider_labels.remove(&id);
        if self
            .animations
            .remove(&id)
            .is_some_and(|animation| animation.playing)
            && !self.has_animations()
        {
            self.animation_running = false;
        }
        self.random_sliders.remove(&id);
    }

    /// Adds a slider, `Slider(min, max)` (`CmdSlider`): a free number with an
    /// interval, which `Locus(Q, slider)` runs through and which
    /// [`Construction::set_number`] keeps its value in. A new number is 0,
    /// put in the interval (`GeoNumeric.setIntervalMin` and `Max`).
    pub fn add_slider(&mut self, label: &str, min: f64, max: f64) -> Result<Id, Error> {
        if min.is_nan() || max.is_nan() {
            if min.is_infinite() || max.is_infinite() {
                return Err(Error::NotFinite);
            }
            // GeoNumeric.resolveMinMax leaves the initial value in place
            // when either endpoint is undefined.
            let id = self.add(label, Def::Number(0.0))?;
            self.saved_slider_bounds
                .insert(id, [Some(Bound::Literal(min)), Some(Bound::Literal(max))]);
            self.remember_slider_slot(id);
            return Ok(id);
        }
        if !(min.is_finite() && max.is_finite()) {
            return Err(Error::NotFinite);
        }
        let reversed = min > max;
        let value = if reversed {
            0.0
        } else {
            0.0_f64.clamp(min, max)
        };
        self.add_saved_slider(label, value, min, max)
    }

    /// Restores an existing slider with its saved value and interval.
    pub fn add_saved_slider(
        &mut self,
        label: &str,
        value: f64,
        min: f64,
        max: f64,
    ) -> Result<Id, Error> {
        // An assigned infinity leaves an infinite interval, and `a = ?` an
        // undefined value.
        if min.is_nan() || max.is_nan() {
            return Err(Error::NotFinite);
        }
        let id = self.add(
            label,
            Def::Number(if !value.is_finite() {
                0.0
            } else if min <= max {
                clamp(value, [Some(min), Some(max)])
            } else {
                value
            }),
        )?;
        if !value.is_finite() {
            self.set_free_number(id, clamp(value, [Some(min), Some(max)]));
        }
        self.sliders.push((id.0, min, max));
        self.remember_slider_slot(id);
        if min > max {
            self.values[id.0] = Value::Undefined;
        }
        Ok(id)
    }
}

/// The free number or angle `def` with the value `value`: a slider of an
/// angle stays an angle when its interval moves its value.
fn free_scalar(def: Def, value: f64) -> Def {
    match def {
        Def::Angle(_) => Def::Angle(value),
        Def::AngleObject(d) if d.is_free() => Def::AngleObject(super::angle::AngleDef {
            source: super::angle::AngleSource::Free(value),
            ..d
        }),
        _ => Def::Number(value),
    }
}

fn bound_parents(bounds: [Option<Bound>; 2]) -> impl Iterator<Item = Id> {
    bounds.into_iter().flatten().filter_map(Bound::dependency)
}

/// A literal endpoint as a saved file holds it.
fn bound_source(value: f64) -> String {
    match value {
        f64::INFINITY => "Infinity".into(),
        f64::NEG_INFINITY => "-Infinity".into(),
        value => value.to_string(),
    }
}

/// `GeoNumeric.setMinFrom`: a value below the minimum moves the minimum to
/// zero when the value's floor is positive, otherwise to minus the next
/// pretty number of its absolute value.
fn extended_min(min: f64, value: f64) -> f64 {
    if value < min {
        if value.floor() > 0.0 {
            0.0
        } else {
            -next_pretty_number(value.abs())
        }
    } else {
        min
    }
}

/// `GeoNumeric.setMaxFrom`: a value above the maximum moves the maximum to
/// zero when the value's ceiling is negative, otherwise to the next pretty
/// number.
fn extended_max(max: f64, value: f64) -> f64 {
    if value > max {
        if value.ceil() < 0.0 {
            0.0
        } else {
            next_pretty_number(value)
        }
    } else {
        max
    }
}

fn clamp(value: f64, [min, max]: [Option<f64>; 2]) -> f64 {
    if let Some(min) = min.filter(|&min| value < min) {
        min
    } else if let Some(max) = max.filter(|&max| value > max) {
        max
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use crate::{script, Value};

    #[test]
    fn redefining_a_bound_source_resolves_each_endpoint_in_order() {
        let mut c =
            crate::script::load("u = -4\nlo = u + 0\nhi = u + 3\na = Slider(lo, hi)").unwrap();
        crate::script::exec(&mut c, "u = -0.5").unwrap();
        assert_eq!(c.number(c.id("a").unwrap()), Some(1.0));
    }

    #[test]
    fn an_omitted_step_is_frozen_after_both_bounds_cascade() {
        let mut c = crate::script::load("h = 0.2\na = Slider(0, 6, h, 2)").unwrap();
        let a = c.id("a").unwrap();
        c.set_number(a, 5.0).unwrap();
        crate::script::exec(&mut c, "h = (a + 1)/10").unwrap();
        crate::script::exec(&mut c, "a = Slider(0, 2)").unwrap();
        assert_eq!(c.slider_animation_options(a)[0], Some("0.3"));
    }

    #[test]
    fn redefining_a_number_as_its_own_slider_ceiling_clamps_later_moves() {
        let mut c = script::load("a = 3\nd = 2a").unwrap();
        let [a, d] = ["a", "d"].map(|label| c.id(label).unwrap());
        assert_eq!(script::exec(&mut c, "a = Slider(0, a)").unwrap(), Some(a));
        c.set_number(a, 7.0).unwrap();
        assert_eq!(c.value(a), Value::Number(3.0));
        assert_eq!(c.value(d), Value::Number(6.0));
    }

    #[test]
    fn a_slider_outlives_the_objects_at_its_ends() {
        let source = "k = 2\nw = Slider(0, k)\nd = 2 w\nb = 2°\na = Slider(0°, b)";
        let c = script::load(source).unwrap();
        let outlives = |child: &str, parent: &str| {
            let [child, parent] = [child, parent].map(|label| c.id(label).unwrap());
            c.outlives(child, parent, &mut 100)
        };
        assert_eq!(outlives("w", "k"), Ok(true));
        assert_eq!(outlives("a", "b"), Ok(true));
        assert_eq!(outlives("d", "w"), Ok(false));
    }

    /// `Slider(0°, 180°)` makes an angle (`CmdSlider`), whose endpoints keep
    /// their degrees; an endpoint that moves its value leaves it an angle.
    #[test]
    fn a_slider_of_angles_is_an_angle_and_stays_one() {
        use crate::{Def, Kind};
        let mut c = script::load(
            "m = 3
α = Slider(0°, m, 15°)
β = 2α",
        )
        .unwrap();
        let alpha = c.id("α").unwrap();
        assert_eq!(c.kind(alpha), Kind::Angle);
        assert_eq!(
            c.slider_bound_sources(alpha),
            [Some("0°".into()), Some("m".into())]
        );
        assert_eq!(c.slider_constant_bounds(alpha), [Some(0.0), None]);
        assert_eq!(c.slider_animation_options(alpha)[0], Some("15°"));
        let style = c.slider_style(alpha);
        assert_eq!((style.width, style.fixed), (180.0, true));
        c.set_number(alpha, 2.5).unwrap();
        script::exec(&mut c, "m = 1").unwrap();
        assert_eq!(c.value(alpha), Value::Number(1.0));
        assert!(matches!(c.def(alpha), Def::Angle(_)));
        assert_eq!(c.kind(alpha), Kind::Angle);
        assert_eq!(c.value(c.id("β").unwrap()), Value::Number(2.0));
        // a number slider takes no angle increment of its own
        let c = script::load("a = Slider(0, 5)").unwrap();
        assert_eq!(c.kind(c.id("a").unwrap()), Kind::Number);
    }
}
