// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/desktop/desktop/src/main/java/org/geogebra/desktop/export/AnimationExportDialogD.java
// source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/app/GeoGebraFrame.java
// source/desktop/desktop/src/main/java/org/geogebra/desktop/main/AppD.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! The frames of an exported animation: the values a slider takes, and the
//! state of the export dialog. No drawing and no file format.

use crate::app::App;
use crate::snap::check_decimal_fraction;
use crate::workbench::Workbench;
use geo_kernel::kernel::animation::AnimationMode;
use geo_kernel::kernel::{Construction, Id};
use std::path::PathBuf;

/// `Kernel.STANDARD_PRECISION`.
const STANDARD_PRECISION: f64 = 1e-8;
/// The delay the dialog offers, in milliseconds.
pub const DEFAULT_DELAY: &str = "500";
/// The most frames of one export.
pub const MAX_FRAMES: usize = 10_000;
/// The most pixels of one frame.
pub const MAX_FRAME_PIXELS: usize = 16 * 1024 * 1024;
/// The longest side of a frame.
pub const MAX_SIDE: usize = 8192;
/// The most pixels of all frames together: what bounds the work and the file.
pub const MAX_TOTAL_PIXELS: u64 = 1 << 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    NoInterval,
    BadStep,
    TooManyFrames,
    TooLarge,
}

impl FrameError {
    pub fn message(self) -> &'static str {
        match self {
            FrameError::NoInterval => "Suwak nie ma przedziału.",
            FrameError::BadStep => "Krok suwaka nie jest dodatni.",
            FrameError::TooManyFrames => "Animacja miałaby zbyt wiele klatek.",
            FrameError::TooLarge => "Animacja byłaby zbyt duża.",
        }
    }
}

/// The values of the frames, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Frames {
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    left: usize,
}

fn is_zero(x: f64) -> bool {
    x.abs() < STANDARD_PRECISION
}

impl Frames {
    /// The rule of the dialog and of the command line.
    pub fn new(min: f64, max: f64, step: f64, mode: AnimationMode) -> Result<Frames, FrameError> {
        if !(min.is_finite() && max.is_finite() && min <= max) {
            return Err(FrameError::NoInterval);
        }
        if !step.is_finite() || step <= 0.0 {
            return Err(FrameError::BadStep);
        }
        let steps = (max - min) / step;
        // twice the limit: the count below is exact up to here
        if steps.is_nan() || steps > (2 * MAX_FRAMES) as f64 {
            return Err(FrameError::TooManyFrames);
        }
        let (mut n, exact) = match mode {
            AnimationMode::Oscillating => ((steps as usize) * 2, steps * 2.0),
            _ => (steps as usize, steps),
        };
        if is_zero(exact - n as f64) {
            n += 1;
        }
        let n = n.max(1);
        if n > MAX_FRAMES {
            return Err(FrameError::TooManyFrames);
        }
        let down = mode == AnimationMode::Decreasing;
        Ok(Frames {
            min,
            max,
            step: if down { -step } else { step },
            value: if down { max } else { min },
            left: n,
        })
    }

    /// The frames of the slider `id` of a document.
    pub fn of(c: &mut Construction, id: Id) -> Result<Frames, FrameError> {
        let [Some(min), Some(max)] = c.slider_bounds(id) else {
            return Err(FrameError::NoInterval);
        };
        let step = c.key_increment(id).ok_or(FrameError::NoInterval)?;
        let mode = match c.animation(id) {
            Some(animation) => animation.mode,
            None => c.default_animation_mode(id),
        };
        // an unknown type runs like an increasing one here
        Frames::new(min, max, step, mode)
    }

    /// Whether frames of `width` by `height` pixels stay within the bounds.
    pub fn check_size(&self, width: usize, height: usize) -> Result<(), FrameError> {
        let pixels = width.checked_mul(height).ok_or(FrameError::TooLarge)?;
        let total = (pixels as u64).checked_mul(self.left as u64);
        if pixels == 0
            || width.max(height) > MAX_SIDE
            || pixels > MAX_FRAME_PIXELS
            || total.is_none_or(|total| total > MAX_TOTAL_PIXELS)
        {
            return Err(FrameError::TooLarge);
        }
        Ok(())
    }
}

