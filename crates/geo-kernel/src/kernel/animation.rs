// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/kernel/AnimationManager.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/RandomNumberGenerator.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoNumeric.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoPoint.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! Animation: a playing slider moves through its interval and a point made by
//! `Point(path)` along its path, one step per frame, so that the whole way
//! takes ten seconds at speed 1.

use super::{Construction, Def, Id, PathDef, Value};
use crate::algo;
use crate::algo::path::PathState;
use crate::expr::math::java_round;
use crate::tol::STANDARD_PRECISION;
use std::f64::consts::PI;

/// What a line asks the application for the look of an object
/// ([`Construction::take_look_requests`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookRequest {
    /// `setEuclidianVisible(false)`.
    Hide,
    /// `setAuxiliaryObject(true)`.
    Auxiliary,
    /// The object took the place of a deleted one: nothing of the look of
    /// that is left.
    New,
}

/// How an animated object runs through its interval (the codes of saved
/// files).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationMode {
    /// Back and forth between the ends.
    Oscillating,
    /// Up, jumping back to the lower end.
    Increasing,
    /// Down, jumping back to the upper end.
    Decreasing,
    /// Up once, stopping at the upper end.
    IncreasingOnce,
    /// A code the reference does not know: it is kept as it is and runs
    /// like [`Self::Oscillating`], always upwards from where it is
    /// (`setAnimationType`).
    Other(u8),
}

impl AnimationMode {
    /// The mode of a saved code.
    pub fn from_code(code: i64) -> Self {
        match code {
            0 => Self::Oscillating,
            1 => Self::Increasing,
            2 => Self::Decreasing,
            3 => Self::IncreasingOnce,
            _ => Self::Other(u8::try_from(code).unwrap_or(0)),
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Oscillating => 0,
            Self::Increasing => 1,
            Self::Decreasing => 2,
            Self::IncreasingOnce => 3,
            Self::Other(code) => code,
        }
    }

    /// `setAnimationType`: every type but the decreasing one goes upwards.
    fn direction(self) -> f64 {
        if self == Self::Decreasing {
            -1.0
        } else {
            1.0
        }
    }
}

/// The animation of a slider or of a point on a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animation {
    /// The increment the slider's value is rounded to, unless `auto_step`.
    pub step: f64,
    /// Whether the increment follows the interval instead (a new number of
    /// the reference has one): while playing, the pretty number above
    /// `0.0009` times the width and the speed.
    pub auto_step: bool,
    /// The speed while `speed_object` is `None`, else the value that object
    /// had when it was read last.
    pub speed: f64,
    /// A number object the speed is read from on every step (a slider or an
    /// expression).
    pub speed_object: Option<Id>,
    pub mode: AnimationMode,
    pub playing: bool,
    /// The unrounded position; `NaN` until the next step reads the value.
    position: f64,
    /// `1` or `-1`.
    direction: f64,
    /// The value the last frame set (the path parameter of a point), `NaN`
    /// after a value set by hand: a frame's value is not journaled.
    frame_value: f64,
    /// When the animation was started last: the animation started last
    /// steps first.
    serial: u64,
}

/// Positions produced by frames and missing from the journal, by label.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoppedValues(Vec<(String, Stopped, bool)>);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stopped {
    Number(f64),
    /// The place on the path and the normalized position there.
    OnPath(PathState, Option<f64>),
}

impl StoppedValues {
    /// Whether there are any frames to restore.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The objects of `pairs` have their new labels.
    pub fn rename(&mut self, pairs: &[(String, String)]) {
        for (label, _, _) in &mut self.0 {
            if let Some((_, new)) = pairs.iter().find(|(old, _)| old == label) {
                label.clone_from(new);
            }
        }
    }
}

/// The time, in seconds, the interval takes at speed 1.
const STANDARD_ANIMATION_TIME: f64 = 10.0;
/// The frame rate of the first frame and the highest one.
pub const MAX_ANIMATION_FRAME_RATE: f64 = 30.0;
/// The lowest frame rate a frame is computed with.
pub const MIN_ANIMATION_FRAME_RATE: f64 = 6.0;
/// `GeoElementND.MAX_ANIMATION_SPEED`.
pub const MAX_ANIMATION_SPEED: f64 = 100.0;
/// `Kernel.MIN_PRECISION`.
const MIN_PRECISION: f64 = 1e-5;

impl Animation {
    /// Pausing resets the fractional position, but only changing the
    /// animation type resets the direction after a bounce. The value the last
    /// frame gave stays the one of the object.
    pub(super) fn resume_from(&mut self, previous: &Self) {
        self.frame_value = previous.frame_value;
        if self.mode == previous.mode {
            self.direction = previous.direction;
        }
    }

    /// A playing animation with speed 1 and an automatic increment; `step`
    /// is the increment stored besides it.
    pub fn playing(step: f64, mode: AnimationMode) -> Self {
        Self {
            step,
            auto_step: true,
            speed: 1.0,
            speed_object: None,
            mode,
            playing: true,
            position: f64::NAN,
            direction: mode.direction(),
            frame_value: f64::NAN,
            serial: 0,
        }
    }
}

/// `MyMath.nextPrettyNumber(t, 0)`: 2, 5 or 10 times the power of ten
/// below `t`.
pub(super) fn next_pretty_number(t: f64) -> f64 {
    if t < 0.0 {
        return 1.0;
    }
    let pot = 10f64.powf(t.log10().floor());
    let n = t / pot;
    if n > 5.0 {
        10.0 * pot
    } else if n > 2.0 {
        5.0 * pot
    } else {
        2.0 * pot
    }
}

/// `GeoNumeric.AUTO_STEP_MUL`.
pub(super) const AUTO_STEP_MUL: f64 = 0.0009;
/// `GeoNumeric.AUTO_STEP_MUL_ANGLE`.
const AUTO_STEP_MUL_ANGLE: f64 = 0.0025;
/// `GeoNumeric.DEFAULT_SLIDER_INCREMENT`, the increment a slider is dragged
/// by without a fixed one.
const DEFAULT_SLIDER_INCREMENT: f64 = 0.1;

impl Animation {
    /// A rollback to `len` objects: a speed object that goes leaves the
    /// value it had.
    pub(super) fn drop_speed_object_from(&mut self, len: usize) {
        if self.speed_object.is_some_and(|object| object.0 >= len) {
            self.speed_object = None;
        }
    }

    /// A saved animation: the increment is automatic without a step.
    pub fn saved(step: Option<f64>, speed: f64, mode: AnimationMode, playing: bool) -> Self {
        Self {
            step: step.unwrap_or(0.01),
            auto_step: step.is_none(),
            speed,
            playing,
            ..Self::playing(0.01, mode)
        }
    }
}

/// `java.util.Random`, the source of the values a random slider jumps to
/// and of the random commands (`RandomNumberGenerator`). Its sequence is
/// fixed by the Java specification, so a seeded construction draws the
/// numbers the reference draws. The state is drawn from while a tree is
/// evaluated, through a shared reference.
#[derive(Debug)]
pub struct JavaRandom {
    seed: std::sync::atomic::AtomicU64,
}

impl Clone for JavaRandom {
    fn clone(&self) -> Self {
        Self {
            seed: std::sync::atomic::AtomicU64::new(self.state()),
        }
    }
}

impl PartialEq for JavaRandom {
    fn eq(&self, other: &Self) -> bool {
        self.state() == other.state()
    }
}

impl Eq for JavaRandom {}

impl Default for JavaRandom {
    /// `new Random()`: a new construction draws other numbers than the one
    /// before, as a kernel of the reference does.
    fn default() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CONSTRUCTIONS: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos() as u64);
        let count = CONSTRUCTIONS.fetch_add(0x9E37_79B9, Ordering::Relaxed);
        Self::new(nanos.wrapping_add(count) as u32 as i32)
    }
}

impl JavaRandom {
    const MULTIPLIER: u64 = 0x5DEECE66D;
    const ADDEND: u64 = 0xB;
    const MASK: u64 = (1u64 << 48) - 1;

    /// `new Random(seed)`.
    pub fn new(seed: i32) -> Self {
        Self {
            seed: std::sync::atomic::AtomicU64::new(
                (u64::from(seed as u32) ^ Self::MULTIPLIER) & Self::MASK,
            ),
        }
    }

    fn state(&self) -> u64 {
        self.seed.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn next(&self, bits: u32) -> u64 {
        let seed = self
            .state()
            .wrapping_mul(Self::MULTIPLIER)
            .wrapping_add(Self::ADDEND)
            & Self::MASK;
        self.seed.store(seed, std::sync::atomic::Ordering::Relaxed);
        seed >> (48 - bits)
    }

    /// `nextDouble`: a number in `[0, 1)`.
    pub fn next_double(&self) -> f64 {
        (((self.next(26) << 27) + self.next(27)) as f64) * 2f64.powi(-53)
    }

    /// `nextInt(bound)` for a positive `bound`: a number in `[0, bound)`.
    pub fn next_int(&self, bound: i32) -> i32 {
        let r = self.next(31) as i32;
        let m = bound.wrapping_sub(1);
        if bound & m == 0 {
            // a power of two
            return ((i64::from(bound) * i64::from(r)) >> 31) as i32;
        }
        let mut u = r;
        loop {
            let r = u % bound;
            if u.wrapping_sub(r).wrapping_add(m) >= 0 {
                return r;
            }
            u = self.next(31) as i32;
        }
    }
}

/// `Kernel.roundToScale`.
fn round_to_scale(x: f64, scale: f64) -> f64 {
    if scale == 1.0 {
        java_round(x) as f64
    } else {
        java_round(x / scale) as f64 * scale
    }
}

/// `DoubleUtil.checkDecimalFraction`: a value within `1e-13` of five
/// decimals is those five decimals.
pub(super) fn check_decimal_fraction(v: f64) -> f64 {
    check_fraction(v, STANDARD_PRECISION)
}

/// The unbounded angle in SliderModel and AnimationStepModel. Kernel
/// checks for whole degrees before rounding the decimal at precision 10.
pub fn slider_degrees(radians: f64) -> String {
    use crate::kernel::control::NumberRounding;
    let degrees = crate::expr::math::check_integer(radians.to_degrees());
    let degrees = check_fraction(degrees, STANDARD_PRECISION * 10.);
    let mut text = NumberRounding::Decimals(8).text(degrees);
    // DecimalFormat chooses the even last digit of two equally short
    // representations. Keep the existing width when all digits fit.
    if degrees.abs().next_up() - degrees.abs() > 1e-8 {
        if let Some((_, digits)) = text.split_once('.') {
            let places = digits.len();
            if places <= 8 && text.parse::<f64>() == Ok(degrees) {
                text = format!("{degrees:.places$}");
            }
        }
    }
    format!("{text}°")
}

fn check_fraction(v: f64, eps: f64) -> f64 {
    const INV_MIN_PRECISION: f64 = 1e5;
    let fraction = v * INV_MIN_PRECISION;
    let rounded = java_round(fraction) as f64;
    if fraction == rounded || (fraction - eps < rounded && rounded < fraction + eps) {
        rounded / INV_MIN_PRECISION
    } else {
        v
    }
}

/// `AnimationManager.adaptFrameRate`: only 80% of the time may go into the
/// frames (800 ms of every second), so the frame rate follows the time a
/// frame that changed something took, within the reference's range. The
/// steps themselves use the time since the previous frame; this rate only
/// paces the timer.
pub fn adapt_frame_rate(frame_rate: f64, computation_ms: f64) -> f64 {
    let frames_possible = 800.0 / computation_ms;
    if frames_possible < frame_rate {
        (frames_possible).max(MIN_ANIMATION_FRAME_RATE)
    } else if frame_rate < MAX_ANIMATION_FRAME_RATE {
        frames_possible.min(MAX_ANIMATION_FRAME_RATE)
    } else {
        frame_rate
    }
}

/// The delay the animation timer repeats with for a frame rate
/// (`setTimerDelay`).
pub fn frame_delay(frame_rate: f64) -> std::time::Duration {
    std::time::Duration::from_millis(java_round(1000.0 / frame_rate).max(1) as u64)
}

/// A direct dependency must be independent of its owner. A slider
/// frame can instead sample the result of the **previous** frame.
/// No back edge is added to the construction graph in that case.
#[derive(Clone, Copy)]
enum SpeedReader {
    IndependentOf(Id),
    PreviousFrame,
}

/// A speed as the reader of a saved file or the `Slider` command sets it.
enum Speed {
    /// A number typed as such: the speed stays what it is.
    Constant(f64),
    /// A number object or an expression, read again on every step.
    Object(Id),
}

/// The objects without a label that play. The reference keeps such an
/// object in `animatedGeos` after the command that made it, and its timer
/// runs until the construction is cleared (`Kernel.clearAnimations`: a new
/// file, an undo step, a redefinition that rebuilds). It draws nothing and
/// nothing depends on it, so only how many there are and whether one has a
/// constant speed (the play button) matter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Unlabelled {
    count: u32,
    constant_speed: bool,
}

