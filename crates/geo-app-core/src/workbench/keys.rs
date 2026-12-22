// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/main/GlobalKeyDispatcher.java
// source/shared/common/src/main/java/org/geogebra/common/main/App.java
// source/shared/common/src/main/java/org/geogebra/common/kernel/geos/MoveGeos.java
// source/shared/common/src/main/java/org/geogebra/common/util/MyMath.java
// source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! The keys that change the selected objects: arrows move points and step
//! sliders, plus and minus step sliders and points on paths, the space bar
//! plays a slider.

use super::Workbench;
use crate::animation_export::{FrameError, Frames};
use crate::interact;
use crate::options::{Opt, Plane};
use crate::properties::{EditError, Field};
use crate::snap::check_decimal_fraction;
use geo_kernel::kernel::{Def, Id, Kind, Value};
use geo_kernel::tol::STANDARD_PRECISION;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKey {
    Up,
    Down,
    Left,
    Right,
    Plus,
    Minus,
    /// `=`, which is plus but keeps its size with Shift.
    Equals,
    Home,
    End,
    PageUp,
    PageDown,
}

/// The modifiers of a key press; Ctrl has no effect on these keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyModifiers {
    pub shift: bool,
    pub alt: bool,
}

/// `GlobalKeyDispatcher.AUTOSTEPS_PER_KEY`.
const AUTO_STEPS_PER_KEY: f64 = 5.0;
/// `Kernel.MIN_PRECISION`.
const MIN_PRECISION: f64 = 1e-5;
/// More objects than this do not follow a key.
pub const MAX_KEY_TARGETS: usize = crate::properties::MAX_EDIT_TARGETS;

impl MoveKey {
    /// The size of a step: a tenth with Shift, ten times with Alt.
    fn base(self, modifiers: KeyModifiers) -> f64 {
        if modifiers.alt {
            10.0
        } else if modifiers.shift && self != Self::Equals {
            0.1
        } else {
            1.0
        }
    }

    /// How an arrow moves points, in increments.
    fn direction(self, base: f64, isometric: bool) -> Option<(f64, f64)> {
        match self {
            Self::Up => Some((0.0, base)),
            Self::Down => Some((0.0, -base)),
            Self::Left if isometric => Some((-base, -base)),
            Self::Right if isometric => Some((base, base)),
            Self::Plus | Self::Equals if isometric => Some((-base, base)),
            Self::Minus if isometric => Some((base, -base)),
            Self::Left => Some((-base, 0.0)),
            Self::Right => Some((base, 0.0)),
            _ => None,
        }
    }

    /// How the key steps a slider, and which of two or three selected
    /// sliders it steps.
    fn change(self, base: f64) -> (f64, usize) {
        match self {
            Self::Plus | Self::Equals => (base, 2),
            Self::Minus => (-base, 2),
            Self::Up => (base, 0),
            Self::Down => (-base, 0),
            Self::Right => (base, 1),
            Self::Left => (-base, 1),
            Self::Home => (f64::NEG_INFINITY, 0),
            Self::End => (f64::INFINITY, 0),
            Self::PageUp => (10.0 * base, 0),
            Self::PageDown => (-10.0 * base, 0),
        }
    }
}

/// `DoubleUtil.checkDecimalFraction(value, precision)`.
fn check_decimal_fraction_to(value: f64, precision: f64) -> f64 {
    let scale = 10f64.powf((precision.abs().ln() / 10f64.ln()).floor());
    let fraction = value * 1e5;
    let rounded = (fraction + 0.5).floor();
    let eps = 1e-8 * scale;
    if fraction == rounded || (fraction - eps < rounded && rounded < fraction + eps) {
        rounded / 1e5
    } else {
        value
    }
}

/// `MyMath.signedNextMultiple`: round away from zero after removing
/// arithmetic noise around integral step counts.
fn grid_multiple(delta: f64, step: f64) -> f64 {
    if step.abs() < STANDARD_PRECISION {
        return 0.0;
    }
    let count = (delta / step).abs();
    let nearest = count.round();
    let steps = if (count - nearest).abs() < STANDARD_PRECISION {
        nearest
    } else {
        count.ceil()
    };
    (steps * step).copysign(delta)
}

impl Workbench {
    /// A key on the selected objects `labels`. `run` is the undo depth the
    /// press before left while the key stays down: its changes join the
    /// step of the first press. Returns the depth to hand to the next press
    /// when something changed.
    pub fn press_move_key(
        &mut self,
        labels: &[String],
        key: MoveKey,
        modifiers: KeyModifiers,
        run: Option<(usize, usize)>,
    ) -> Option<(usize, usize)> {
        if self.gesture_open() || labels.is_empty() || labels.len() > MAX_KEY_TARGETS {
            return None;
        }
        let joins = run == Some(self.undo_depth());
        self.begin_gesture();
        if joins {
            if let Some(gesture) = &mut self.gesture {
                gesture.committed = true;
            }
        }
        let changed = self.apply_move_key(labels, key, modifiers);
        self.end_gesture();
        changed.then(|| self.undo_depth())
    }

