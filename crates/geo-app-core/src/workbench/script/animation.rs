// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/CoordSystemAnimation.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianView.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The animations that move a view for a command: a zoom by a factor, a new
//! ratio of the axes and the way to the standard view.
//!
//! The timers of `CoordSystemAnimationD` tick when the event that started
//! them is over. A line of the input bar has stored its step by then, so
//! its animations wait for [`Workbench::end_typed_animations`]. Those of a
//! script run at once, within the step of the script.

use super::view::CoordSystem;
use super::Workbench;
use crate::view::STANDARD_SCALE;
use crate::views::ViewId;
use std::mem::Discriminant;

/// `CoordSystemAnimation.MAX_STEPS`, which is `STANDARD_VIEW_STEPS` too.
const MAX_STEPS: u32 = 15;
/// The steps of a zoom by a command (`CmdZoomIn`).
const ZOOM_STEPS: u32 = 4;
/// `Kernel.STANDARD_PRECISION`.
const PRECISION: f64 = 1e-8;

/// A place in the view, or the way from one to another.
type Pixel = (f64, f64);

/// What an animation changes. Each kind has a timer of its own in a view
/// (`zoomer`, `axesRatioZoomer`, `mover`).
#[derive(Clone, Copy)]
enum Motion {
    /// `ZOOM`: the x scale goes from `from` to `to`, and the origin, `arm`
    /// away from the pixel `about`, to the pixel `origin`.
    Zoom {
        about: Pixel,
        arm: Pixel,
        from: f64,
        to: f64,
        origin: Pixel,
    },
    /// `AXES_X` and `AXES_Y`: the scale of one axis goes from `from` to `to`.
    Ratio {
        x_axis: bool,
        from: f64,
        to: f64,
        /// `setStandardViewAfter`.
        then_standard: bool,
    },
    /// `MOVE`: the origin, `arm` away, goes to the pixel `to`.
    Move { arm: Pixel, to: Pixel },
}

/// An animation that has started, after `ticks` of its `steps`.
#[derive(Clone, Copy)]
pub(super) struct Animation {
    view: ViewId,
    motion: Motion,
    steps: u32,
    ticks: u32,
    stores_undo: bool,
}

impl Animation {
    fn timer(&self) -> (ViewId, Discriminant<Motion>) {
        (self.view, std::mem::discriminant(&self.motion))
    }
}

impl Workbench {
    /// `init` and `startAnimation`. An animation on a timer that runs takes
    /// the place of the one there.
    fn start_animation(&mut self, motion: Motion, steps: u32, stores_undo: bool) {
        let mut started = Animation {
            view: self.view_at(),
            motion,
            steps,
            ticks: 0,
            stores_undo,
        };
        let mut animations = self.scripting.animations.iter_mut();
        match animations.find(|running| running.timer() == started.timer()) {
            Some(running) => {
                if let (
                    Motion::Ratio {
                        then_standard: true,
                        ..
                    },
                    Motion::Ratio { then_standard, .. },
                ) = (running.motion, &mut started.motion)
                {
                    // `initAxes` leaves what follows the ratio
                    *then_standard = true;
                }
                *running = started;
            }
            None => self.scripting.animations.push(started),
        }
    }

    /// `EuclidianView.zoom` about a pixel, by a command.
    pub(super) fn start_factor_zoom(&mut self, about: Pixel, factor: f64) {
        let now = self.coord_system();
        let to = now.xscale * factor;
        let arm = (now.x_zero - about.0, now.y_zero - about.1);
        let by = to / now.xscale;
        let motion = Motion::Zoom {
            about,
            arm,
            from: now.xscale,
            to,
            origin: (about.0 + arm.0 * by, about.1 + arm.1 * by),
        };
        self.start_animation(motion, ZOOM_STEPS, true);
    }

    /// `initAxes`: `SetAxesRatio(x, 1)` changes the x axis, unless x is 1.
    pub(super) fn start_axes_ratio(&mut self, ratio_x: f64, ratio_y: f64) {
        let now = self.coord_system();
        let x_axis = ratio_y == 1.0 && ratio_x != 1.0;
        let (from, to) = if x_axis {
            (now.xscale, now.yscale / ratio_x)
        } else {
            (now.yscale, now.xscale * ratio_x / ratio_y)
        };
        let motion = Motion::Ratio {
            x_axis,
            from,
            to,
            then_standard: false,
        };
        self.start_animation(motion, MAX_STEPS, true);
    }

    /// `setStandardView`: scales further apart than the thousandth part
    /// become equal first.
    pub(super) fn start_standard_view(&mut self) {
        let now = self.coord_system();
        if (now.yscale / now.xscale - 1.0).abs() > 0.001 {
            let motion = Motion::Ratio {
                x_axis: false,
                from: now.yscale,
                to: now.xscale,
                then_standard: true,
            };
            self.start_animation(motion, MAX_STEPS, false);
        } else {
            self.start_standard_zoom(false);
        }
    }