impl Construction {
    /// Keeps an object without a label playing (`setAnimating(true)` of the
    /// object a command argument made, as `StartAnimation(Point(c))` does)
    /// and starts the timer. `constant_speed`: its speed is no number
    /// object, so the play button shows.
    pub fn start_unlabelled_animation(&mut self, constant_speed: bool) {
        let u = &mut self.unlabelled_animations;
        u.count = u.count.saturating_add(1);
        u.constant_speed |= constant_speed;
        self.animation_running = true;
    }

    /// Forgets the playing objects without a label, as the reference's
    /// `clearConstruction` does; the timer stops with the last playing
    /// object.
    pub fn clear_unlabelled_animations(&mut self) {
        self.unlabelled_animations = Unlabelled::default();
        if !self.has_animations() {
            self.animation_running = false;
        }
    }

    /// The animation of `id`, if it has one.
    pub fn animation(&self, id: Id) -> Option<&Animation> {
        self.animations.get(&id)
    }

    /// Whether the animation runs: the timer is on and an object plays.
    pub fn is_animating(&self) -> bool {
        self.animation_running && self.has_animations()
    }

    /// Gives `id` a playing animation (`setAnimating(true)`) and starts the
    /// timer (`AnimationManager.startAnimation`).
    pub(crate) fn start_animation(&mut self, id: Id, mut animation: Animation) {
        animation.serial = self.next_animation_serial();
        self.animations.insert(id, animation);
        self.animation_running = true;
    }

    fn next_animation_serial(&mut self) -> u64 {
        self.animation_serial = self.animation_serial.wrapping_add(1);
        self.animation_serial
    }

    /// Restores the animation of `id` from a saved file; the timer runs
    /// when the file says so (`<startAnimation>`).
    pub fn restore_animation(&mut self, id: Id, mut animation: Animation, running: bool) {
        if animation.playing {
            animation.serial = self.next_animation_serial();
        }
        self.animations.insert(id, animation);
        if running && animation.playing {
            self.animation_running = true;
        }
    }

    /// Takes over the animations of `old` after a rebuild of the same
    /// journal: every animated object that exists in both keeps its state
    /// and position, and the value its last frame set, which frames do not
    /// journal; the timer runs as it ran. A point on a path follows the new
    /// path from the parameter it is at. The reference rebuilds from a file
    /// that holds the value and the playing flag.
    pub fn carry_animations_from(&mut self, old: &Construction) {
        // the numbers a random slider draws go on as they did
        self.random = old.random.clone();
        // a rebuild that is no `clearConstruction` of the reference (a
        // deletion, a paste) keeps them; one that is clears them after
        self.unlabelled_animations = old.unlabelled_animations;
        let mut carried = std::collections::BTreeSet::new();
        for (&old_id, animation) in &old.animations {
            let Some(id) = self.id(old.label(old_id)) else {
                continue;
            };
            let animatable = matches!(
                self.def(id),
                Def::Number(_) | Def::Angle(_) | Def::Path(PathDef::On { .. })
            );
            if !self.animations.contains_key(&id)
                || !animatable
                || self.appearance(id).playback != old.appearance(old_id).playback
                || self.slider_style(id).step != old.slider_style(old_id).step
            {
                continue;
            }
            // only what a frame set: a value set by hand and a point dragged
            // are in the journal, which undo and redo follow
            match self.def(id) {
                Def::Path(PathDef::On { .. }) => {
                    if let (Some(state), Some(Def::Path(d))) =
                        (old.path_state(old_id), self.defs.get(id.0).copied())
                    {
                        if state.parameter() == animation.frame_value {
                            let _ = self.restore_path_state(id, d.update(self, &state));
                            if let Some(&value) = old.path_animation_values.get(&old_id) {
                                self.path_animation_values.insert(id, value);
                            }
                        }
                    }
                }
                _ => {
                    if let Value::Number(v) = old.value(old_id) {
                        if v == animation.frame_value {
                            let _ = self.update_number(id, v, false);
                        }
                    }
                }
            }
            let mut animation = *animation;
            let restored = &self.animations[&id];
            let detached = self.appearance(id).detached_slider.as_deref();
            // Anonymous labels are local to the replay: the same
            // \0speed slot may now belong to a different slider.
            let named_speed = animation
                .speed_object
                .map(|object| old.label(object))
                .filter(|label| !label.starts_with('\0'))
                .and_then(|label| self.id(label))
                .filter(|&object| self.kind(object).is_number());
            if detached.is_some_and(|inputs| inputs.speed.is_some())
                || animation.speed_object.is_some() && named_speed.is_none()
            {
                // A deleted object leaves its value at deletion. The
                // old animation only cached the speed at the last frame,
                // or at file open if it never played.
                animation.speed_object = restored.speed_object;
                animation.speed = restored.speed;
            } else {
                animation.speed_object = named_speed.or(restored.speed_object);
            }
            if detached.is_some_and(|inputs| inputs.step.is_some()) {
                animation.step = restored.step;
                animation.auto_step = restored.auto_step;
            }
            self.animations.insert(id, animation);
            carried.insert(id);
        }
        // An object the old construction did not animate was started by its
        // command during the rebuild (a redone SlowPlot): its timer keeps
        // running even when the carried sliders were paused. With nothing
        // playing the timer is off, as it stops with the last object.
        let started = self
            .animations
            .iter()
            .any(|(id, a)| a.playing && !carried.contains(id));
        self.animation_running =
            (old.animation_running && self.has_animations()) || (self.animation_running && started);
    }

    /// Replay must not consume the live random sequence. Pause belongs
    /// to the window too. An undo snapshot should not restart
    /// the timer for the same paused objects. A newly started animation
    /// (such as a redone SlowPlot) still starts it as usual.
    pub fn keep_runtime_after_undo(&mut self, old: &Self) {
        self.random = old.random.clone();
        if !old.animation_running
            && old.has_animations()
            && self
                .animations
                .iter()
                .filter(|(_, a)| a.playing)
                .all(|(&id, _)| {
                    old.id(self.label(id))
                        .and_then(|id| old.animation(id))
                        .is_some_and(|a| a.playing)
                })
        {
            self.animation_running = false;
        }
    }

    /// What frames gave to the objects that play no more, in their order: a
    /// journal does not have it.
    pub fn stopped_values(&self) -> StoppedValues {
        self.frame_values(false)
    }

    /// The construction XML of an undo step also saves the positions
    /// of objects that have started their next run.
    pub fn animation_undo_values(&self) -> StoppedValues {
        self.frame_values(true)
    }

    fn frame_values(&self, include_playing: bool) -> StoppedValues {
        let objects = self
            .animations
            .iter()
            .filter(|(_, a)| include_playing || !a.playing);
        let values = objects.filter_map(|(&id, a)| {
            let value = match self.path_state(id) {
                Some(state) if state.parameter() == a.frame_value => {
                    Stopped::OnPath(state, self.path_animation_values.get(&id).copied())
                }
                None if matches!(self.value(id), Value::Number(v) if v == a.frame_value) => {
                    Stopped::Number(a.frame_value)
                }
                _ => return None,
            };
            Some((self.label(id).to_owned(), value, a.playing))
        });
        StoppedValues(values.collect())
    }

    /// Gives the objects that do not play the values frames gave them.
    pub fn restore_stopped_values(&mut self, stopped: &StoppedValues) {
        self.restore_frame_values(stopped, false);
    }

    /// Restores the positions saved at an undo point, including
    /// the start of a run that was still playing.
    pub fn restore_animation_undo_values(&mut self, values: &StoppedValues) {
        self.restore_frame_values(values, true);
    }

    fn restore_frame_values(&mut self, stopped: &StoppedValues, include_playing: bool) {
        for (label, value, playing) in &stopped.0 {
            let Some(id) = self.id(label) else { continue };
            if self
                .animations
                .get(&id)
                .is_none_or(|a| !include_playing && a.playing)
            {
                continue;
            }
            let frame_value = match (value, self.defs[id.0]) {
                (Stopped::OnPath(state, position), Def::Path(d @ PathDef::On { .. })) => {
                    let _ = self.restore_path_state(id, d.update(self, state));
                    if let Some(position) = position {
                        self.path_animation_values.insert(id, *position);
                    }
                    self.path_state(id).map(|state| state.parameter())
                }
                (Stopped::Number(v), def) if def.free_scalar().is_some() => self
                    .update_number(id, *v, false)
                    .ok()
                    .and_then(|_| self.number(id)),
                _ => None,
            };
            if let (Some(value), Some(a)) = (frame_value, self.animations.get_mut(&id)) {
                a.frame_value = value;
                if include_playing {
                    // IncreasingOnce may have stopped on its own since
                    // the most recent journaled change of playback.
                    a.playing = *playing;
                }
            }
        }
        if include_playing && !self.has_animations() {
            self.animation_running = false;
        }
    }