    fn apply_move_key(&mut self, labels: &[String], key: MoveKey, modifiers: KeyModifiers) -> bool {
        let ids: Vec<Id> = self.labelled(labels);
        if ids.is_empty() {
            return false;
        }
        let base = key.base(modifiers);
        let arrow = key.direction(base, Opt::GridType.code(self.options()) == 1);
        if let Some(direction) = arrow {
            if self.move_by_arrow(&ids, direction) {
                return true;
            }
        }
        let (change, index) = key.change(base);
        let sliders = ids.iter().filter(|&&id| self.key_number(id)).count();
        // with two or three sliders each pair of keys has its own
        let one_of = (sliders == ids.len() && matches!(sliders, 2 | 3)).then_some(index);
        let mut changed = false;
        for (i, id) in ids.into_iter().enumerate() {
            if one_of.is_some_and(|index| index != i) {
                continue;
            }
            if self.key_number(id) {
                changed |= self.step_slider(id, change);
            } else if arrow.is_none() && change.is_finite() {
                changed |= self.step_point_on_path(id, change);
            }
        }
        changed
    }

    pub(crate) fn frames_of(&mut self, id: Id) -> Result<Frames, FrameError> {
        if self.is_animating() {
            self.set_animation_running(false);
        }
        Frames::of(&mut self.construction, id)
    }

    /// The value of one frame of an export: it stays, with no undo step of
    /// its own.
    pub fn set_export_frame(&mut self, id: Id, value: f64) {
        if self.gesture_open() || id.index() >= self.construction.len() {
            return;
        }
        self.begin_gesture();
        if let Some(gesture) = &mut self.gesture {
            gesture.committed = true;
        }
        let [min, max] = self.construction.slider_bounds(id);
        let value = min.map_or(value, |min| value.max(min));
        let value = max.map_or(value, |max| value.min(max));
        self.set_number(id, value);
        self.end_gesture();
    }

    fn labelled(&self, labels: &[String]) -> Vec<Id> {
        labels
            .iter()
            .filter_map(|label| self.construction.id(label))
            .collect()
    }

    fn locked(&self, id: Id) -> bool {
        self.construction.appearance(id).fixed.unwrap_or(false)
    }

    /// `canChangeValueUsingKeys` of an object the pointer may change.
    fn key_number(&self, id: Id) -> bool {
        !self.locked(id) && self.construction.is_free_scalar(id)
    }

    /// `handleArrowKeyMovement`.
    fn move_by_arrow(&mut self, ids: &[Id], (dx, dy): (f64, f64)) -> bool {
        // sliders step instead
        if ids.iter().all(|&id| self.key_number(id)) {
            return false;
        }
        let Some((horizontal, vertical)) = self.arrow_increment(ids[0]) else {
            return false;
        };
        let by = self.arrow_translation(ids, (dx * horizontal, dy * vertical));
        let mut free: Vec<Id> = Vec::new();
        let mut on_path: Vec<Id> = Vec::new();
        for &id in ids {
            let c = &self.construction;
            if !interact::movable(c, id) || self.key_number(id) {
                continue;
            }
            match c.def(id) {
                Def::FreePoint { .. } => free.push(id),
                Def::Path(_) => on_path.push(id),
                _ => free.extend(interact::free_input_points(c, id)),
            }
        }
        // a point shared by two objects moves once
        free.sort_unstable();
        free.dedup();
        free.retain(|&id| !self.locked(id));
        let mut moved = !free.is_empty() && self.translate(&free, by);
        for id in on_path {
            let Value::Point { x, y } = self.construction.value(id) else {
                continue;
            };
            let along = |at: f64, by: f64| {
                if by.abs() > MIN_PRECISION {
                    check_decimal_fraction(at + by)
                } else {
                    at + by
                }
            };
            moved |= self.move_point(id, along(x, by.0), along(y, by.1));
        }
        moved |= self.move_screen_objects_by_key(ids, by);
        if !moved {
            for &id in ids {
                moved |= self.toggle_boolean(id);
            }
        }
        moved
    }

