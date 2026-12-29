// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianView.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The view as scripts see and change it: the camera, the axes, the grid and
//! the selection. The window reports what it shows and takes over what a
//! script set; without a window the document keeps it all the same.

use super::{UndoState, Workbench};
use crate::app::Decor;
use crate::options::Plane;
use crate::view::{Bounds, Camera};
use crate::views::ViewId;
use geo_import::options::Section;
use geo_kernel::algo::predicate::RelationReport;
use std::collections::BTreeSet;

pub(crate) type RelationRequest = (Vec<RelationReport>, Vec<String>);

/// The size a view has before a window reports one (`EuclidianSettings`).
const DEFAULT_SIZE: (f64, f64) = (800.0, 600.0);

/// `CoordSystemAnimation.MAX_STEPS`.
const MAX_STEPS: u32 = 15;

/// What scripts change of the view, and what the window has yet to take.
#[derive(Default)]
pub(crate) struct ScriptView {
    side: ViewSide,
    selection: Option<Vec<String>>,
    selected: Vec<String>,
    input_box_focus: Option<String>,
    cancel_drag: bool,
    pub(crate) properties: Option<bool>,
    relation: Option<RelationRequest>,
}

/// What belongs to one of the graphics views.
#[derive(Default)]
pub(crate) struct ViewSide {
    size: Option<(f64, f64)>,
    decor: Option<Decor>,
    restored_decor: Option<Decor>,
    /// A script set the camera and the window has not taken it over.
    waits: bool,
    factor_zoom: bool,
    /// The view before the scripts of the open step changed it.
    before: Option<(Camera, Decor)>,
    decor_changed: bool,
    /// The view before the scripts of the open drag changed it.
    drag_before: Option<(Camera, Decor)>,
}

impl ScriptView {
    pub(crate) fn waits(&self) -> bool {
        self.side.waits
    }

    pub(crate) fn taken(&mut self) {
        self.side.waits = false;
    }

    pub(super) fn touched(&self) -> bool {
        self.side.before.is_some()
    }

    pub(crate) fn take_before(&mut self) -> Option<(Camera, Option<Decor>)> {
        self.side.take_before()
    }

    pub(crate) fn side(&self) -> &ViewSide {
        &self.side
    }

    /// Brings in what belongs to the other view.
    pub(crate) fn swap(&mut self, other: &mut ViewSide) {
        std::mem::swap(&mut self.side, other);
    }
}

impl ViewSide {
    /// Whether the window has to draw its view again.
    pub(crate) fn waits(&self) -> bool {
        self.waits || self.restored_decor.is_some()
    }

    pub(crate) fn size(&self) -> Option<(f64, f64)> {
        self.size
    }

    pub(crate) fn decor(&self) -> Option<Decor> {
        self.decor
    }

    pub(crate) fn touched(&self) -> bool {
        self.before.is_some()
    }

    /// The view before the open step, once, when its scripts changed it.
    pub(crate) fn take_before(&mut self) -> Option<(Camera, Option<Decor>)> {
        let decor_changed = std::mem::take(&mut self.decor_changed);
        let (camera, decor) = self.before.take()?;
        Some((camera, decor_changed.then_some(decor)))
    }
}

/// The origin in pixels and the scales (`xZero`, `yZero`, `xscale`, `yscale`).
#[derive(Clone, Copy)]
pub(super) struct CoordSystem {
    pub(super) x_zero: f64,
    pub(super) y_zero: f64,
    pub(super) xscale: f64,
    pub(super) yscale: f64,
}

impl Workbench {
    /// The pending camera came from the four-step factor zoom.
    pub fn take_factor_zoom(&mut self) -> bool {
        std::mem::take(&mut self.script_view.side.factor_zoom)
    }

    /// The size of the drawing in pixels, as the window reports it.
    pub fn set_view_size(&mut self, width: f64, height: f64) {
        if width >= 1.0 && height >= 1.0 && self.script_view.side.size != Some((width, height)) {
            self.script_view.side.size = Some((width, height));
            self.refresh_script_bounds();
        }
    }