    /// The objects that do not play have the values of the journal from here.
    pub fn forget_stopped_values(&mut self) {
        for a in self.animations.values_mut().filter(|a| !a.playing) {
            a.frame_value = f64::NAN;
        }
    }

    /// Whether an object plays, the timer running or paused (the reference
    /// shows its play button then).
    pub fn has_animations(&self) -> bool {
        self.unlabelled_animations.count > 0 || self.animations.values().any(|a| a.playing)
    }

    /// Whether the reference draws its play button
    /// (`AnimationManager.updateNeedToShowAnimationButton`): while an object
    /// with a constant speed plays. One whose speed is a number object or an
    /// expression has no button.
    pub fn needs_animation_button(&self) -> bool {
        self.unlabelled_animations.constant_speed
            || self
                .animations
                .values()
                .any(|a| a.playing && a.speed_object.is_none())
    }

    /// Whether the timer runs, playing or not.
    pub fn animation_running(&self) -> bool {
        self.animation_running
    }

    /// Starts or stops the timer (`AnimationManager.startAnimation` and
    /// `stopAnimation`); it starts only with a playing object.
    pub fn set_animation_running(&mut self, running: bool) {
        self.animation_running = running && self.has_animations();
    }

    /// Asks the application to hide `id`, as a command that hides an input
    /// does (`setEuclidianVisible(false)`); see
    /// [`Construction::take_look_requests`].
    pub(crate) fn request_hidden(&mut self, id: Id) {
        self.request_look(id, LookRequest::Hide);
    }

    pub(crate) fn request_look(&mut self, id: Id, look: LookRequest) {
        self.look_requests.push((id, look));
    }

    /// What commands asked for the look of objects since the last call,
    /// oldest first. The look belongs to the application, which applies the
    /// requests of the lines it runs.
    pub fn take_look_requests(&mut self) -> Vec<(Id, LookRequest)> {
        std::mem::take(&mut self.look_requests)
    }

    /// Whether `id` is a free number or angle (`update_number` sets it).
    fn free_scalar(&self, id: Id) -> Option<bool> {
        match self.defs.get(id.0) {
            Some(Def::Number(_)) => Some(false),
            Some(Def::Angle(_)) => Some(true),
            Some(Def::AngleObject(d)) if d.is_free() => Some(true),
            _ => None,
        }
    }

    /// Whether `id` is a free number or a free angle.
    pub fn is_free_scalar(&self, id: Id) -> bool {
        self.free_scalar(id).is_some()
    }

    /// Whether `id` is a point made by `Point(path)`, which moves along it.
    pub fn is_point_on_path(&self, id: Id) -> bool {
        matches!(self.defs.get(id.0), Some(Def::Path(PathDef::On { .. })))
    }

    /// Whether `id` can animate (`isAnimatable`): a free number or angle
    /// with both interval ends, or a point on a path that is not fixed.
    pub fn is_animatable(&self, id: Id) -> bool {
        match self.free_scalar(id) {
            Some(_) => self.slider_bounds(id).iter().all(Option::is_some),
            None if self.turtle(id).is_some() => true,
            None => self.is_point_on_path(id) && self.appearance(id).fixed != Some(true),
        }
    }

    /// Starts or stops the animation of `id` (`setAnimating`); `false` when
    /// it cannot animate. A number that is set animating goes on from its
    /// value; a point keeps the position it had. The timer is not touched.
    pub fn set_animation_playing(&mut self, id: Id, playing: bool) -> bool {
        let scalar = self.free_scalar(id);
        if scalar.is_none() && !self.is_point_on_path(id) && self.turtle(id).is_none() {
            return false;
        }
        let playing = playing && self.is_animatable(id);
        let mut animation = match self.animations.get(&id).copied() {
            Some(animation) => animation,
            None if playing => self.fresh_animation(id),
            None => return false,
        };
        if playing && !animation.playing {
            animation.serial = self.next_animation_serial();
        }
        animation.playing = playing;
        if scalar.is_some() {
            // `GeoNumeric.setAnimating` forgets the position
            animation.position = f64::NAN;
        }
        self.animations.insert(id, animation);
        true
    }

    /// The type of the animation of an object that had none
    /// (`getAnimationType`): `GeoPoint` is increasing by default.
    pub fn default_animation_mode(&self, id: Id) -> AnimationMode {
        if self.is_point_on_path(id) {
            AnimationMode::Increasing
        } else {
            AnimationMode::Oscillating
        }
    }

    /// The increment for a new slider with no step argument. GeoAngle
    /// starts with one degree. GeoNumeric chooses a step from the range.
    pub fn default_slider_step(&self, id: Id) -> Option<f64> {
        (self.free_scalar(id) == Some(true)).then_some(PI / 180.0)
    }

    /// The fixed increment used by the slider tab and pointer. An omitted
    /// numeric step and an explicitly automatic step have no fixed value.
    pub fn fixed_slider_step(&self, id: Id) -> Option<f64> {
        if let Some(style) = self
            .slider_animation_options
            .get(&id)
            .and_then(|o| o.inherited)
        {
            return style.step;
        }
        if self.automatic_option(id) {
            return None;
        }
        if let Some(source) = self.slider_animation_options(id)[0] {
            // A second replacement reads the already copied step, even
            // when the first copy encountered a pole or an undefined value.
            return match source {
                "NaN" => Some(f64::NAN),
                "Infinity" => Some(f64::INFINITY),
                "-Infinity" => Some(f64::NEG_INFINITY),
                _ => self.numeric_value(source),
            };
        }
        let style = self.slider_style(id);
        if let Some(source) = style.step_expression.as_deref() {
            return crate::expr::numeric_style_value(
                self,
                source,
                crate::expr::MAX_PRESENTATION_WORK,
            );
        }
        if let Some(step) = style.step {
            return Some(step);
        }
        if let Some(animation) = self.animation(id) {
            return (!animation.auto_step).then_some(animation.step);
        }
        self.default_slider_step(id)
    }

    /// Current increment for the pointer and the numeric property panel.
    /// Before playback the speed expression may exist only on the command.
    pub fn slider_step_value(&self, id: Id) -> f64 {
        if let Some(step) = self.fixed_slider_step(id) {
            return step;
        }
        self.automatic_slider_step(
            id,
            self.slider_speed_value(id),
            self.kind(id) == crate::Kind::Angle,
            self.animation(id).is_some_and(|a| a.playing),
        )
    }

    /// On XML read an absent output of AlgoRoots has a label if a
    /// speed uses it. Its return does not update that speed by itself.
    /// A sibling input, such as k in k*x(B), still propagates normally.
    pub fn read_slider_speed_inputs(&mut self) {
        self.refresh_inactive_speeds();
        self.inactive_speed_inputs.clear();
        // An unopened Slider command keeps its expression as text
        // until its first frame. Give it a reader only when necessary.
        if self
            .transient_slider_inputs
            .iter()
            .any(|&parent| !self.value(parent).is_defined())
        {
            let pending: Vec<_> = self
                .slider_animation_options
                .iter()
                .filter(|(id, _)| !self.animations.contains_key(*id))
                .filter_map(|(&id, options)| {
                    let source = options.args[1].as_deref()?;
                    if crate::expr::plain_number(source).is_some() {
                        return None;
                    }
                    crate::expr::argument_parents(self, source)
                        .into_iter()
                        .any(|parent| self.missing_interval_output(parent))
                        .then(|| (id, source.to_owned()))
                })
                .collect();
            for (id, source) in pending {
                let _ = self.set_playback_speed(id, &source);
            }
        }
        for (&id, a) in &self.animations {
            let Some(object) = a.speed_object else {
                continue;
            };
            if !self.has_slider_bounds(id) || !self.label(object).starts_with("\0speed") {
                continue;
            }
            for parent in self.reads(object) {
                if self.missing_interval_output(parent) {
                    self.inactive_speed_inputs.insert((parent, object));
                }
            }
        }
        self.read_late_root_readers();
        // One pass per XML read, so that a typed line only looks its
        // target up (`is_twice_listed_root`).
        self.twice_listed_roots = self
            .ids()
            .filter(|&id| {
                matches!(self.def(id), Def::Analysis(d)
                    if d.interval_root_slot().is_some_and(|slot| slot > 0))
                    && !self.value(id).is_defined()
                    && !self.label(id).starts_with('\0')
                    && self.read_only_by_sliders(id)
            })
            .collect();
    }

    /// The objects of the construction that read a later output of a root
    /// command which the XML read found without a root. The return of the
    /// root does not update them, nor does its loss, until the next read.
    ///
    /// Desktop 112919f, measured with `n = x(C)`, `Q = (x(C), 1)`,
    /// `Q = C + (1, 1)`, `Line(P, C)` and `Midpoint(P, C)` on
    /// `{A, B, C} = Roots(f, 1, b)`, saved at `b = 2`, 4 or 7: after
    /// `SetValue(b, 10)` the three roots are back and each reader stays
    /// undefined, although its input is still `C`. Another XML read or
    /// `UpdateConstruction()` computes it.
    ///
    /// `AlgoRoots.initPoints` detaches a later point that has no root
    /// (`setParentAlgorithm(null)`) while the command is read, before the
    /// file names a reader. `GeoElement.addToUpdateSets` then puts the
    /// algorithm of the reader into the update set of the point and stops,
    /// because it climbs through `algoParent` only. The next `initPoints`
    /// attaches the point again, but no update set above it gets the reader,
    /// so the cascade of `b` (`AlgoElement.updateCascadeAlgos`, which only
    /// calls `update` on the outputs) never reaches it. A reader that is in
    /// those sets by another input is updated with the command: `x(C) + b`,
    /// `(x(A), x(C))` through the first point, which is never detached, and
    /// `(x(B), x(C))` when `B` had its root in the file. `x(C) + k` follows
    /// `k` alone and keeps its number when `C` loses its root again.
    ///
    /// The edges go into the set that the speeds use: the cascade skips
    /// them, `refresh_inactive_speeds` visits their readers and the next
    /// read builds the set anew. One pass per XML read; an edit only looks
    /// an edge up. A reader typed after the read is left alone (not
    /// measured), as is an object without a label.
    fn read_late_root_readers(&mut self) {
        let mut inactive = Vec::new();
        // The outputs of one command read the same inputs.
        let mut above: Option<(Vec<Id>, Option<std::collections::BTreeSet<Id>>)> = None;
        for parent in self.ids() {
            if !self.missing_interval_output(parent) {
                continue;
            }
            for child in self.children(parent) {
                if !self.is_late_root_reader(parent, child) {
                    continue;
                }
                let inputs = self.read_ids(&self.def(parent));
                let known = matches!(&above, Some((of, _)) if *of == inputs);
                if !known {
                    let objects =
                        self.attached_ancestors(&inputs, |id| self.missing_interval_output(id));
                    above = Some((inputs, objects));
                }
                // Too many objects to look at: the reader is updated as before.
                let Some((_, Some(objects))) = &above else {
                    continue;
                };
                let detached = |id| self.missing_interval_output(id);
                if !self.follows_attached_inputs(child, objects, detached) {
                    inactive.push((parent, child));
                }
            }
        }
        self.inactive_speed_inputs.extend(inactive);
    }