    fn move_screen_objects_by_key(&mut self, ids: &[Id], (dx, dy): (f64, f64)) -> bool {
        use crate::interact::TextMove;
        use geo_kernel::kernel::{image::ImagePlacement, text::TextPosition};
        let [.., xs, ys] = self.construction.view();
        let offset = [
            (dx * xs + 0.5).floor() as i32,
            ((dy * ys + 0.5).floor() as i32).saturating_neg(),
        ];
        if offset == [0, 0] {
            return false;
        }
        let moved_to = |[x, y]: [f64; 2]| {
            [
                (x as i32).saturating_add(offset[0]),
                (y as i32).saturating_add(offset[1]),
            ]
        };
        let mut images = Vec::new();
        let mut moved = false;
        for &id in ids {
            if self.locked(id) {
                continue;
            }
            if let Some(text) = self.construction.text_presentation(id) {
                if !text.fixed {
                    if let TextPosition::Screen { x, y } = text.position {
                        let [next_x, next_y] = moved_to([x, y]);
                        if [next_x, next_y] != [x as i32, y as i32] {
                            self.move_text(
                                id,
                                TextMove::Screen {
                                    x: next_x,
                                    y: next_y,
                                },
                            );
                            moved = true;
                        }
                    }
                }
            } else if let Some(image) = self.construction.image(id) {
                if let ImagePlacement::Screen(xy) = image.placement {
                    let next = moved_to(xy).map(f64::from);
                    if next != xy {
                        images.push((self.construction.label(id).to_owned(), next));
                    }
                }
            }
        }
        for (label, [x, y]) in images {
            if let Some(id) = self.construction.id(&label) {
                moved |= self.set_image_coords(id, x, y).is_ok();
            }
        }
        moved
    }

    /// `handleArrowKeyMovement` snaps the displacement, so an off-grid
    /// point keeps its offset. Only the fixed-to-grid mode changes the step.
    fn arrow_translation(&self, ids: &[Id], (dx, dy): (f64, f64)) -> (f64, f64) {
        if Opt::PointCapturing.code(self.options()) != 2 {
            return (dx, dy);
        }
        let plane = Plane::of(self.options());
        let [.., xs, ys] = self.construction.view();
        let numbering = plane.numbering([xs, ys], crate::metrics::Metrics::default().numbering_px);
        let [gx, gy] = plane.grid_steps(numbering);
        match plane.grid {
            1 if dx.abs() < STANDARD_PRECISION => (dx, grid_multiple(dy, gy)),
            1 => (
                grid_multiple(dx, gx * (3.0_f64.sqrt() / 2.0)),
                grid_multiple(dy, gy * 0.5),
            ),
            2 => {
                let Value::Point { x, y } = self.construction.value(ids[0]) else {
                    return (dx, dy);
                };
                let radius = x.hypot(y);
                let angle = y.atan2(x);
                // The dispatcher zeros both components for a group before
                // choosing the radial direction from the first point.
                if ids.len() != 1 || dx.abs() < STANDARD_PRECISION {
                    let step = if ids.len() == 1 && dy > 0.0 { gx } else { -gx };
                    if radius < STANDARD_PRECISION {
                        (step, 0.0)
                    } else {
                        (step * angle.cos(), step * angle.sin())
                    }
                } else {
                    let next = angle - plane.grid_angle.copysign(dx);
                    (radius * next.cos() - x, radius * next.sin() - y)
                }
            }
            _ => (grid_multiple(dx, gx), grid_multiple(dy, gy)),
        }
    }

    /// Changes a free boolean: a check box, or one typed as a value.
    fn toggle_boolean(&mut self, id: Id) -> bool {
        let Value::Bool(value) = self.construction.value(id) else {
            return false;
        };
        if self.locked(id) || self.construction.inputs(id).next().is_some() {
            return false;
        }
        if matches!(self.construction.def(id), Def::Boolean(_)) {
            return self.set_boolean(id, !value);
        }
        let label = self.construction.label(id).to_owned();
        // as the toolbar makes a free boolean
        let changed = self.define(&format!("{label} = $checkBox({}, _)", !value));
        let now = self.construction.id(&label);
        changed.is_ok() && now.map(|id| self.construction.value(id)) == Some(Value::Bool(!value))
    }

    /// `getIncrement`: the increments of the first object, or of the first
    /// free point it is made from.
    fn arrow_increment(&mut self, id: Id) -> Option<(f64, f64)> {
        let source = match self.construction.value(id) {
            Value::Point { .. } | Value::Number(_) => id,
            _ => interact::free_input_points(&self.construction, id)
                .first()
                .copied()
                .unwrap_or(id),
        };
        let step = self.construction.key_increment(source).unwrap_or(0.1);
        // `GeoPointND.getVerticalIncrement`: an expression, read at each press
        let vertical = matches!(self.construction.value(source), Value::Point { .. })
            .then(|| self.file_tag(source, "incrementY", "val"))
            .flatten()
            .and_then(|raw| geo_kernel::expr::point_increment_value(&self.construction, raw))
            .unwrap_or(step);
        (step.is_finite() && vertical.is_finite()).then_some((step, vertical))
    }