    /// The axes and the grid, as the window reports them.
    pub fn set_decor(&mut self, decor: Decor) {
        if self.script_view.side.restored_decor.is_none() {
            self.script_view.side.decor = Some(decor);
        }
    }

    /// The axes and the grid the view shows.
    pub fn decor(&self) -> Decor {
        self.script_view
            .side
            .decor
            .unwrap_or_else(|| Decor::for_document(self))
    }

    /// The axes and the grid that a script, an undo or a redo set, once: the
    /// window takes them over.
    pub fn take_restored_decor(&mut self) -> Option<Decor> {
        self.script_view.side.restored_decor.take()
    }

    /// The labels that a script selected, once: the window takes them over.
    pub fn take_script_selection(&mut self) -> Option<Vec<String>> {
        self.script_view.selection.take()
    }

    /// The labels that the last `SelectObjects` selected.
    pub fn script_selection(&self) -> &[String] {
        &self.script_view.selected
    }

    /// The input box the last selection command asks the active view to focus.
    pub fn take_script_input_box_focus(&mut self) -> Option<String> {
        self.script_view.input_box_focus.take()
    }

    pub(crate) fn take_script_drag_cancellation(&mut self) -> bool {
        std::mem::take(&mut self.script_view.cancel_drag)
    }

    pub(crate) fn take_script_properties_request(&mut self) -> Option<bool> {
        self.script_view.properties.take()
    }

    pub(crate) fn open_script_relation(&mut self, args: &[&str]) -> Result<(), String> {
        self.script_view.relation = Some(self.construction.evaluate_relation(args)?);
        Ok(())
    }

    pub(crate) fn take_script_relation(&mut self) -> Option<RelationRequest> {
        self.script_view.relation.take()
    }

    /// Whether the window has to draw again to show what a script set.
    pub fn view_change_waits(&self) -> bool {
        let view = &self.script_view;
        view.side.waits()
            || view.selection.is_some()
            || view.input_box_focus.is_some()
            || view.properties.is_some()
            || view.relation.is_some()
            || self.other_view_waits()
    }

    /// The camera of the view: the window's, or what a script, an undo or
    /// the file set.
    pub fn current_view(&self) -> Camera {
        self.restored_view
            .or(self.camera)
            .or_else(|| {
                let file = self.file_view?;
                Camera::from_file(file, self.scale_limits)
            })
            .unwrap_or(Camera::STANDARD)
    }

    /// The size of the view in pixels (`getWidth`, `getHeight`).
    pub fn view_size(&self) -> (f64, f64) {
        self.script_view.side.size.unwrap_or_else(|| {
            if let Some(view) = self.file_view {
                return (f64::from(view.size[0]), f64::from(view.size[1]));
            }
            let size = |key| {
                self.options()
                    .get(Section::View, "size", None, key)?
                    .parse()
                    .ok()
            };
            size("width").zip(size("height")).unwrap_or(DEFAULT_SIZE)
        })
    }

    pub(crate) fn restore_decor(&mut self, decor: Option<Decor>) {
        // Every undo state carries the decor; only a change waits for the
        // window to take it.
        if let Some(decor) = decor.filter(|&d| d != self.decor()) {
            self.script_view.side.decor = Some(decor);
            self.script_view.side.restored_decor = Some(decor);
        }
    }

    /// A script is about to change the view: the open drag, or the step of
    /// the script, brings it back.
    fn begin_view_change(&mut self) {
        if self.gesture.is_some() {
            self.note_change();
            let now = (self.current_view(), self.decor());
            self.script_view.side.drag_before.get_or_insert(now);
        }
        if self.script_view.side.before.is_none() {
            self.script_view.side.before = Some((self.current_view(), self.decor()));
        }
    }

    /// A drag begins or ends: what its scripts did to the view stays.
    pub(crate) fn forget_view_before_drag(&mut self) {
        self.script_view.side.drag_before = None;
    }