    /// Whether the file that made this construction can have another value of
    /// `reader` than its inputs give, as [`Self::read_late_root_readers`] says:
    /// `reader` is computed from later points of root commands, and nothing
    /// else connects it to what those commands read.
    ///
    /// Desktop 112919f, recorded with `n = x(C)`, `n = x(C) + k` and
    /// `m = n + 1` on `Roots`, `Extremum` and `Intersect` in an interval: the
    /// reader is saved undefined beside a root that came back, and with the
    /// number it had beside a root that was lost. Reading the file computes
    /// it. This read cannot know which roots the file before had, so that
    /// every later point counts as detached then. True only for these two
    /// changes: the reader is defined and `saved` is not, or the other way
    /// round while one of those points has no root. A walk that is too long
    /// is no proof.
    pub fn reads_late_roots_only(&self, reader: Id, saved: bool) -> bool {
        if self.label(reader).starts_with('\0') || self.late_root(reader) {
            return false;
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut pending = vec![reader];
        let mut roots = Vec::new();
        while let Some(id) = pending.pop() {
            for parent in self.read_ids(&self.def(id)) {
                if !seen.insert(parent) {
                    continue;
                }
                if seen.len() > Self::MAX_UPDATE_SET_WALK {
                    return false;
                }
                match self.late_root(parent) {
                    true => roots.push(parent),
                    false => pending.push(parent),
                }
            }
        }
        let lost = roots.iter().any(|&root| !self.value(root).is_defined());
        !roots.is_empty()
            && self.value(reader).is_defined() != saved
            && lost == saved
            && roots.iter().all(|&root| {
                self.attached_ancestors(&self.read_ids(&self.def(root)), |id| self.late_root(id))
                    .is_some_and(|above| above.is_disjoint(&seen))
            })
    }

    /// Whether `id` is a point behind the first one of a command that removes
    /// its points without a root.
    fn late_root(&self, id: Id) -> bool {
        match self.def(id) {
            Def::Analysis(d) => d.removable_slot().is_some_and(|slot| slot > 0),
            Def::IntersectBoundary(d) => d.interval_index().is_some_and(|slot| slot > 0),
            _ => false,
        }
    }

    /// Whether the labelled object `child` computes from the output `parent`
    /// of a root command and is no output of such a command itself. The
    /// expressions of a slider have their own rules
    /// (`read_slider_speed_inputs`).
    fn is_late_root_reader(&self, parent: Id, child: Id) -> bool {
        let def = self.def(child);
        let output = match def {
            Def::Analysis(d) => d.removable_slot().is_some(),
            Def::IntersectBoundary(d) => d.interval_index().is_some(),
            _ => false,
        };
        !output && !self.label(child).starts_with('\0') && self.read_ids(&def).contains(&parent)
    }

    /// The most objects one reader or one command is followed through.
    const MAX_UPDATE_SET_WALK: usize = 4096;

    /// `inputs` and everything they are computed from, not through an
    /// output that the read detached (`detached`): the objects whose
    /// cascade updates the command. `None` when there are too many.
    fn attached_ancestors(
        &self,
        inputs: &[Id],
        detached: impl Fn(Id) -> bool,
    ) -> Option<std::collections::BTreeSet<Id>> {
        let mut seen = std::collections::BTreeSet::new();
        let mut pending = Vec::new();
        for &input in inputs {
            if !detached(input) && seen.insert(input) {
                pending.push(input);
            }
        }
        while let Some(id) = pending.pop() {
            for parent in self.read_ids(&self.def(id)) {
                if detached(parent) || !seen.insert(parent) {
                    continue;
                }
                if seen.len() > Self::MAX_UPDATE_SET_WALK {
                    return None;
                }
                pending.push(parent);
            }
        }
        Some(seen)
    }

    /// Whether the update set of an object of `above` has `reader`: one of
    /// them is reached from it without passing a detached output
    /// (`detached`). A walk that is too long counts as reaching one.
    fn follows_attached_inputs(
        &self,
        reader: Id,
        above: &std::collections::BTreeSet<Id>,
        detached: impl Fn(Id) -> bool,
    ) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        let mut pending = vec![reader];
        while let Some(id) = pending.pop() {
            for parent in self.read_ids(&self.def(id)) {
                if detached(parent) {
                    continue;
                }
                if above.contains(&parent) {
                    return true;
                }
                if seen.insert(parent) {
                    if seen.len() > Self::MAX_UPDATE_SET_WALK {
                        return true;
                    }
                    pending.push(parent);
                }
            }
        }
        false
    }

    fn missing_interval_output(&self, parent: Id) -> bool {
        !self.value(parent).is_defined() && self.late_root(parent)
    }

    /// Whether `id` is a later point of `Roots(f, a, b)` that the last XML
    /// read found without a root while only sliders read it (a speed, a
    /// step or an end of the interval), whatever its value is now.
    ///
    /// Desktop 112919f. `AlgoRoots.initPoints` detaches such a point while
    /// the command is read (`setParentAlgorithm(null)`: the numbers of the
    /// sliders are read later, so nothing reads it yet), so it is
    /// independent (`GeoElement.isIndependent`) when the labels of the file
    /// are set, and the construction lists it once more beside the command.
    /// The next `initPoints` attaches it again, but the second entry stays
    /// until the next read: the file and the XML that
    /// `Construction.replace` builds have two elements of the point, the
    /// second one with the coordinates it has then. For a real algorithm
    /// reader the replacement takes the typed value. A file read with all
    /// the roots gives one element. Only `Roots` on an interval was probed.
    pub fn is_twice_listed_root(&self, id: Id) -> bool {
        self.twice_listed_roots.contains(&id)
            && matches!(self.def(id), Def::Analysis(d) if d.interval_root_slot().is_some())
    }

    /// Takes over from `old`, which a replay of the journal without a read
    /// takes the place of, the objects that do not follow a returned root
    /// ([`Self::read_late_root_readers`]) with the values they have. `name`
    /// gives the present label of an object that has no new definition. A new
    /// name of the root updates the reader.
    pub fn carry_unreached_readers_from<'a>(
        &mut self,
        old: &'a Construction,
        name: impl Fn(&'a str) -> Option<&'a str>,
    ) {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for &(parent, reader) in &old.inactive_speed_inputs {
            let now = |id| {
                let label = old.label(id);
                name(label)
                    .filter(|_| !label.starts_with('\0'))
                    .and_then(|label| self.id(label))
            };
            let renamed = now(parent).is_some_and(|id| self.label(id) != old.label(parent));
            let Some((parent, id)) = now(parent).zip(now(reader)) else {
                continue;
            };
            if !self.reads(id).contains(&parent) {
                continue;
            }
            self.inactive_speed_inputs.insert((parent, id));
            if renamed {
                continue;
            }
            self.values[id.0] = old.value(reader);
            for child in self.children[id.0].iter() {
                dirty.insert(self.evaluation_rank(child));
            }
        }
        self.propagate_dirty(dirty, 0);
    }

    /// UpdateConstruction visits these algorithms directly, even
    /// though a returning root did not notify them.
    pub fn refresh_inactive_speeds(&mut self) {
        if self.inactive_speed_inputs.is_empty() {
            return;
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.len());
        for &(_, reader) in &self.inactive_speed_inputs {
            dirty.insert(self.evaluation_rank(reader));
        }
        self.propagate_dirty(dirty, 0);
    }

    /// The speed as read by getAnimationSpeed, including before the
    /// first frame when only the Slider command holds the expression.
    pub fn slider_speed_value(&self, id: Id) -> f64 {
        self.animation_speed(id).unwrap_or_else(|| {
            self.slider_animation_options(id)[1]
                .and_then(|source| {
                    crate::expr::numeric_style_value(
                        self,
                        source,
                        crate::expr::MAX_PRESENTATION_WORK,
                    )
                })
                .map_or(1., Self::limited_speed)
        })
    }

    /// The speed definition for the properties dialog and XML. A
    /// numeric literal has no speed object, but its original decimals
    /// still matter on file. Ignore a stale literal after a speed edit.
    pub fn slider_speed_source(&self, id: Id) -> Option<String> {
        self.animation_speed_source(id).or_else(|| {
            let speed = self.animation(id).map(|a| a.speed);
            let saved = self
                .appearance(id)
                .saved_animation
                .as_ref()
                .and_then(|a| a.speed.as_deref());
            self.slider_animation_options(id)[1]
                .into_iter()
                .chain(saved)
                .find(|&source| {
                    speed.is_none_or(|value| {
                        if matches!(source, "NaN" | "?") {
                            return value.is_nan();
                        }
                        crate::expr::plain_number(source) == Some(value)
                    })
                })
                .map(str::to_owned)
        })
    }

    /// The animation of an object that had none: the reference's defaults,
    /// with the increment and the speed the `Slider` command or a file gave.
    /// A new number has an automatic increment; a free angle has the fixed
    /// increment of the default angle, one degree.
    fn default_animation(&self, id: Id) -> Animation {
        let step = self.fixed_slider_step(id);
        let mut animation =
            Animation::playing(step.unwrap_or(PI / 180.0), self.default_animation_mode(id));
        // Setting a property does not start the animation.
        animation.playing = false;
        animation.auto_step = step.is_none();
        animation
    }

    fn playback_reader(&self, id: Id) -> SpeedReader {
        if self.has_slider_bounds(id) && self.free_scalar(id).is_some() {
            SpeedReader::PreviousFrame
        } else {
            SpeedReader::IndependentOf(id)
        }
    }

    pub(super) fn fresh_animation(&mut self, id: Id) -> Animation {
        let mut animation = self.default_animation(id);
        if let Some(source) = self.slider_animation_options(id)[1].map(str::to_owned) {
            match self.speed_source(self.playback_reader(id), &source) {
                Ok(Speed::Constant(speed)) => animation.speed = speed,
                Ok(Speed::Object(object)) => animation.speed_object = Some(object),
                Err(_) => {}
            }
        }
        animation
    }

    /// The animation `id` gets when it starts, read without keeping it: the
    /// speed object an expression of its command needs is made for the
    /// reading and removed again, so a read never adds objects.
    pub(super) fn read_fresh_animation<T>(
        &mut self,
        id: Id,
        read: impl FnOnce(&Self, Animation) -> T,
    ) -> T {
        let start = self.checkpoint();
        let animation = self.fresh_animation(id);
        let result = read(self, animation);
        self.discard_since(start);
        result
    }