    /// `setAnimatedCoordSystem` with the standard origin and scale.
    fn start_standard_zoom(&mut self, stores_undo: bool) {
        let (width, height) = self.view_size();
        let to = (0.5 * width, 0.5 * height);
        let now = self.coord_system();
        let motion = if (now.xscale - STANDARD_SCALE).abs() < PRECISION {
            let arm = (now.x_zero - to.0, now.y_zero - to.1);
            if arm.0.abs() < PRECISION && arm.1.abs() < PRECISION {
                return;
            }
            Motion::Move { arm, to }
        } else {
            let factor = STANDARD_SCALE / now.xscale;
            let about = (
                (to.0 - now.x_zero * factor) / (1.0 - factor),
                (to.1 - now.y_zero * factor) / (1.0 - factor),
            );
            Motion::Zoom {
                about,
                arm: (now.x_zero - about.0, now.y_zero - about.1),
                from: now.xscale,
                to: STANDARD_SCALE,
                origin: to,
            }
        };
        self.start_animation(motion, MAX_STEPS, stores_undo);
    }

    /// The animations that a command of a script started end with it.
    pub(super) fn end_script_animations(&mut self) {
        if !self.scripting.typed_line {
            self.run_animations(|_| {});
        }
    }

    /// What the timers do after a typed line, which has stored its own step
    /// (the `typed-` cases of the clipboard recording). `ZoomIn(2)` makes
    /// two steps: the first undo brings the old view back and the second
    /// changes nothing. `ZoomIn()` has stored both of its steps by now: the
    /// standard view goes with the next step, and no redo brings it back.
    pub(super) fn end_typed_animations(&mut self) {
        let animations = self.scripting.animations.iter();
        let views: Vec<ViewId> = animations.map(|animation| animation.view).collect();
        if views.is_empty() {
            return;
        }
        let mut stored = self.state(self.copy(&self.log));
        for &view in &views {
            let camera = self.with_view(view, |w| w.current_view());
            stored.set_camera_of(view, camera);
        }
        self.run_animations(|w| {
            let now = w.state(w.copy(&w.log));
            w.record_view_undo(std::mem::replace(&mut stored, now));
            w.step_decor = Some(w.decors_now());
        });
        self.take_views_before().for_each(drop);
        let moved = |view: &ViewId| {
            let camera = self.with_view(*view, |w| w.current_view());
            stored.camera_of(*view) != Some(camera)
        };
        if views.iter().any(moved) {
            self.stamp_decor(&mut stored);
            self.unstored_before = Some(stored);
        }
    }

    /// Runs the animations side by side to their ends. `store` is called
    /// where the reference stores undo info.
    fn run_animations(&mut self, mut store: impl FnMut(&mut Self)) {
        loop {
            // one started by the end of another one ticks from the next round on
            let round: Vec<_> = self
                .scripting
                .animations
                .iter()
                .map(|a| a.timer())
                .collect();
            if round.is_empty() {
                return;
            }
            for timer in round {
                let mut animations = self.scripting.animations.iter();
                let Some(at) = animations.position(|running| running.timer() == timer) else {
                    continue;
                };
                let running = &mut self.scripting.animations[at];
                running.ticks += 1;
                let animation = *running;
                let ends = animation.ticks == animation.steps;
                if ends {
                    self.scripting.animations.remove(at);
                }
                self.with_view(animation.view, |w| {
                    w.tick(&animation, ends);
                    if !ends {
                        return;
                    }
                    if let Motion::Ratio {
                        then_standard: true,
                        ..
                    } = animation.motion
                    {
                        w.start_standard_zoom(animation.stores_undo);
                    }
                    if animation.stores_undo {
                        store(w);
                    }
                });
            }
        }
    }

    /// `CoordSystemAnimation.step` and what `stopAnimation` does to the view:
    /// a scale out of bounds leaves the view of the step before.
    fn tick(&mut self, animation: &Animation, ends: bool) {
        let now = self.coord_system();
        let ticks = f64::from(animation.ticks);
        let steps = f64::from(animation.steps);
        // the scale as a multiple of the one at the start
        let grown = |from: f64, to: f64| 1.0 + ticks * ((to - from) / steps) / from;
        let next = match animation.motion {
            Motion::Zoom {
                about,
                arm,
                from,
                to,
                origin,
            } => {
                let by = grown(from, to);
                let (xscale, (x_zero, y_zero)) = if ends {
                    (to, origin)
                } else {
                    let origin = (about.0 + arm.0 * by, about.1 + arm.1 * by);
                    (from * by, origin)
                };
                CoordSystem {
                    x_zero,
                    y_zero,
                    xscale,
                    yscale: xscale * (now.yscale / now.xscale),
                }
            }
            Motion::Ratio {
                x_axis, from, to, ..
            } => {
                let scale = if ends { to } else { from * grown(from, to) };
                if x_axis {
                    CoordSystem {
                        xscale: scale,
                        ..now
                    }
                } else {
                    CoordSystem {
                        yscale: scale,
                        ..now
                    }
                }
            }
            Motion::Move { arm, to } => {
                let left = if ends { 0.0 } else { 1.0 - ticks / steps };
                CoordSystem {
                    x_zero: to.0 + arm.0 * left,
                    y_zero: to.1 + arm.1 * left,
                    ..now
                }
            }
        };
        let before = self.current_view();
        if self.set_coord_system(next) {
            self.view_moved();
            if ends && animation.steps == ZOOM_STEPS && self.current_view() != before {
                self.keep_factor_zoom();
            }
        }
    }
}