    /// `changeSliderValue`.
    fn step_slider(&mut self, id: Id, change: f64) -> bool {
        let Value::Number(value) = self.construction.value(id) else {
            return false;
        };
        let Some(step) = self.construction.key_increment(id) else {
            return false;
        };
        let step = if self.construction.has_auto_increment(id) {
            step * AUTO_STEPS_PER_KEY
        } else {
            step
        };
        let [min, max] = self.construction.slider_bounds(id);
        if (change > 0.0 && max == Some(value)) || (change < 0.0 && min == Some(value)) {
            return false;
        }
        let mut new = if change.is_finite() {
            value + change * step
        } else {
            // GlobalKeyDispatcher.changeSliderValue assigns the requested
            // endpoint even when it is absent (NaN). Use the same journal
            // representation as SetValue(a, ?) rather than a drag value.
            let end = if change > 0.0 { max } else { min };
            match end {
                Some(end) => end,
                None => {
                    let label = self.construction.label(id).to_owned();
                    return self.set_value(&label, "?").is_ok();
                }
            }
        };
        if step > MIN_PRECISION {
            new = if self.construction.kind(id) == geo_kernel::Kind::Angle {
                PI / 180.0 * check_decimal_fraction_to(new * (180.0 / PI), 1.0 / step)
            } else {
                check_decimal_fraction_to(new, 1.0 / step)
            };
        }
        // a key never takes a slider out of its interval
        if let Some(min) = min {
            new = new.max(min);
        }
        if let Some(max) = max {
            new = new.min(max);
        }
        if !new.is_finite() {
            return false;
        }
        // the timer stops, the object keeps its playing flag
        if self.construction.animation(id).is_some_and(|a| a.playing) {
            self.set_animation_running(false);
        }
        self.set_number(id, new)
    }

    /// Plus and minus on a point on a path (`addToPathParameter`).
    fn step_point_on_path(&mut self, id: Id, change: f64) -> bool {
        if self.locked(id) {
            return false;
        }
        let Some(step) = self.construction.key_increment(id) else {
            return false;
        };
        match self.construction.path_position_after(id, change * step) {
            Some((x, y)) => self.move_point(id, x, y),
            None => false,
        }
    }

    /// Whether the animation item of a menu is offered for `id` and whether
    /// it is ticked: it plays and the timer runs.
    pub fn animation_item(&self, id: Id) -> Option<bool> {
        self.construction.is_animatable(id).then(|| {
            self.construction.animation_running()
                && self.construction.animation(id).is_some_and(|a| a.playing)
        })
    }

    /// The animation item of a menu and the play button of a row: the object
    /// plays unless it plays already while the timer runs; one undo step.
    pub fn toggle_animation(&mut self, id: Id) -> Result<bool, EditError> {
        let Some(running) = self.animation_item(id) else {
            return Ok(false);
        };
        self.play(id, !running)
    }

    fn play(&mut self, id: Id, playing: bool) -> Result<bool, EditError> {
        let label = self.construction.label(id).to_owned();
        self.edit_property(&[label], Field::Animating, &playing.to_string(), None)?;
        if playing {
            self.set_animation_running(true);
        }
        Ok(true)
    }

    /// `App.handleSpaceKey`: the space bar on the only selected object. A
    /// free boolean changes, a slider plays or stops, any other object runs
    /// its click script. Returns whether the key did something.
    pub fn press_space(&mut self, id: Id) -> Result<bool, EditError> {
        if id.index() >= self.construction.len() || self.gesture_open() {
            return Ok(false);
        }
        if matches!(self.construction.value(id), Value::Bool(_)) {
            return Ok(self.toggle_boolean(id));
        }
        if self.key_number(id) && self.construction.is_animatable(id) {
            let playing = self.construction.animation(id).is_some_and(|a| a.playing);
            return self.play(id, !playing);
        }
        let label = self.construction.label(id).to_owned();
        Ok(self.click(&label, None).unwrap_or(false))
    }