    /// The animation of `id`, or the one it gets when it starts.
    fn animation_or_fresh(&mut self, id: Id) -> Option<Animation> {
        match self.animations.get(&id).copied() {
            Some(animation) => Some(animation),
            None if self.is_point_on_path(id) || self.free_scalar(id).is_some() => {
                Some(self.fresh_animation(id))
            }
            None => None,
        }
    }

    /// Sets the type of the animation of `id` from a saved code
    /// (`setAnimationType`); `false` when `id` cannot animate.
    pub fn set_animation_mode(&mut self, id: Id, code: u8) -> bool {
        let Some(mut animation) = self.animation_or_fresh(id) else {
            return false;
        };
        animation.mode = AnimationMode::from_code(i64::from(code));
        animation.direction = animation.mode.direction();
        self.animations.insert(id, animation);
        true
    }

    /// Sets the speed of the animation of `id` from the text a file or the
    /// `Slider` command holds (`processAnimationSpeedList`): a number stays
    /// a constant, anything else is a number object of the construction
    /// that every step reads again.
    pub fn set_animation_speed(&mut self, id: Id, source: &str) -> Result<(), String> {
        self.install_speed(id, source, SpeedReader::IndependentOf(id))
    }

    /// The file and the animation dialog sample a slider before moving
    /// it. The next frame reads its newly propagated value.
    pub(crate) fn set_playback_speed(&mut self, id: Id, source: &str) -> Result<(), String> {
        self.install_speed(id, source, self.playback_reader(id))
    }

    /// Replacing the slider already invalidates checkpoints. Reuse its
    /// private expression here, keeping the IDs of all named inputs and
    /// the graph's ordinary cycle and work checks. A property change or
    /// a temporary read must never redefine an existing object.
    pub(super) fn replace_slider_speed(&mut self, id: Id, source: &str) -> Result<(), String> {
        let slot = self
            .animation_speed_object(id)
            .filter(|&object| self.label(object).starts_with("\0speed"))
            .or_else(|| self.slider_animation_options.get(&id)?.speed_slot)
            .filter(|&object| {
                !self.has_dependents(object)
                    && !self
                        .animations
                        .iter()
                        .any(|(&other, a)| other != id && a.speed_object == Some(object))
            });
        let Some(slot) = slot else {
            return self.set_playback_speed(id, source);
        };
        if self.animation_speed_source(id).as_deref() == Some(source) {
            return Ok(());
        }
        let direct = crate::expr::plain_number(source).is_some()
            || matches!(crate::script::ungroup(source), "?" | "NaN")
            || self.resolve_label(source).is_some();
        // Validate the new reader before detaching anything. In
        // particular a named object can exceed the dependency budget.
        let speed = if direct {
            self.speed_source(SpeedReader::PreviousFrame, source)?
        } else {
            Speed::Object(slot)
        };
        let label = self.label(slot).to_owned();
        // Detach the old inputs while the slot is idle. Only anonymous
        // readers of disappearing outputs outlive the previous speed.
        let expression = if direct { "1" } else { source };
        if self.construction_source(slot) != Some(expression) {
            self.redefine(slot, false, |c| {
                let fresh = c.speed_expression(&label, expression)?;
                c.check_speed_inputs(SpeedReader::PreviousFrame, fresh)?;
                Ok(Some(fresh))
            })?;
        }
        self.slider_animation_options
            .entry(id)
            .or_default()
            .speed_slot = Some(slot);
        self.apply_speed(id, self.animations[&id], speed, source);
        Ok(())
    }

    fn install_speed(&mut self, id: Id, source: &str, reader: SpeedReader) -> Result<(), String> {
        // Do not materialise a helper for the old speed just to replace
        // it, or a duplicate when the dialog starts a fresh animation.
        let animation = if let Some(&a) = self.animation(id) {
            a
        } else if self.is_point_on_path(id) || self.free_scalar(id).is_some() {
            self.default_animation(id)
        } else {
            return Err(format!(
                "`{}` cannot animate",
                self.labels.get(id.0).map(String::as_str).unwrap_or("")
            ));
        };
        let stored = self.animation_speed_source(id);
        let speed =
            if stored.as_deref() == Some(source) && matches!(reader, SpeedReader::PreviousFrame) {
                Speed::Object(animation.speed_object.expect("speed source has an object"))
            } else {
                self.speed_source(reader, source)?
            };
        self.apply_speed(id, animation, speed, source);
        Ok(())
    }

    fn apply_speed(&mut self, id: Id, mut animation: Animation, speed: Speed, source: &str) {
        if let Some(old) = animation.speed_object {
            if !self.inactive_speed_inputs.is_empty() {
                self.inactive_speed_inputs
                    .retain(|&(_, object)| object != old);
            }
        }
        match speed {
            Speed::Constant(speed) => {
                animation.speed = speed;
                animation.speed_object = None;
            }
            Speed::Object(object) => {
                self.retired_speed_readers.remove(&object);
                if self.has_slider_bounds(id) && self.label(object).starts_with("\0speed") {
                    self.keep_slider_inputs(source);
                }
                animation.speed_object = Some(object);
                animation.speed = number_at(self, object);
            }
        }
        // The property editor replaces the command's speed as well.
        // Otherwise an old expression can supersede an edited constant
        // on export and become live again when the file is opened.
        if let Some(options) = self.slider_animation_options.get_mut(&id) {
            if let Some(stored) = &mut options.args[1] {
                source.clone_into(stored);
            }
        }
        self.animations.insert(id, animation);
    }

    /// The increment and speed arguments of the long slider command.
    pub(crate) fn set_slider_command_options(
        &mut self,
        id: Id,
        [step, speed]: [&str; 2],
    ) -> Result<(), String> {
        if !self.has_slider_bounds(id) {
            return Err(format!("`{}` is not a slider", self.label(id)));
        }
        let value = self
            .numeric_value(step)
            .ok_or_else(|| format!("`{step}` is not a number"))?;
        self.set_playback_speed(id, speed)?;
        let animation = self.animations.get_mut(&id).expect("animation speed set");
        animation.auto_step = !value.is_finite();
        if value.is_finite() {
            animation.step = value;
        }
        self.set_slider_animation_options(id, &[step, speed], !value.is_finite());
        Ok(())
    }

    /// The number object the speed of `id` is read from, if it is one.
    pub fn animation_speed_object(&self, id: Id) -> Option<Id> {
        self.animations.get(&id)?.speed_object
    }

    /// What a saved file holds for the speed of `id` when it is a number
    /// object: the label, or the expression of an object without one.
    pub fn animation_speed_source(&self, id: Id) -> Option<String> {
        let object = self.animation_speed_object(id)?;
        let label = self.label(object);
        Some(if label.starts_with('\0') {
            self.construction_source(object).unwrap_or(label).to_owned()
        } else {
            label.to_owned()
        })
    }

    /// The speed of the animation of `id` as every step reads it
    /// (`getAnimationSpeed`): cut to `-100` to `100`, an undefined one is 0.
    pub fn animation_speed(&self, id: Id) -> Option<f64> {
        self.animations.get(&id).map(|a| Self::speed_of(self, a))
    }

    /// `getAnimationSpeed` of an animation.
    fn speed_of(c: &Construction, animation: &Animation) -> f64 {
        let speed = match animation.speed_object {
            Some(object) => number_at(c, object),
            None => animation.speed,
        };
        Self::limited_speed(speed)
    }

    fn limited_speed(speed: f64) -> f64 {
        if speed.is_nan() {
            0.0
        } else {
            speed.clamp(-MAX_ANIMATION_SPEED, MAX_ANIMATION_SPEED)
        }
    }

    /// Reads the speed of an animation for a step: the value of its speed
    /// object at this moment is the one the properties show.
    fn read_speed(&self, animation: &mut Animation) -> f64 {
        if let Some(object) = animation.speed_object {
            animation.speed = number_at(self, object);
        }
        Self::speed_of(self, animation)
    }

    fn speed_source(&mut self, reader: SpeedReader, source: &str) -> Result<Speed, String> {
        if let Some(value) = crate::expr::plain_number(source) {
            return Ok(Speed::Constant(value));
        }
        if matches!(crate::script::ungroup(source), "?" | "NaN") {
            return Ok(Speed::Constant(f64::NAN));
        }
        // A refused expression leaves no object behind.
        let start = self.checkpoint();
        let result = self.speed_object_of(reader, source);
        if result.is_err() {
            self.discard_since(start);
        }
        result.map(Speed::Object)
    }

    fn speed_object_of(&mut self, reader: SpeedReader, source: &str) -> Result<Id, String> {
        let object = match self.resolve_label(source) {
            Some(id) if self.kind(id).is_number() => id,
            Some(_) => return Err(format!("`{source}` is not a number")),
            None => {
                let label = format!("\0speed{}", self.len());
                self.speed_expression(&label, source)?
            }
        };
        self.check_speed_inputs(reader, object)?;
        Ok(object)
    }

    fn speed_expression(&mut self, label: &str, source: &str) -> Result<Id, String> {
        if !crate::expr::argument_object(self, source, label, crate::Kind::Number) {
            return Err(format!("`{source}` is not a number"));
        }
        let id = self
            .id(label)
            .ok_or_else(|| format!("`{source}` is not a number"))?;
        self.remember_construction_source(id, source);
        Ok(id)
    }

    fn check_speed_inputs(&self, reader: SpeedReader, object: Id) -> Result<(), String> {
        // Walk the same bounded input graph for both kinds of readers.
        let mut remaining = super::MAX_REDEFINITION_EDGES;
        let mut parents = vec![object];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(parent) = parents.pop() {
            if matches!(reader,SpeedReader::IndependentOf(owner) if parent==owner) {
                return Err("animation speed is circular".into());
            }
            if seen.insert(parent) {
                let reads = self.reads(parent);
                remaining = remaining
                    .checked_sub(1 + reads.len())
                    .ok_or("animation speed exceeds the dependency budget")?;
                parents.extend(reads);
            }
        }
        Ok(())
    }

    /// Sets the increment of the slider `id` from the text a file holds
    /// (`processAnimationStepList`): an undefined one makes the increment
    /// automatic, for an angle too, whose increment is a degree by default.
    pub fn set_animation_step(&mut self, id: Id, source: &str) -> Result<(), String> {
        self.install_animation_step(id, source, false)
    }