    /// The drag is taken back, and what its scripts did to the view with it.
    pub(crate) fn restore_view_before_drag(&mut self) {
        if let Some((camera, decor)) = self.script_view.side.drag_before.take() {
            self.camera = Some(camera);
            self.restored_view = Some(camera);
            self.script_view.side.waits = true;
            let (width, height) = self.view_size();
            self.set_locus_view(camera.transform(width, height));
            self.restore_decor(Some(decor));
        }
    }

    /// Writes the views before the change into the step that undoes it.
    pub(super) fn keep_view_before(&mut self, state: &mut UndoState) {
        for (view, (camera, decor)) in self.take_views_before() {
            state.keep_view(view, camera, decor);
        }
    }

    /// The same for a step that has been recorded.
    pub(super) fn keep_view_in_last_step(&mut self) {
        for (view, (camera, decor)) in self.take_views_before() {
            let unstored = self.unstored_before.as_mut();
            if let Some(state) = unstored.or_else(|| self.undo.last_mut()) {
                state.keep_view(view, camera, decor);
            }
        }
    }

    fn set_script_camera(&mut self, camera: Camera) {
        if camera != self.current_view() {
            self.script_view.side.factor_zoom = false;
            self.begin_view_change();
            self.camera = Some(camera);
            self.restored_view = Some(camera);
            self.script_view.side.waits = true;
            let (width, height) = self.view_size();
            self.set_locus_view(camera.transform(width, height));
        }
    }

    /// Shows or hides the axes and the grid (`setShowAxes`, `showGrid`).
    pub(crate) fn set_script_decor(&mut self, decor: Decor) {
        let now = self.decor();
        if (now.axes, now.grid) != (decor.axes, decor.grid) {
            self.begin_view_change();
            self.script_view.side.decor_changed = true;
            self.restore_decor(Some(decor));
            if now.axes != decor.axes {
                self.set_axes_options(decor.axes);
            }
            self.view_moved();
        }
    }

    /// Sets both axes, including when exactly one axis was already visible.
    pub(crate) fn set_script_axes(&mut self, axes: bool) {
        let decor = self.decor();
        if decor.axes != axes {
            self.set_script_decor(Decor { axes, ..decor });
        } else if Plane::of(self.options()).shown_axes() != [axes; 2] {
            self.begin_view_change();
            self.set_axes_options(axes);
            self.script_view.side.decor_changed = true;
            self.view_moved();
        }
    }

    /// `SelectionManager.setSelectedGeos` with the objects of these labels.
    pub(super) fn set_script_selection(&mut self, labels: Vec<String>) {
        self.script_view.selected.clone_from(&labels);
        self.script_view.selection = Some(labels);
        self.script_view.input_box_focus = None;
    }

    pub(super) fn focus_script_input_box(&mut self, label: Option<String>) {
        self.script_view.input_box_focus = label;
    }

    pub(super) fn cancel_script_drag(&mut self) {
        self.script_view.cancel_drag = true;
    }

    pub(super) fn coord_system(&self) -> CoordSystem {
        let camera = self.current_view();
        let (width, height) = self.view_size();
        CoordSystem {
            x_zero: 0.5 * width - camera.cx * camera.xscale,
            y_zero: 0.5 * height + camera.cy * camera.yscale,
            xscale: camera.xscale,
            yscale: camera.yscale,
        }
    }

    /// `EuclidianView.setCoordSystem`: a scale out of bounds is refused.
    /// `updateBounds` then keeps a locked ratio, and a view whose bounds
    /// follow numbers goes back to them.
    pub(super) fn set_coord_system(&mut self, view: CoordSystem) -> bool {
        let limits = self.scale_limits;
        let allowed = |scale: f64| scale >= limits.min && scale <= limits.max;
        if !allowed(view.xscale) || !allowed(view.yscale) {
            return false;
        }
        let (width, height) = self.view_size();
        let mut camera = Camera {
            cx: (0.5 * width - view.x_zero) / view.xscale,
            cy: (view.y_zero - 0.5 * height) / view.yscale,
            xscale: view.xscale,
            yscale: view.yscale,
        };
        if !camera.cx.is_finite() || !camera.cy.is_finite() {
            return false;
        }
        if let Some(ratio) = Plane::of(self.options()).ratio {
            camera.lock_ratio(ratio, limits);
        }
        self.set_script_camera(self.followed_view().unwrap_or(camera));
        true
    }