/// `exportAnimatedGIF`: the value of each frame, turning at the ends.
impl Iterator for Frames {
    type Item = f64;

    fn next(&mut self) -> Option<f64> {
        self.left = self.left.checked_sub(1)?;
        let value = check_decimal_fraction(self.value);
        self.value = value + self.step;
        if self.value > self.max + STANDARD_PRECISION || self.value < self.min - STANDARD_PRECISION
        {
            self.value -= 2.0 * self.step;
            self.step = -self.step;
        }
        Some(value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl ExactSizeIterator for Frames {}

impl Workbench {
    /// The frames of the slider `id`; the timer stops, as it does when the
    /// dialog opens.
    pub fn export_frames(&mut self, id: Id) -> Result<Frames, FrameError> {
        if id.index() >= self.construction().len() || !is_slider(self.construction(), id) {
            return Err(FrameError::NoInterval);
        }
        self.frames_of(id)
    }
}

/// The sliders the dialog lists: every free number with both ends of its
/// interval, in the order of the labels.
pub fn sliders(wb: &Workbench) -> Vec<String> {
    let c = wb.construction();
    let mut labels: Vec<String> = c
        .ids()
        .filter(|&id| is_slider(c, id))
        .map(|id| c.label(id).to_owned())
        .collect();
    labels.sort();
    labels
}

/// Whether an animation of `id` can be exported.
pub fn is_slider(c: &Construction, id: Id) -> bool {
    c.is_free_scalar(id) && c.slider_bounds(id).iter().all(Option::is_some)
}

/// The delay between frames, in milliseconds: a positive whole number.
pub fn delay(text: &str) -> Option<u32> {
    text.trim().parse::<i32>().ok().and_then(|delay| {
        let delay = u32::try_from(delay).ok()?;
        (delay > 0).then_some(delay)
    })
}

/// What is left of an export after one step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    /// The part of the frames that is written.
    Written(f32),
    Done,
}

/// An export in progress, one frame a call.
pub trait Job: Send {
    fn advance(&mut self, app: &mut App) -> Result<Progress, String>;
}

/// The state of the export dialog.
pub struct Dialog {
    pub sliders: Vec<String>,
    pub selected: usize,
    pub delay: String,
    pub repeat: bool,
    pub path: String,
    pub overwrite: Option<PathBuf>,
    pub error: Option<String>,
    pub job: Option<Box<dyn Job>>,
    pub progress: f32,
}

impl Dialog {
    pub fn open(wb: &Workbench, path: String) -> Dialog {
        Dialog {
            sliders: sliders(wb),
            selected: 0,
            delay: DEFAULT_DELAY.to_owned(),
            repeat: false,
            path,
            overwrite: None,
            error: None,
            job: None,
            progress: 0.0,
        }
    }

    pub fn slider(&self) -> Option<&str> {
        self.sliders.get(self.selected).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(min: f64, max: f64, step: f64, mode: AnimationMode) -> Vec<f64> {
        Frames::new(min, max, step, mode).unwrap().collect()
    }

    #[test]
    fn each_type_has_its_frames() {
        let up = [0.0, 0.5, 1.0, 1.5, 2.0];
        assert_eq!(values(0.0, 2.0, 0.5, AnimationMode::Increasing), up);
        assert_eq!(values(0.0, 2.0, 0.5, AnimationMode::IncreasingOnce), up);
        let down: Vec<f64> = up.iter().rev().copied().collect();
        assert_eq!(values(0.0, 2.0, 0.5, AnimationMode::Decreasing), down);
        assert_eq!(
            values(0.0, 1.0, 0.5, AnimationMode::Oscillating),
            [0.0, 0.5, 1.0, 0.5, 0.0]
        );
    }

    #[test]
    fn an_interval_the_step_does_not_divide_stops_short() {
        assert_eq!(values(0.0, 1.0, 0.4, AnimationMode::Increasing), [0.0, 0.4]);
        // the count of the steps is cut before it is doubled
        assert_eq!(
            values(0.0, 1.0, 0.4, AnimationMode::Oscillating),
            [0.0, 0.4, 0.8, 0.4]
        );
        assert_eq!(values(0.0, 1.0, 5.0, AnimationMode::Decreasing), [1.0]);
        assert_eq!(values(1.0, 1.0, 0.1, AnimationMode::Increasing), [1.0]);
    }

    #[test]
    fn the_values_are_decimal() {
        let all = values(0.0, 1.0, 0.1, AnimationMode::Increasing);
        assert_eq!(all.len(), 11);
        assert_eq!(all[3], 0.3);
        assert_eq!(all[10], 1.0);
    }

    #[test]
    fn hostile_sliders_are_refused_before_any_work() {
        let new = |min, max, step| Frames::new(min, max, step, AnimationMode::Oscillating);
        assert_eq!(new(0.0, 1.0, 1e-300), Err(FrameError::TooManyFrames));
        assert_eq!(new(-1e308, 1e308, 1.0), Err(FrameError::TooManyFrames));
        assert_eq!(new(0.0, 1.0, 0.0), Err(FrameError::BadStep));
        assert_eq!(new(0.0, 1.0, -1.0), Err(FrameError::BadStep));
        assert_eq!(new(0.0, 1.0, f64::NAN), Err(FrameError::BadStep));
        assert_eq!(new(0.0, f64::INFINITY, 1.0), Err(FrameError::NoInterval));
        assert_eq!(new(1.0, 0.0, 1.0), Err(FrameError::NoInterval));
        assert_eq!(new(f64::NAN, 1.0, 1.0), Err(FrameError::NoInterval));
        // a step that vanishes against the value still ends
        assert!(
            Frames::new(1e17, 1e17 + 64.0, 1.0, AnimationMode::Increasing)
                .unwrap()
                .all(f64::is_finite)
        );
    }

    #[test]
    fn the_size_of_an_export_is_bounded() {
        let frames = Frames::new(0.0, 5000.0, 1.0, AnimationMode::Increasing).unwrap();
        assert_eq!(frames.check_size(800, 600), Ok(()));
        for (w, h) in [
            (0, 10),
            (9000, 1),
            (8000, 8000),
            (4000, 4000),
            (usize::MAX, 2),
        ] {
            assert_eq!(
                frames.check_size(w, h),
                Err(FrameError::TooLarge),
                "{w} {h}"
            );
        }
    }

    #[test]
    fn the_dialog_lists_the_sliders_and_reads_the_delay() {
        let wb = Workbench::from_script("b = Slider(0, 1)\na = Slider(0, 1)\nc = 3\nA = (1, 1)")
            .unwrap();
        let dialog = Dialog::open(&wb, String::new());
        assert_eq!(dialog.sliders, ["a", "b"]);
        assert_eq!(dialog.slider(), Some("a"));
        assert!(!dialog.repeat);
        assert_eq!(delay(&dialog.delay), Some(500));
        for bad in ["", "0", "-5", "1.5", "x", "99999999999"] {
            assert_eq!(delay(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_playing_slider_has_its_finer_automatic_step() {
        let mut wb = Workbench::from_script("a = Slider(0, 10)").unwrap();
        let id = wb.construction().id("a").unwrap();
        let count = |wb: &mut Workbench| wb.export_frames(id).unwrap().len();
        let resting = count(&mut wb);
        wb.toggle_animation(id).unwrap();
        assert!(count(&mut wb) > resting);
    }

    #[test]
    fn an_export_leaves_the_last_value_and_no_undo_step() {
        let mut wb = Workbench::from_script("a = Slider(0, 2, 1)\nB = (a, 0)").unwrap();
        let id = wb.construction().id("a").unwrap();
        let before = wb.undo_depth();
        for v in [0.0, 1.0, 2.0] {
            wb.set_export_frame(id, v);
        }
        assert_eq!(wb.undo_depth(), before);
        assert_eq!(
            wb.construction().value(id),
            geo_kernel::kernel::Value::Number(2.0)
        );
    }
}
