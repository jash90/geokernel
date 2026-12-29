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
    pub(super) copied: bool,
    /// processReplace supplied a definition after setting the double.
    /// The next file read evaluates it before applying the endpoints.
    pub(super) typed: bool,
    /// GeoNumeric.setVisualStyle copies the drawing flag and step of
    /// the previous object even when no slider interval is copied.
    /// The new algorithm has neither in its own XML.
    pub(super) inherited: Option<ScalarStyle>,
    /// The private expression of a redefined slider, also while a
    /// constant or named speed has taken its place.
    pub(super) speed_slot: Option<Id>,
    /// Last private input displaced at either end. Alternating the
    /// same two expressions must not grow their dependency subgraphs.
    pub(super) previous_bounds: [Option<Id>; 2],
    /// Ends that lost their object when it was redefined as another
    /// class. The journal line of the slider still names that object,
    /// so the file writer takes the constant kept here instead.
    pub(super) frozen: [bool; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScalarStyle {
    pub(super) drawable: bool,
    pub(super) step: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Bound {
    Literal(f64),
    Object(Id),
    /// GeoBoolean is a GeoNumberValue, but setIntervalMin/Max
    /// registers listeners only on GeoNumeric. Query the boolean's
    /// current value without scheduling a clamp when it changes.
    Boolean(Id),
    /// An endpoint that reads the slider or is computed after its formula.
    /// No edge in the dependency order. Its update resolves the slider
    /// afterwards, in the order that GeoNumeric notifies listeners.
    Passive(Id),
}

impl Bound {
    fn input(self) -> Option<Id> {
        match self {
            Self::Object(id) | Self::Passive(id) | Self::Boolean(id) => Some(id),
            Self::Literal(_) => None,
        }
    }

    fn value(self, c: &Construction) -> f64 {
        match self {
            Self::Literal(v) => v,
            Self::Object(id) | Self::Passive(id) | Self::Boolean(id) => match c.value(id) {
                Value::Number(v) => v,
                Value::Bool(v) => f64::from(u8::from(v)),
                _ => f64::NAN,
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
            Self::Object(id) | Self::Passive(id) | Self::Boolean(id) => {
                id.index() < len || super::axis::get(id).is_some()
            }
            Self::Literal(_) => true,
        }
    }
}

impl Construction {
    /// Active lower and upper bounds. An omitted or undefined endpoint is unbounded.
    pub fn slider_bounds(&self, id: Id) -> [Option<f64>; 2] {
        self.slider_bound_values(id)
            .map(|bound| bound.filter(|v| v.is_finite()))
    }

    /// The endpoint values before isIntervalMinActive/isIntervalMaxActive.
    /// Automatic stepping also reads the infinite and undefined ones.
    pub fn slider_bound_values(&self, id: Id) -> [Option<f64>; 2] {
        if let Some(bounds) = self.saved_slider_bounds.get(&id) {
            return bounds.map(|bound| bound.map(|bound| bound.value(self)));
        }
        self.sliders
            .binary_search_by_key(&id.index(), |&(owner, _, _)| owner)
            .ok()
            .map_or([None; 2], |slot| {
                let (_, min, max) = self.sliders[slot];
                [Some(min), Some(max)]
            })
    }

    /// The endpoints of the slider `id` that are booleans. GeoBoolean is a
    /// GeoNumberValue, so CmdSlider and the XML reader hand it to
    /// GeoNumeric.setIntervalMin/Max as it is. Only a GeoNumeric endpoint
    /// registers a min/max listener, hence these are absent from `reads`
    /// and a change of the boolean does not resolve the interval. Copy,
    /// deletion and the next file read have to ask for them here.
    pub fn slider_boolean_inputs(&self, id: Id) -> [Option<Id>; 2] {
        self.saved_slider_bounds
            .get(&id)
            .map_or([None; 2], |bounds| {
                bounds.map(|bound| match bound {
                    Some(Bound::Boolean(input)) => Some(input),
                    _ => None,
                })
            })
    }

    /// The ends of the slider `id` that kept a constant when their object
    /// changed class (see [`Self::freeze_slider_ends`]).
    pub fn frozen_slider_ends(&self, id: Id) -> [bool; 2] {
        self.slider_animation_options
            .get(&id)
            .map_or([false; 2], |options| options.frozen)
    }

    /// The slider ends that name `input` and cannot follow it to the class
    /// `next`, with the value each has now: a boolean end when `input`
    /// stops being a boolean, a numeric end when it stops being a number
    /// or an angle (a boolean, a vector, a text, a point, a list: only a
    /// GeoNumeric takes the listeners over in GeoNumeric.moveDependencies,
    /// 112919f). Sorted, so that the constants are made in the same order
    /// on every replay.
    pub(super) fn slider_ends_losing(&self, input: Id, next: Kind) -> Vec<(Id, usize, f64)> {
        let mut ends = Vec::new();
        for (&owner, bounds) in &self.saved_slider_bounds {
            if owner == input {
                continue;
            }
            for (end, bound) in bounds.iter().enumerate() {
                let lost = match *bound {
                    Some(Bound::Boolean(id)) => id == input && next != Kind::Boolean,
                    Some(Bound::Object(id) | Bound::Passive(id)) => {
                        id == input && !next.is_number()
                    }
                    _ => false,
                };
                if let Some(bound) = bound.filter(|_| lost) {
                    ends.push((owner, end, bound.value(self)));
                }
            }
        }
        ends.sort_unstable_by_key(|&(owner, end, _)| (owner, end));
        ends
    }

    /// Construction.replace of an object by one of another class (boolean
    /// to number or back) builds the construction from XML in which the
    /// slider no longer finds its former end: the reference (112919f)
    /// writes the old boolean as the literal `false`/`true` and the old
    /// number as its value from then on. The interval is not resolved
    /// (the value stays, even outside), no min/max listener remains, and
    /// later values of the redefined object do not reach the slider. This
    /// is what a deletion of the end leaves, with the source kept: a
    /// literal boolean is still a GeoBoolean, so the next file read cuts
    /// the value as for any boolean end.
    ///
    /// Only the `!oldGeo.hasChildren()` branch of Construction.replace
    /// does this (reference/Construction.java:1496-1528): the caller checks
    /// that no algorithm reads `input`, and [`Self::follow_slider_ends`]
    /// handles the rebuild otherwise. The literal boolean is one hidden
    /// object for each detached end, made at the same place of every
    /// replay of the redefinition; a detached end no longer names `input`,
    /// so a later class change makes no further one.
    ///
    /// The new class does not matter in that branch: `moveDependencies`
    /// is only overridden by GeoNumeric (reference/GeoNumeric.java:1725),
    /// so a number that becomes a vector, a text, a point or a list leaves
    /// its old value at the end like one that becomes a boolean.
    pub(super) fn freeze_slider_ends(
        &mut self,
        input: Id,
        ends: Vec<(Id, usize, f64)>,
        was_boolean: bool,
    ) {
        for (owner, end, value) in ends {
            let Some(current) = self
                .saved_slider_bounds
                .get(&owner)
                .and_then(|bounds| bounds[end])
                .filter(|bound| bound.input() == Some(input))
            else {
                continue;
            };
            let source = match value {
                _ if !was_boolean => None,
                1.0 => Some("true"),
                0.0 => Some("false"),
                _ => None,
            };
            let frozen = source
                .and_then(|source| {
                    let mark = self.checkpoint();
                    match self.slider_bound(None, source) {
                        Ok(bound @ Bound::Boolean(_)) => Some(bound),
                        _ => {
                            self.discard_since(mark);
                            None
                        }
                    }
                })
                .unwrap_or(Bound::Literal(value));
            if let Some(bounds) = self.saved_slider_bounds.get_mut(&owner) {
                bounds[end] = Some(frozen);
            }
            // The listener goes unless the other end or a formula of the
            // slider still reads the object.
            if matches!(current, Bound::Object(_)) && !self.reads(owner).contains(&input) {
                self.children[input.0].remove(owner);
            }
            self.slider_animation_options
                .entry(owner)
                .or_default()
                .frozen[end] = true;
        }
    }

    /// The other branch of Construction.replace (112919f): `input` has an
    /// algorithm child, so the construction is built again from XML in
    /// which the slider still names it. The end takes the class `input` has
    /// now: a number registers the min/max listener, a boolean is read
    /// without one. setIntervalMin/Max of that read resolve the interval
    /// (GeoNumeric.resolveMinMax). Returns the sliders whose value moved.
    /// No object is made here.
    pub(super) fn follow_slider_ends(&mut self, input: Id, ends: Vec<(Id, usize, f64)>) -> Vec<Id> {
        let kind = self.kind(input);
        let mut moved = Vec::new();
        for (owner, end, _) in ends {
            let Some(current) = self
                .saved_slider_bounds
                .get(&owner)
                .and_then(|bounds| bounds[end])
                .filter(|bound| bound.input() == Some(input))
            else {
                continue;
            };
            let next = match kind {
                Kind::Boolean => Bound::Boolean(input),
                // A listener made after its slider must not reorder it.
                Kind::Number | Kind::Angle if self.dependency_needs_reorder(input, owner) => {
                    Bound::Passive(input)
                }
                Kind::Number | Kind::Angle => Bound::Object(input),
                // evaluateToNumeric gives no number: the end stays undefined
                _ => continue,
            };
            if let Some(bounds) = self.saved_slider_bounds.get_mut(&owner) {
                bounds[end] = Some(next);
            }
            if matches!(next, Bound::Object(_)) {
                self.children[input.0].insert(owner);
            } else if matches!(current, Bound::Object(_)) && !self.reads(owner).contains(&input) {
                self.children[input.0].remove(owner);
            }
            if self.update_slider_bounds(owner) && !moved.contains(&owner) {
                moved.push(owner);
            }
        }
        moved
    }

    /// Whether AlgebraProcessor.evaluateToNumeric would give a GeoBoolean
    /// for this endpoint text: a boolean object or a boolean expression.
    pub fn is_boolean_slider_endpoint(&self, source: &str) -> bool {
        match self.resolve_label(source) {
            Some(id) => self.kind(id) == Kind::Boolean,
            None => crate::expr::is_boolean_argument(self, source),
        }
    }

    /// GeoNumeric copies the independent endpoints of a replacement
    /// by value. A newly entered command can still carry their definitions.
    pub fn copied_slider_bounds(&self, id: Id) -> bool {
        self.slider_animation_options
            .get(&id)
            .is_some_and(|o| o.copied)
    }

    pub(crate) fn note_slider_copy(&mut self, id: Id) {
        self.slider_animation_options.entry(id).or_default().copied = true;
    }

    /// The definition given to an existing slider by a numeric assignment.
    pub fn typed_slider_source(&self, id: Id) -> Option<&str> {
        self.slider_animation_options
            .get(&id)
            .filter(|options| options.typed)?;
        self.construction_source(id)
    }

    pub(crate) fn retain_slider_definition(&mut self, id: Id, source: &str) -> Result<(), String> {
        if !self.is_free_scalar(id)
            || !self.has_slider_track(id)
            || !(source == "NaN"
                || crate::expr::plain_number(source).is_some()
                || crate::expr::independent_number(self, source).is_some())
        {
            return Err("a retained slider definition needs a free slider and a constant".into());
        }
        self.remember_construction_source(id, source);
        self.slider_animation_options.entry(id).or_default().typed = true;
        if self.kind(id) == Kind::Number {
            crate::expr::record_slider_literal(self, id, source);
            self.propagate(id);
        }
        Ok(())
    }

    /// GeoNumeric.needsAnimationAttributes for an independent number
    /// with a definition. A named or explicit speed is an object too.
    pub fn omit_slider_animation(&self, id: Id) -> bool {
        self.typed_slider_source(id).is_some()
            && !matches!(self.slider_bounds(id), [Some(min),Some(max)] if min<max)
            && self.slider_speed_source(id).is_none()
            && self.animation(id).is_none()
    }

    /// Drawing inherited from the scalar preceding an algorithm
    /// replacement, before a fresh XML read makes a new object.
    pub fn inherited_scalar_drawing(&self, id: Id) -> Option<bool> {
        self.slider_animation_options
            .get(&id)?
            .inherited
            .map(|style| style.drawable)
    }

    pub(super) fn scalar_style_before_replacement(&self, id: Id, def: Def) -> Option<ScalarStyle> {
        let old = self.def(id);
        if !matches!(
            old,
            Def::Number(_) | Def::Angle(_) | Def::Expr(_) | Def::Distance(..)
        ) || !matches!(
            def,
            Def::Number(_) | Def::Angle(_) | Def::Expr(_) | Def::Distance(..)
        ) || !old.kind().is_number()
            || !def.kind().is_number()
        {
            return None;
        }
        let inherited = self
            .slider_animation_options
            .get(&id)
            .and_then(|o| o.inherited);
        let track = self.has_slider_bounds(id);
        if inherited.is_none() && !track {
            // Independent values use GeoNumeric.set. A dependent
            // angle, on the other hand, can inherit a numeric
            // algorithm's automatic flag even with no track.
            if old.is_free() && def.is_free()
                || old.kind() == Kind::Number && def.kind() == Kind::Number && !def.is_free()
            {
                return None;
            }
        }
        let step = inherited.map_or_else(
            || {
                self.fixed_slider_step(id).or_else(|| {
                    (old.kind() == Kind::Angle && !self.automatic_option(id))
                        .then_some(std::f64::consts::PI / 180.0)
                })
            },
            |style| style.step,
        );
        Some(ScalarStyle {
            drawable: old.kind() == Kind::Number
                && (track || inherited.is_some_and(|s| s.drawable)),
            step,
        })
    }

    /// An undo step reads the expression first. It determines the numeric
    /// class even if the old element tag names the other class. A live
    /// endpoint then gets its turn when its parent is updated.
    pub(crate) fn read_slider_definition(&mut self, id: Id) {
        if let Some(options) = self.slider_animation_options.get_mut(&id) {
            options.inherited = None;
        }
        let Some(source) = self.typed_slider_source(id) else {
            return;
        };
        let Some(old) = self.def(id).free_scalar() else {
            return;
        };
        let undefined = source == "NaN" || self.input_box_number(source).is_some_and(f64::is_nan);
        let angle = crate::expr::is_angle_expression(self, source);
        let raw = crate::expr::plain_number(source)
            .or_else(|| crate::expr::independent_number(self, source))
            .unwrap_or(old);
        let bounds = self.slider_bounds(id);
        let active = matches!(bounds,[Some(lo),Some(hi)] if lo<=hi);
        let live = self.slider_bound_parents(id).next().is_some();
        let omitted = self.omit_slider_animation(id);
        let kind_changed = angle != (self.kind(id) == Kind::Angle);
        // An angle writes its implicit increment to the animation
        // tag in radians. A numeric object resulting from the read
        // keeps this increment even though its default is automatic.
        let angle_step = (kind_changed && !angle && !omitted && self.has_slider_track(id))
            .then(|| self.default_slider_step(id))
            .flatten();
        let pending = self.slider_animation_options.entry(id).or_default();
        pending.typed = false;
        if let Some(step) = angle_step.filter(|_| pending.args[0].is_none() && !pending.automatic) {
            pending.args[0] = Some(step.to_string());
        }
        if omitted {
            pending.args[0] = None;
            pending.automatic = !angle;
        }
        // An inactive MyDouble is omitted from <slider>. The caller
        // supplies the endpoint implied by <show> on this XML read.
        if pending.copied {
            if let Some(ends) = self.saved_slider_bounds.get_mut(&id) {
                for end in ends {
                    if matches!(end, Some(Bound::Literal(value)) if !value.is_finite()) {
                        *end = None;
                    }
                }
            }
        }
        if kind_changed {
            pending.copied = true;
            self.defs[id.0] = if angle {
                Def::Angle(old)
            } else {
                Def::Number(old)
            };
            self.retype_readers(id, true);
        }
        let value = if undefined && live && active {
            clamp(1.0, bounds)
        } else if active {
            clamp(raw, bounds)
        } else if bounds.iter().any(Option::is_none) {
            // With a lost active endpoint the new expression is
            // evaluated again, without the previous clipping.
            raw
        } else {
            old
        };
        // The lower bound is installed first. It can already have
        // clipped the constant before a reversed upper bound is read.
        let clipped_first = matches!(bounds,[Some(lo), Some(hi)] if lo>hi && raw<lo && old==lo);
        if clipped_first || active && (undefined || raw.to_bits() != value.to_bits()) {
            self.remove_construction_source(id);
            crate::expr::forget_decimal(self, id);
        } else if active {
            // GeoNumeric.resolveMinMax sets the double even when it
            // restores the unchanged expression afterwards.
            crate::expr::forget_decimal(self, id);
        } else if kind_changed && !angle && !undefined {
            // With no active bounds, a newly read number keeps its
            // exact decimal even if the previous object was an angle.
            if let Some(text) = self.construction_source(id).map(str::to_owned) {
                crate::expr::record_slider_literal(self, id, &text);
            }
        }
        if value.to_bits() != old.to_bits() {
            self.defs[id.0] = free_scalar(self.def(id), value);
            self.values[id.0] = if value.is_nan() {
                Value::Undefined
            } else {
                Value::Number(value)
            };
            if value.is_finite() {
                self.set_animation_position(id, value);
            }
        }
        self.propagate(id);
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
            || {
                self.slider_bound_values(id)
                    .map(|bound| bound.map(bound_source))
            },
            |bounds| {
                bounds.map(|bound| {
                    bound.map(|bound| match bound {
                        Bound::Literal(v) => bound_source(v),
                        Bound::Object(id) | Bound::Passive(id) | Bound::Boolean(id) => {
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
            None => self.slider_bound_values(id)[1].map(Bound::Literal),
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

    /// The value a numeric set would use given the active slider ends.
    /// A single active end can still restrict a set.
    pub fn clamp_slider(&self, id: Id, value: f64) -> f64 {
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
        for (index, (slot, source)) in restored.iter_mut().zip(bounds).enumerate() {
            if let Some(source) = source {
                let mut bound = self.edited_slider_bound(Some(id), index, source);
                let own = self.labels[id.0].clone();
                // `a12` was `a1 * 2` when the slider `a` was typed, and reads
                // as `a * 12` now.
                let reads_name = matches!(bound, Ok(Bound::Passive(_)))
                    && !crate::spreadsheet::names_cell(source, &own);
                if bound.is_err() || reads_name {
                    self.by_label.remove(&own);
                    let typed = self.slider_bound(Some(id), source);
                    self.by_label.insert(own, id);
                    if typed.is_ok() || bound.is_err() {
                        bound = typed;
                    }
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
        if let Some(options) = self.slider_animation_options.get_mut(&id) {
            options.inherited = None;
            options.frozen = [false; 2];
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
        if let Some(old) = self.saved_slider_bounds.get(&id).copied() {
            for (index, end) in old.into_iter().enumerate() {
                if let Some(input) = end.and_then(Bound::input) {
                    if self.label(input).starts_with('\0')
                        && bounds[index].and_then(Bound::input) != Some(input)
                    {
                        self.slider_animation_options
                            .entry(id)
                            .or_default()
                            .previous_bounds[index] = Some(input);
                    }
                }
            }
        }
        if let Some(options) = self.slider_animation_options.get_mut(&id) {
            options.frozen = [false; 2];
        }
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

    /// Whether `id` keeps its label only for the anonymous numbers of slider
    /// steps, bounds and speeds, and no other object reads it.
    ///
    /// `AlgoRoots.initPoints` keeps a point while its `getAlgoUpdateSet` is
    /// not empty, whatever the points before it do, and
    /// `AlgoElement.getCmdOutputXML` writes the removed points before it as
    /// empty slots. Such a point is what makes an empty slot in the middle
    /// of a root command that the export saves and the reader fills again.
    pub fn read_only_by_sliders(&self, id: Id) -> bool {
        self.has_dependents(id)
            && self.children(id).all(|child| {
                let label = self.label(child);
                label.starts_with("\0speed") || label.starts_with("\0bound")
            })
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
    /// The end of the read removes the labels held solely by an earlier,
    /// replaced expression (`BoundaryOutputs::end_read`).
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
        let released = held != active;
        self.transient_slider_inputs = active;
        released
    }

    /// Whether the text of a slider step or speed that the last read found
    /// computes with `id`: the reference made an algorithm for it.
    pub fn is_slider_input(&self, id: Id) -> bool {
        self.transient_slider_inputs.contains(&id)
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
            // A boolean expression such as `a > 2` is a dependent GeoBoolean
            // in resArgs. It bounds the slider by 0 or 1 like a named one.
            // A numeric expression is tried first and stays as it was.
            if !crate::expr::argument_object(self, source, &label, Kind::Number)
                && !crate::expr::argument_object(self, source, &label, Kind::Boolean)
            {
                // a command that reads geometry in place: `Distance(A, (0, 0))`
                label = crate::script::saved_argument(self, source, 0)
                    .ok()
                    .filter(|label| label.starts_with('\0'))
                    .ok_or(super::INVALID_SLIDER_ENDPOINT)?;
            }
            let id = self.id(&label).expect("the bound was just added");
            self.remember_construction_source(id, source);
            id
        };
        if self.kind(id) == Kind::Boolean {
            return Ok(Bound::Boolean(id));
        }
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

    /// Resolve names afresh before reusing a private endpoint. Text
    /// alone would miss a newly created label, e.g. s12 that used to
    /// denote a product. Never reuse a new random draw.
    fn edited_slider_bound(
        &mut self,
        owner: Option<Id>,
        index: usize,
        text: &str,
    ) -> Result<Bound, String> {
        let current = owner
            .and_then(|id| self.saved_slider_bounds.get(&id))
            .and_then(|bounds| bounds[index])
            .and_then(Bound::input);
        let previous = owner
            .and_then(|id| self.slider_animation_options.get(&id))
            .and_then(|o| o.previous_bounds[index]);
        let Some(prev) = [current, previous].into_iter().flatten().find(|&prev| {
            prev.index() < self.len()
                && self.label(prev).starts_with('\0')
                && self.construction_source(prev) == Some(text)
        }) else {
            return self.slider_bound(owner, text);
        };
        let mark = self.checkpoint();
        let before = self.len();
        let bound = self.slider_bound(owner, text)?;
        if let Bound::Object(next) | Bound::Passive(next) | Bound::Boolean(next) = bound {
            if self.same_private_bound(prev, next, before) {
                self.discard_since(mark);
                return Ok(match bound {
                    Bound::Passive(_) => Bound::Passive(prev),
                    // A private boolean expression is reused like a
                    // numeric one and still registers no listener.
                    Bound::Boolean(_) => Bound::Boolean(prev),
                    _ => Bound::Object(prev),
                });
            }
        }
        Ok(bound)
    }

    fn same_private_bound(&self, prev: Id, next: Id, before: usize) -> bool {
        if next.index() < before
            || self.len().checked_sub(1) != Some(next.index())
            || self.has_own_random_draws(next)
            || self.has_own_random_draws(prev)
        {
            return false;
        }
        if next.index() == before {
            return crate::expr::same_definition(self, self.def(prev), self.def(next));
        }
        // Distance(A,(0,0)) makes a private point too. Its fresh
        // slot differs but the definition, including each named
        // input and the coordinates of the point, must still match.
        let same_point = |left: Id, right: Id| {
            left == right
                || (left.index() < before
                    && right.index() >= before
                    && right.index() < next.index()
                    && self.label(left).starts_with('\0')
                    && self.label(right).starts_with('\0')
                    && matches!(self.def(left), Def::FreePoint { .. })
                    && self.def(left) == self.def(right)
                    && !self.has_own_random_draws(left)
                    && !self.has_own_random_draws(right))
        };
        matches!((self.def(prev),self.def(next)),(Def::Distance(a,b),Def::Distance(x,y)) if same_point(a,x)&&same_point(b,y))
    }

    /// Replacing the bounds of an existing numeric object turns an
    /// independent expression into a MyDouble. The original class of
    /// that expression still determines the class of the slider.
    fn command_bound(
        &mut self,
        owner: Option<Id>,
        index: usize,
        source: &str,
        replace: bool,
    ) -> Result<(Bound, bool), String> {
        let checkpoint = self.checkpoint();
        let before = self.len();
        let bound = self.edited_slider_bound(owner, index, source)?;
        let angle = match bound {
            Bound::Object(id) | Bound::Passive(id) => self.kind(id) == Kind::Angle,
            Bound::Literal(_) | Bound::Boolean(_) => false,
        };
        if replace {
            if let Bound::Object(id) = bound {
                if id.index() == before && self.len() == before + 1 {
                    if let Some(value) = crate::expr::independent_number(self, source) {
                        self.discard_since(checkpoint);
                        return Ok((Bound::Literal(value), angle));
                    }
                }
            }
        }
        Ok((bound, angle))
    }

    /// CmdSlider can put a live interval on an existing algorithm. An
    /// endpoint is a listener, separate from the inputs of the formula.
    /// XML writes only the algorithm for this dependent number.
    pub(crate) fn attach_formula_slider(&mut self, id: Id, ends: [&str; 2]) -> Result<(), String> {
        let start = self.checkpoint();
        let mut bounds = [None; 2];
        for (index, (slot, text)) in bounds.iter_mut().zip(ends).enumerate() {
            let bound = self
                .command_bound(Some(id), index, text, true)
                .map(|(bound, _)| bound);
            match bound {
                // A late listener must not reorder the algorithm of an
                // existing formula. With a=2k followed by m=k+1, the
                // formula first uses the old upper bound, then m updates.
                Ok(Bound::Object(input)) if self.dependency_needs_reorder(input, id) => {
                    *slot = Some(Bound::Passive(input))
                }
                Ok(bound) => *slot = Some(bound),
                Err(error) => {
                    self.discard_since(start);
                    return Err(error);
                }
            }
        }
        let mut parents = self.read_ids(&self.def(id));
        parents.extend(self.parsed_inputs.get(&id).into_iter().flatten().copied());
        let old = self.slider_bound_parents(id).collect::<Vec<_>>();
        let inputs = parents.len();
        parents.extend(bound_parents(bounds));
        // A late endpoint is passive, so the remaining parents
        // precede the algorithm in both evaluation orders.
        for parent in old {
            if !parents.contains(&parent) {
                self.children[parent.0].remove(id);
            }
        }
        for &parent in &parents[inputs..] {
            self.children[parent.0].insert(id);
        }
        let old_max = self.slider_upper_bound(id);
        self.install_redefined_slider_bounds(id, bounds, old_max);
        self.propagate(id);
        Ok(())
    }

    /// Adds a numeric slider with live endpoint expressions (`CmdSlider`).
    /// The command transaction rolls back hidden endpoint objects on error.
    pub(crate) fn add_expression_slider(
        &mut self,
        label: &str,
        [min, max]: [&str; 2],
        as_angle: bool,
    ) -> Result<Id, String> {
        let owner = self.replacement_target;
        let replace = owner.is_some_and(|id| self.is_free_scalar(id));
        let (min, min_angle) = self.command_bound(owner, 0, min, replace)?;
        let (max, max_angle) = self.command_bound(owner, 1, max, replace)?;
        let bounds = [min, max];
        let angle = as_angle || min_angle || max_angle;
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
        if let Def::Expr(d) = self.def(id) {
            crate::expr::set_slider_result(self, d, value, false);
        }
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
        let angle = self.kind(id) == Kind::Angle;
        let constants = self.slider_constant_bounds(id);
        if let Some(inputs) = self
            .appearances
            .get_mut(&id)
            .and_then(|a| a.detached_slider.as_mut())
        {
            for (end, constant) in inputs.bounds.iter_mut().zip(constants) {
                if constant.is_some()
                    && end.as_deref().is_some_and(|s| {
                        matches!(s, "NaN" | "Infinity" | "-Infinity")
                            || crate::expr::plain_number(s).is_some()
                    })
                {
                    *end = None;
                }
            }
        }
        if let Some(bounds) = self.saved_slider_bounds.get_mut(&id) {
            // setMaxFrom and setMinFrom replace every changeable
            // endpoint with a MyDouble, even when its value stays.
            for (end, constant) in constants.into_iter().enumerate() {
                let Some(v) = constant else {
                    continue;
                };
                if let Some(Bound::Object(input)) = bounds[end] {
                    self.children[input.0].remove(id);
                }
                bounds[end] = Some(Bound::Literal(if end == 0 {
                    extended_min(v, value, angle)
                } else {
                    extended_max(v, value, angle)
                }));
            }
            return;
        }
        if let Ok(slot) = self
            .sliders
            .binary_search_by_key(&id.0, |&(owner, ..)| owner)
        {
            let (owner, min, max) = self.sliders[slot];
            self.sliders[slot] = (
                owner,
                extended_min(min, value, angle),
                extended_max(max, value, angle),
            );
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

    /// A free number with a value that no literal states: `SetValue` or a
    /// file left it undefined or infinite, and it has no definition.
    pub(crate) fn add_bare_number(&mut self, label: &str, value: f64) -> Result<Id, Error> {
        let id = self.add(label, Def::Number(0.0))?;
        self.set_free_number(id, value);
        Ok(id)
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
        Def::Number(_) => Def::Number(value),
        _ => def,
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
fn extended_min(min: f64, value: f64, angle: bool) -> f64 {
    if value < min {
        if value.floor() > 0.0 {
            0.0
        } else {
            -next_end(value.abs(), angle)
        }
    } else {
        min
    }
}

/// `GeoNumeric.setMaxFrom`: a value above the maximum moves the maximum to
/// zero when the value's ceiling is negative, otherwise to the next pretty
/// number.
fn extended_max(max: f64, value: f64, angle: bool) -> f64 {
    if value > max {
        if value.ceil() < 0.0 {
            0.0
        } else {
            next_end(value, angle)
        }
    } else {
        max
    }
}

/// MyMath.nextMultiple(t, PI) for angles, nextPrettyNumber for numbers.
fn next_end(value: f64, angle: bool) -> f64 {
    if angle {
        use std::f64::consts::PI;
        (value / PI).ceil() * PI
    } else {
        next_pretty_number(value)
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

    fn number(c: &crate::Construction, label: &str) -> f64 {
        match c.value(c.id(label).unwrap()) {
            Value::Number(value) => value,
            other => panic!("{label} is {other:?}"),
        }
    }

    fn assert_bounds(c: &crate::Construction, label: &str, expected: [f64; 2]) {
        let bounds = c.slider_bounds(c.id(label).unwrap());
        for (bound, expected) in bounds.into_iter().zip(expected) {
            let bound = bound.unwrap_or_else(|| panic!("{label}: {bounds:?}"));
            assert!((bound - expected).abs() < 1e-9, "{label}: {bounds:?}");
        }
    }

    /// CmdSlider passes a GeoBoolean (a GeoNumberValue) to setIntervalMin,
    /// which registers a listener on a GeoNumeric only: the minimum follows
    /// the boolean, the value waits for the next set or file read.
    #[test]
    fn a_boolean_minimum_is_read_without_a_listener() {
        let mut c = script::load("k = false\nw = Slider(k, 10)\nd = 2 w").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        assert_eq!(c.kind(w), crate::Kind::Number);
        assert_eq!(c.slider_boolean_inputs(w), [Some(k), None]);
        assert_eq!(c.slider_bound_sources(w)[0].as_deref(), Some("k"));
        // no `If(k, 1, 0)` in between and no listener edge
        assert!(!c.reads(w).contains(&k), "{:?}", c.reads(w));
        assert!(c.ids().all(|id| !c.reads(id).contains(&k)));
        assert_bounds(&c, "w", [0.0, 10.0]);
        assert!(number(&c, "w").abs() < 1e-9);
        c.set_boolean(k, true).unwrap();
        assert_bounds(&c, "w", [1.0, 10.0]);
        assert!(number(&c, "w").abs() < 1e-9);
        assert!(number(&c, "d").abs() < 1e-9);
        // GeoNumeric.setValue still cuts at the active minimum
        c.set_number(w, 0.5).unwrap();
        assert!((number(&c, "w") - 1.0).abs() < 1e-9);
        assert!((number(&c, "d") - 2.0).abs() < 1e-9);
        c.set_boolean(k, false).unwrap();
        assert_bounds(&c, "w", [0.0, 10.0]);
        assert!((number(&c, "w") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_boolean_maximum_is_read_without_a_listener() {
        let mut c = script::load("k = true\nw = Slider(-2, k)\nd = 2 w").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        assert_eq!(c.slider_boolean_inputs(w), [None, Some(k)]);
        assert_bounds(&c, "w", [-2.0, 1.0]);
        c.set_number(w, 1.0).unwrap();
        assert!((number(&c, "w") - 1.0).abs() < 1e-9);
        c.set_boolean(k, false).unwrap();
        assert_bounds(&c, "w", [-2.0, 0.0]);
        assert!((number(&c, "w") - 1.0).abs() < 1e-9);
        assert!((number(&c, "d") - 2.0).abs() < 1e-9);
        // setIntervalMax of a file read resolves the interval
        c.restore_slider_bounds(w, [Some("-2"), Some("k")]).unwrap();
        assert_eq!(c.slider_boolean_inputs(w), [None, Some(k)]);
        assert!(number(&c, "w").abs() < 1e-9);
        assert!(number(&c, "d").abs() < 1e-9);
    }

    /// resArgs makes a dependent GeoBoolean of a comparison. It is no
    /// GeoNumeric either, so it bounds the slider without a listener.
    #[test]
    fn a_boolean_expression_bounds_a_slider_without_a_listener() {
        let mut c = script::load("a = 1\nw = Slider(a > 2, 10)").unwrap();
        let [a, w] = ["a", "w"].map(|label| c.id(label).unwrap());
        assert!(c.slider_boolean_inputs(w)[0].is_some());
        assert!(c.is_boolean_slider_endpoint("a > 2"));
        assert!(!c.is_boolean_slider_endpoint("a + 2"));
        assert_bounds(&c, "w", [0.0, 10.0]);
        c.set_number(a, 3.0).unwrap();
        assert_bounds(&c, "w", [1.0, 10.0]);
        assert!(number(&c, "w").abs() < 1e-9);
    }

    /// The numeric operand of the other places is unchanged: a boolean
    /// step is still the number 0 or 1, and a numeric end still listens.
    #[test]
    fn a_numeric_end_still_clamps_next_to_a_boolean_one() {
        let mut c = script::load("k = true\nm = 5\nw = Slider(k, m)").unwrap();
        let [k, m, w] = ["k", "m", "w"].map(|label| c.id(label).unwrap());
        assert_eq!(c.slider_boolean_inputs(w), [Some(k), None]);
        assert!(c.reads(w).contains(&m) && !c.reads(w).contains(&k));
        c.set_number(w, 4.0).unwrap();
        c.set_number(m, 3.0).unwrap();
        assert!((number(&c, "w") - 3.0).abs() < 1e-9);
    }

    /// AlgebraProcessor probe (112919f): k=false, w=Slider(k,10), k=3,
    /// SetValue(k,5). The XML of w has min="false" from the redefinition
    /// on: the minimum and the value stay 0 and nothing listens to k.
    #[test]
    fn a_boolean_end_is_frozen_when_its_object_becomes_a_number() {
        let mut c = script::load("k = false\nw = Slider(k, 10)\nd = 2 w").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        script::exec(&mut c, "k = 3").unwrap();
        assert_eq!(c.id("k"), Some(k));
        assert_eq!(c.kind(k), crate::Kind::Number);
        assert_eq!(c.slider_bound_sources(w)[0].as_deref(), Some("false"));
        assert_eq!(c.frozen_slider_ends(w), [true, false]);
        // a literal boolean, not `k`, and still no listener
        assert!(c.slider_boolean_inputs(w)[0].is_some_and(|end| end != k));
        assert!(c.ids().all(|id| !c.reads(id).contains(&k)));
        assert_bounds(&c, "w", [0.0, 10.0]);
        c.set_number(k, 5.0).unwrap();
        assert_bounds(&c, "w", [0.0, 10.0]);
        assert!(number(&c, "w").abs() < 1e-9);
        assert!(number(&c, "d").abs() < 1e-9);
    }

    /// The same with SetValue(k,true) before k=3: min="true", and the
    /// value stays 0 below it until setIntervalMin of the next file read.
    /// A maximum is frozen the same way.
    #[test]
    fn a_frozen_boolean_end_keeps_the_value_until_the_next_read() {
        let mut c = script::load("k = false\nw = Slider(k, 10)").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        c.set_boolean(k, true).unwrap();
        script::exec(&mut c, "k = 3").unwrap();
        c.set_number(k, 5.0).unwrap();
        assert_eq!(c.slider_bound_sources(w)[0].as_deref(), Some("true"));
        assert_bounds(&c, "w", [1.0, 10.0]);
        assert!(number(&c, "w").abs() < 1e-9);
        c.restore_slider_bounds(w, [Some("true"), Some("10")])
            .unwrap();
        assert_bounds(&c, "w", [1.0, 10.0]);
        assert!((number(&c, "w") - 1.0).abs() < 1e-9);

        let mut c = script::load("k = true\nw = Slider(-2, k)").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        script::exec(&mut c, "k = 3").unwrap();
        c.set_number(k, -1.0).unwrap();
        assert_eq!(c.slider_bound_sources(w)[1].as_deref(), Some("true"));
        assert_eq!(c.frozen_slider_ends(w), [false, true]);
        assert_bounds(&c, "w", [-2.0, 1.0]);
        assert!(number(&c, "w").abs() < 1e-9);
    }

    /// k=2, w=Slider(k,10), k=false, k=3, SetValue(k,6): the XML has
    /// min="2" from k=false on, the listener is gone, w stays 2.
    #[test]
    fn a_numeric_end_is_frozen_when_its_object_becomes_a_boolean() {
        let mut c = script::load("k = 2\nw = Slider(k, 10)\nd = 2 w").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        assert!(c.reads(w).contains(&k));
        script::exec(&mut c, "k = false").unwrap();
        assert_eq!(c.id("k"), Some(k));
        assert_eq!(c.kind(k), crate::Kind::Boolean);
        assert_eq!(c.slider_literal_bounds(w), [Some(2.0), Some(10.0)]);
        assert_eq!(c.slider_bound_sources(w)[0].as_deref(), Some("2"));
        assert_eq!(c.slider_boolean_inputs(w), [None, None]);
        assert_eq!(c.frozen_slider_ends(w), [true, false]);
        assert!(!c.reads(w).contains(&k));
        assert!(c.direct_dependents(k).next().is_none());
        script::exec(&mut c, "k = 3").unwrap();
        c.set_number(k, 6.0).unwrap();
        assert_bounds(&c, "w", [2.0, 10.0]);
        assert!((number(&c, "w") - 2.0).abs() < 1e-9);
        assert!((number(&c, "d") - 4.0).abs() < 1e-9);
    }

    /// Desktop 112919f: k=2, w=Slider(k,10), then k=(1,2) or k="abc". The
    /// listener of w is no algorithm child, so Construction.replace takes
    /// its `!oldGeo.hasChildren()` branch for any new class, and only a
    /// GeoNumeric takes the listeners over (GeoNumeric.moveDependencies):
    /// w keeps min 2, max 10 and the value 2, and nothing reads k.
    #[test]
    fn a_numeric_end_is_frozen_when_its_object_becomes_a_vector_or_a_text() {
        for (typed, kind) in [
            ("k = (1, 2)", crate::Kind::Vector),
            (r#"k = "abc""#, crate::Kind::Text),
        ] {
            let mut c = script::load("k = 2\nw = Slider(k, 10)\nd = 2 w").unwrap();
            let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
            assert!(c.reads(w).contains(&k), "{typed}");
            assert!(c.algorithm_dependents(k).next().is_none(), "{typed}");
            script::exec(&mut c, typed).unwrap();
            assert_eq!(c.id("k"), Some(k), "{typed}");
            assert_eq!(c.kind(k), kind, "{typed}");
            assert_eq!(c.kind(w), crate::Kind::Number, "{typed}");
            assert_eq!(
                c.slider_literal_bounds(w),
                [Some(2.0), Some(10.0)],
                "{typed}"
            );
            assert_eq!(
                c.slider_bound_sources(w)[0].as_deref(),
                Some("2"),
                "{typed}"
            );
            assert_eq!(c.slider_boolean_inputs(w), [None, None], "{typed}");
            assert_eq!(c.frozen_slider_ends(w), [true, false], "{typed}");
            assert!(!c.reads(w).contains(&k), "{typed}");
            assert!(c.direct_dependents(k).next().is_none(), "{typed}");
            assert_bounds(&c, "w", [2.0, 10.0]);
            assert!((number(&c, "w") - 2.0).abs() < 1e-9, "{typed}");
            assert!((number(&c, "d") - 4.0).abs() < 1e-9, "{typed}");
            // the slider still moves inside the interval it kept
            c.set_number(w, 1.0).unwrap();
            assert!((number(&c, "w") - 2.0).abs() < 1e-9, "{typed}");
            c.set_number(w, 5.0).unwrap();
            assert!((number(&c, "d") - 10.0).abs() < 1e-9, "{typed}");
        }
    }

    /// The other ends and classes: a maximum, both ends at once, an angle
    /// end, and a point as the new class.
    #[test]
    fn every_numeric_end_is_frozen_by_a_class_that_is_no_number() {
        let mut c = script::load("K = 2\nw = Slider(-10, K)").unwrap();
        let [k, w] = ["K", "w"].map(|label| c.id(label).unwrap());
        script::exec(&mut c, "K = (1, 2)").unwrap();
        assert_eq!(c.kind(k), crate::Kind::Point);
        assert_eq!(c.frozen_slider_ends(w), [false, true]);
        assert_eq!(c.slider_literal_bounds(w), [Some(-10.0), Some(2.0)]);
        assert!(!c.reads(w).contains(&k));
        assert_bounds(&c, "w", [-10.0, 2.0]);

        let mut c = script::load("k = 2\nw = Slider(k, k)\nd = 2 w").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        script::exec(&mut c, "k = (1, 2)").unwrap();
        assert_eq!(c.kind(k), crate::Kind::Vector);
        assert_eq!(c.frozen_slider_ends(w), [true, true]);
        assert_eq!(c.slider_literal_bounds(w), [Some(2.0), Some(2.0)]);
        assert!(c.direct_dependents(k).next().is_none());
        assert!((number(&c, "w") - 2.0).abs() < 1e-9);
        assert!((number(&c, "d") - 4.0).abs() < 1e-9);

        // GeoAngle is a GeoNumeric: its listener is left behind the same way
        let mut c = script::load("k = 30°\nw = Slider(k, 90°)").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        assert!(c.reads(w).contains(&k));
        let before = c.slider_bounds(w);
        script::exec(&mut c, "k = (1, 2)").unwrap();
        assert_eq!(c.kind(k), crate::Kind::Vector);
        assert_eq!(c.frozen_slider_ends(w), [true, false]);
        assert!(!c.reads(w).contains(&k));
        let after = c.slider_bounds(w);
        for end in 0..2 {
            let (old, new) = (before[end].unwrap(), after[end].unwrap());
            assert!((old - new).abs() < 1e-9, "end {end}: {old} {new}");
        }
        assert!((after[0].unwrap() - 30f64.to_radians()).abs() < 1e-9);
    }

    /// Only the listener is exempt. With an algorithm child of k the
    /// reference builds the construction again (`oldGeo.hasChildren()`), so
    /// the kernel still refuses to replace in place and detaches nothing;
    /// that reader is not touched.
    #[test]
    fn a_numeric_end_is_not_detached_by_a_vector_while_an_algorithm_reads_it() {
        for typed in ["k = (1, 2)", r#"k = "abc""#] {
            let mut c = script::load("k = 2\nw = Slider(k, 10)\ne = k + 1").unwrap();
            let [k, w, e] = ["k", "w", "e"].map(|label| c.id(label).unwrap());
            let count = c.len();
            let error = script::exec(&mut c, typed).unwrap_err();
            assert!(error.contains("requires the original"), "{typed}: {error}");
            assert_eq!(c.len(), count, "{typed}");
            assert_eq!(c.kind(k), crate::Kind::Number, "{typed}");
            assert_eq!(c.frozen_slider_ends(w), [false, false], "{typed}");
            assert_eq!(
                c.slider_bound_sources(w)[0].as_deref(),
                Some("k"),
                "{typed}"
            );
            assert!(
                c.reads(w).contains(&k) && c.reads(e).contains(&k),
                "{typed}"
            );
            assert_bounds(&c, "w", [2.0, 10.0]);
            assert!((number(&c, "e") - 3.0).abs() < 1e-9, "{typed}");
        }
    }

    /// Desktop 112919f: k=2, w=Slider(k,10), k=Point({1,2}), k=Point({3,4}).
    /// The point is the output of AlgoPointsFromList on an unlabelled
    /// literal list (CmdPoint). Construction.replace takes its
    /// `!oldGeo.hasChildren()` branch both times, and a GeoPoint takes no
    /// min/max listener over (GeoNumeric.moveDependencies): w keeps min 2,
    /// max 10 and the value 2, k is (1, 2) and then (3, 4), nothing reads k.
    #[test]
    fn a_numeric_end_is_frozen_when_its_object_becomes_a_point_of_a_list() {
        let mut c = script::load("k = 2\nw = Slider(k, 10)\nd = 2 w").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        assert!(c.reads(w).contains(&k));
        for (typed, [x, y]) in [
            ("k = Point({1, 2})", [1.0, 2.0]),
            ("k = Point({3, 4})", [3.0, 4.0]),
            ("k = Point({1, 2})", [1.0, 2.0]),
        ] {
            script::exec(&mut c, typed).unwrap_or_else(|e| panic!("{typed}: {e}"));
            assert_eq!(c.id("k"), Some(k), "{typed}");
            assert_eq!(c.kind(k), crate::Kind::Point, "{typed}");
            let (px, py) = c.point(k).unwrap_or_else(|| panic!("{typed}: no point"));
            assert!(
                (px - x).abs() < 1e-9 && (py - y).abs() < 1e-9,
                "{typed}: {px} {py}"
            );
            assert_eq!(c.kind(w), crate::Kind::Number, "{typed}");
            assert_eq!(
                c.slider_literal_bounds(w),
                [Some(2.0), Some(10.0)],
                "{typed}"
            );
            assert_eq!(
                c.slider_bound_sources(w)[0].as_deref(),
                Some("2"),
                "{typed}"
            );
            assert_eq!(c.slider_boolean_inputs(w), [None, None], "{typed}");
            assert_eq!(c.frozen_slider_ends(w), [true, false], "{typed}");
            assert!(!c.reads(w).contains(&k), "{typed}");
            assert!(c.direct_dependents(k).next().is_none(), "{typed}");
            assert_bounds(&c, "w", [2.0, 10.0]);
            assert!((number(&c, "w") - 2.0).abs() < 1e-9, "{typed}");
            assert!((number(&c, "d") - 4.0).abs() < 1e-9, "{typed}");
        }
        // the slider still moves inside the interval it kept
        c.set_number(w, 5.0).unwrap();
        assert!((number(&c, "d") - 10.0).abs() < 1e-9);
    }

    /// The same from a boolean: k=true, w=Slider(k,10), k=Point({0,1}),
    /// k=Point({2,-1}). A GeoBoolean end has no listener at all, and w
    /// keeps the minimum 1 as the literal `true`.
    #[test]
    fn a_boolean_end_is_frozen_when_its_object_becomes_a_point_of_a_list() {
        let mut c = script::load("k = true\nw = Slider(k, 10)").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        assert_bounds(&c, "w", [1.0, 10.0]);
        let value = number(&c, "w");
        for (typed, [x, y]) in [
            ("k = Point({0, 1})", [0.0, 1.0]),
            ("k = Point({2, -1})", [2.0, -1.0]),
        ] {
            script::exec(&mut c, typed).unwrap_or_else(|e| panic!("{typed}: {e}"));
            assert_eq!(c.id("k"), Some(k), "{typed}");
            assert_eq!(c.kind(k), crate::Kind::Point, "{typed}");
            let (px, py) = c.point(k).unwrap_or_else(|| panic!("{typed}: no point"));
            assert!(
                (px - x).abs() < 1e-9 && (py - y).abs() < 1e-9,
                "{typed}: {px} {py}"
            );
            assert_eq!(
                c.slider_bound_sources(w)[0].as_deref(),
                Some("true"),
                "{typed}"
            );
            assert_eq!(c.frozen_slider_ends(w), [true, false], "{typed}");
            // a literal boolean, not `k`, and nothing reads the point
            assert!(
                c.slider_boolean_inputs(w)[0].is_some_and(|end| end != k),
                "{typed}"
            );
            assert!(c.ids().all(|id| !c.reads(id).contains(&k)), "{typed}");
            assert_bounds(&c, "w", [1.0, 10.0]);
            assert!((number(&c, "w") - value).abs() < 1e-9, "{typed}");
        }
    }

    /// Every object has one evaluation rank and one proof rank of its own.
    fn assert_orders_are_permutations(c: &crate::Construction, at: &str) {
        let expected: Vec<usize> = (0..c.len()).collect();
        let mut evaluation: Vec<usize> = c.ids().map(|id| c.evaluation_rank(id)).collect();
        evaluation.sort_unstable();
        assert_eq!(evaluation, expected, "{at}: evaluation ranks");
        let mut proof: Vec<usize> = c.ids().map(|id| c.proof_rank(id)).collect();
        proof.sort_unstable();
        assert_eq!(proof, expected, "{at}: proof ranks");
    }

    /// Desktop 112919f: k=true, w=Slider(k,10), a second slider on the same
    /// boolean (the pasted copy of w names k too), k=Point({0,1}),
    /// k=Point({2,-1}). Both assignments take the `!oldGeo.hasChildren()`
    /// branch of Construction.replace: a GeoBoolean end is no algorithm
    /// child and the anonymous list is a new input, so there is no cycle.
    ///
    /// The first assignment stages its order before each detached end makes
    /// its hidden `true`. With two or more of them the second assignment
    /// used to find its new list filed under the rank slot of the first
    /// constant, count the edge list -> k twice, and refuse a cycle.
    #[test]
    fn hidden_constants_of_detached_ends_keep_the_orders_whole() {
        let sliders = ["w", "s", "t"];
        for count in 1..=sliders.len() {
            let mut source = "k = true".to_owned();
            for (label, max) in sliders[..count].iter().zip([10, 5, 7]) {
                source.push_str(&format!("\n{label} = Slider(k, {max})"));
            }
            let mut c = script::load(&source).unwrap();
            let k = c.id("k").unwrap();
            assert_orders_are_permutations(&c, &format!("{count}: made"));
            for (typed, [x, y]) in [
                ("k = Point({0, 1})", [0.0, 1.0]),
                ("k = Point({2, -1})", [2.0, -1.0]),
                ("k = Point({-3, 4})", [-3.0, 4.0]),
            ] {
                let at = format!("{count}: {typed}");
                script::exec(&mut c, typed).unwrap_or_else(|e| panic!("{at}: {e}"));
                assert_eq!(c.id("k"), Some(k), "{at}");
                let (px, py) = c.point(k).unwrap_or_else(|| panic!("{at}: no point"));
                assert!((px - x).abs() < 1e-9 && (py - y).abs() < 1e-9, "{at}");
                assert_orders_are_permutations(&c, &at);
                // the one edge of the replacement: its list comes first
                let reads = c.reads(k);
                assert_eq!(reads.len(), 1, "{at}");
                assert!(
                    c.evaluation_rank(reads[0]) < c.evaluation_rank(k),
                    "{at}: evaluation"
                );
                assert!(c.proof_rank(reads[0]) < c.proof_rank(k), "{at}: proof");
                for label in &sliders[..count] {
                    let id = c.id(label).unwrap();
                    assert_eq!(
                        c.slider_bound_sources(id)[0].as_deref(),
                        Some("true"),
                        "{at}: {label}"
                    );
                    assert_eq!(c.frozen_slider_ends(id), [true, false], "{at}: {label}");
                    assert!(
                        c.slider_boolean_inputs(id)[0].is_some_and(|end| end != k),
                        "{at}: {label}"
                    );
                    assert!((number(&c, label) - 1.0).abs() < 1e-9, "{at}: {label}");
                }
                assert!(c.ids().all(|id| !c.reads(id).contains(&k)), "{at}");
            }
        }
    }

    /// The same document afterwards: a replacement that needs a reorder and
    /// has no cycle is installed, and a genuine cycle through the edge that
    /// reorder added is still refused with nothing changed.
    #[test]
    fn a_real_cycle_is_still_refused_after_detached_ends_made_constants() {
        let source = "k = true\nw = Slider(k, 10)\ns = Slider(k, 5)\np = 1\nq = 5";
        let mut c = script::load(source).unwrap();
        script::exec(&mut c, "k = Point({0, 1})").unwrap();
        script::exec(&mut c, "k = Point({2, -1})").unwrap();
        let [p, q] = ["p", "q"].map(|label| c.id(label).unwrap());

        // no cycle: p now reads the later q and moves behind it
        script::exec(&mut c, "p = q + 1").unwrap();
        assert!((number(&c, "p") - 6.0).abs() < 1e-9);
        assert!(c.reads(p).contains(&q));
        assert!(c.evaluation_rank(q) < c.evaluation_rank(p));
        assert_orders_are_permutations(&c, "reordered");

        let is_cycle = |error: &str| {
            error.contains("dependency cycle") || error.contains("cannot read itself")
        };
        let count = c.len();
        for typed in ["q = p + 1", "q = 2 p"] {
            let error = script::exec(&mut c, typed).unwrap_err();
            assert!(is_cycle(&error), "{typed}: {error}");
            assert_eq!(c.len(), count, "{typed}");
            assert!((number(&c, "q") - 5.0).abs() < 1e-9, "{typed}");
            assert!((number(&c, "p") - 6.0).abs() < 1e-9, "{typed}");
            assert!(c.reads(p).contains(&q), "{typed}");
            assert!(!c.reads(q).contains(&p), "{typed}");
            assert_orders_are_permutations(&c, typed);
        }
        // the graph is intact: q still drives p, and the sliders kept 1
        c.set_number(q, 8.0).unwrap();
        assert!((number(&c, "p") - 9.0).abs() < 1e-9);
        for label in ["w", "s"] {
            assert!((number(&c, label) - 1.0).abs() < 1e-9, "{label}");
        }
    }

    /// Only that shape is exempt. An algorithm child of k (the reference
    /// builds the construction again), or a list that reads another object,
    /// is still refused in place: nothing is made, detached or retyped.
    #[test]
    fn a_point_of_a_list_is_not_installed_over_an_algorithm_input_or_from_a_live_list() {
        for (script, typed) in [
            ("k = 2\nw = Slider(k, 10)\ne = k + 1", "k = Point({1, 2})"),
            ("a = 1\nk = 2\nw = Slider(k, 10)", "k = Point({a, 2})"),
        ] {
            let mut c = script::load(script).unwrap();
            let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
            let count = c.len();
            let error = script::exec(&mut c, typed).unwrap_err();
            assert!(
                error.contains("cannot be installed in place"),
                "{typed}: {error}"
            );
            assert_eq!(c.len(), count, "{typed}");
            assert_eq!(c.kind(k), crate::Kind::Number, "{typed}");
            assert_eq!(c.frozen_slider_ends(w), [false, false], "{typed}");
            assert_eq!(
                c.slider_bound_sources(w)[0].as_deref(),
                Some("k"),
                "{typed}"
            );
            assert!(c.reads(w).contains(&k), "{typed}");
            assert_bounds(&c, "w", [2.0, 10.0]);
        }
    }

    /// A new value or definition of the same class leaves the end live:
    /// a number goes on listening, a boolean is read without a listener.
    #[test]
    fn an_end_follows_an_object_redefined_in_its_class() {
        let mut c = script::load("k = 2\nw = Slider(k, 10)").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        script::exec(&mut c, "k = 3").unwrap();
        assert!((number(&c, "w") - 3.0).abs() < 1e-9);
        c.set_number(k, 5.0).unwrap();
        assert!((number(&c, "w") - 5.0).abs() < 1e-9);
        assert_eq!(c.slider_bound_sources(w)[0].as_deref(), Some("k"));
        assert_eq!(c.frozen_slider_ends(w), [false, false]);

        let mut c = script::load("k = true\nw = Slider(k, 10)").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        script::exec(&mut c, "k = false").unwrap();
        assert_eq!(c.slider_boolean_inputs(w), [Some(k), None]);
        assert_bounds(&c, "w", [0.0, 10.0]);
        c.set_boolean(k, true).unwrap();
        assert_bounds(&c, "w", [1.0, 10.0]);
        assert_eq!(c.frozen_slider_ends(w), [false, false]);
        assert!((number(&c, "w") - 1.0).abs() < 1e-9);
    }

    /// Construction.replace (112919f) detaches an end only in its
    /// `!oldGeo.hasChildren()` branch. In k=false, w=Slider(k,k+10) the sum
    /// is an algorithm child of k, so k=3 builds the construction again
    /// instead: the kernel refuses to replace in place (the document
    /// replays its journal), freezes nothing and makes no hidden object.
    #[test]
    fn an_end_is_not_detached_while_an_algorithm_reads_its_object() {
        for (start, typed, ends) in [
            ("false", "k = 3", [0.0, 10.0]),
            ("2", "k = false", [2.0, 12.0]),
        ] {
            let mut c = script::load(&format!("k = {start}\nw = Slider(k, k + 10)")).unwrap();
            let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
            assert!(c.algorithm_dependents(k).next().is_some(), "{start}");
            let (count, kind) = (c.len(), c.kind(k));
            let error = script::exec(&mut c, typed).unwrap_err();
            assert!(error.contains("requires the original"), "{start}: {error}");
            assert_eq!(c.len(), count, "{start}");
            assert_eq!(c.kind(k), kind, "{start}");
            assert_eq!(c.frozen_slider_ends(w), [false, false], "{start}");
            assert_eq!(
                c.slider_bound_sources(w)[0].as_deref(),
                Some("k"),
                "{start}"
            );
            assert_bounds(&c, "w", ends);
        }
    }

    /// The listener of a slider is no algorithm (GeoElement.hasChildren
    /// looks at the algorithm list alone): with it and nothing else at k,
    /// both ends that name k are detached, each with its own constant.
    #[test]
    fn both_ends_are_detached_when_only_the_slider_listens() {
        let mut c = script::load("k = 2\nw = Slider(k, k)\nd = 2 w").unwrap();
        let [k, w] = ["k", "w"].map(|label| c.id(label).unwrap());
        assert!(c.algorithm_dependents(k).next().is_none());
        script::exec(&mut c, "k = false").unwrap();
        assert_eq!(c.frozen_slider_ends(w), [true, true]);
        assert_eq!(c.slider_literal_bounds(w), [Some(2.0), Some(2.0)]);
        assert!(c.direct_dependents(k).next().is_none());
        script::exec(&mut c, "k = 7").unwrap();
        assert_bounds(&c, "w", [2.0, 2.0]);
        assert!((number(&c, "w") - 2.0).abs() < 1e-9);
        assert!((number(&c, "d") - 4.0).abs() < 1e-9);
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