    pub(crate) fn install_animation_step(
        &mut self,
        id: Id,
        source: &str,
        retain: bool,
    ) -> Result<(), String> {
        if !self.has_slider_track(id) {
            return Err(format!("`{}` is not a slider", self.label(id)));
        }
        let step = match self.numeric_value(source) {
            None => return Err(format!("`{source}` is not a number")),
            Some(step) if step.is_nan() && !retain => None,
            Some(step) => Some(step),
        };
        self.set_slider_increment(id, step.filter(|s| s.is_finite()));
        // Preserve the literal's spelling too. The panel rounds to
        // eight decimal places, but the XML retains the definition.
        if step.is_some() {
            self.set_slider_animation_options(id, &[source], false);
        }
        // the animation an object gets when it starts follows the increment
        let Some(mut animation) = self.animation_or_fresh(id) else {
            return Ok(());
        };
        animation.auto_step = step.is_none();
        if let Some(step) = step {
            animation.step = step;
        }
        self.animations.insert(id, animation);
        Ok(())
    }

    pub(crate) fn restore_animation_step_source(&mut self, id: Id, source: &str) {
        use crate::expr::{numeric_style_value, MAX_PRESENTATION_WORK};
        if !self.has_slider_bounds(id)
            || numeric_style_value(self, source, MAX_PRESENTATION_WORK).is_none_or(f64::is_nan)
        {
            return;
        }
        let mut style = self.slider_style(id).clone();
        style.step = None;
        style.step_expression = Some(source.into());
        self.set_slider_style(id, style);
        if let Some(animation) = self.animations.get_mut(&id) {
            animation.auto_step = false;
        }
    }

    /// Whether the slider `id` jumps to random values while it animates
    /// (`GeoNumeric.isRandom`).
    pub fn is_random_slider(&self, id: Id) -> bool {
        self.random_sliders.contains(&id)
    }

    /// `GeoNumeric.setRandom`; `false` when `id` is not a free number.
    pub fn set_slider_random(&mut self, id: Id, random: bool) -> bool {
        if self.free_scalar(id).is_none() {
            return false;
        }
        if random {
            self.random_sliders.insert(id);
        } else {
            self.random_sliders.remove(&id);
        }
        true
    }

    /// `getRandom`: one of the values the increment fits in.
    fn random_value(&mut self, [min, max]: [f64; 2], increment: f64) -> f64 {
        let n = 1i32.wrapping_add(java_round((max - min) / increment) as i32);
        let value = min + (self.random.next_double() * f64::from(n)).floor() * increment;
        check_decimal_fraction(value)
    }

    /// `GeoNumeric.updateRandomNoCascade`: the next value of a random slider
    /// with an interval.
    pub fn next_random_value(&mut self, id: Id) -> Option<f64> {
        if !self.random_sliders.contains(&id) {
            return None;
        }
        let [Some(min), Some(max)] = self.slider_bounds(id) else {
            return None;
        };
        let increment = self.key_increment(id)?;
        Some(self.random_value([min, max], increment))
    }

    /// Seeds the numbers a random slider jumps to (`setRandomSeed`).
    pub fn set_random_seed(&mut self, seed: i32) {
        self.random = JavaRandom::new(seed);
    }

    /// The generator of the random sliders and commands
    /// (`Kernel.randomNumberGenerator`).
    pub(crate) fn random_generator(&self) -> &JavaRandom {
        &self.random
    }

    /// Whether a file is being saved (`Kernel.setSaving`): no frame runs
    /// meanwhile.
    pub fn set_saving(&mut self, saving: bool) {
        self.saving = saving;
    }

    /// Where the animation of `id` goes on from.
    pub(super) fn set_animation_position(&mut self, id: Id, position: f64) {
        if let Some(a) = self.animations.get_mut(&id) {
            a.position = position;
            if !a.frame_value.is_nan() {
                // A cascade can clamp this frame while another slider
                // advances. The clamped value is the one written to XML.
                a.frame_value = position;
            }
        }
    }

    /// A value set by hand is where the animation goes on from.
    pub(super) fn reset_animation_position(&mut self, id: Id) {
        if let Some(a) = self.animations.get_mut(&id) {
            a.position = f64::NAN;
            a.frame_value = f64::NAN;
        }
    }

    /// `GeoPoint.setCoords`: the animation of the point `id` on `path` goes
    /// on from the normalized parameter (0 to 1) its state was placed at.
    pub(super) fn remember_path_animation_value(&mut self, id: Id, path: Id, state: &PathState) {
        let geometry = algo::path::geom(self, path);
        let (min, max) = geometry.range();
        let value = algo::path::to_normalized(state.animation_parameter(), min, max);
        self.path_animation_values.insert(id, value);
        // placed by hand, not by a frame
        if let Some(a) = self.animations.get_mut(&id) {
            a.frame_value = f64::NAN;
        }
    }

    /// One frame of every playing object at `frame_rate` frames per second
    /// (clamped to the reference's range), the one started last first, then
    /// the update of everything that depends on the objects that changed
    /// (`AnimationManager.sliderStep`). Returns whether a value changed;
    /// nothing moves while the timer is off or a file is saved.
    pub fn animate(&mut self, frame_rate: f64) -> bool {
        self.animate_each(frame_rate, |_| ())
    }

    /// [`Self::animate`], telling `moved` every object whose value the frame
    /// changed, in the order of the frame.
    pub fn animate_each(&mut self, frame_rate: f64, mut moved: impl FnMut(Id)) -> bool {
        if self.saving || !self.animation_running {
            return false;
        }
        let frame_rate = if frame_rate.is_nan() {
            MAX_ANIMATION_FRAME_RATE
        } else {
            frame_rate.clamp(MIN_ANIMATION_FRAME_RATE, MAX_ANIMATION_FRAME_RATE)
        };
        // the manager walks its list from the last added to the first
        let mut playing: Vec<(u64, Id)> = self
            .animations
            .iter()
            .filter(|(_, a)| a.playing)
            .map(|(&id, a)| (a.serial, id))
            .collect();
        if playing.is_empty() {
            return false;
        }
        playing.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        let mut changed = false;
        for &(_, id) in &playing {
            if self.animation_step(id, frame_rate) {
                changed = true;
                moved(id);
            }
        }
        // the timer stops with the last playing object
        if !self.has_animations() {
            self.animation_running = false;
        }
        changed
    }

    fn animation_step(&mut self, id: Id, frame_rate: f64) -> bool {
        match self.defs.get(id.0) {
            Some(Def::Number(_) | Def::Angle(_) | Def::AngleObject(_)) => {
                self.slider_step(id, frame_rate)
            }
            Some(Def::Path(PathDef::On { .. })) => self.point_step(id, frame_rate),
            Some(Def::Turtle) => self.turtle_step(id, frame_rate),
            _ => false,
        }
    }

    /// `GeoNumeric.getAnimationStep` while the object animates: the fixed
    /// increment, or for an automatic one the pretty number of the width.
    fn animation_increment(&self, id: Id, animation: &Animation, speed: f64, angle: bool) -> f64 {
        if animation.auto_step {
            return self.automatic_slider_step(id, speed, angle, animation.playing);
        }
        if let Some(source) = self.slider_style(id).step_expression.as_deref() {
            return crate::expr::numeric_style_value(
                self,
                source,
                crate::expr::MAX_PRESENTATION_WORK,
            )
            .unwrap_or(f64::NAN);
        }
        self.slider_animation_options(id)[0]
            .filter(|step| crate::expr::plain_number(step).is_none())
            .and_then(|step| self.numeric_value(step))
            .unwrap_or(animation.step)
    }

    fn automatic_slider_step(&self, id: Id, speed: f64, angle: bool, playing: bool) -> f64 {
        let [min, max] = self.slider_bound_values(id);
        let drag_increment = if angle {
            PI / 180.0
        } else {
            DEFAULT_SLIDER_INCREMENT
        };
        let automatic = match (min, max) {
            (Some(min), Some(max)) if angle => {
                next_pretty_number((max - min) * speed * (180.0 / PI) * AUTO_STEP_MUL_ANGLE)
                    * (PI / 180.0)
            }
            (Some(min), Some(max)) => next_pretty_number((max - min) * speed * AUTO_STEP_MUL),
            _ if angle => PI / 180.0,
            _ => 0.05,
        };
        if playing || automatic >= drag_increment {
            automatic
        } else {
            drag_increment
        }
    }

    /// `getAnimationStep` of a free number, of a free angle or of a point: the
    /// increment the keyboard and the export of an animation step it by.
    pub fn key_increment(&mut self, id: Id) -> Option<f64> {
        if let Some(angle) = self.free_scalar(id) {
            return Some(match self.animations.get(&id).copied() {
                Some(mut animation) => {
                    let speed = self.read_speed(&mut animation);
                    self.animation_increment(id, &animation, speed, angle)
                }
                None => self.read_fresh_animation(id, |kernel, mut animation| {
                    let speed = kernel.read_speed(&mut animation);
                    kernel.animation_increment(id, &animation, speed, angle)
                }),
            });
        }
        // `GeoPoint` starts with the increment 0.1
        matches!(self.value(id), Value::Point { .. }).then_some(DEFAULT_SLIDER_INCREMENT)
    }

    /// Whether the increment of the free number `id` is automatic
    /// (`isAutoStep`).
    pub fn has_auto_increment(&mut self, id: Id) -> bool {
        match self.animations.get(&id) {
            Some(animation) => animation.auto_step,
            None => self.read_fresh_animation(id, |_, animation| animation.auto_step),
        }
    }

    /// Where `GeoPoint.addToPathParameter` takes the point `id` on its path;
    /// `None` when `id` is no such point or the path ends there
    /// (`Path.cannotAdd`). Nothing changes.
    pub fn path_position_after(&self, id: Id, increment: f64) -> Option<(f64, f64)> {
        let path = match self.defs.get(id.0) {
            Some(Def::Path(PathDef::On { path })) => *path,
            _ => return None,
        };
        let geometry = algo::path::geom(self, path);
        if !geometry.is_defined() {
            return None;
        }
        let mut state = self.paths[self.path_slot(id.0)?].1;
        let t = state.parameter();
        let (min, max) = geometry.range();
        let threshold = if increment < 0.0 { min } else { max };
        if max - min > MIN_PRECISION && (t - threshold).abs() < STANDARD_PRECISION {
            return None;
        }
        state.put_t(t + increment);
        geometry.path_changed(&mut state);
        state.update_coords();
        match PathDef::value(&state) {
            Value::Point { x, y } if x.is_finite() && y.is_finite() => Some((x, y)),
            _ => None,
        }
    }