    /// `EuclidianView.zoom` about a pixel.
    fn zoom_pixel(&mut self, px: f64, py: f64, factor: f64) {
        if self.view_bounds().is_some() {
            return;
        }
        let before = self.current_view();
        self.start_factor_zoom((px, py), factor);
        self.end_script_animations();
        self.keep_zoom_checkpoint(before);
    }

    /// The window draws the steps of the zoom that ends here.
    pub(super) fn keep_factor_zoom(&mut self) {
        self.script_view.side.factor_zoom = true;
    }

    /// `ZoomIn` and `ZoomOut` about the middle of the view.
    pub(super) fn zoom_middle(&mut self, factor: f64) {
        let (width, height) = self.view_size();
        self.zoom_pixel(0.5 * width, 0.5 * height, factor);
    }

    /// `ZoomIn` and `ZoomOut` about a point.
    pub(super) fn zoom_about(&mut self, factor: f64, (x, y): (f64, f64)) {
        let view = self.coord_system();
        self.zoom_pixel(
            view.x_zero + x * view.xscale,
            view.y_zero - y * view.yscale,
            factor,
        );
    }

    /// `setXminObject` and the other bounds: an empty interval is ignored.
    pub(super) fn show_script_bounds(&mut self, sources: [&str; 4], bounds: Bounds) {
        let dynamic = sources
            .iter()
            .any(|source| !self.construction.constant_numeric_argument(source));
        if self.options().view_bounds(Section::View) != dynamic.then_some(sources) {
            self.begin_view_change();
            let mut options = self.options().clone();
            for (key, source) in ["xMin", "yMin", "xMax", "yMax"].into_iter().zip(sources) {
                options.set(
                    Section::View,
                    "coordSystem",
                    None,
                    key,
                    dynamic.then(|| source.to_owned()),
                );
            }
            self.take_options_at(options);
            self.version += 1;
        }
        if let Some(camera) = self.bounds_camera(bounds) {
            self.set_script_camera(camera);
            self.view_moved();
        }
    }

    fn bounds_camera(&self, bounds: Bounds) -> Option<Camera> {
        if bounds.xmin < bounds.xmax && bounds.ymin < bounds.ymax {
            let (width, height) = self.view_size();
            let xscale = width / (bounds.xmax - bounds.xmin);
            let yscale = height / (bounds.ymax - bounds.ymin);
            let limits = self.scale_limits;
            if [xscale, yscale]
                .into_iter()
                .all(|scale| (limits.min..=limits.max).contains(&scale))
            {
                return Some(Camera {
                    cx: 0.5 * (bounds.xmin + bounds.xmax),
                    cy: 0.5 * (bounds.ymin + bounds.ymax),
                    xscale,
                    yscale,
                });
            }
        }
        None
    }

    /// What the bounds that follow numbers are now, if there are such.
    fn followed_bounds(&self) -> Option<Bounds> {
        let bounds = self.view_bounds()?;
        let [xmin, ymin, xmax, ymax] = bounds.map(|source| self.construction.numeric_value(source));
        Some(Bounds {
            xmin: xmin?,
            ymin: ymin?,
            xmax: xmax?,
            ymax: ymax?,
        })
    }

    /// The view that these bounds give. There is none while one of them is
    /// undefined or an interval is empty: the view moves freely then.
    pub(crate) fn followed_view(&self) -> Option<Camera> {
        self.bounds_camera(self.followed_bounds()?)
    }