    /// Ctrl+Shift+D: when any object may not be selected, every object
    /// may; otherwise none may. Buttons, input boxes, drop-down lists, free
    /// numbers, booleans and unfixed points stay selectable, and the free
    /// numbers' sliders are fixed while the others may not be selected. The
    /// reference stores no undo point.
    pub fn toggle_selection_allowed(&mut self) {
        let ids: Vec<Id> = self.object_ids().collect();
        let allowed = ids.iter().any(|&id| !self.selection_allowed(id));
        self.without_checkpoint(|wb| {
            for &id in &ids {
                let c = &wb.construction;
                let kind = c.kind(id);
                let free_number = kind.is_number() && c.def(id).is_free();
                let stays = matches!(kind, Kind::Button | Kind::InputBox | Kind::Boolean)
                    || crate::widget::is_drop_down(c, id)
                    || free_number
                    || kind == Kind::Point && wb.property_value(id, Field::Fixed) != "true";
                wb.style_property(id, Field::Selectable, &(stays || allowed).to_string());
                if free_number {
                    wb.style_property(id, Field::SliderFixed, &(!allowed).to_string());
                }
            }
        });
        self.version += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(lines: &str) -> Workbench {
        Workbench::from_script(lines).expect("the script runs")
    }

    fn press(w: &mut Workbench, labels: &[&str], key: MoveKey) -> bool {
        press_with(w, labels, key, KeyModifiers::default())
    }

    fn press_with(w: &mut Workbench, labels: &[&str], key: MoveKey, m: KeyModifiers) -> bool {
        let labels: Vec<String> = labels.iter().map(|&l| l.to_owned()).collect();
        w.press_move_key(&labels, key, m, None).is_some()
    }

    #[test]
    fn screen_texts_and_images_use_the_view_scale_for_arrow_keys() {
        use crate::properties::Field;
        use geo_kernel::kernel::image::ImagePlacement;
        use geo_kernel::kernel::text::TextPosition;
        let mut w = document(r#"T = "A label""#);
        let view = crate::view::Camera::STANDARD.transform(800.0, 600.0);
        w.set_view(view);
        w.edit_property(&["T".into()], Field::Absolute, "true", Some(&view))
            .unwrap();
        let image = w
            .insert_image(
                &crate::editor::ImageRequest {
                    corners: Vec::new(),
                    at: (0.0, 0.0),
                    scale: view.xscale(),
                    yscale: view.yscale(),
                    xmax: 8.0,
                    ymax: 6.0,
                },
                include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png")
                    .to_vec(),
            )
            .unwrap();
        let image_label = w.construction().label(image).to_owned();
        w.edit_property(
            std::slice::from_ref(&image_label),
            Field::Absolute,
            "true",
            Some(&view),
        )
        .unwrap();
        let image_xy = |w: &Workbench| {
            let c = w.construction();
            let ImagePlacement::Screen(xy) =
                c.image(c.id(&image_label).unwrap()).unwrap().placement
            else {
                panic!("image must remain on the screen");
            };
            xy
        };
        let text_xy = |w: &Workbench| {
            let c = w.construction();
            let Some(TextPosition::Screen { x, y }) = c.text_position(c.id("T").unwrap()) else {
                panic!("text must remain on the screen");
            };
            [x, y]
        };
        let before = [text_xy(&w), image_xy(&w)];
        assert!(press(&mut w, &["T", &image_label], MoveKey::Right));
        let shift = (view.xscale() * 0.1).round();
        assert_eq!(text_xy(&w), [before[0][0] + shift, before[0][1]]);
        assert_eq!(image_xy(&w), [before[1][0] + shift, before[1][1]]);
        assert!(w.undo());
        assert_eq!([text_xy(&w), image_xy(&w)], before);
    }

    fn value(w: &Workbench, label: &str) -> Value {
        let c = w.construction();
        c.value(c.id(label).expect("the object exists"))
    }

    const SHIFT: KeyModifiers = KeyModifiers {
        shift: true,
        alt: false,
    };
    const ALT: KeyModifiers = KeyModifiers {
        shift: true,
        alt: true,
    };

    #[test]
    fn arrows_move_a_free_point_by_its_increment() {
        let mut w = document("A = (1, 2)");
        assert!(press(&mut w, &["A"], MoveKey::Right));
        assert_eq!(value(&w, "A"), Value::Point { x: 1.1, y: 2.0 });
        assert!(press_with(&mut w, &["A"], MoveKey::Down, SHIFT));
        assert_eq!(value(&w, "A"), Value::Point { x: 1.1, y: 1.99 });
        // Alt wins over Shift
        assert!(press_with(&mut w, &["A"], MoveKey::Up, ALT));
        assert_eq!(value(&w, "A"), Value::Point { x: 1.1, y: 2.99 });
    }

    #[test]
    fn only_fixed_grid_keys_round_the_step_and_keep_the_points_offset() {
        let mut w = document("A = (0.25, 0.25)");
        w.set_option(Opt::GridX, "0.04").unwrap();
        w.set_option(Opt::GridY, "0.5").unwrap();
        w.set_option(Opt::PointCapturing, "1").unwrap();
        assert!(press(&mut w, &["A"], MoveKey::Right));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.35, y: 0.25 });
        w.set_option(Opt::PointCapturing, "2").unwrap();
        assert!(press(&mut w, &["A"], MoveKey::Left));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.23, y: 0.25 });
        assert!(press_with(&mut w, &["A"], MoveKey::Down, SHIFT));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.23, y: -0.25 });
        assert!(w.undo());
        assert_eq!(value(&w, "A"), Value::Point { x: 0.23, y: 0.25 });
        assert!((grid_multiple(0.1 + 0.2, 0.1) - 0.3).abs() < 1e-12);
    }

    #[test]
    fn isometric_keys_follow_both_diagonals_and_the_vertical() {
        let mut w = document("A = (0, 0)");
        w.set_option(Opt::GridType, "1").unwrap();
        w.set_option(Opt::PointCapturing, "2").unwrap();
        w.set_option(Opt::GridX, "1").unwrap();
        w.set_option(Opt::GridY, "1").unwrap();
        assert!(press(&mut w, &["A"], MoveKey::Right));
        assert_eq!(
            value(&w, "A"),
            Value::Point {
                x: 3.0_f64.sqrt() / 2.0,
                y: 0.5
            }
        );
        assert!(press(&mut w, &["A"], MoveKey::Plus));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 1.0 });
        assert!(press(&mut w, &["A"], MoveKey::Down));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 0.0 });
    }

    #[test]
    fn polar_keys_step_out_of_the_origin_and_turn_by_one_ray() {
        let mut w = document("A = (0, 0)");
        w.set_option(Opt::GridType, "2").unwrap();
        w.set_option(Opt::PointCapturing, "2").unwrap();
        w.set_option(Opt::GridX, "2").unwrap();
        w.set_option(Opt::GridAngle, "90").unwrap();
        assert!(press(&mut w, &["A"], MoveKey::Up));
        assert_eq!(value(&w, "A"), Value::Point { x: 2.0, y: 0.0 });
        assert!(press(&mut w, &["A"], MoveKey::Right));
        let Value::Point { x, y } = value(&w, "A") else {
            panic!()
        };
        assert!(x.abs() < 1e-12 && (y + 2.0).abs() < 1e-12);
        assert!(press(&mut w, &["A"], MoveKey::Up));
        let Value::Point { x, y } = value(&w, "A") else {
            panic!()
        };
        assert!(x.abs() < 1e-12 && (y + 4.0).abs() < 1e-12);
    }

    /// `getIncrement`: up and down go by the vertical increment of the
    /// point (`<incrementY>`, `VerticalStepProperty`), of the first free
    /// point of a dependent object too; left and right by its step.
    #[test]
    fn arrows_move_a_point_up_and_down_by_its_vertical_increment() {
        // `A = (1, 2)` saved with `<incrementY val="0.25"/>`
        let mut w = Workbench::default();
        w.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-element-properties-003.xml"),
            "saved",
        )
        .unwrap();
        assert!(press(&mut w, &["A"], MoveKey::Up));
        assert_eq!(value(&w, "A"), Value::Point { x: 1.0, y: 2.25 });
        assert!(press(&mut w, &["A"], MoveKey::Right));
        assert_eq!(value(&w, "A"), Value::Point { x: 1.1, y: 2.25 });

        let mut w = document("k = 2\nA = (0, 0)\nB = (2, 1)\ns = Segment(A, B)");
        w.edit_property(&["A".to_owned()], Field::VerticalIncrement, "k / 4", None)
            .expect("an increment is a number");
        assert!(press(&mut w, &["s"], MoveKey::Down));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: -0.5 });
        assert_eq!(value(&w, "B"), Value::Point { x: 2.0, y: 0.5 });
        // read again when its number changes
        w.run_line("k = 4").unwrap();
        assert!(press(&mut w, &["A"], MoveKey::Up));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 0.5 });
        w.edit_property(&["A".to_owned()], Field::VerticalIncrement, "", None)
            .expect("an empty increment takes the step again");
        assert!(press(&mut w, &["A"], MoveKey::Up));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 0.6 });
    }

    /// The saved increments that name a list keep the reference's brackets.
    #[test]
    fn saved_vertical_increments_read_their_lists() {
        let mut w = Workbench::default();
        w.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-export-point-increments-001.xml"),
            "saved",
        )
        .unwrap();
        // `Length[L]`, `Length[L] + 1` and `Sum[L]` of `L = {2, 4, 8}`
        for (label, y) in [("P", 4.0), ("Q", 6.0), ("R", 17.0)] {
            assert!(press(&mut w, &[label], MoveKey::Up), "{label}");
            assert_eq!(value(&w, label), Value::Point { x: 0.0, y }, "{label}");
        }
    }

    #[test]
    fn a_saved_list_step_changes_branch_and_count_after_reopening() {
        let xml = br#"<geogebra format="5.0"><construction>
<expression label="n" exp="1"/>
<element type="numeric" label="n"><value val="1"/></element>
<expression label="L" exp="{2,4,8}"/>
<element type="list" label="L"/>
<element type="point" label="A">
  <coords x="0" y="0" z="1"/><incrementY val="If[n &lt; 2, Length[L], Sum[L, n]]"/>
</element>
</construction></geogebra>"#;
        let mut w = Workbench::default();
        w.load_bytes(xml, "construction.xml").unwrap();
        let exported = w.export_ggb(None).unwrap();
        w.load_bytes(&exported, "construction.ggb").unwrap();
        assert!(press(&mut w, &["A"], MoveKey::Up));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 3.0 });
        for (n, y) in [(2.0, 9.0), (3.0, 23.0)] {
            assert!(w.set_number(w.construction().id("n").unwrap(), n));
            assert!(press(&mut w, &["A"], MoveKey::Up));
            assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y });
        }
    }

    #[test]
    fn weighted_vertical_steps_follow_both_lists_after_reopening() {
        let xml = br#"<geogebra format="5.0"><construction>
<expression label="n" exp="2"/><element type="numeric" label="n"><value val="2"/></element>
<expression label="m" exp="8"/><element type="numeric" label="m"><value val="8"/></element>
<expression label="L" exp="{2,4,m}"/><element type="list" label="L"/>
<expression label="F" exp="{1,n,1}"/><element type="list" label="F"/>
<element type="point" label="P">
  <coords x="0" y="0" z="1"/><incrementY val="mean[L, F]"/>
</element>
</construction></geogebra>"#;
        let mut w = Workbench::default();
        w.load_bytes(xml, "weighted.xml").unwrap();
        let exported = w.export_ggb(None).unwrap();
        w.load_bytes(&exported, "weighted.ggb").unwrap();
        assert!(press(&mut w, &["P"], MoveKey::Up));
        assert_eq!(value(&w, "P"), Value::Point { x: 0., y: 4.5 });
        assert!(w.set_number(w.construction().id("m").unwrap(), 10.));
        assert!(press(&mut w, &["P"], MoveKey::Up));
        assert_eq!(value(&w, "P"), Value::Point { x: 0., y: 9.5 });
        assert!(w.set_number(w.construction().id("n").unwrap(), 0.));
        assert!(press(&mut w, &["P"], MoveKey::Down));
        assert_eq!(value(&w, "P"), Value::Point { x: 0., y: 3.5 });
    }

    #[test]
    fn a_saved_vertical_increment_can_sum_an_inline_sequence() {
        let xml = br#"<geogebra format="5.0"><construction>
<expression label="n" exp="2"/>
<element type="numeric" label="n"><value val="2"/></element>
<element type="point" label="A">
  <coords x="0" y="0" z="1"/><incrementY val="Sum[Sequence(n, k, 1, 2)]"/>
</element>
</construction></geogebra>"#;
        let mut w = Workbench::default();
        w.load_bytes(xml, "construction.xml").unwrap();
        let exported = w.export_ggb(None).unwrap();
        w.load_bytes(&exported, "construction.ggb").unwrap();
        assert!(press(&mut w, &["A"], MoveKey::Up));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 4.0 });
        assert!(w.set_number(w.construction().id("n").unwrap(), 4.0));
        assert!(press(&mut w, &["A"], MoveKey::Up));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 12.0 });
    }

    #[test]
    fn arrows_move_a_dependent_object_by_its_free_points() {
        let mut w = document("A = (0, 0)\nB = (2, 1)\ns = Segment(A, B)");
        assert!(press(&mut w, &["s"], MoveKey::Left));
        assert_eq!(value(&w, "A"), Value::Point { x: -0.1, y: 0.0 });
        assert_eq!(value(&w, "B"), Value::Point { x: 1.9, y: 1.0 });
        // the points of the object and the object itself move once
        assert!(press(&mut w, &["A", "s"], MoveKey::Right));
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 0.0 });
    }

    #[test]
    fn a_fixed_object_does_not_follow_the_keys() {
        let mut w = document("A = (1, 2)");
        w.edit_property(&["A".to_owned()], Field::Fixed, "true", None)
            .expect("the object can be fixed");
        assert!(!press(&mut w, &["A"], MoveKey::Right));
    }

    #[test]
    fn keys_step_a_slider_within_its_interval() {
        let mut w = document("a = Slider(0, 2, 0.5)");
        assert!(press(&mut w, &["a"], MoveKey::End));
        assert_eq!(value(&w, "a"), Value::Number(2.0));
        assert!(!press(&mut w, &["a"], MoveKey::Up));
        assert!(press(&mut w, &["a"], MoveKey::Minus));
        assert_eq!(value(&w, "a"), Value::Number(1.5));
        assert!(press(&mut w, &["a"], MoveKey::PageUp));
        assert_eq!(value(&w, "a"), Value::Number(2.0));
        assert!(press(&mut w, &["a"], MoveKey::Home));
        assert_eq!(value(&w, "a"), Value::Number(0.0));
        assert!(press_with(&mut w, &["a"], MoveKey::Equals, SHIFT));
        assert_eq!(value(&w, "a"), Value::Number(0.5));
    }

    #[test]
    fn home_and_end_without_the_requested_bound_undefine_the_number() {
        for key in [MoveKey::Home, MoveKey::End] {
            let mut w = document("a = 3\nb = a+1");
            let before = w.undo_depth().0;
            assert!(press(&mut w, &["a"], key));
            assert_eq!(w.undo_depth().0, before + 1);
            for name in ["a", "b"] {
                assert!(!value(&w, name).is_defined(), "{name}");
            }
            assert!(w.undo());
            assert_eq!(value(&w, "b"), Value::Number(4.0));
            assert!(w.redo());
            assert!(!value(&w, "b").is_defined());
        }
    }

    #[test]
    fn an_automatic_increment_counts_five_times() {
        let mut w = document("a = 1");
        assert!(press(&mut w, &["a"], MoveKey::Plus));
        assert_eq!(value(&w, "a"), Value::Number(1.5));
    }

    #[test]
    fn two_sliders_share_the_arrows() {
        let mut w = document("a = Slider(0, 9, 1)\nb = Slider(0, 9, 1)");
        assert!(press(&mut w, &["a", "b"], MoveKey::Up));
        assert!(press(&mut w, &["a", "b"], MoveKey::Right));
        assert!(press(&mut w, &["a", "b"], MoveKey::Right));
        let (a, b) = (value(&w, "a"), value(&w, "b"));
        let Value::Number(b0) = b else { panic!() };
        let Value::Number(a0) = a else { panic!() };
        assert_eq!(b0 - a0, 1.0);
        // plus is for a third slider
        assert!(!press(&mut w, &["a", "b"], MoveKey::Plus));
    }

    #[test]
    fn plus_moves_a_point_along_its_path_and_stops_at_the_end() {
        let mut w = document("A = (0, 0)\nB = (4, 0)\ns = Segment(A, B)\nP = Point(s)");
        let p = w.construction().id("P").unwrap();
        assert!(w.move_point(p, 3.8, 0.0));
        assert!(press(&mut w, &["P"], MoveKey::Plus));
        assert_eq!(value(&w, "P"), Value::Point { x: 4.0, y: 0.0 });
        assert!(!press(&mut w, &["P"], MoveKey::Plus));
        // an arrow moves it as a drag does
        assert!(press(&mut w, &["P"], MoveKey::Left));
        assert_eq!(value(&w, "P"), Value::Point { x: 3.9, y: 0.0 });
    }

    #[test]
    fn a_held_key_is_one_undo_step() {
        let mut w = document("A = (0, 0)");
        let labels = ["A".to_owned()];
        let before = w.undo_depth().0;
        let mut run = None;
        for _ in 0..5 {
            run = w.press_move_key(&labels, MoveKey::Right, KeyModifiers::default(), run);
        }
        assert_eq!(w.undo_depth().0, before + 1);
        // released and pressed again: another step
        w.press_move_key(&labels, MoveKey::Right, KeyModifiers::default(), None);
        assert_eq!(w.undo_depth().0, before + 2);
        assert!(w.undo());
        assert_eq!(value(&w, "A"), Value::Point { x: 0.5, y: 0.0 });
        assert!(w.undo());
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 0.0 });
        // a run an undo ended does not go on
        w.press_move_key(&labels, MoveKey::Right, KeyModifiers::default(), run);
        assert!(w.undo());
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 0.0 });
    }

    #[test]
    fn a_key_stops_the_timer_of_a_playing_slider() {
        let mut w = document("a = Slider(0, 5, 1)");
        let a = w.construction().id("a").unwrap();
        assert_eq!(w.toggle_animation(a), Ok(true));
        assert!(w.is_animating());
        assert!(press(&mut w, &["a"], MoveKey::Up));
        assert!(!w.is_animating());
        assert!(w.construction().animation(a).unwrap().playing);
        // the item starts it again: it plays, but the timer is off
        assert_eq!(w.animation_item(a), Some(false));
        assert_eq!(w.toggle_animation(a), Ok(true));
        assert_eq!(w.animation_item(a), Some(true));
    }

    #[test]
    fn the_space_bar_toggles_and_is_one_step() {
        let mut w = document("a = Slider(0, 5, 1)\nb = true\nA = (1, 1)");
        let id = |w: &Workbench, label: &str| w.construction().id(label).unwrap();
        let before = w.undo_depth().0;
        let a = id(&w, "a");
        assert_eq!(w.press_space(a), Ok(true));
        assert!(w.is_animating());
        assert_eq!(w.undo_depth().0, before + 1);
        assert_eq!(w.press_space(a), Ok(true));
        assert!(!w.is_animating());
        assert_eq!(w.undo_depth().0, before + 2);
        let b = id(&w, "b");
        assert_eq!(w.press_space(b), Ok(true));
        assert_eq!(value(&w, "b"), Value::Bool(false));
        let point = id(&w, "A");
        assert_eq!(w.press_space(point), Ok(false));
    }

    #[test]
    fn a_hostile_interval_changes_nothing_or_stays_finite() {
        for script in ["a = Slider(0, 1e308, 1e308)", "a = Slider(0, 1, 1e-300)"] {
            let Ok(mut w) = Workbench::from_script(script) else {
                continue;
            };
            for key in [MoveKey::PageUp, MoveKey::End, MoveKey::Minus, MoveKey::Home] {
                press_with(&mut w, &["a"], key, ALT);
                assert!(matches!(value(&w, "a"), Value::Number(v) if v.is_finite()));
            }
        }
    }
}
