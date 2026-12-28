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
    /// A key on the selected objects `labels`. The reference stores no
    /// checkpoint for it and does not ask for saving (the desktop never reads
    /// `hasUnsavedGeoChanges`): an undo takes the change back with the step
    /// before. Returns whether something changed.
    pub fn press_move_key(
        &mut self,
        labels: &[String],
        key: MoveKey,
        modifiers: KeyModifiers,
    ) -> bool {
        if self.gesture_open() || labels.is_empty() || labels.len() > MAX_KEY_TARGETS {
            return false;
        }
        self.begin_gesture();
        let changed = self.apply_move_key(labels, key, modifiers);
        self.end_gesture_without_step();
        changed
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
        self.begin_gesture_in_last_step();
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
            .and_then(|raw| {
                self.detached_steps
                    .get(self.construction.label(source))
                    .copied()
                    .or_else(|| self.construction.vertical_increment(source, raw))
            })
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
            return Ok(self.without_checkpoint(|wb| wb.toggle_boolean(id)));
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
        w.press_move_key(&labels, key, m)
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
        w.run_line("k = 1").unwrap();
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
    fn vertical_increments_keep_separate_path_placements_until_an_xml_read() {
        const STEP: &str = "Length(Segment(O, Point(q)))";
        fn set(w: &mut Workbench, label: &str, text: &str) {
            w.edit_property(&[label.to_owned()], Field::VerticalIncrement, text, None)
                .unwrap();
        }
        fn check(w: &mut Workbench, label: &str, expected: f64) {
            let at = w.construction().id(label).unwrap();
            let step = w.arrow_increment(at).unwrap().1;
            assert!(
                (step - expected).abs() <= 1e-9,
                "{label} expected {expected}, got {step}"
            );
        }
        fn moves(w: &mut Workbench, label: &str, expected: f64) {
            let Value::Point { y: before, .. } = value(w, label) else {
                panic!()
            };
            assert!(press(w, &[label], MoveKey::Up));
            let Value::Point { y, .. } = value(w, label) else {
                panic!()
            };
            assert!(
                (y - before - expected).abs() <= 1e-9,
                "{label} moved by {}",
                y - before
            );
        }
        let mut w = document(
            "n = 2\nA = (1, 0)\nB = (2, 0)\nO = (0, 0)\nM = (3*(n - 1),3*(2 - n))\nq = Circle(M,1)",
        );
        set(&mut w, "A", STEP);
        check(&mut w, "A", 2.);
        assert!(w.set_number(w.construction().id("n").unwrap(), 1.));
        let kept = 10f64.sqrt();
        check(&mut w, "A", kept);
        set(&mut w, "B", STEP);
        check(&mut w, "A", kept);
        check(&mut w, "B", 2.);
        moves(&mut w, "A", kept);
        moves(&mut w, "B", 2.);
        assert!(w.undo());
        // Kernel.undo reads XML. Even an unrelated step places the points afresh.
        check(&mut w, "A", 2.);
        assert!(w.redo());
        check(&mut w, "A", 2.);
        assert!(w.set_number(w.construction().id("n").unwrap(), 3.));
        check(&mut w, "A", 7.211102550927979);
        set(&mut w, "B", "");
        check(&mut w, "B", 0.1);
        check(&mut w, "A", 7.211102550927979);
        let saved = w.export_ggb(None).unwrap();
        w.load_bytes(&saved, "step.ggb").unwrap();
        check(&mut w, "A", 5.708203932499369);
        check(&mut w, "B", 0.1);
        moves(&mut w, "A", 5.708203932499369);
    }

    #[test]
    fn a_saved_step_sums_a_function_over_a_list_after_undo_and_reopening() {
        let xml = br#"<geogebra format="5.0"><construction>
<expression label="n" exp="2"/><element type="numeric" label="n"><value val="2"/></element>
<expression label="L" exp="{2,n,8}"/><element type="list" label="L"/>
<expression label="f" exp="f(x) = x^2 + n" type="function"/><element type="function" label="f"/>
<element type="point" label="A">
  <coords x="0" y="0" z="1"/><incrementY val="Sum[f(L)]"/>
</element>
</construction></geogebra>"#;
        // Up then Down returns A to y = 0
        let check = |w: &mut Workbench, step: f64| {
            for (key, y) in [(MoveKey::Up, step), (MoveKey::Down, 0.0)] {
                assert!(press(w, &["A"], key));
                assert_eq!(value(w, "A"), Value::Point { x: 0.0, y });
            }
        };
        let reopen = |w: &mut Workbench| {
            let saved = w.export_ggb(None).unwrap();
            w.load_bytes(&saved, "nested.ggb").unwrap();
        };
        let edit = |w: &mut Workbench| {
            w.edit_property(&["A".to_owned()], Field::VerticalIncrement, "n / 3", None)
                .expect("an increment is a number");
        };
        let mut w = Workbench::default();
        w.load_bytes(xml, "nested.xml").unwrap();
        check(&mut w, 78.0);
        reopen(&mut w);
        check(&mut w, 78.0);
        assert!(w.set_number(w.construction().id("n").unwrap(), 1.0));
        assert!(w.undo());
        check(&mut w, 78.0);
        for (n, step) in [(1.0, 72.0), (3.0, 86.0)] {
            assert!(w.set_number(w.construction().id("n").unwrap(), n));
            check(&mut w, step);
            reopen(&mut w);
            check(&mut w, step);
        }
        edit(&mut w);
        assert!(w.undo());
        check(&mut w, 86.0);
        reopen(&mut w);
        check(&mut w, 86.0);
        edit(&mut w);
        check(&mut w, 1.0);
        w.edit_property(
            &["A".to_owned()],
            Field::VerticalIncrement,
            "Sum[f(L)]",
            None,
        )
        .unwrap();
        check(&mut w, 86.0);
        w.rename_object("L", "R").unwrap();
        let tag = |w: &Workbench| {
            w.file_tag(w.construction().id("A").unwrap(), "incrementY", "val")
                .map(str::to_owned)
        };
        assert_eq!(tag(&w).as_deref(), Some("Sum[f(R)]"));
        check(&mut w, 86.0);
        w.rename_object("f", "h").unwrap();
        assert_eq!(tag(&w).as_deref(), Some("Sum[h(R)]"));
        check(&mut w, 86.0);
        reopen(&mut w);
        check(&mut w, 86.0);
        assert_eq!(tag(&w).as_deref(), Some("Sum[h(R)]"));
        assert!(w.delete_objects(&["h".to_owned()], false));
        assert!(!tag(&w).unwrap().contains('h'));
        assert!(w.set_number(w.construction().id("n").unwrap(), 1.0));
        // Desktop keeps the last value until an XML read. A new
        // function with the same label does not replace the old body.
        w.run_line("h(x) = x^2 + n + 1000").unwrap();
        check(&mut w, 86.0);
        reopen(&mut w);
        check(&mut w, 72.0);
        assert!(w.set_number(w.construction().id("n").unwrap(), 2.0));
        check(&mut w, 78.0);
    }

    #[test]
    fn editing_a_detached_step_replaces_its_frozen_value() {
        let mut w = document("n = 2\nL = {2,n,8}\nf(x) = x^2+n\nA = (0,0)");
        let edit = |w: &mut Workbench, source: &str| {
            w.edit_property(&["A".to_owned()], Field::VerticalIncrement, source, None)
                .unwrap();
            w.finish_style_edits();
        };
        let step = |w: &mut Workbench| {
            w.arrow_increment(w.construction().id("A").unwrap())
                .unwrap()
                .1
        };
        edit(&mut w, "Sum[f(L)]");
        assert!(w.delete(w.construction().id("f").unwrap()));
        assert!(w.set_number(w.construction().id("n").unwrap(), 3.0));
        assert_eq!(step(&mut w), 78.0);
        edit(&mut w, "n / 2");
        assert_eq!(step(&mut w), 1.5);
        assert!(w.set_number(w.construction().id("n").unwrap(), 1.0));
        assert_eq!(step(&mut w), 0.5);
    }

    #[test]
    fn deleted_point_step_inputs_follow_the_desktop_printer_on_reload() {
        // Desktop 112919f. Until the XML reader runs the increment keeps
        // its old value. A deleted algorithm prints its command: in
        // particular a derivative loses its argument (getVerticalIncrement
        // is NaN after reading Derivative[g], rather than f(3)).
        for (remove, source, reuse, old, after, again) in [
            ("h", "h(3)", "h(x) = 900+x", 8., Some(5.), Some(4.)),
            ("h", "h(n)+1", "h(x) = 900+x", 8., Some(5.), Some(4.)),
            (
                "h",
                "Sum[h({2,3})]",
                "h(x) = 900+x",
                15.,
                Some(9.),
                Some(7.),
            ),
            (
                "s",
                "s/2",
                "s = Segment(D,E)",
                2.5,
                Some(2.),
                Some(17_f64.sqrt() / 2.),
            ),
            (
                "s",
                "s*n",
                "s = Segment(D,E)",
                10.,
                Some(8.),
                Some(2. * 17_f64.sqrt()),
            ),
            (
                "s",
                "Length[s]",
                "s = Segment(D,E)",
                5.,
                Some(4.),
                Some(17_f64.sqrt()),
            ),
            ("f", "f(3)", "f(x) = 90+x", 6., None, None),
            ("f", "f(n)+1", "f(x) = 90+x", 5., None, None),
            ("s", "x(s)", "s = Segment(E,D)", -4., Some(-4.), Some(-4.)),
            ("s", "y(s)", "s = Segment(E,D)", -3., Some(0.), Some(1.)),
            ("s", "z(s)", "s = Segment(E,D)", 23., Some(8.), Some(3.)),
            ("s", "s^2", "s = Segment(D,E)", 25., Some(16.), Some(17.)),
            (
                "s",
                "If[IsDefined[s],s/2,n]",
                "s = Segment(D,E)",
                2.5,
                Some(2.),
                Some(17_f64.sqrt() / 2.),
            ),
            ("l", "x(l)", "l = Line(E,D)", -4., Some(-4.), Some(-4.)),
            ("l", "y(l)", "l = Line(E,D)", -3., Some(0.), Some(1.)),
            ("l", "z(l)", "l = Line(E,D)", 23., Some(8.), Some(3.)),
            ("U", "x(U)", "U = Vector(E,D)", -3., Some(0.), Some(1.)),
            (
                "U",
                "Length[U]",
                "U = Vector(E,D)",
                5.,
                Some(4.),
                Some(17_f64.sqrt()),
            ),
            ("m", "m/1°", "m = 50°", 30., Some(30.), Some(30.)),
            ("p", "p(3)", "p(x) = 900+x", 10., Some(7.), Some(6.)),
            ("k", "k(3)", "k(x) = 900+x", 12., Some(12.), Some(12.)),
            ("u", "u(3)", "u(x) = 90+x", 9., None, None),
            ("j", "j(3)", "j(x) = 90+x", 2., None, None),
        ] {
            let mut w=document("n = 2\nA = (0,0)\nD = (5,1)\nE = (2,5)\ns = Segment(D,E)\ng(x) = x^2\nf = Derivative(g)\nh(x) = x+x(D)\nl = Line(D,E)\nU = Vector(D,E)\nm = 30°\np(x) = x+x(D+E)\nk(x) = x(x+1)\nu = Integral(g)\nj = Derivative(g,2)");
            w.edit_property(&["A".to_owned()], Field::VerticalIncrement, source, None)
                .unwrap();
            w.finish_style_edits();
            let check = |w: &mut Workbench, want: Option<f64>, phase: &str| {
                let a = w.construction().id("A").unwrap();
                let got = w.arrow_increment(a).map(|p| p.1);
                let tag = w.file_tag(a, "incrementY", "val").unwrap();
                assert!(
                    match (got, want) {
                        (Some(g), Some(v)) => (g - v).abs() <= 1e-9,
                        (None, None) => true,
                        _ => false,
                    },
                    "{source} {phase} with {tag}: {got:?}, expected {want:?}"
                );
            };
            check(&mut w, Some(old), "initial");
            w.run_line(&format!("Delete({remove})")).unwrap();
            check(&mut w, Some(old), "deleted");
            w.run_line("SetValue(D,(2,1))").unwrap();
            w.run_line(reuse).unwrap();
            check(&mut w, Some(old), "new owner");
            let file = w.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&file).unwrap();
            let tag = xml
                .split_once("<incrementY ")
                .unwrap()
                .1
                .split_once("/>")
                .unwrap()
                .0;
            assert!(
                tag.contains(match remove {
                    "s" => "Segment[",
                    "l" => "Line[",
                    "f" | "j" => "Derivative[",
                    "U" => "Vector[",
                    "u" => "Integral[",
                    "m" => "30°",
                    "p" => "x(D",
                    "k" => "3",
                    _ => "x(D)",
                }),
                "{source}: {tag}"
            );
            w.load_bytes(&file, "after-delete.ggb").unwrap();
            check(&mut w, after, "reloaded");
            w.run_line("SetValue(D,(1,1))").unwrap();
            check(&mut w, again, "moved");
        }
    }

    #[test]
    fn deleted_step_sources_do_not_join_coefficients_or_rebind_to_new_owners() {
        // Desktop 112919f. The first reading still sees the deleted
        // object's value. The next one uses its printed definition.
        for (remove, source, reuse, old, after) in [
            ("n", "h(3)", "n = 8", Some(36.), Some(54.)),
            ("n", "2n*3", "n = 8", Some(36.), Some(54.)),
            ("n", "2n^2", "n = 8", Some(72.), Some(162.)),
            ("n", "n^2", "n = 8", Some(36.), Some(81.)),
            ("r", "r^2", "r = 8", Some(4.), Some(9.)),
            ("k", "k(3)", "k(x) = 9", None, None),
            ("w", "w(3)", "w(x) = 3", None, None),
            ("p", "p/2", "p = 4", Some(4.), Some(1.)),
            ("q", "q/2", "q = 20", Some(2.5), Some(2.)),
            (
                "s",
                "Sum[Sequence[s*i,i,1,3]]",
                "s = 0.1",
                Some(30.),
                Some(24.),
            ),
            (
                "s",
                "Sum[Zip[s*i,i,{1,2,3}]]",
                "s = 0.1",
                Some(30.),
                Some(24.),
            ),
        ] {
            let mut w=document("A = (0,0)\nD = (5,1)\nE = (2,5)\nF = (1,1)\np = Polygon(D,E,F)\nq = Distance(D,E)\ns = Segment(D,E)\nm = 2\nn = 3m\nr = -m\nh(x) = 2n*x\nk(x) = 1/(x-3)\nw(x) = 0/(x-3)");
            if old.is_none() {
                // A saved file can start at a pole. The property panel
                // only accepts a finite increment when it is entered.
                let file = w.export_ggb(None).unwrap();
                let mut xml = geo_import::archive::extract_xml(&file).unwrap();
                let start = xml.find(r#"label="A">"#).unwrap();
                let end = start + xml[start..].find("</element>").unwrap();
                xml.to_mut()
                    .insert_str(end, &format!(r#"<incrementY val="{source}"/>"#));
                w.load_bytes(xml.as_bytes(), "pole.ggb").unwrap();
            } else {
                w.edit_property(&["A".to_owned()], Field::VerticalIncrement, source, None)
                    .unwrap_or_else(|e| panic!("{source} {e:?}"));
                w.finish_style_edits();
            }
            let check = |w: &mut Workbench, want: Option<f64>, phase: &str| {
                let a = w.construction().id("A").unwrap();
                let got = w.arrow_increment(a).map(|p| p.1);
                let tag = w.file_tag(a, "incrementY", "val").unwrap();
                assert_eq!(got, want, "{source} {phase} with {tag}");
            };
            check(&mut w, old, "initial");
            w.run_line(&format!("Delete({remove})")).unwrap();
            check(&mut w, old, "deleted");
            w.run_line("SetValue(D,(2,1))").unwrap();
            w.run_line("SetValue(m,3)").unwrap();
            w.run_line(reuse).unwrap();
            check(&mut w, old, "new owner");
            let file = w.export_ggb(None).unwrap();
            w.load_bytes(&file, "after-delete.ggb").unwrap();
            check(&mut w, after, "reloaded");
        }
    }

    #[test]
    fn a_moved_point_and_angle_in_a_deleted_step_print_their_last_values() {
        for (remove, source, reuse, expected) in [
            ("D", "x(D)+y(D)", "D = (2,1)", 10.),
            ("D", "x(l)", "D = (2,1)", 1.),
            ("D", "y(s)", "D = (2,1)", -2.),
            ("D", "h(3)", "D = (2,1)", 7.),
            ("m", "m/1°", "m = 10°", 50.),
        ] {
            let mut w=document("A = (0,0)\nD = (5,1)\nE = (2,5)\ns = Segment(D,E)\nl = Line(D,E)\nm = 30°\nh(x) = x+x(D)");
            w.edit_property(&["A".to_owned()], Field::VerticalIncrement, source, None)
                .unwrap();
            w.finish_style_edits();
            w.run_line("SetValue(D,(4,6))").unwrap();
            w.run_line("SetValue(m,50°)").unwrap();
            w.run_line(&format!("Delete({remove})")).unwrap();
            w.run_line(reuse).unwrap();
            for reload in [false, true] {
                if reload {
                    let file = w.export_ggb(None).unwrap();
                    w.load_bytes(&file, "moved.ggb").unwrap();
                }
                let a = w.construction().id("A").unwrap();
                let read = w.arrow_increment(a).unwrap().1;
                let tag = w.file_tag(a, "incrementY", "val").unwrap();
                assert!(
                    (read - expected).abs() <= 1e-9,
                    "{source} {tag} {read} expected {expected}"
                );
            }
        }
    }

    #[test]
    fn a_deleted_step_input_is_printed_in_the_original_expression() {
        // Measured via getVerticalIncrement(), before and after the Desktop
        // XML reader sees the printed definition in place of its label.
        for (remove, source, before, after) in [
            ("L", "Sum[2*L]", 20., 15.),
            ("L", "Sum[L^2]", 52., 29.),
            ("L", "Sum[-L]", -10., 3.),
            ("R", "Sum[2*R]", 20., 15.),
            ("R", "Sum[R^2]", 52., 29.),
            ("m", "Sum[m*W]", 36., 22.),
            ("m", "Sum[W^m]", 528., 4193.),
            ("m", "m^2", 9., 4.),
            ("f", "Sum[2*f(W)]", 156., 163.),
            ("f", "Sum[f(W)^2]", 4428., 4682.),
            ("f", "Sum[-f(W)]", -78., -68.),
            ("f", "2*f(n)", 12., 21.),
            ("f", "f(n)^2", 36., 144.),
        ] {
            let mut w = document("n = 2\nK = {1,n}\nL = {1,n} + {3,4}\nR = K + {3,4}\nW = {2,n,8}\nm = n+1\nf(x) = x^2+n\nA = (0,0)");
            w.edit_property(&["A".to_owned()], Field::VerticalIncrement, source, None)
                .unwrap();
            w.finish_style_edits();
            let step = |w: &mut Workbench| {
                w.arrow_increment(w.construction().id("A").unwrap())
                    .unwrap()
                    .1
            };
            assert_eq!(step(&mut w), before, "{source}");
            w.run_line(&format!("Delete({remove})")).unwrap();
            assert!(w.set_number(w.construction().id("n").unwrap(), 3.));
            assert_eq!(step(&mut w), before, "{source} while open");
            let bytes = w.export_ggb(None).unwrap();
            w.load_bytes(&bytes, "grouping.ggb").unwrap();
            assert_eq!(step(&mut w), after, "{source} after XML");
        }
    }

    #[test]
    fn a_step_renames_the_number_but_keeps_the_command_of_the_same_name() {
        for (name, result) in [("Sum", 19.), ("Product", 39.), ("Length", 10.)] {
            let mut w = document(&format!("n = 2\nL = {{2,n,8}}\n{name} = 7\nA = (0,0)"));
            let source = format!("{name}[L] + {name}");
            w.edit_property(&["A".to_owned()], Field::VerticalIncrement, &source, None)
                .unwrap();
            w.finish_style_edits();
            w.rename_object(name, "c").unwrap();
            let expected = format!("{name}[L] + c");
            let check = |w: &mut Workbench| {
                let id = w.construction().id("A").unwrap();
                assert_eq!(w.file_tag(id, "incrementY", "val"), Some(expected.as_str()));
                assert_eq!(w.arrow_increment(id).unwrap().1, result);
            };
            check(&mut w);
            let bytes = w.export_ggb(None).unwrap();
            w.load_bytes(&bytes, "rename.ggb").unwrap();
            check(&mut w);
        }
    }

    #[test]
    fn deleted_function_products_and_indexed_lists_use_the_printed_definition() {
        for (remove, source, before, after, last) in [
            ("f", "Length[f*L]", 3., Some(3.), Some(3.)),
            ("f", "Length[f*n*L]", 3., Some(3.), Some(3.)),
            ("f", "If[n>1,Length[f*L],4]", 3., Some(3.), Some(4.)),
            ("f", "If[IsDefined[f],n,1]", 2., Some(3.), Some(1.)),
            ("L", "L(n)", 2., None, None),
            ("L", "f(L(n))", 6., None, None),
            ("L", "If[n<2,L(n),n]", 2., None, None),
            ("L", "Element[L,n]", 2., Some(8.), Some(2.)),
            ("L", "If[IsDefined[L(n)],2,1]", 2., Some(2.), Some(2.)),
            ("L", "Sum[L(n)*K]", 18., Some(51.), Some(45.)),
        ] {
            let mut w = document("n = 2\nL = {2,n,8}\nK = {1,3,5}\nf(x) = x^2+n\nA = (0,0)");
            w.edit_property(&["A".to_owned()], Field::VerticalIncrement, source, None)
                .unwrap();
            w.finish_style_edits();
            let step = |w: &mut Workbench| {
                w.arrow_increment(w.construction().id("A").unwrap())
                    .map(|(_, y)| y)
            };
            assert_eq!(step(&mut w), Some(before), "{source}");
            w.run_line(&format!("Delete({remove})")).unwrap();
            assert!(w.set_number(w.construction().id("n").unwrap(), 3.));
            assert_eq!(step(&mut w), Some(before), "{source} after removal");
            // A new object with the old name is unrelated.
            w.run_line(if remove == "L" {
                "L = {1,1,1,1}"
            } else {
                "f(x) = x + 1000"
            })
            .unwrap();
            assert_eq!(step(&mut w), Some(before), "{source} after replacement");
            let bytes = w.export_ggb(None).unwrap();
            w.load_bytes(&bytes, "deleted.ggb").unwrap();
            assert_eq!(step(&mut w), after, "{source} at n=3");
            assert!(w.set_number(w.construction().id("n").unwrap(), 1.));
            assert_eq!(step(&mut w), last, "{source} at n=1");
        }
    }

    #[test]
    fn deleted_inputs_leave_their_last_value_until_the_point_step_is_read_again() {
        for (remove, replace) in [
            ("f", "f(x) = x^2 + n + 1000"),
            ("L", "L = {2,n,8,50}"),
            ("n", "n = 7"),
        ] {
            for source in ["Sum[f(L)]", "Sum[Zip[f(k),k,L]]"] {
                let mut w = document("n = 2\nL = {2,n,8}\nf(x) = x^2+n\nA = (0,0)");
                w.edit_property(&["A".to_owned()], Field::VerticalIncrement, source, None)
                    .unwrap();
                w.finish_style_edits();
                let step = |w: &mut Workbench| {
                    w.arrow_increment(w.construction().id("A").unwrap())
                        .unwrap()
                        .1
                };
                assert_eq!(step(&mut w), 78.0);
                assert!(w.delete(w.construction().id(remove).unwrap()));
                assert_eq!(step(&mut w), 78.0, "after removing {remove} from {source}");
                assert!(w.undo());
                assert_eq!(step(&mut w), 78.0);
                assert!(w.redo());
                assert_eq!(step(&mut w), 78.0);
                assert!(w.undo());
                assert!(w.delete(w.construction().id(remove).unwrap()));
                w.run_line(replace).unwrap();
                if remove != "n" {
                    assert!(w.set_number(w.construction().id("n").unwrap(), 3.0));
                }
                assert_eq!(step(&mut w), 78.0);
                let bytes = w.export_ggb(None).unwrap();
                w.load_bytes(&bytes, "detached.ggb").unwrap();
                let expected = if remove == "n" { 78.0 } else { 86.0 };
                assert_eq!(step(&mut w), expected, "{remove} from {source} after XML");
                assert!(w.set_number(w.construction().id("n").unwrap(), 1.0));
                assert_eq!(step(&mut w), if remove == "n" { 78.0 } else { 72.0 });
            }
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
            assert_eq!(w.undo_depth().0, before);
            for name in ["a", "b"] {
                assert!(!value(&w, name).is_defined(), "{name}");
            }
            w.run_line("k = 1").unwrap();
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
    fn an_undo_takes_the_keys_back_with_the_step_before_or_after_them() {
        let mut w = document("A = (0, 0)");
        w.run_line("B = (3, 3)").unwrap();
        let before = w.undo_depth().0;
        for _ in 0..5 {
            assert!(press(&mut w, &["A"], MoveKey::Right));
        }
        assert_eq!(w.undo_depth().0, before);
        assert!(w.undo());
        assert!(w.construction().id("B").is_none());
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 0.0 });
        assert!(press(&mut w, &["A"], MoveKey::Right));
        w.run_line("C = (4, 4)").unwrap();
        assert!(w.undo());
        assert_eq!(value(&w, "A"), Value::Point { x: 0.0, y: 0.0 });
        assert!(w.redo());
        assert_eq!(value(&w, "A"), Value::Point { x: 0.1, y: 0.0 });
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
    fn the_space_bar_stores_a_step_for_a_slider_only() {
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
        assert_eq!(w.undo_depth().0, before + 2);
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