    /// `GeoNumeric.doAnimationStep`, for a number or an angle with an
    /// interval.
    fn slider_step(&mut self, id: Id, frame_rate: f64) -> bool {
        let [Some(min), Some(max)] = self.slider_bounds(id) else {
            // an endpoint that is not a number: nothing moves
            return false;
        };
        let Some(angle) = self.free_scalar(id) else {
            return false;
        };
        let Some(mut a) = self.animations.get(&id).copied().filter(|a| a.playing) else {
            return false;
        };
        // an undefined slider (a reversed interval) reads as NaN
        let old = match self.values[id.0] {
            Value::Number(v) => v,
            _ => f64::NAN,
        };
        let speed = self.read_speed(&mut a);
        let width = max - min;

        if self.random_sliders.contains(&id) {
            // the position is an accumulator that runs from 0 to the increment
            let increment = self.animation_increment(id, &a, speed, angle);
            if a.position < -2.0 * increment {
                a.position = 0.0;
            }
            let step = width * speed / (STANDARD_ANIMATION_TIME * frame_rate);
            if a.position.is_nan() || a.position < 0.0 {
                a.position = 0.0;
            }
            a.position += step.abs();
            if a.position > increment {
                a.position -= increment;
                let value = self.random_value([min, max], increment);
                return self.set_animated_number(id, a, self.styled_angle(id, angle, value));
            }
            self.animations.insert(id, a);
            return false;
        }

        let step = width * speed * a.direction / (STANDARD_ANIMATION_TIME * frame_rate);
        if a.position.is_nan() {
            a.position = old;
        }
        a.position += step;
        match a.mode {
            AnimationMode::Increasing | AnimationMode::Decreasing => {
                if a.position > max {
                    a.position -= width;
                } else if a.position < min {
                    a.position += width;
                }
            }
            AnimationMode::IncreasingOnce => {
                if a.position > max {
                    a.playing = false;
                    a.position = f64::NAN;
                    // already at the end: nothing changed
                    if max == old {
                        self.animations.insert(id, a);
                        return false;
                    }
                    return self.set_animated_number(id, a, self.styled_angle(id, angle, max));
                } else if a.position < min {
                    a.playing = false;
                    a.position = f64::NAN;
                    return self.set_animated_number(id, a, self.styled_angle(id, angle, min));
                }
            }
            AnimationMode::Oscillating | AnimationMode::Other(_) => {
                if a.position >= max {
                    a.position = max;
                    a.direction = -a.direction;
                } else if a.position <= min {
                    a.position = min;
                    a.direction = -a.direction;
                }
            }
        }
        let increment = self.animation_increment(id, &a, speed, angle);
        let mut value = min + round_to_scale(a.position - min, increment);
        if increment > MIN_PRECISION {
            // round to decimal fraction, e.g. 2.800000000001 to 2.8
            value = check_decimal_fraction(value);
        }
        let value = self.styled_angle(id, angle, value);
        // `setValue` keeps the value in the interval with ordered tests,
        // which a reversed interval also passes through; nothing changed
        // when that value is the old one
        if self.clamp_slider(id, value) == old {
            self.animations.insert(id, a);
            return false;
        }
        self.set_animated_number(id, a, value)
    }

    /// `GeoAngle.setValue` before `GeoNumeric.setValue`: an angle with a
    /// reflex style is the one in `[0, 2 pi]` it shows; an unbounded free
    /// angle keeps every value.
    fn styled_angle(&self, id: Id, angle: bool, value: f64) -> f64 {
        if angle {
            self.angle_style(id)
                .map_or(value, |style| style.value(value))
        } else {
            value
        }
    }

    /// Writes a value a frame computed (`setValue(value, false)`): it stays
    /// in the interval without widening it, the value set by hand is
    /// forgotten and the position stays unrounded. Returns whether the value
    /// changed.
    fn set_animated_number(&mut self, id: Id, mut a: Animation, value: f64) -> bool {
        let old = match self.values[id.0] {
            Value::Number(v) => Some(v),
            _ => None,
        };
        // An undefined or infinite live increment can make a rounded
        // frame NaN. Use the same assignment as a typed undefined value
        // in that case. NaN cannot widen either bound. The unrounded
        // position in a is still needed when the increment recovers.
        if self.update_number(id, value, !value.is_nan()).is_err() {
            self.animations.insert(id, a);
            return false;
        }
        // kept in the interval
        let new = match self.values[id.0] {
            Value::Number(v) => Some(v),
            _ => None,
        };
        a.frame_value = new.unwrap_or(f64::NAN);
        self.animations.insert(id, a);
        // GeoNumeric compares the two doubles directly, including NaN.
        new.is_none() || new != old
    }

    /// `GeoPoint.doAnimationStep`, for a point made by `Point(path)`.
    fn point_step(&mut self, id: Id, frame_rate: f64) -> bool {
        let path = match self.defs.get(id.0) {
            Some(Def::Path(PathDef::On { path })) => *path,
            _ => return false,
        };
        let Some(mut a) = self.animations.get(&id).copied().filter(|a| a.playing) else {
            return false;
        };
        let Some(slot) = self.path_slot(id.0) else {
            return false;
        };
        let old = self.paths[slot].1.parameter();
        let speed = self.read_speed(&mut a);
        // the path parameter from 0 to 1, one way in ten seconds
        let step = speed * a.direction / (STANDARD_ANIMATION_TIME * frame_rate);
        let mut position = self
            .path_animation_values
            .get(&id)
            .copied()
            .unwrap_or(f64::NAN);
        if position.is_nan() {
            position = old;
        }
        position += step;
        match a.mode {
            AnimationMode::Increasing | AnimationMode::Decreasing => {
                if position > 1.0 {
                    position -= 1.0;
                } else if position < 0.0 {
                    position += 1.0;
                }
            }
            AnimationMode::IncreasingOnce => {
                if position > 1.0 {
                    position = 1.0;
                    a.playing = false;
                } else if position < 0.0 {
                    position = 0.0;
                    a.playing = false;
                }
            }
            AnimationMode::Oscillating | AnimationMode::Other(_) => {
                if position >= 1.0 {
                    position = 1.0;
                    a.direction = -a.direction;
                } else if position <= 0.0 {
                    position = 0.0;
                    a.direction = -a.direction;
                }
            }
        }
        let geometry = algo::path::geom(self, path);
        let (min, max) = geometry.range();
        let parameter = algo::path::to_parent(position, min, max);
        let mut state = self.paths[slot].1;
        // `!=` of the reference is true for two NaN parameters as well
        let changed = parameter != old;
        if changed {
            state.put_t(parameter);
            geometry.path_changed(&mut state);
            state.update_coords();
            self.paths[slot].1 = state;
            self.values[id.0] = PathDef::value(&state);
            a.frame_value = state.parameter();
        }
        self.path_animation_values.insert(id, position);
        self.animations.insert(id, a);
        if changed {
            self.propagate(id);
        }
        changed
    }
}

