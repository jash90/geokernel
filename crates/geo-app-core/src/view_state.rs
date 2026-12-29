//! What the window keeps of each graphics view. The fields of `App` are
//! those of the view the document is at; those of the other view wait here.

use geo_kernel::kernel::Id;
use std::cell::RefCell;

use crate::app::{App, Decor, ViewRequest};
use crate::gesture::Gesture;
use crate::views::ViewId;

/// The parts of `App` that belong to one graphics view.
struct ViewState {
    camera: Option<crate::view::Camera>,
    script_zoom: Option<(crate::view::Camera, crate::view::Camera, f64)>,
    locus_sample_time: Option<f64>,
    view_request: Option<ViewRequest>,
    drag: Option<crate::interact::Drag>,
    gesture: Gesture,
    /// `None` until the view is first drawn.
    decor: Option<Decor>,
    hovered: Option<Id>,
    style_bar: bool,
    overlays: crate::layout::Overlays,
    button_overlays: crate::layout::Overlays,
    seen_rebuilds: u64,
    view: Option<(crate::geom::Rect, crate::interact::ViewTransform)>,
    press_view: Option<(crate::geom::Rect, crate::interact::ViewTransform)>,
    press_slider: Option<crate::interact::Drag>,
    press_vector: Option<crate::interact::Drag>,
    tool_press: Option<crate::toolpress::ToolPress>,
    erasing: bool,
    view_gesture: crate::camera::ViewGesture,
    pinching: bool,
    pointer_on_canvas: bool,
    fingers: std::collections::BTreeMap<crate::gesture::PointerId, (f64, f64)>,
    pinch: Option<crate::camera::Pinch>,
    touch_target: Option<crate::camera::TouchTarget>,
    axis: Option<crate::camera::AxisDrag>,
    rectangle: Option<crate::rectangle::Rectangle>,
    pen_samples: Vec<(f64, f64)>,
    pen_started: f64,
    key_zoom: Option<f64>,
    key_view: Option<crate::shortcuts::KeyView>,
    label_rects: RefCell<Vec<(Id, crate::geom::Rect)>>,
    text_rects: RefCell<Vec<(Id, crate::geom::Rect)>>,
    input_box_rects: Vec<(Id, crate::geom::Rect)>,
}

/// The view `App` is at, and the state of the other one.
pub struct ViewStates {
    at: ViewId,
    parked: Option<Box<ViewState>>,
}

impl ViewStates {
    pub(crate) fn at(view: ViewId) -> ViewStates {
        ViewStates {
            at: view,
            parked: None,
        }
    }
}

impl ViewState {
    /// The state of `view` for a new document: its style bar opens as the
    /// file's panel says (`DockPanelData.showStyleBar`).
    fn new(app: &App, view: ViewId) -> ViewState {
        let mut gesture = Gesture::new(&app.metrics);
        gesture.set_pan_lock(app.rules.pan_axis_lock);
        ViewState {
            camera: None,
            script_zoom: None,
            locus_sample_time: None,
            view_request: Some(ViewRequest::Initial),
            drag: None,
            gesture,
            decor: None,
            hovered: None,
            style_bar: file_style_bar(app, view),
            overlays: Default::default(),
            button_overlays: Default::default(),
            seen_rebuilds: app.wb.rebuilds(),
            view: None,
            press_view: None,
            press_slider: None,
            press_vector: None,
            tool_press: None,
            erasing: false,
            view_gesture: Default::default(),
            pinching: false,
            pointer_on_canvas: false,
            fingers: Default::default(),
            pinch: None,
            touch_target: None,
            axis: None,
            rectangle: None,
            pen_samples: Vec::new(),
            pen_started: 0.0,
            key_zoom: None,
            key_view: None,
            label_rects: Default::default(),
            text_rects: Default::default(),
            input_box_rects: Vec::new(),
        }
    }