    pub(crate) fn refresh_script_bounds(&mut self) {
        for (section, view) in [
            (Section::View, ViewId::First),
            (Section::SecondView, ViewId::Second),
        ] {
            if self.options.view_bounds(section).is_none() {
                continue;
            }
            self.with_view(view, |w| {
                let Some((sources, now)) = w.view_bounds().zip(w.followed_bounds()) else {
                    return;
                };
                let Some(camera) = w.bounds_camera(now) else {
                    return;
                };
                let old = w.current_view();
                if camera == old {
                    return;
                }
                let (width, height) = w.view_size();
                let old = old.transform(width, height).view();
                let changed = sources
                    .into_iter()
                    .zip([now.xmin, now.ymin, now.xmax, now.ymax])
                    .zip([old.xmin, old.ymin, old.xmax, old.ymax])
                    .filter(|((_, now), old)| (now - old).abs() > 1e-8)
                    .map(|((source, _), _)| source);
                let moves = changed.collect::<BTreeSet<_>>().len();
                w.camera = Some(camera);
                w.restored_view = Some(camera);
                w.script_view.side.waits = true;
                w.set_locus_view(camera.transform(width, height));
                // each number that the bounds follow moves the view
                for _ in 0..moves {
                    w.view_moved();
                }
            });
        }
    }

    /// A file was read: then the numbers that the bounds follow move the view.
    pub(crate) fn restart_locus_copies(&mut self) {
        self.construction.restart_locus_copies();
        for section in [Section::View, Section::SecondView] {
            let sources = self.options.view_bounds(section).into_iter().flatten();
            let numbers = sources.filter(|s| !self.construction.constant_numeric_argument(s));
            for _ in 0..numbers.collect::<BTreeSet<_>>().len() {
                self.view_moved();
            }
        }
    }

    /// `setStandardView(true)`, which stores undo info before the view moves.
    pub(super) fn show_standard_view(&mut self) {
        if self.view_bounds().is_some() {
            return;
        }
        self.keep_standard_view_checkpoint();
        let before = self.current_view();
        self.start_standard_view();
        self.end_script_animations();
        self.keep_zoom_checkpoint(before);
    }

    /// `translateCoordSystemInPixels`.
    pub(super) fn pan_view(&mut self, dx: i32, dy: i32) {
        let mut view = self.coord_system();
        view.x_zero += f64::from(dx);
        view.y_zero += f64::from(dy);
        self.set_coord_system(view);
        self.view_moved();
    }

    /// The user or a command moved the view. The reference then recalculates
    /// every locus (`AlgoLocusND.euclidianViewUpdate`), which only those through
    /// tangents show.
    pub fn view_moved(&mut self) {
        if self.construction.recalculate_all_loci() {
            self.rows_at = None;
        }
    }

    /// The view moved in the steps of an animation (`CoordSystemAnimation`).
    pub fn view_animated(&mut self) {
        for _ in 0..MAX_STEPS {
            self.view_moved();
        }
    }

    /// The moves of `setStandardView` from the view `from`: one animation
    /// makes the scales equal, the next one zooms or moves to the standard.
    pub fn moves_to_standard_view(&mut self, from: Camera) {
        if (from.yscale / from.xscale - 1.0).abs() > 0.001 {
            self.view_animated();
        }
        let to = Camera::STANDARD;
        let away = [from.cx - to.cx, from.cy - to.cy, from.xscale - to.xscale];
        if away.iter().any(|by| by.abs() > 1e-8) {
            self.view_animated();
        }
    }

    /// `EuclidianView.centerView`; for bounds as in [`Self::set_coord_system`].
    pub(super) fn center_view(&mut self, (cx, cy): (f64, f64)) {
        if cx.is_finite() && cy.is_finite() {
            if self.followed_view().is_none() {
                self.set_script_camera(Camera {
                    cx,
                    cy,
                    ..self.current_view()
                });
            }
            self.view_moved();
        }
    }

    /// `EuclidianView.zoomAxesRatio`: a locked ratio, as with a polar grid,
    /// starts no animation.
    pub(super) fn zoom_axes_ratio(&mut self, ratio_x: f64, ratio_y: f64) {
        if self.view_bounds().is_some() || Plane::of(self.options()).ratio.is_some() {
            return;
        }
        self.start_axes_ratio(ratio_x, ratio_y);
        self.end_script_animations();
    }
}