/// The value of a number object, `NaN` when it is undefined.
fn number_at(c: &Construction, id: Id) -> f64 {
    match c.values.get(id.0) {
        Some(Value::Number(v)) => *v,
        _ => f64::NAN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script;

    fn number(c: &Construction, label: &str) -> f64 {
        match c.value(c.id(label).unwrap()) {
            Value::Number(v) => v,
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn reading_the_increment_of_a_slider_adds_no_objects() {
        let mut c = script::load("b = 2\na = Slider(0, 10, 1, 2 b)").unwrap();
        let a = c.id("a").unwrap();
        let before = c.len();
        let increment = c.key_increment(a);
        for _ in 0..5 {
            assert_eq!(c.key_increment(a), increment);
            assert!(!c.has_auto_increment(a));
        }
        assert_eq!(c.len(), before);
        // the speed object is made once the slider plays
        play(&mut c, "a", 0);
        assert_eq!(c.len(), before + 1);
    }

    fn play(c: &mut Construction, label: &str, code: u8) {
        let id = c.id(label).unwrap();
        assert!(c.set_animation_mode(id, code));
        assert!(c.set_animation_playing(id, true));
        c.set_animation_running(true);
    }

    #[test]
    fn rounding_follows_the_slider_increment() {
        assert_eq!(round_to_scale(0.0033, 0.01), 0.0);
        assert_eq!(round_to_scale(0.0067, 0.01), 0.01);
        assert_eq!(check_decimal_fraction(0.30000000000000004), 0.3);
        assert_eq!(check_decimal_fraction(0.123456), 0.123456);
        assert_eq!(next_pretty_number(0.0009), 0.001);
        assert_eq!(next_pretty_number(0.003), 0.005);
        // a negative or a zero width gives the smallest increments
        assert_eq!(next_pretty_number(-0.018), 1.0);
        assert_eq!(next_pretty_number(0.0), 0.0);
        // an angle of a whole turn takes whole degrees
        assert_eq!(
            next_pretty_number((2.0 * PI) * (180.0 / PI) * AUTO_STEP_MUL_ANGLE) * (PI / 180.0),
            PI / 180.0
        );
    }

    #[test]
    fn a_once_animation_stops_at_the_upper_end() {
        let mut c = Construction::new();
        let a = c.add_slider("a", 0.0, 1.0).unwrap();
        c.start_animation(a, Animation::playing(0.01, AnimationMode::IncreasingOnce));
        let mut frames = 0;
        while c.is_animating() && frames < 1000 {
            c.animate(30.0);
            frames += 1;
        }
        assert_eq!(c.value(a), crate::Value::Number(1.0));
        assert!(frames < 400, "{frames}");
    }

    #[test]
    fn java_random_draws_the_numbers_of_a_seed() {
        // `new Random(1)`: the first doubles of java.util.Random
        let random = JavaRandom::new(1);
        let first: Vec<f64> = (0..3).map(|_| random.next_double()).collect();
        assert_eq!(
            first,
            [0.7308781907032909, 0.41008081149220166, 0.20771484130971707]
        );
    }

    #[test]
    fn every_type_runs_through_its_interval() {
        let mut c = script::load("a = Slider(0, 10)").unwrap();
        play(&mut c, "a", 0);
        for _ in 0..298 {
            c.animate(30.0);
        }
        assert_eq!(number(&c, "a"), 9.93);
        // the turn takes a frame
        for _ in 0..4 {
            c.animate(30.0);
        }
        assert_eq!(number(&c, "a"), 9.97);
        // decreasing wraps to the top on its first step
        let mut c = script::load("a = Slider(0, 10)").unwrap();
        play(&mut c, "a", 2);
        c.animate(30.0);
        assert_eq!(number(&c, "a"), 9.97);
    }

    #[test]
    fn an_unknown_code_runs_like_oscillating_upwards() {
        let mut c = script::load("a = Slider(0, 10)").unwrap();
        let id = c.id("a").unwrap();
        assert!(c.set_animation_mode(id, 250));
        assert!(c.set_animation_playing(id, true));
        c.set_animation_running(true);
        c.animate(30.0);
        c.animate(30.0);
        assert_eq!(number(&c, "a"), 0.07);
        assert_eq!(c.animation(id).unwrap().mode.code(), 250);
        // the decreasing type then runs down from where the position is
        assert!(c.set_animation_mode(id, 2));
        c.animate(30.0);
        c.animate(30.0);
        assert_eq!(number(&c, "a"), 0.0);
    }

    #[test]
    fn a_speed_beyond_the_limits_is_cut() {
        let mut c = script::load("a = Slider(0, 10)\nu = 0 / 0").unwrap();
        let id = c.id("a").unwrap();
        c.set_animation_speed(id, "150").unwrap();
        play(&mut c, "a", 0);
        c.animate(30.0);
        c.animate(30.0);
        // the automatic increment follows the speed: 1
        assert_eq!(number(&c, "a"), 7.0);
        c.animate(30.0);
        assert_eq!(number(&c, "a"), 10.0);
        // an undefined speed is 0, and an increment of 0 puts the value on
        // the lower end
        c.set_animation_speed(id, "u").unwrap();
        for _ in 0..3 {
            c.animate(30.0);
        }
        assert_eq!(number(&c, "a"), 0.0);
        assert_eq!(c.animation_speed(id), Some(0.0));
        assert!(!c.needs_animation_button());
    }

    #[test]
    fn a_speed_object_is_read_on_every_step() {
        let mut c = script::load("a = Slider(0, 10)\nb = Slider(0, 2)\nd = b + 1").unwrap();
        let id = c.id("a").unwrap();
        c.set_animation_speed(id, "b").unwrap();
        // nothing plays yet, and a slider with a speed object has no button
        assert!(!c.needs_animation_button());
        play(&mut c, "a", 0);
        assert!(!c.needs_animation_button());
        for _ in 0..3 {
            assert!(!c.animate(30.0));
        }
        let b = c.id("b").unwrap();
        c.set_number(b, 1.0).unwrap();
        for _ in 0..3 {
            c.animate(30.0);
        }
        assert_eq!(number(&c, "a"), 0.07);
        c.set_number(b, 2.0).unwrap();
        for _ in 0..3 {
            c.animate(30.0);
        }
        assert_eq!(number(&c, "a"), 0.26);
        // an expression is a number object too
        c.set_animation_speed(id, "d").unwrap();
        for _ in 0..2 {
            c.animate(30.0);
        }
        assert_eq!(number(&c, "a"), 0.45);
    }

    #[test]
    fn the_speed_of_a_slider_cannot_read_it() {
        let mut c = script::load("a = Slider(0, 10)\nb = a + 1").unwrap();
        let id = c.id("a").unwrap();
        assert!(c.set_animation_speed(id, "b").is_err());
        assert!(c.set_animation_speed(id, "a").is_err());
        // a refused expression leaves nothing that reads the slider
        let objects = c.len();
        assert!(c.set_animation_speed(id, "a + 1").is_err());
        assert!(c.set_animation_speed(id, "a + missing").is_err());
        assert_eq!(c.len(), objects);
        c.set_number(id, 3.0).unwrap();
        assert_eq!(number(&c, "b"), 4.0);
        assert!(c.set_animation_speed(id, "2 + 1").is_ok());
        assert_eq!(c.animation_speed(id), Some(3.0));
    }

    #[test]
    fn a_random_slider_jumps_when_the_accumulator_passes_the_step() {
        let mut c = script::load("a = Slider(0, 10, 1)").unwrap();
        let id = c.id("a").unwrap();
        assert!(c.set_slider_random(id, true));
        c.set_random_seed(1);
        play(&mut c, "a", 0);
        for _ in 0..30 {
            assert!(!c.animate(30.0));
        }
        c.animate(30.0);
        assert_eq!(number(&c, "a"), 8.0);
        for _ in 0..29 {
            c.animate(30.0);
        }
        assert_eq!(number(&c, "a"), 8.0);
        c.animate(30.0);
        assert_eq!(number(&c, "a"), 4.0);
    }

    #[test]
    fn the_animation_started_last_steps_first() {
        let mut c = script::load("a = Slider(0, 10)\nb = Slider(0, 10)").unwrap();
        let [a, b] = [c.id("a").unwrap(), c.id("b").unwrap()];
        c.set_animation_speed(a, "b").unwrap();
        c.set_animation_speed(b, "0.1").unwrap();
        for &id in &[a, b] {
            assert!(c.set_animation_playing(id, true));
        }
        c.set_animation_running(true);
        for _ in 0..50 {
            c.animate(30.0);
        }
        // b stepped first, so a read b's new value every time
        assert_eq!(number(&c, "a"), 0.142);
        // started again, a steps first and reads b's value of the last frame
        assert!(c.set_animation_playing(a, false));
        assert!(c.set_animation_playing(a, true));
        for _ in 0..50 {
            c.animate(30.0);
        }
        assert_eq!(number(&c, "a"), 0.555);
    }

    #[test]
    fn an_angle_slider_takes_whole_degrees_and_does_not_wrap_at_a_turn() {
        let mut c = script::load("r = 45°").unwrap();
        let id = c.id("r").unwrap();
        crate::script::saved::Property::SliderBounds {
            label: "r".into(),
            bounds: [Some("0".into()), Some((2.0 * PI).to_string())],
        }
        .apply(&mut c)
        .unwrap();
        play(&mut c, "r", 0);
        for _ in 0..10 {
            c.animate(30.0);
        }
        assert!((number(&c, "r") - 57.0 * PI / 180.0).abs() < 1e-15);
        // the increasing type wraps at the upper end of the interval only
        crate::script::saved::Property::SliderBounds {
            label: "r".into(),
            bounds: [
                Some((300.0 * PI / 180.0).to_string()),
                Some((400.0 * PI / 180.0).to_string()),
            ],
        }
        .apply(&mut c)
        .unwrap();
        assert!(c.set_animation_mode(id, 1));
        for _ in 0..241 {
            c.animate(30.0);
        }
        assert!((number(&c, "r") - 380.0 * PI / 180.0).abs() < 1e-15);
        for _ in 0..60 {
            c.animate(30.0);
        }
        assert!((number(&c, "r") - 300.0 * PI / 180.0).abs() < 1e-15);
    }

    #[test]
    fn a_point_on_a_path_moves_along_it() {
        let mut c = script::load(
            "M = (1, 0)\nA = (2, 0)\nc = Circle(M, A)\nP = Point(c)\nq = PathParameter(P)",
        )
        .unwrap();
        let p = c.id("P").unwrap();
        assert!(c.is_animatable(p));
        // `Point(path)` increases by default
        assert!(c.set_animation_playing(p, true));
        assert_eq!(c.animation(p).unwrap().mode, AnimationMode::Increasing);
        c.set_animation_running(true);
        for _ in 0..75 {
            assert!(c.animate(30.0));
        }
        assert!(
            (number(&c, "q") - 0.25).abs() < 1e-12,
            "{}",
            number(&c, "q")
        );
        match c.value(p) {
            Value::Point { x, y } => {
                assert!((x - 1.0).abs() < 1e-12 && (y + 1.0).abs() < 1e-12);
            }
            v => panic!("{v:?}"),
        }
        // a drag is where the animation goes on from
        c.move_point(p, 1.0, 2.0).unwrap();
        assert!((number(&c, "q") - 0.75).abs() < 1e-12);
        for _ in 0..10 {
            c.animate(30.0);
        }
        assert!((number(&c, "q") - 0.7833333333333333).abs() < 1e-12);
    }

    #[test]
    fn a_point_on_a_path_keeps_its_position_while_it_is_paused() {
        let mut c = script::load(
            "M = (1, 0)\nA = (2, 0)\nc = Circle(M, A)\nP = Point(c)\nq = PathParameter(P)",
        )
        .unwrap();
        let p = c.id("P").unwrap();
        play(&mut c, "P", 0);
        for _ in 0..300 {
            c.animate(30.0);
        }
        let paused = number(&c, "q");
        assert!(c.set_animation_playing(p, false));
        assert!(c.set_animation_mode(p, 3));
        assert!(c.set_animation_playing(p, true));
        c.set_animation_running(true);
        c.animate(30.0);
        assert!((number(&c, "q") - (paused + 1.0 / 300.0)).abs() < 1e-9);
    }

    #[test]
    fn a_point_with_a_parameter_or_a_fixed_one_cannot_animate() {
        let mut c = script::load(
            "M = (1, 0)\nA = (2, 0)\nc = Circle(M, A)\nu = 0.3\nS = Point(c, u)\nP = Point(c)",
        )
        .unwrap();
        let s = c.id("S").unwrap();
        assert!(!c.is_animatable(s));
        assert!(!c.set_animation_playing(s, true));
        let p = c.id("P").unwrap();
        let mut fixed = c.appearance(p).clone();
        fixed.fixed = Some(true);
        c.set_appearance(p, fixed).unwrap();
        assert!(!c.is_animatable(p));
    }

    #[test]
    fn degenerate_intervals_move_nothing() {
        let mut c = script::load("a = Slider(0, 10)").unwrap();
        play(&mut c, "a", 1);
        crate::script::saved::Property::SliderBounds {
            label: "a".into(),
            bounds: [Some("3".into()), Some("3".into())],
        }
        .apply(&mut c)
        .unwrap();
        for _ in 0..5 {
            assert!(!c.animate(30.0));
        }
        // a reversed interval is undefined until a frame sets the upper end
        crate::script::saved::Property::SliderBounds {
            label: "a".into(),
            bounds: [Some("5".into()), Some("1".into())],
        }
        .apply(&mut c)
        .unwrap();
        assert!(c.animate(30.0));
        assert_eq!(number(&c, "a"), 1.0);
        assert!(!c.animate(30.0));
    }

    #[test]
    fn no_frame_runs_while_a_file_is_saved_or_the_timer_is_off() {
        let mut c = script::load("a = Slider(0, 10)").unwrap();
        let id = c.id("a").unwrap();
        play(&mut c, "a", 1);
        c.set_saving(true);
        assert!(!c.animate(30.0));
        c.set_saving(false);
        assert!(c.animate(30.0));
        c.set_animation_running(false);
        assert!(!c.animate(30.0));
        assert!(c.animation(id).unwrap().playing);
        assert!(c.has_animations() && c.needs_animation_button());
    }

    #[test]
    fn the_frame_rate_follows_the_computation_time() {
        let top = MAX_ANIMATION_FRAME_RATE;
        // a frame of 10 ms allows 80 per second: the rate stays at its top
        assert_eq!(adapt_frame_rate(top, 10.0), top);
        // 100 ms per frame allows 8: the rate drops to 8
        assert_eq!(adapt_frame_rate(top, 100.0), 8.0);
        // and never below 6
        assert_eq!(adapt_frame_rate(top, 1000.0), MIN_ANIMATION_FRAME_RATE);
        // a faster frame raises it again, at most to the top
        assert_eq!(adapt_frame_rate(8.0, 20.0), top);
        assert_eq!(adapt_frame_rate(8.0, 50.0), 16.0);
        assert_eq!(frame_delay(top), std::time::Duration::from_millis(33));
        assert_eq!(frame_delay(8.0), std::time::Duration::from_millis(125));
    }
}