    fn swap(&mut self, app: &mut App) {
        use std::mem::swap;
        let decor = self.decor.replace(app.decor);
        app.decor = decor.unwrap_or_else(|| Decor::for_document(&app.wb));
        swap(&mut self.camera, &mut app.camera);
        swap(&mut self.script_zoom, &mut app.script_zoom);
        swap(&mut self.locus_sample_time, &mut app.locus_sample_time);
        swap(&mut self.view_request, &mut app.view_request);
        swap(&mut self.drag, &mut app.drag);
        swap(&mut self.gesture, &mut app.gesture);
        swap(&mut self.hovered, &mut app.hovered);
        swap(&mut self.style_bar, &mut app.style_bar);
        swap(&mut self.overlays, &mut app.overlays);
        swap(&mut self.button_overlays, &mut app.button_overlays);
        swap(&mut self.seen_rebuilds, &mut app.seen_rebuilds);
        swap(&mut self.view, &mut app.view);
        swap(&mut self.press_view, &mut app.press_view);
        swap(&mut self.press_slider, &mut app.press_slider);
        swap(&mut self.press_vector, &mut app.press_vector);
        swap(&mut self.tool_press, &mut app.tool_press);
        swap(&mut self.erasing, &mut app.erasing);
        swap(&mut self.view_gesture, &mut app.view_gesture);
        swap(&mut self.pinching, &mut app.pinching);
        swap(&mut self.pointer_on_canvas, &mut app.pointer_on_canvas);
        swap(&mut self.fingers, &mut app.fingers);
        swap(&mut self.pinch, &mut app.pinch);
        swap(&mut self.touch_target, &mut app.touch_target);
        swap(&mut self.axis, &mut app.axis);
        swap(&mut self.rectangle, &mut app.rectangle);
        swap(&mut self.pen_samples, &mut app.pen_samples);
        swap(&mut self.pen_started, &mut app.pen_started);
        swap(&mut self.key_zoom, &mut app.key_zoom);
        swap(&mut self.key_view, &mut app.key_view);
        swap(&mut self.label_rects, &mut app.label_rects);
        swap(&mut self.text_rects, &mut app.text_rects);
        swap(&mut self.input_box_rects, &mut app.input_box_rects);
    }
}

impl App {
    /// The graphics view the fields of the window are of.
    pub fn view_at(&self) -> ViewId {
        self.views.at
    }

    /// Brings in the state of `view`, of the document and of the window.
    /// Returns the view they were of.
    pub fn turn_to(&mut self, view: ViewId) -> ViewId {
        let before = self.views.at;
        self.wb.turn_to(view);
        if before != view {
            let mut state = self
                .views
                .parked
                .take()
                .unwrap_or_else(|| Box::new(ViewState::new(self, view)));
            state.swap(self);
            self.views.at = view;
            self.views.parked = Some(state);
        }
        before
    }

    /// Goes to the view that is active in the document: a command, an undo
    /// or a change of the panels may have chosen another one.
    pub fn follow_active_view(&mut self) {
        self.turn_to(self.wb.active_view());
    }

    /// Makes `view` the active one, unless it is not shown or the active
    /// one holds the pointer.
    pub fn activate_view(&mut self, view: ViewId) -> bool {
        self.follow_active_view();
        if view == self.views.at {
            return true;
        }
        if self.drag.is_some()
            || self.tool_press.is_some()
            || self.gesture.pressed()
            || self.gesture.pinching()
        {
            return false;
        }
        let active = self.wb.set_active_view(view);
        self.follow_active_view();
        active
    }

    /// Forgets both views: another document was opened. The style bar of
    /// a view opens as the file's panel says.
    pub fn reset_views(&mut self) {
        self.views = ViewStates::at(self.wb.view_at());
        self.script_zoom = None;
        self.style_bar = file_style_bar(self, self.wb.view_at());
    }
}

/// Whether the file's panel of `view` shows its style bar.
fn file_style_bar(app: &App, view: ViewId) -> bool {
    app.wb
        .layout()
        .and_then(|layout| layout.panel(view.panel()))
        .is_some_and(|panel| panel.style_bar)
}

impl App {
    /// The axes and the grid of the first graphics view, which the tooltip
    /// of a point reads (`getSettings().getEuclidian(1).axisShown()`).
    pub fn first_view_decor(&self) -> Decor {
        if self.views.at == ViewId::First {
            return self.decor;
        }
        self.views
            .parked
            .as_ref()
            .and_then(|parked| parked.decor)
            .unwrap_or_else(|| Decor::for_document(&self.wb))
    }
}
