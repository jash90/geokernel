//! The graphics view: camera, pointer interaction, tools, the buttons over it.

use crate::app::{App, ViewRequest};
use crate::draw::{self, Scene};
use crate::floating;
use crate::geom::{ToCore, ToEgui};
use crate::gesture::{Button, Event as GestureEvent, Gesture, Grab, Intents, TouchPhase, MOUSE};
use crate::grid;
use crate::hit;
use crate::icons::Icon;
use crate::interact::{self, Drag, Hold, Step, ViewTransform};
use crate::theme;
use crate::tools::{Pick, Tool};
use crate::view::{self, Camera};
use eframe::egui::{self, pos2, vec2, Rect, Sense, Stroke, Ui};
use geo_app_core::app::InputBoxEdit;
use geo_app_core::camera;
use geo_app_core::options::Opt;
use geo_app_core::rectangle::Rectangle;
use geo_app_core::text::{self, Label};
use geo_app_core::views::{view_window, ViewId};
use geo_kernel::kernel::{Id, Kind, Value};

/// The zoom of the buttons over the drawing (`EuclidianView
/// .MODE_ZOOM_FACTOR`, 1.5, about the centre).
const ZOOM_BUTTON: f64 = 1.5;
const ZOOM_TOOL: f64 = 1.5;
const LOCUS_SCALE_RATIO: f64 = 1.5;
const LOCUS_SAMPLE_INTERVAL: f64 = 0.08;
/// How many places where a press or a finger went down in one frame are
/// checked against what lies over the drawing; any further one is not the
/// drawing's.
const STARTS: usize = 8;

#[cfg(test)]
thread_local! {
    pub(crate) static BOUNDS_PASSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn show(app: &mut App, ui: &mut Ui) {
    show_with(app, ui, |_, _| {});
}

/// A frame that draws no graphics view.
pub(crate) fn show_none(app: &mut App, ui: &mut Ui) {
    app.wb.defer_scripts();
    let _ = app.take_script_view();
    animate_sliders(app, ui);
    app.wb.run_deferred_scripts();
    app.animation_frame_start = None;
    app.view = None;
    forget_stale_ids(app);
}

/// Draws the active view, then `others` in the same frame.
pub(crate) fn show_with(app: &mut App, ui: &mut Ui, others: impl FnOnce(&mut App, &mut Ui)) {
    app.wb.defer_scripts();
    show_frame(app, ui);
    others(app, ui);
    app.wb.run_deferred_scripts();
    // The work of an animation frame, its step, the drawing of the view and
    // its update scripts: the pacing of the next frame reads it
    // (`animate_sliders`).
    if let Some(start) = app.animation_frame_start.take() {
        app.animation_work = Some(start.elapsed());
    }
    forget_stale_ids(app);
}

/// Draws the view the document is at.
pub(crate) fn show_frame(app: &mut App, ui: &mut Ui) {
    let active = app.wb.active_view() == app.view_at();
    let size = ui.available_size();
    let (response, painter) = ui.allocate_painter(size, Sense::click_and_drag());
    let rect = response.rect;
    // Keep the return target registered while the inspector is open.
    if active
        && (app.properties.is_some() || ui.memory(|m| m.has_focus(crate::properties::canvas_id())))
    {
        let focus = ui.interact(
            rect,
            crate::properties::canvas_id(),
            Sense::focusable_noninteractive(),
        );
        focus.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::GenericContainer, true, "Widok graficzny")
        });
    }
    let (w, h) = (rect.width() as f64, rect.height() as f64);
    // A press, or a finger going down, belongs to the area when it lands
    // on it, no area (a menu, a dialog) lies over it there and no widget
    // over the drawing (a button, the notice, the tool hint) is there:
    // decided for each one where it happened (egui's own hit test is
    // private and made for one position a frame). The widgets are those
    // painted in the last frame, which is what the user saw. egui's lock is
    // held while the events are read, so the places are read first (into a
    // fixed array, nothing when no press came) and asked about outside it.
    // The first finger's touch and the press egui-winit makes of it share
    // one place.
    let mut starts: [Option<egui::Pos2>; STARTS] = [None; STARTS];
    ui.input(|i| {
        let found = i.events.iter().filter_map(|e| match *e {
            egui::Event::PointerButton {
                pos, pressed: true, ..
            }
            | egui::Event::Touch {
                pos,
                phase: egui::TouchPhase::Start,
                ..
            } => Some(pos),
            _ => None,
        });
        let mut n = 0;
        for pos in found {
            if n == STARTS {
                break;
            }
            if !starts[..n].contains(&Some(pos)) {
                starts[n] = Some(pos);
                n += 1;
            }
        }
    });
    let owned = starts.map(|p| {
        p.is_some_and(|p| {
            active
                && !app.modal()
                && rect.contains(p)
                && ui.ctx().layer_id_at(p) == Some(response.layer_id)
                && !app.overlays.contains(p.core())
                && !app.button_overlays.contains(p.core())
        })
    });
    // A place beyond the array (more than `STARTS` in one frame, never seen
    // in practice) is not found and so is not the drawing's: the safe side,
    // as nothing was checked there.
    let owns = |pos: egui::Pos2| {
        starts
            .iter()
            .position(|s| *s == Some(pos))
            .is_some_and(|i| owned[i])
    };
    let mut gesture = app.gesture;
    let fed = ui.input(|i| {
        gesture.begin_frame(i.time);
        feed(&mut gesture, &i.events, owns)
    });
    if w < 1.0 || h < 1.0 {
        // Nothing can be pressed on an area this small; a press held when
        // it shrank ends as a cancel.
        let intents = gesture.cancel();
        app.gesture = gesture;
        app.overlays.clear();
        end_drag(app, &intents, false);
        if app.press_slider.take().is_some() {
            app.wb.end_gesture();
        }
        if fed.released {
            app.press_view = None;
        }
        return;
    }
    // Opening or closing the keyboard, or resizing the window, keeps the
    // world point at the centre of the drawing there (`keepCenter`; spec
    // D11): the camera names the centre's world point itself, so there is
    // nothing to move. A view request is made for the new size, so it
    // comes after.
    let frame_list_limit = view::MAX_DESKTOP_FRAME_LIST_ITEMS;
    let mut list_items_left = frame_list_limit;
    let request = app.view_request.take();
    if app.camera.is_none() || request.is_some() {
        // A fit asked for (`setViewShowAllObjects`) measures the drawn
        // shapes through the view it leaves; the first frame of a document
        // has none and fits the content bounds.
        let was = app.camera;
        let t = was.map(|c| c.transform(w, h));
        app.camera = Some(match request {
            Some(ViewRequest::Standard) => Camera::STANDARD,
            Some(ViewRequest::Show(camera)) => camera,
            Some(ViewRequest::Fit) => {
                let c = app.wb.construction();
                t.as_ref()
                    .and_then(|t| {
                        Camera::fit_drawn_of(c, t, (w, h), app.rules.scale_limits, |id| {
                            app.wb.in_current_view(id)
                        })
                    })
                    .unwrap_or_else(|| {
                        let bounds = camera_bounds(
                            app,
                            |id| app.wb.in_current_view(id),
                            &mut list_items_left,
                        );
                        Camera::fit(bounds, w, h, app.rules.scale_limits)
                    })
            }
            Some(ViewRequest::Initial) | None => {
                initial_camera(app, &painter, rect, &mut list_items_left)
            }
        });
        if list_items_left < frame_list_limit {
            // A follow-up frame can spend the full allowance on drawing.
            ui.ctx().request_repaint();
        }
        // A fit or the standard view is one undo step
        // (`setViewShowAllObjects(storeUndo)` / `setStandardView(true)`),
        // never the view a document opens with.
        if let (Some(before), Some(now)) = (was, app.camera) {
            if matches!(
                request,
                Some(ViewRequest::Fit | ViewRequest::Standard | ViewRequest::Show(_))
            ) {
                app.wb.set_camera(now);
                app.wb.record_view_step(before);
            }
        }
    }
    // Ids are only valid until the construction is rebuilt (undo, redo,
    // delete, open): a drag or a half-finished tool must not outlive that.
    if app.seen_rebuilds != app.wb.rebuilds() {
        app.seen_rebuilds = app.wb.rebuilds();
        if app.drag.take().is_some() {
            // a deletion by a script leaves the step of the drag open
            app.wb.end_gesture();
        }
        app.press_slider = None;
        app.tool_press = None;
        app.touch_target = None;
        app.pinch = None;
        app.label_rects.borrow_mut().clear();
        app.text_rects.borrow_mut().clear();
        gesture.forget_target();
        // A tool's picks are labels: they outlive the rebuild unless one
        // of them went (a change from outside takes an unfinished tool use
        // back, a failed one puts it back as it was).
        let c = app.wb.construction();
        if app.tool.picks().iter().any(|p| c.id(p.label()).is_none()) {
            app.reset_tool();
        }
    }
    let mut cam = app.camera.unwrap_or(Camera::STANDARD);
    // A camera that a script set or an undo or redo step restored becomes
    // the view this frame starts from.
    if let Some(restored) = app.take_script_view() {
        cam = restored;
        app.camera = Some(cam);
        app.view_gesture = Default::default();
        app.pinching = false;
    }
    let to_local = |pos: egui::Pos2| {
        let d = pos - rect.min;
        (d.x as f64, d.y as f64)
    };

    // The camera as it was before this frame changed it: where a view
    // gesture (a wheel run, a pinch) begins.
    let cam0 = cam;

    // The wheel of this frame, from its raw events: the zoom is
    // proportional to the scroll amount (the owner's rule, spec D2), so
    // egui's smoothed delta is no measure of it; the reference app zooms
    // one fixed x1.1 per event whatever its delta. The wheel belongs to a
    // text field that has the keyboard (`isTextfieldHasFocus`). It zooms about the
    // pointer while that is over the drawing; horizontal scrolling zooms
    // nothing; Alt strengthens the zoom (`wrapMouseWheelMoved`).
    let typing = ui.ctx().egui_wants_keyboard_input();
    let (notches, events, alt) = if response.hovered() && !typing {
        ui.input(|i| {
            let (mut n, mut e, mut alt) = (0.0, 0.0, false);
            for ev in &i.events {
                if let egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } = *ev
                {
                    let d = camera::wheel_notches(
                        unit == egui::MouseWheelUnit::Line,
                        delta.y as f64,
                        delta.x as f64,
                    );
                    n += d;
                    // The signed count of the events that zoom: only their
                    // sign decides in or out for the reference app.
                    e += d.signum();
                    alt |= modifiers.alt;
                }
            }
            (n, e, alt)
        })
    } else {
        (0.0, 0.0, false)
    };
    let wheel = if notches != 0.0 || events != 0.0 {
        camera::wheel_zoom_factor(app.rules.wheel_zoom_fixed_per_event, notches, events, alt)
    } else {
        1.0
    };
    // A trackpad's pinch, as the platform reports it (egui's zoom events,
    // unsmoothed): like the wheel, it zooms about the pointer only when
    // no text field has focus. Two touch pointers pinch under the fingers.
    let native = if response.hovered() && !typing {
        ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match *e {
                    egui::Event::Zoom(f) => Some(f as f64),
                    _ => None,
                })
                .product::<f64>()
        })
    } else {
        1.0
    };
    let wheel = wheel * native;
    let mut zoomed = wheel != 1.0;

    // The zoom the keyboard asked for (Ctrl + plus / minus, spec D14):
    // about the last pointer position, by the wheel factor.
    if let Some(f) = app.key_zoom.take() {
        zoomed = true;
        let at = ui
            .input(|i| i.pointer.latest_pos())
            .unwrap_or(rect.center());
        if rect.contains(at) {
            let (sx, sy) = to_local(at);
            cam.zoom_at(f, sx, sy, w, h, app.rules.scale_limits);
        } else {
            cam.zoom_at(f, 0.5 * w, 0.5 * h, w, h, app.rules.scale_limits);
        }
    }

    // Two fingers pinch (`twoTouchStart` .. `twoTouchEnd`): each move of a
    // finger, as its event came and wherever the other one stands, is one
    // step of the pinch's own rule — the owner's tracks the fingers
    // exactly (spec H4), the reference's lags behind its dead bands
    // (`camera::Pinch`). The places of the pointers a pinch may measure
    // are kept every frame, whole pixels as the reference counts them, so
    // the pinch begins wherever its fingers stand. A trackpad's pinch
    // (the platform's zoom events) is a zoom like the wheel's, about the
    // pointer; the frame's wheel or keyboard zoom stands down while two
    // fingers pinch.
    let pinching = gesture.pinching();
    {
        let ids = pinching.then(|| gesture.pinch_ids()).flatten();
        let bands = app.rules.pinch_bands;
        let limits = app.rules.scale_limits;
        let mut fingers = std::mem::take(&mut app.fingers);
        let mut pinch = app.pinch;
        let mut target = app.touch_target;
        let mut latest = None;
        ui.input(|i| {
            for ev in &i.events {
                let (id, at, down) = match *ev {
                    egui::Event::Touch {
                        id,
                        pos,
                        phase: egui::TouchPhase::Cancel | egui::TouchPhase::End,
                        ..
                    } => (id.0, to_local(pos), false),
                    egui::Event::Touch { id, pos, .. } => (id.0, to_local(pos), true),
                    egui::Event::PointerMoved(pos) => (MOUSE, to_local(pos), true),
                    _ => continue,
                };
                if !down {
                    fingers.remove(&id);
                    continue;
                }
                fingers.insert(id, (at.0.round(), at.1.round()));
                let Some((first, second)) = ids else {
                    continue;
                };
                if id != first && id != second {
                    continue;
                }
                let (Some(&a), Some(&b)) = (fingers.get(&first), fingers.get(&second)) else {
                    continue;
                };
                if target.is_some() {
                    latest = Some([a, b]);
                } else if let Some(p) = pinch.as_mut() {
                    camera::pinch_move(&mut cam, p, a, b, w, h, limits);
                } else {
                    if gesture.touch_press() && app.tool.tool() == Tool::Move {
                        target = camera::TouchTarget::start(app, cam, &cam.transform(w, h), [a, b]);
                    }
                    if target.is_none() {
                        pinch = Some(camera::Pinch::start(a, b, bands));
                    }
                }
            }
        });
        if let (Some(target), Some(pair)) = (target, latest) {
            if target.moves_geometry() && !app.wb.gesture_open() {
                app.wb.begin_gesture();
            }
            target.update(app, &mut cam, (w, h), pair);
        }
        if !pinching
            && app
                .touch_target
                .is_some_and(camera::TouchTarget::moves_geometry)
        {
            app.wb.end_gesture();
        }
        app.fingers = fingers;
        app.touch_target = pinching.then_some(target).flatten();
        app.pinch = pinching.then_some(pinch).flatten();
    }
    // The arrow and page keys move the view, with Shift they stretch it.
    if let Some(key) = app.key_view.take() {
        zoomed = true;
        key.apply(&mut cam, (w, h), app.rules.scale_limits);
    }
    if !pinching && zoomed {
        let center = response.hover_pos().unwrap_or(rect.center());
        let (sx, sy) = to_local(center);
        cam.zoom_at(wheel, sx, sy, w, h, app.rules.scale_limits);
    }
    if pinching {
        zoomed = false;
    }

    // a zoom tool left by any way stores its clicks
    app.settle_zoom_clicks();
    app.settle_show_hide();
    let tool = app.tool.tool();
    let move_tool = tool == Tool::Move;
    let mut input_box_click = None;
    // Construction tools take their picks on press (spec E1). Relation
    // also picks on press, and Attach or Detach needs both press and release.
    let press_tool = !tool.is_direct() || matches!(tool, Tool::Relation | Tool::AttachDetach);
    // The show/hide tool picks objects a click could not select otherwise.
    let show_all = tool == Tool::ShowHide;
    let t = cam.transform(w, h);
    if tool.draws_stroke() {
        let strokes = ui.input(|i| feed_pen(&mut app.pen_samples, &t, &i.events, owns, to_local));
        for samples in strokes {
            if tool == Tool::PenStroke {
                finish_pen_stroke(app, samples);
            } else {
                match app
                    .wb
                    .recognize_stroke(&samples, &t, tool == Tool::FreehandFunction)
                {
                    Ok(Some(id)) => app.select_only(Some(id)),
                    Ok(None) => {}
                    Err(error) => {
                        app.wb.cancel_tool_use();
                        app.tool_error = Some(geo_app_core::errors::polish(&error));
                    }
                }
            }
        }
    }
    // How far a pointer reaches (`App.getCapturingThreshold` by the
    // pointer's type): the hover is the mouse's; a press is its pointer's.
    let hover_reach = hit::Reach::of(&app.metrics, false);
    let press_reach = hit::Reach::of(&app.metrics, gesture.touch_press());
    let shown = |app: &App, id: Id| app.wb.is_drawn(id);

    // What the pointer is over (for highlighting and for picking).
    let pick_at = |app: &App, pos: (f64, f64)| -> Option<Id> {
        let c = app.wb.construction();
        let accept = |id| {
            shown(app, id)
                && (show_all || c.appearance(id).selection_allowed.unwrap_or(true))
                && (move_tool
                    || if tool == Tool::MoveRotate {
                        app.rotation_center.is_some() || c.kind(id) == Kind::Point
                    } else {
                        app.accepts_tool_hit(id)
                    })
        };
        let text = app.text_at(pos, app.wb.selected, accept);
        hit::pick_with_text(c, &t, pos, &hover_reach, app.wb.selected, text, accept)
            .filter(|&id| tool != Tool::MoveRotate || app.accepts_tool_hit(id))
    };
    // What a press of the move tool at `pos` (in the area as it was, with
    // the transform `pt`) takes hold of.
    let target = |app: &App, pt: &ViewTransform, pos: (f64, f64)| -> Target {
        let c = app.wb.construction();
        let accept = |id| shown(app, id) && c.appearance(id).selection_allowed.unwrap_or(true);
        let text = app.text_at(pos, app.wb.selected, accept);
        let Some(id) = hit::pick_with_text(c, pt, pos, &press_reach, app.wb.selected, text, accept)
        else {
            return Target::Nothing;
        };
        // A side of a polygon under the pointer: the reference app drags
        // the side (`press_on_polygon_edge_does_nothing` as the desktop
        // records it); `hit::SIDE_TAKES_THE_POLYGON` takes the polygon.
        if let Some(p) = app.wb.polygon_of_side(id).filter(|&p| shown(app, p)) {
            let (t0, retry) = (press_reach.threshold, press_reach.retry);
            let hits = |th: f64| hit::hit(c, p, pt, pos, th, &press_reach).is_some();
            if app.rules.side_takes_the_polygon && (hits(t0) || retry.is_some_and(hits)) {
                return Target::Object(p);
            }
        }
        Target::Object(id)
    };
    app.hovered = response.hover_pos().and_then(|p| pick_at(app, to_local(p)));
    if let Some(id) = app.hovered {
        let at = response.hover_pos().map(to_local);
        crate::tips::object(app, &response, id, |app| {
            let c = app.wb.construction();
            at.map(|pos| hit::hits(c, &t, pos, &hover_reach, |h| shown(app, h)))
                .unwrap_or_default()
        });
    }

    // Remember what the user saw when the button went down (the area may
    // change in this very frame, e.g. the keyboard closes on a press). The
    // press is read from this frame's events: when press and release come
    // in one frame (a touch tap) egui keeps no press origin.
    // A tap in the frame of a later press (release, then press) belongs to
    // the earlier press and its view.
    let tap_view = app.press_view;
    let earlier_slider = app.press_slider;
    let tap_before_press = fed.pressed.is_some() && !fed.released;
    if let Some(pos) = fed.pressed {
        app.press_slider = None;
        app.press_view = app
            .view
            .filter(|(r, _)| r.contains(pos.core()))
            .or_else(|| rect.contains(pos).then_some((rect.core(), t)));
    }
    // A press position in the area as it was at the press, and that
    // transform.
    let at_view = |view: Option<(geo_app_core::geom::Rect, ViewTransform)>, pos: egui::Pos2| {
        let (r, pt) = view.unwrap_or((rect.core(), t));
        let d = pos - r.min.egui();
        ((d.x as f64, d.y as f64), pt)
    };
    let at_press = |app: &App, pos: egui::Pos2| at_view(app.press_view, pos);

    // A press of this frame picks at once (spec E1, E2); the release of an
    // earlier press ends that one first (spec E3). Without a new press, the
    // release waits until the drag it ends took hold of what that press
    // made.
    if let (Some(pos), Some(_)) = (fed.early_release, fed.owned) {
        release_tool(app, &t, to_local(pos), &press_reach);
    }
    if let Some(pos) = response.hover_pos() {
        app.observe_tool_pointer(to_local(pos));
    }
    if let (true, Some(pos)) = (press_tool, fed.owned) {
        let (local, pt) = at_press(app, pos);
        app.tool_press = Some(app.press_tool(&pt, local, &press_reach));
    }

    // A drag that starts takes hold of what was under the pointer when the
    // button went down. With the move tool: a label first
    // (`handleMousePressedForMoveMode` asks `getLabelHit` before anything
    // else), then what the press chose, if it can move; a press on any
    // object never pans, only one that hits nothing does
    // (`hasNoHitsDisablingModeForShallMoveView`). The move-view tool
    // pans from anywhere. The delete tool's drag erases (spec E11). The
    // point tool drags the point its press made or found (spec E4); a press
    // of another tool that picked does not pan; else a press on a point
    // does not pan.
    //
    // A modifier press pans from anywhere (`shallMoveView` /
    // `specialMoveEvent`): Shift without Ctrl, or the Space bar held. A
    // press on an axis rescales that axis instead of panning when the view
    // can be scaled there (`moveAxesPossible`): the view-move tool, or any
    // tool with Shift. The zoom in tool drags a rectangle out (`processZoomRectangle`);
    // its zoom out kin has no rectangle. The create list, fit line and
    // relation tools drag a selection rectangle out and take what it
    // encloses at the release (`allowSelectionRectangle`); the fit line and
    // relation tools' start only from empty space.
    let shift = fed.pressed_mods.shift && !fed.pressed_mods.ctrl;
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    let modifiers_pan = shift || space;
    // The move tool selects what a press takes hold of when the button goes
    // down (`handleMousePressedForMoveMode`), whether it then drags or not;
    // a press on a label takes the label and selects nothing.
    let earlier_rotation = app.press_rotation;
    if tool == Tool::MoveRotate && !modifiers_pan {
        if let Some(pos) = fed.owned {
            let ((sx, sy), pt) = at_press(app, pos);
            let c = app.wb.construction();
            let hit = hit::pick(c, &pt, (sx, sy), &press_reach, None, |id| {
                shown(app, id) && (app.rotation_center.is_some() || c.kind(id) == Kind::Point)
            });
            app.press_rotation = app.rotation_press(hit, pt.screen_to_world(sx, sy));
        }
    }
    let mut fixed_checkbox = None;
    // A press on one of several selected objects keeps them all selected and
    // drags them together (`handleMovedElement(geo, selGeos.size() > 1)`).
    let press_on_selection = |app: &App, pos: egui::Pos2| {
        let (local, pt) = at_press(app, pos);
        let ids = app.selected_ids();
        ids.len() > 1
            && app.label_at(local).is_none()
            && matches!(target(app, &pt, local), Target::Object(id) if ids.contains(&id))
    };
    // a press ends the move tool's kept rectangle
    if fed.owned.is_some() {
        app.kept_rectangle = None;
    }
    let earlier_multiple = app.press_multiple;
    if fed.owned.is_some() || fed.secondary.is_some() {
        app.press_secondary = fed.secondary.is_some();
    }
    // a secondary press in the move tool presses as the primary one: its drag
    // moves what it is on, or draws a selection rectangle
    // (`wrapMouseDraggedND`: "allow right mouse button to drag points")
    if let (true, Some(pos)) = (move_tool, fed.owned.or(fed.secondary)) {
        app.press_multiple = !modifiers_pan && press_on_selection(app, pos);
        app.press_alt = fed.pressed_mods.alt;
        if !app.press_multiple {
            app.property_selection.clear();
        }
        let (local, pt) = at_press(app, pos);
        if app.label_at(local).is_none() {
            if let Target::Object(id) = target(app, &pt, local) {
                if !app.press_multiple {
                    app.select_only(Some(id));
                }
                if !modifiers_pan {
                    let c = app.wb.construction();
                    if c.kind(id) == Kind::Number || hit::is_slider(c, id) {
                        app.press_slider = Drag::slider(c, id, &pt, local, &press_reach);
                    } else if c.checkbox_style(id).fixed && c.checkbox_position(id).is_some() {
                        fixed_checkbox = Some(id);
                    }
                }
            }
        }
    }

    // Submit the editor before a slider press changes the linked value.
    // Run the same widget here so it can first read text from this frame.
    let submit_before_slider = app.input_box_edit.is_some()
        && app
            .press_slider
            .is_some_and(|drag| matches!(drag.hold(), Hold::Slider))
        && fed.owned.is_some();
    if submit_before_slider {
        let boxes = std::mem::take(&mut app.input_box_rects);
        input_box_editor(app, ui, rect, &boxes, Some(None), &starts);
        app.input_box_rects = boxes;
    }

    let apply_slider_press = |app: &mut App| {
        if let (Some(pos), Some(drag)) = (fed.owned, app.press_slider) {
            if matches!(drag.hold(), Hold::Slider) {
                let (local, pt) = at_press(app, pos);
                slider_pointer(app, drag.id(), &pt, local, true);
            }
        }
    };
    // A value grab advances a notch before its drag. When this frame also
    // ends an earlier press, finish that gesture before advancing the new one.
    if fed.early_release.is_none() {
        apply_slider_press(app);
    }

    // Which axis the press sits on, within the press's reach
    // (`HitDetector.addXAxis` / `addYAxis`: `< threshold`).
    let ratio_locked = geo_app_core::options::Plane::of(app.wb.options())
        .ratio
        .is_some();
    let axis_under = |pt: &ViewTransform, (sx, sy): (f64, f64)| -> Option<bool> {
        let (ox, oy) = pt.world_to_screen(0.0, 0.0);
        let reach = press_reach.threshold;
        let x = (sy - oy).abs() < reach;
        let y = (sx - ox).abs() < reach;
        match (x, y) {
            (false, false) => None,
            (true, false) => Some(true),
            (false, true) => Some(false),
            // Both at the origin: the nearer axis.
            (true, true) => Some((sy - oy).abs() <= (sx - ox).abs()),
        }
    };
    let mut grabbed = None;
    let mut refused = None;
    let mut erase = false;
    let mut axis = None;
    let mut rectangle = None;
    let intents = gesture.end_frame(|origin| {
        let ((sx, sy), pt) = at_press(app, origin.egui());
        let c = app.wb.construction();
        // the secondary button pans in the other tools
        if app.press_secondary && !move_tool {
            return Grab::Pan;
        }
        if tool.draws_stroke() {
            return Grab::Nothing;
        }
        if tool == Tool::CreateList {
            rectangle = Some(Rectangle::selection((sx, sy)));
            return Grab::Rect;
        }
        if tool == Tool::ZoomIn || tool == Tool::ZoomOut {
            // A drag of the zoom in tool over empty space zooms to the
            // rectangle it draws; one that starts on an object zooms
            // nothing, and the zoom out tool has no rectangle.
            let empty =
                hit::pick(c, &pt, (sx, sy), &press_reach, None, |id| shown(app, id)).is_none();
            if tool == Tool::ZoomIn && empty {
                rectangle = Some(Rectangle::zoom((sx, sy)));
                return Grab::Rect;
            }
            return Grab::Nothing;
        }
        // A press on an axis with the view-move tool, or with Shift held
        // (`mousePressedTranslatedView`): the drag rescales that axis.
        if let Some(x_axis) = axis_under(&pt, (sx, sy)).filter(|_| !ratio_locked) {
            if tool == Tool::MoveView || (modifiers_pan && tool != Tool::Delete) {
                let (wx, wy) = pt.screen_to_world(sx, sy);
                axis = Some(camera::AxisDrag {
                    x: x_axis,
                    grabbed: if x_axis { wx } else { wy },
                });
                return Grab::Axis;
            }
        }
        if modifiers_pan || tool == Tool::MoveView {
            return Grab::Pan;
        }
        if tool == Tool::MoveRotate {
            grabbed = if fed.early_release.is_some() && fed.owned.is_some() {
                earlier_rotation
            } else {
                app.press_rotation
            };
            return if grabbed.is_some() {
                Grab::Point
            } else {
                Grab::Nothing
            };
        }
        if move_tool {
            let slider = if fed.early_release.is_some() && fed.owned.is_some() {
                earlier_slider
            } else {
                app.press_slider
            };
            if let Some(slider) = slider {
                grabbed = Some(slider);
                return Grab::Point;
            }
            if let Some(id) = app.label_at((sx, sy)) {
                let old = app.wb.label_offset(id).unwrap_or((0.0, 0.0));
                grabbed = Some(Drag::label(id, old, (sx, sy)));
                return Grab::Point;
            }
            let id = match target(app, &pt, (sx, sy)) {
                Target::Object(id) => id,
                // With Alt held, or with the secondary button, a drag on
                // empty space draws a selection rectangle
                // (`allowSelectionRectangle`, `isRightClick`).
                Target::Nothing if app.press_alt || app.press_secondary => {
                    rectangle = Some(Rectangle::selection((sx, sy)));
                    return Grab::Rect;
                }
                Target::Nothing => return Grab::Pan,
            };
            // The press position, captured to the grid with no offset
            // (`wrapMousePressed` calls `transformCoords`).
            let press = app
                .snap(pt.xscale(), pt.yscale())
                .capture(pt.screen_to_world(sx, sy), (0.0, 0.0));
            let multiple = if fed.early_release.is_some() && fed.owned.is_some() {
                earlier_multiple
            } else {
                app.press_multiple
            };
            grabbed = if multiple {
                Some(Drag::selection(id, press))
            } else if c.kind(id) == Kind::Text {
                Drag::text(c, id, (sx, sy), press)
            } else if c.kind(id) == Kind::Boolean {
                Drag::checkbox(c, id, (sx, sy))
            } else if c.kind(id) == Kind::Number || hit::is_slider(c, id) {
                Drag::slider(c, id, &pt, (sx, sy), &press_reach)
            } else {
                Drag::begin(c, id, press)
            };
            if grabbed.is_some() {
                return Grab::Point;
            }
            refused = Some(id);
            return Grab::Nothing;
        }
        if tool == Tool::Delete {
            erase = true;
            return Grab::Point;
        }
        if let (true, Some(press)) = (press_tool, app.tool_press) {
            if let Some(id) = press.point {
                let at = app
                    .snap(pt.xscale(), pt.yscale())
                    .capture(pt.screen_to_world(sx, sy), (0.0, 0.0));
                grabbed = Drag::begin(c, id, at);
                if grabbed.is_some() {
                    return Grab::Point;
                }
            }
            if press.acted {
                return Grab::Nothing;
            }
        }
        if matches!(tool, Tool::FitLine | Tool::Relation) || app.tool.takes_selection_rectangle() {
            // The selection rectangle starts from empty space only; a drag
            // that begins on an object drags nothing (`view.getHits()
            // .isEmpty()` in `wrapMouseDraggedND`).
            if hit::pick(c, &pt, (sx, sy), &press_reach, None, |id| shown(app, id)).is_none() {
                rectangle = Some(Rectangle::selection((sx, sy)));
                return Grab::Rect;
            }
            return Grab::Nothing;
        }
        let on_point = hit::pick(c, &pt, (sx, sy), &press_reach, None, |id| {
            shown(app, id) && c.kind(id) == Kind::Point
        })
        .is_some();
        if on_point {
            Grab::Nothing
        } else {
            Grab::Pan
        }
    });
    app.gesture = gesture;
    if fed.released {
        app.press_rotation = None;
    }
    // A refused drag of a dependent point says why, once per press (the
    // owner's rule, `interact::REFUSED_DRAG_NOTICE`).
    if let Some(id) = refused.filter(|_| app.rules.refused_drag_notice) {
        if app.wb.construction().kind(id) == Kind::Point {
            app.wb.notice = Some(text::label(Label::PointDependsOnOthers).to_owned());
        }
    }
    // The intents in their order: a drag that starts (perhaps one whose
    // press already ended this frame), its motion, then the end of a drag,
    // then the click.
    if intents.started.is_some() {
        if erase {
            app.erasing = true;
            app.wb.begin_gesture();
        }
        app.drag = grabbed;
        if let Some(drag) = grabbed {
            if !matches!(drag.hold(), Hold::Slider) || !app.wb.gesture_open() {
                app.wb.begin_gesture();
            }
            if !matches!(drag.hold(), Hold::Label { .. } | Hold::Selection { .. }) {
                app.select_only(Some(drag.id()));
            }
        }
        // A drag that only changes the view (a pan, an axis rescale, a
        // zoom rectangle) holds no object.
        app.axis = axis;
        app.rectangle = rectangle;
    }
    if let (Some(pos), Some(mut drag)) = (intents.drag_to, app.drag) {
        // A drag that a pinch suspended and that now goes on is a gesture
        // of its own (the pinch's step lies between).
        if !app.wb.gesture_open() {
            app.wb.begin_gesture();
        }
        let at = pos.egui();
        let (sx, sy) = to_local(if drag.hold() == Hold::Point {
            rect.clamp(at)
        } else {
            at
        });
        let now = cam.transform(w, h);
        match drag.step(&now, &app.snap(now.xscale(), now.yscale()), sx, sy) {
            Step::Point { x, y } => {
                app.wb.move_point(drag.id(), x, y);
            }
            Step::Translate { dx, dy } => {
                let points = interact::free_input_points(app.wb.construction(), drag.id());
                app.wb.translate(&points, (dx, dy));
            }
            Step::TranslateSelection { dx, dy } => {
                let ids = app.selected_ids();
                let points = interact::selection_points(app.wb.construction(), &ids);
                app.wb.translate(&points, (dx, dy));
            }
            Step::Rotate { center, angle } => {
                app.wb.rotate(drag.id(), center, angle);
            }
            Step::Label { x, y } => app.wb.set_label_offset(drag.id(), (x, y)),
            Step::Text(movement) => app.wb.move_text(drag.id(), movement),
            Step::Slider { x, y } => slider_pointer(app, drag.id(), &now, (x, y), false),
            Step::SliderPosition { x, y } => app.wb.move_slider(drag.id(), (x, y)),
            Step::CheckboxPosition { x, y } => app.wb.move_checkbox(drag.id(), [x, y]),
        }
        app.drag = Some(drag);
    }
    // An axis drag rescales its axis about the origin so that the grabbed
    // tick follows the pointer (`scaleXAxis` / `scaleYAxis`).
    if let (Some(pos), Some(axis)) = (intents.drag_to, app.axis) {
        let (sx, sy) = to_local(pos.egui());
        let v = cam.transform(w, h).view();
        let (ox, oy) = cam.transform(w, h).world_to_screen(0.0, 0.0);
        cam = camera::axis_scale(
            &cam,
            axis.x,
            camera::ScreenAxis {
                zero: if axis.x { ox } else { oy },
                size: if axis.x { w } else { h },
                min: if axis.x { v.xmin } else { v.ymin },
                max: if axis.x { v.xmax } else { v.ymax },
            },
            axis.grabbed,
            if axis.x { sx } else { sy },
            app.rules.scale_limits,
        );
    }
    // The rectangle the drag pulls out, for its preview: the pointer only
    // moves its corner.
    if let (Some(pos), Some(rectangle)) = (intents.drag_to, app.rectangle.as_mut()) {
        rectangle.drag_to(to_local(pos.egui()));
    }
    // The eraser deletes what it meets once the pointer went beyond the
    // click threshold (`draggingBeyondThreshold`), at each position the
    // frame delivers.
    if let (Some(pos), true) = (intents.drag_to, app.erasing) {
        if app.gesture.beyond_threshold() {
            let radius = f64::from(draw::FREE_POINT_RADIUS);
            if app.erase_at(&t, to_local(pos.egui()), radius) {
                // The eraser holds no ids, so its own deletions leave the
                // stroke going (unlike a rebuild under a drag).
                app.seen_rebuilds = app.wb.rebuilds();
                app.label_rects.borrow_mut().clear();
                app.text_rects.borrow_mut().clear();
                app.hovered = None;
            }
        }
    }
    if let Some((dx, dy)) = intents.pan {
        cam.pan_pixels(dx as f64, dy as f64);
    }
    // What the rectangle of a drag that ended is for (`processZoomRectangle`,
    // `processSelectionRectangle`): the zoom in tool's zooms the view to
    // it, from 30 px on in both directions; a selection rectangle hands
    // what it encloses to its tool, once it exists. The release has to be
    // beyond the click threshold, except for the create list tool, which
    // also takes a drag of a single move.
    if intents.end_drag {
        let dragged = intents.released.is_some_and(|r| r.beyond_threshold);
        if let Some(rectangle) = app.rectangle.take() {
            match rectangle {
                Rectangle::Zoom { from, to } if dragged => {
                    let (x0, y0, x1, y1) = camera::zoom_rectangle(from, to, w, h);
                    if x1 - x0 >= camera::ZOOM_RECT_THRESHOLD
                        && y1 - y0 >= camera::ZOOM_RECT_THRESHOLD
                    {
                        let t_now = cam.transform(w, h);
                        let wx0 = t_now.screen_to_world(x0, y0).0;
                        let wx1 = t_now.screen_to_world(x1, y0).0;
                        let wy0 = t_now.screen_to_world(x0, y1).1;
                        let wy1 = t_now.screen_to_world(x0, y0).1;
                        cam = Camera::showing(
                            view::Bounds {
                                xmin: wx0,
                                ymin: wy0,
                                xmax: wx1,
                                ymax: wy1,
                            },
                            w,
                            h,
                            app.rules.scale_limits,
                        );
                    }
                }
                Rectangle::Selection(selection) if selection.started() => {
                    let t = cam.transform(w, h);
                    match tool {
                        Tool::CreateList => {
                            let mut work_left = MAX_LIST_TOOL_WORK;
                            if let Some(hits) =
                                rectangle_list_hits(app, &selection, &t, &mut work_left)
                            {
                                create_list(app, hits, work_left);
                            }
                        }
                        Tool::FitLine if dragged => app.fit_line_rectangle(&t, &selection),
                        Tool::Relation if dragged => app.relation_rectangle(&t, &selection),
                        Tool::Move if dragged => app.move_rectangle(&t, &selection),
                        _ if dragged && app.tool.takes_selection_rectangle() => {
                            app.transform_rectangle(&t, &selection)
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    let outside = fed
        .late_release
        .or(fed.early_release)
        .is_some_and(|pos| !rect.contains(pos))
        && app.drag.is_some_and(|drag| drag.hold() == Hold::Point);
    end_drag(app, &intents, outside);
    // The automaton alone decides a click (egui's click rules take no part
    // in the drawing); the release must still be over the drawing, not over
    // a button on it.
    let tap = intents
        .tap
        .filter(|p| rect.contains(p.egui()) && !app.overlays.contains(*p));
    if let Some(pos) = tap.map(ToEgui::egui) {
        let local = to_local(pos);
        match tool {
            // The zoom tools' clicks are one undo step when the tool is left.
            Tool::ZoomIn => {
                if intents.end_drag {
                    // A single accepted move can start a rectangle preview and
                    // still count as a click. Only the click changes the view.
                    app.view_gesture.end(cam);
                }
                zoom_click(app, &mut cam, ZOOM_TOOL, local, w, h);
            }
            Tool::ZoomOut => zoom_click(app, &mut cam, 1.0 / ZOOM_TOOL, local, w, h),
            Tool::MoveView
            | Tool::MoveRotate
            | Tool::PenStroke
            | Tool::FreehandShape
            | Tool::FreehandFunction => {}
            Tool::Text => {
                if app.tool.control_request().is_none() {
                    app.control_fields = Default::default();
                    app.control_focus = true;
                    let c = app.wb.construction();
                    let anchor = hit::pick(c, &t, local, &press_reach, None, |id| {
                        c.kind(id) == Kind::Point && shown(app, id)
                    });
                    app.tool.begin_text(
                        t.screen_to_world(local.0, local.1),
                        anchor.map(|id| c.label(id)),
                    );
                }
            }
            Tool::CreateList => {
                let c = app.wb.construction();
                let mut list_items_left = geo_kernel::expr::MAX_FRAME_CANVAS_LIST_ITEMS;
                let hits = c
                    .ids()
                    .filter(|&id| {
                        shown(app, id)
                            && hit::hit_with_list_budget(
                                c,
                                id,
                                &t,
                                local,
                                press_reach.threshold,
                                &press_reach,
                                &mut list_items_left,
                            )
                            .is_some()
                    })
                    .take(MAX_LIST_TOOL_MEMBERS + 1)
                    .collect();
                create_list(app, hits, MAX_LIST_TOOL_WORK);
            }
            Tool::Slider | Tool::Checkbox | Tool::InputBox | Tool::Button => {
                if app.tool.control_request().is_none() {
                    app.control_fields = if tool == Tool::Slider {
                        ["-5".into(), "5".into(), "0.1".into()]
                    } else {
                        Default::default()
                    };
                    app.slider_integer = false;
                    app.slider_angle = false;
                    app.slider_width = "200".into();
                    app.slider_fixed = false;
                    app.tool.begin_control(local);
                }
            }
            // the box of a drop-down list opens its options
            _ if move_tool && crate::drop_down::box_at(app, pos).is_some() => {
                if let Some(id) = crate::drop_down::box_at(app, pos) {
                    crate::drop_down::toggle(app, id);
                }
            }
            // Its press picked already (spec E1).
            _ if press_tool => {}
            _ => {
                let view = if tap_before_press {
                    tap_view
                } else {
                    app.press_view
                };
                let (local, pt) = at_view(view, pos);
                let hit = if move_tool {
                    let slider = if tap_before_press {
                        earlier_slider
                    } else {
                        app.press_slider
                    };
                    slider.map_or_else(|| target(app, &pt, local), |drag| Target::Object(drag.id()))
                } else {
                    let c = app.wb.construction();
                    let accept = |id| {
                        shown(app, id)
                            && (tool != Tool::FunctionInspector || app.accepts_tool_hit(id))
                    };
                    let text = app.text_at(local, None, accept);
                    match hit::pick_with_text(c, &pt, local, &press_reach, None, text, accept) {
                        Some(id) => Target::Object(id),
                        None => Target::Nothing,
                    }
                };
                match hit {
                    Target::Object(id) => {
                        click(app, &pt, local, Some(id));
                        if move_tool && response.double_clicked() {
                            app.edit_point_definition(id);
                        }
                        input_box_click = Some(Some(id));
                    }
                    Target::Nothing => {
                        click(app, &pt, local, None);
                        input_box_click = Some(None);
                    }
                }
            }
        }
    }
    if earlier_slider.is_some() && tap_before_press && app.drag.is_none() {
        app.wb.end_gesture();
    }
    if fed.early_release.is_some() {
        apply_slider_press(app);
    }
    // A fixed checkbox toggles on press, even if the pointer then drags.
    if let Some(id) = fixed_checkbox {
        toggle_checkbox(app, id);
    }
    if !app.gesture.pressed() && app.press_slider.take().is_some() && app.drag.is_none() {
        app.wb.end_gesture();
    }
    let early = fed.early_release.filter(|_| fed.owned.is_none());
    // The release of a press the area no longer knows (a tap the frame
    // after its press, or one in its very frame) reads the view the press
    // was made in: the area may have changed size in between (the keyboard
    // closing on the press keeps the centre, spec D11, not the corner).
    let press_t = app.press_view.map(|(_, t)| t).unwrap_or(t);
    for pos in early.into_iter().chain(fed.late_release) {
        release_tool(app, &press_t, to_local(pos), &press_reach);
    }

    // The undo steps of the view (`OwnerRules::view_changes_are_steps`):
    // under the owner's rule every view gesture — a pan, an axis rescale,
    // a zoom rectangle, a pinch, a run of wheel or keyboard zoom — is one
    // step right after it; under the reference's a run of wheel or
    // keyboard zooms waits for the next canvas press, which stores it —
    // one step for every view change since — exactly as the reference app
    // keeps it (`storeUndoInfoIfSetCoordSystemOccurred`, spec F3). The
    // pointer leaving the area (`wrapMouseExited`) and any key
    // (`handleGeneralKeys`) store it too.
    let on_canvas = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|p| rect.contains(p));
    let left = std::mem::replace(&mut app.pointer_on_canvas, on_canvas) && !on_canvas;
    let key = ui.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
    });
    let idle = !app.gesture.pressed() && !pinching;
    if (fed.owned.is_some() || (idle && (left || key))) && !app.rules.view_changes_are_steps {
        if let Some(before) = app.view_gesture.end(cam0) {
            app.wb.record_view_step(before);
        }
    }
    app.wb.set_camera(cam);
    app.wb.set_decor(app.decor);
    app.wb
        .set_view_size(f64::from(rect.width()), f64::from(rect.height()));
    if app.wb.view_change_waits() {
        ui.ctx().request_repaint();
    }
    if intents.started.is_some_and(|g| {
        matches!(g, Grab::Pan | Grab::Axis) || (g == Grab::Rect && tool == Tool::ZoomIn)
    }) {
        if let Some(before) = app.view_gesture.begin(cam0) {
            app.wb.record_view_step(before);
        }
    }
    if pinching && !app.pinching {
        // A drag the pinch suspends ends its own step here; the pinch is a
        // gesture of its own until the last other finger lifts.
        if !app
            .touch_target
            .is_some_and(camera::TouchTarget::moves_geometry)
        {
            app.wb.end_gesture();
        }
        if let Some(before) = app.view_gesture.begin(cam0) {
            app.wb.record_view_step(before);
        }
    }
    if !pinching && app.pinching {
        if let Some(before) = app.view_gesture.end(cam) {
            app.wb.record_view_step(before);
        }
    }
    app.pinching = pinching;
    if let Some(before) = app
        .view_gesture
        .zoom_run(cam0, zoomed, app.rules.view_changes_are_steps)
    {
        app.wb.record_view_step(before);
    }
    if intents.cancel_view {
        if let Some(back) = app.view_gesture.cancel(cam) {
            cam = back;
            app.wb.set_camera(cam);
        }
    }
    if intents.end_drag {
        if let Some(before) = app.view_gesture.end(cam) {
            app.wb.record_view_step(before);
        }
    }

    let cursor = match tool {
        _ if app.drag.is_some() || app.gesture.panning() => Some(egui::CursorIcon::Grabbing),
        Tool::MoveView => Some(egui::CursorIcon::Grab),
        Tool::ZoomIn => Some(egui::CursorIcon::ZoomIn),
        Tool::ZoomOut => Some(egui::CursorIcon::ZoomOut),
        Tool::Move => app.hovered.and_then(|id| {
            let c = app.wb.construction();
            if c.checkbox_position(id).is_some() {
                Some(egui::CursorIcon::PointingHand)
            } else if interact::movable(c, id) || hit::is_slider(c, id) {
                Some(egui::CursorIcon::Grab)
            } else {
                None
            }
        }),
        _ => response.hover_pos().map(|_| egui::CursorIcon::Crosshair),
    };
    if let (Some(c), true) = (cursor, response.hovered() || app.drag.is_some()) {
        ui.ctx().set_cursor_icon(c);
    }

    if let Some(ratio) = geo_app_core::options::Plane::of(app.wb.options()).ratio {
        cam.lock_ratio(ratio, app.rules.scale_limits);
    }
    app.camera = Some(cam);
    let t = cam.transform(w, h);
    sample_loci(app, ui, t);
    if active {
        animate_sliders(app, ui);
    }
    let mut also_selected = std::mem::take(&mut app.selection_buffer);
    app.fill_selection(&mut also_selected);
    // Whoever got the press (this area, a button over it, a dialog), it
    // ends with the release.
    if fed.released {
        app.press_view = None;
    }
    let plane = geo_app_core::options::Plane::of(app.wb.options());
    let _lines = draw::scale_lines(plane.line_scale(t.xscale()));
    painter.rect_filled(rect, 0.0, grid::background(&plane));
    let c = app.wb.construction();
    let visible = |id: Id| app.wb.is_drawn(id);
    let ghost = |_: Id| false;
    draw::image::paint_background(&painter, rect, c, &t, &visible, &ghost);
    grid::paint(
        &painter,
        rect,
        &t,
        app.decor,
        &plane,
        app.metrics.numbering_px,
    );
    crate::trace::paint(app, &painter, rect, &t);
    let mut input_boxes = std::mem::take(&mut app.input_box_rects);
    input_boxes.clear();
    let input_boxes = std::cell::RefCell::new(input_boxes);
    draw::paint_with_list_budget(
        &painter,
        rect,
        c,
        &t,
        &Scene {
            visible: &visible,
            ghost: &ghost,
            selected: app.wb.selected,
            also_selected: &also_selected,
            hovered: app.hovered,
            palette: app.wb.palette(),
            cull: true,
            generation: app.wb.rebuilds(),
            label_offset: &|id| app.wb.label_offset(id),
            label_rects: Some(&app.label_rects),
            text_rects: Some(&app.text_rects),
            input_box_rects: move_tool.then_some(&input_boxes),
        },
        &mut list_items_left,
    );
    let input_boxes = input_boxes.into_inner();
    if active && !submit_before_slider {
        input_box_editor(app, ui, rect, &input_boxes, input_box_click, &starts);
    }
    app.input_box_rects = input_boxes;
    if active {
        crate::drop_down::options(app, ui, rect);
    }
    app.selection_buffer = also_selected;
    if app.pen_samples.len() >= 2 {
        let samples = app
            .pen_samples
            .iter()
            .map(|&(x, y)| {
                let (x, y) = t.world_to_screen(x, y);
                rect.min + vec2(x as f32, y as f32)
            })
            .collect();
        painter.add(egui::Shape::line(samples, Stroke::new(2.0, theme::TEXT)));
    }
    preview(app, &painter, rect, &t, response.hover_pos());
    let coordinates = Opt::MouseCoordinates;
    if let Some(p) = response
        .hover_pos()
        .filter(|_| coordinates.is_on(app.wb.options_for(coordinates)))
    {
        let at = p - rect.min;
        let world = t.screen_to_world(f64::from(at.x), f64::from(at.y));
        let (x, y) = app.snap(t.xscale(), t.yscale()).apply(world);
        painter.text(
            p + vec2(15.0, 15.0),
            egui::Align2::LEFT_BOTTOM,
            crate::describe::coordinates(x, y),
            egui::FontId::proportional(12.0),
            theme::MUTED,
        );
    }
    // The rectangle the drag pulls out (`updateSelectionRectangle`): the
    // zoom in tool's, snapped to the view's ratio when it is near it; a
    // selection rectangle once the pointer went far enough for it.
    if let Some(rectangle) = app.rectangle {
        let drawn = match rectangle {
            Rectangle::Zoom { from, to } => Some(camera::zoom_rectangle(from, to, w, h)),
            Rectangle::Selection(selection) => selection.started().then_some(selection.bounds()),
        };
        if let Some((x0, y0, x1, y1)) = drawn {
            let r = Rect::from_min_max(
                rect.min + vec2(x0 as f32, y0 as f32),
                rect.min + vec2(x1 as f32, y1 as f32),
            );
            painter.rect_filled(r, 2.0, theme::POLYGON.gamma_multiply(0.08));
            painter.rect_stroke(
                r,
                2.0,
                Stroke::new(1.5, theme::CURVE),
                egui::StrokeKind::Outside,
            );
        }
    }
    construction_buttons(app, ui, rect);
    overlay(app, ui, rect, w, h, &mut cam);
    app.camera = Some(cam);
    app.view = Some((rect.core(), cam.transform(w, h)));
}

/// Paints the drawing alone into `rect`: no selection, no pointer, no
/// widgets of the window (`exportPaint`); without the view's background
/// colour when `background` is false (`exportPaintPre` of a transparent
/// picture).
pub(crate) fn paint_picture(app: &mut App, ui: &mut Ui, rect: Rect, background: bool) {
    let _format = geo_app_core::describe::in_format(app.wb.number_format());
    let (w, h) = (f64::from(rect.width()), f64::from(rect.height()));
    let camera = app.camera.unwrap_or(Camera::STANDARD);
    let t = camera.transform(w, h);
    sample_loci(app, ui, t);
    let painter = ui.painter_at(rect);
    let plane = geo_app_core::options::Plane::of(app.wb.options());
    let _lines = draw::scale_lines(plane.line_scale(t.xscale()));
    if background {
        painter.rect_filled(rect, 0.0, grid::background(&plane));
    }
    let c = app.wb.construction();
    let visible = |id: Id| app.wb.is_drawn(id);
    let ghost = |_: Id| false;
    draw::image::paint_background(&painter, rect, c, &t, &visible, &ghost);
    grid::paint(
        &painter,
        rect,
        &t,
        app.decor,
        &plane,
        app.metrics.numbering_px,
    );
    crate::trace::paint(app, &painter, rect, &t);
    draw::paint_with_list_budget(
        &painter,
        rect,
        c,
        &t,
        &Scene {
            visible: &visible,
            ghost: &ghost,
            selected: None,
            also_selected: &[],
            hovered: None,
            palette: app.wb.palette(),
            cull: true,
            generation: app.wb.rebuilds(),
            label_offset: &|id| app.wb.label_offset(id),
            label_rects: None,
            text_rects: None,
            input_box_rects: None,
        },
        &mut geo_kernel::expr::MAX_FRAME_CANVAS_LIST_ITEMS.clone(),
    );
    construction_buttons(app, ui, rect);
}

/// The camera a document opens with in a view of `size` pixels, without a
/// window.
pub(crate) fn opening_camera(app: &mut App, size: (f32, f32)) -> Camera {
    let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(size.0, size.1));
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(rect),
        ..Default::default()
    };
    let mut camera = Camera::STANDARD;
    let mut out = ctx.run_ui(input, |ui| {
        let mut left = geo_kernel::expr::MAX_FRAME_CANVAS_LIST_ITEMS;
        camera = initial_camera(app, ui.painter(), rect, &mut left);
    });
    // nothing is drawn
    out.textures_delta.clear();
    camera
}

/// The buttons of the construction at their screen positions
/// (`DrawButton` at the label offset). A press on one runs its click script
/// (`EuclidianController.runScriptsIfNeeded`) once the scripts of the
/// document are allowed.
fn construction_buttons(app: &mut App, ui: &mut Ui, canvas: Rect) {
    app.button_overlays.clear();
    let active = app.tool.tool() == Tool::Move && !app.modal() && app.wb.has_scripts();
    let mut buttons: Vec<(Id, egui::RichText, [f32; 4], Option<egui::Color32>)> = Vec::new();
    {
        let c = app.wb.construction();
        let palette = app.wb.palette();
        for id in c.ids() {
            if c.kind(id) != Kind::Button || !app.wb.is_drawn(id) {
                continue;
            }
            // `DrawButtonWidget`: the saved size, font and background, the
            // caption in the object's colour.
            let look = geo_app_core::widget::Look::of(c, palette.imported_style(id), id);
            let rect = look.button_rect(c, id).map(|v| v as f32);
            let mut caption = egui::RichText::new(c.button_caption(id))
                .size(look.button_font_size() as f32)
                .color(palette.color(id).egui());
            if look.italic {
                caption = caption.italics();
            }
            let fill = palette
                .text_background(id)
                .map(|[r, g, b, a]| egui::Color32::from_rgba_unmultiplied(r, g, b, a));
            buttons.push((id, caption, rect, fill));
            if buttons.len() == geo_app_core::layout::Overlays::MAX {
                break;
            }
        }
    }
    let mut clicked = None;
    for (id, caption, [x, y, width, height], fill) in buttons {
        let rect = Rect::from_min_size(canvas.min + vec2(x, y), vec2(width, height));
        let rect = rect.intersect(canvas);
        let mut builder = egui::UiBuilder::new()
            .id_salt(("construction button", id))
            .max_rect(rect)
            .layout(egui::Layout::centered_and_justified(
                egui::Direction::TopDown,
            ));
        if !active {
            builder = builder.disabled();
        }
        let mut button_ui = ui.new_child(builder);
        button_ui.set_clip_rect(ui.clip_rect().intersect(canvas));
        let mut button = egui::Button::new(caption).truncate().min_size(rect.size());
        if let Some(fill) = fill {
            button = button.fill(fill);
        }
        let response = button_ui.add(button);
        // without its script a button is an object like the others
        if active {
            app.button_overlays
                .add(response.rect.intersect(canvas).core());
        }
        if response.clicked() {
            clicked = Some(id);
        }
    }
    if let Some(id) = clicked {
        let label = app.wb.construction().label(id).to_owned();
        if let Err(error) = app.wb.click(&label, None) {
            app.wb.notice = Some(geo_app_core::errors::polish(&error));
        }
        ui.ctx().request_repaint();
    }
}

fn camera_bounds(
    app: &App,
    visible: impl Fn(Id) -> bool,
    list_items_left: &mut usize,
) -> Option<view::Bounds> {
    #[cfg(test)]
    BOUNDS_PASSES.with(|passes| passes.set(passes.get() + 1));
    view::visible_content_bounds_with_list_budget(app.wb.construction(), visible, list_items_left)
}

fn initial_camera(
    app: &App,
    painter: &egui::Painter,
    rect: Rect,
    list_items_left: &mut usize,
) -> Camera {
    let (w, h) = (f64::from(rect.width()), f64::from(rect.height()));
    let limits = app.rules.scale_limits;
    let Some(saved) = app.wb.file_view() else {
        if app.view_at() == ViewId::Second {
            return Camera::STANDARD;
        }
        let bounds = camera_bounds(app, |id| app.wb.in_current_view(id), list_items_left);
        return Camera::initial(bounds, w, h, limits);
    };
    let c = app.wb.construction();
    let visible = |id| app.wb.is_drawn(id);
    if let Some(camera) = Camera::from_file(saved, limits) {
        let t = camera.transform(w, h);
        // Probe the saved view with the actual object renderer once at open.
        // Axes, grid and selection overlays do not count as visible objects.
        let layer = egui::LayerId::new(
            egui::Order::Background,
            egui::Id::unique("saved-view-probe"),
        );
        let probe = painter.clone().with_layer_id(layer);
        draw::image::paint_background(&probe, rect, c, &t, &visible, &|_| false);
        draw::paint_with_list_budget(
            &probe,
            rect,
            c,
            &t,
            &Scene {
                visible: &visible,
                ghost: &|_| false,
                hovered: None,
                selected: None,
                also_selected: &[],
                palette: app.wb.palette(),
                cull: true,
                generation: app.wb.rebuilds(),
                label_offset: &|id| app.wb.label_offset(id),
                label_rects: None,
                text_rects: None,
                input_box_rects: None,
            },
            list_items_left,
        );
        let has_objects = painter.ctx().graphics_mut(|graphics| {
            graphics.get_mut(layer).is_some_and(|list| {
                std::mem::take(list).all_entries().any(|shape| {
                    shape
                        .shape
                        .visual_bounding_rect()
                        .intersects(rect.intersect(shape.clip_rect))
                })
            })
        });
        if has_objects || c.is_empty() {
            return camera;
        }
    }
    let bounds = camera_bounds(app, visible, list_items_left)
        .or_else(|| camera_bounds(app, |id| app.wb.in_current_view(id), list_items_left));
    Camera::fit(bounds, w, h, limits)
}

/// The zoom of a zoom tool's click (`view.zoom` with no undo): the clicks
/// of one use of the tool are one undo step when it is left
/// (`toggleModeChangedKernel`, `endOfMode`).
fn zoom_click(app: &mut App, cam: &mut Camera, factor: f64, at: (f64, f64), w: f64, h: f64) {
    let tool = app.tool.tool();
    let document = app.wb.document_generation();
    if app
        .zoom_clicks
        .is_none_or(|(clicked, _, of)| clicked != tool || of != document)
    {
        app.settle_zoom_clicks();
        app.zoom_clicks = Some((tool, *cam, document));
    }
    cam.zoom_at(factor, at.0, at.1, w, h, app.rules.scale_limits);
    app.wb.set_camera(*cam);
}

/// Plays the animated sliders: a frame every thirtieth of a second, with
/// the frame rate the time since the last frame gives
/// (`AnimationManager.sliderStep`; the first frame runs at the highest rate).
/// The timer paces itself with the work of the frames that changed
/// something (`adaptFrameRate`): only 80% of the time goes into them.
fn animate_sliders(app: &mut App, ui: &Ui) {
    use geo_kernel::kernel::animation::{adapt_frame_rate, frame_delay, MAX_ANIMATION_FRAME_RATE};
    app.wb.draw_shown_turtles();
    if !app.wb.is_animating() {
        app.animation_time = None;
        return;
    }
    let now = ui.input(|i| i.time);
    let frame_rate = app.animation_frame_rate.unwrap_or(MAX_ANIMATION_FRAME_RATE);
    let delay = frame_delay(frame_rate);
    let rate = match app.animation_time {
        Some(last) if now - last < delay.as_secs_f64() => {
            let rest = delay.saturating_sub(std::time::Duration::from_secs_f64(now - last));
            ui.ctx().request_repaint_after(rest);
            return;
        }
        Some(last) => 1.0 / (now - last),
        None => MAX_ANIMATION_FRAME_RATE,
    };
    app.animation_frame_start = Some(std::time::Instant::now());
    let changed = app.wb.animate(rate);
    app.animation_time = Some(now);
    let frame_rate = if changed {
        app.animation_work.map_or(frame_rate, |work| {
            adapt_frame_rate(frame_rate, work.as_secs_f64() * 1000.0)
        })
    } else {
        frame_rate
    };
    app.animation_frame_rate = Some(frame_rate);
    ui.ctx().request_repaint_after(frame_delay(frame_rate));
}

fn sample_loci(app: &mut App, ui: &Ui, t: ViewTransform) {
    // The view-dependent objects (`Corner`, `AxisStepX`) follow the view on
    // every change, like GeoGebra's `euclidianViewUpdate`; `set_view` skips
    // an unchanged window, so this is one comparison per frame.
    if app.view_at() == ViewId::Second {
        sample_second_view(app, ui, t);
        return;
    }
    app.wb.set_view(t);
    let c = app.wb.construction();
    if !c.has_loci() {
        return;
    }
    let now = ui.input(|i| i.time);
    if let Some([xmin, xmax, ymin, ymax, xscale, yscale]) = c.first_locus_view() {
        // The sampler already covers half a view past each edge.
        let (mx, my) = ((xmax - xmin) * 0.5, (ymax - ymin) * 0.5);
        let v = t.view();
        if v.xmin >= xmin - mx
            && v.xmax <= xmax + mx
            && v.ymin >= ymin - my
            && v.ymax <= ymax + my
            && (1.0 / LOCUS_SCALE_RATIO..=LOCUS_SCALE_RATIO).contains(&(t.xscale() / xscale))
            && (1.0 / LOCUS_SCALE_RATIO..=LOCUS_SCALE_RATIO).contains(&(t.yscale() / yscale))
        {
            return;
        }
        if let Some(last) = app.locus_sample_time {
            let remaining = LOCUS_SAMPLE_INTERVAL - (now - last);
            if remaining > 0.0 {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(remaining));
                return;
            }
        }
    }
    app.wb.set_locus_view(t);
    app.locus_sample_time = Some(now);
}

/// The objects that read the second view follow it; with loci, which follow
/// it too, as often as theirs.
fn sample_second_view(app: &mut App, ui: &Ui, t: ViewTransform) {
    let now = ui.input(|i| i.time);
    let c = app.wb.construction();
    let moved = c.second_view() != Some(view_window(&t));
    if moved && c.has_loci() && c.second_view().is_some() {
        if let Some(last) = app.locus_sample_time {
            let remaining = LOCUS_SAMPLE_INTERVAL - (now - last);
            if remaining > 0.0 {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(remaining));
                return;
            }
        }
    }
    if moved {
        app.locus_sample_time = Some(now);
    }
    app.wb.publish_views(Some(t));
}

/// What a press of the move tool takes hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// Nothing is hit: the press pans, a click deselects.
    Nothing,
    Object(Id),
}

/// Puts back or ends the drag that the automaton ended.
/// A script of this frame may have rebuilt the construction: the ids the
/// frame still holds go (the next frame does the rest, `seen_rebuilds`).
fn forget_stale_ids(app: &mut App) {
    if app.seen_rebuilds != app.wb.rebuilds() {
        app.hovered = None;
        if app.drag.take().is_some() {
            app.wb.end_gesture();
        }
        app.press_slider = None;
        app.touch_target = None;
    }
}

fn end_drag(app: &mut App, intents: &Intents, outside: bool) {
    if intents.cancel_drag {
        app.cancel_drag();
        if app.erasing {
            app.wb.cancel_gesture();
        }
        app.erasing = false;
    }
    if intents.end_drag {
        // The reference skips short drags and point releases outside the
        // canvas. The owner keeps one step for any drag that changed an object.
        let short = intents.released.is_some_and(|r| !r.beyond_threshold);
        let keep_step = !(outside || short) || app.rules.every_drag_is_a_step;
        let dragged = app
            .drag
            .filter(|drag| !matches!(drag.hold(), Hold::Label { .. }))
            .map(|drag| drag.id());
        app.wb.end_drag(dragged, keep_step);
        app.drag = None;
        app.erasing = false;
        app.axis = None;
        app.rectangle = None;
    }
}

/// The release that ends a construction tool's press, at `pos` in the area.
fn release_tool(app: &mut App, t: &ViewTransform, pos: (f64, f64), reach: &hit::Reach) {
    if let Some(press) = app.tool_press.take() {
        app.release_tool(press, t, pos, reach);
    }
}

/// What `feed` saw of the primary button.
struct Fed {
    /// The position of the last primary press among the events.
    pressed: Option<egui::Pos2>,
    /// The modifiers held at that press.
    pressed_mods: egui::Modifiers,
    /// The last primary button event was a release.
    released: bool,
    /// The position of the last primary press that was the area's.
    owned: Option<egui::Pos2>,
    /// A primary release before any primary press of the frame.
    early_release: Option<egui::Pos2>,
    /// A primary release after the last primary press of the frame.
    late_release: Option<egui::Pos2>,
    /// The position of the last secondary press that was the area's.
    secondary: Option<egui::Pos2>,
}

/// Gives this frame's pointer events to the automaton, in order. Each press,
/// and each finger going down, is the area's when `owns` says so at its
/// position; any other press only moves the pointer.
fn feed(gesture: &mut Gesture, events: &[egui::Event], owns: impl Fn(egui::Pos2) -> bool) -> Fed {
    let mut fed = Fed {
        pressed: None,
        pressed_mods: egui::Modifiers::NONE,
        released: false,
        owned: None,
        early_release: None,
        late_release: None,
        secondary: None,
    };
    for event in events {
        match *event {
            egui::Event::PointerMoved(pos) => gesture.event(GestureEvent::Move {
                pos: pos.core(),
                id: MOUSE,
            }),
            egui::Event::PointerButton {
                pos,
                button,
                pressed: down,
                modifiers,
            } => {
                let primary = button == egui::PointerButton::Primary;
                if primary {
                    if down {
                        fed.pressed = Some(pos);
                        fed.pressed_mods = modifiers;
                        fed.late_release = None;
                    } else if fed.pressed.is_none() {
                        fed.early_release.get_or_insert(pos);
                    } else {
                        fed.late_release = Some(pos);
                    }
                    fed.released = !down;
                }
                let button = match button {
                    egui::PointerButton::Primary => Button::Primary,
                    egui::PointerButton::Secondary => Button::Secondary,
                    _ => Button::Other,
                };
                let core = pos.core();
                gesture.event(if !down {
                    GestureEvent::Up {
                        pos: core,
                        id: MOUSE,
                        button,
                    }
                } else if owns(pos) {
                    if primary {
                        fed.owned = Some(pos);
                        fed.secondary = None;
                    } else if button == Button::Secondary {
                        fed.secondary = Some(pos);
                        fed.pressed_mods = modifiers;
                    }
                    GestureEvent::Down {
                        pos: core,
                        id: MOUSE,
                        button,
                    }
                } else {
                    GestureEvent::Move {
                        pos: core,
                        id: MOUSE,
                    }
                });
            }
            egui::Event::PointerGone => gesture.event(GestureEvent::Gone),
            egui::Event::WindowFocused(false) => gesture.event(GestureEvent::FocusLost),
            egui::Event::Touch { id, phase, pos, .. } => {
                let phase = match phase {
                    egui::TouchPhase::Start => TouchPhase::Start,
                    egui::TouchPhase::Move => TouchPhase::Move,
                    egui::TouchPhase::End => TouchPhase::End,
                    egui::TouchPhase::Cancel => TouchPhase::Cancel,
                };
                gesture.touch(id.0, phase, phase == TouchPhase::Start && owns(pos));
            }
            _ => {}
        }
    }
    fed
}

/// EuclidianController.moveNumeric pauses the timer when the pointer first
/// changes the value, keeping the slider marked as playing for a later resume.
fn slider_pointer(app: &mut App, id: Id, t: &ViewTransform, at: (f64, f64), click: bool) {
    let c = app.wb.construction();
    let Some(slider) = c.slider_geometry(id, (t.xscale(), t.yscale()), |(x, y)| {
        t.world_to_screen(x, y)
    }) else {
        return;
    };
    let Some(value) = c.slider_pointer_value(id, slider.pointer(at), click) else {
        return;
    };
    if c.value(id) == Value::Number(value) {
        return;
    }
    let pause = c.animation_running() && c.animation(id).is_some_and(|animation| animation.playing);
    if click && !app.wb.gesture_open() {
        app.wb.begin_gesture();
    }
    if app.wb.set_number(id, value) && pause {
        app.wb.set_animation_running(false);
    }
}

fn toggle_checkbox(app: &mut App, id: Id) {
    let c = app.wb.construction();
    if let Value::Bool(value) = c.value(id) {
        if c.checkbox_position(id).is_some() {
            app.wb.set_boolean(id, !value);
        }
    }
}

/// A click on the drawing area, with the object under it.
fn click(app: &mut App, t: &ViewTransform, pos: (f64, f64), hit: Option<Id>) {
    if app.tool.tool() == Tool::Move {
        app.select_only(hit);
        // an update script of the checkbox may rebuild the construction
        let label = hit.map(|id| app.wb.construction().label(id).to_owned());
        if let Some(id) = hit.filter(|&id| !app.wb.construction().checkbox_style(id).fixed) {
            toggle_checkbox(app, id);
        }
        app.style_bar = false;
        // A click on an object runs its click script (`runScriptsIfNeeded`);
        // the script of an input box runs when its text is submitted.
        if let Some(label) = label.filter(|label| {
            let c = app.wb.construction();
            !app.modal() && c.id(label).is_some_and(|id| c.kind(id) != Kind::InputBox)
        }) {
            let _ = app.wb.click(&label, None);
        }
        return;
    }
    if app.editor_click(hit, t, pos) {
        return;
    }
    // A new point takes the position captured to the grid
    // (`transformCoords` in `updateNewPoint`).
    let world = app
        .snap(t.xscale(), t.yscale())
        .apply(t.screen_to_world(pos.0, pos.1));
    let hit_owned: Option<(String, Kind)> = hit.map(|id| {
        let c = app.wb.construction();
        (c.label(id).to_owned(), c.kind(id))
    });
    let outcome = {
        let c = app.wb.construction();
        app.tool.click(
            hit_owned.as_ref().map(|(l, k)| (l.as_str(), *k)),
            world,
            &|l| c.id(l).is_some(),
        )
    };
    app.apply_outcome(outcome);
}

use geo_app_core::tools::freehand::MAX_STROKE_SAMPLES as MAX_PEN_SAMPLES;

fn add_pen_sample(samples: &mut Vec<(f64, f64)>, t: &ViewTransform, (x, y): (f64, f64)) {
    if samples.len() == MAX_PEN_SAMPLES {
        return;
    }
    let (wx, wy) = t.screen_to_world(x, y);
    if samples.last().is_none_or(|&(last_x, last_y)| {
        let (last_x, last_y) = t.world_to_screen(last_x, last_y);
        (x - last_x).hypot(y - last_y) >= 1.0
    }) {
        samples.push((wx, wy));
    }
}

#[cfg(test)]
#[test]
fn closing_pen_frame_limits_repeated_presses_at_one_position() {
    let start = pos2(100.0, 100.0);
    let end = pos2(120.0, 100.0);
    let mut events = Vec::new();
    for _ in 0..20 {
        for (pos, pressed) in [(start, true), (end, false)] {
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    let mut samples = Vec::new();
    let t = Camera::STANDARD.transform(400.0, 300.0);
    let strokes = feed_pen(
        &mut samples,
        &t,
        &events,
        |_| true,
        |pos| (f64::from(pos.x), f64::from(pos.y)),
    );
    assert_eq!(strokes.len(), STARTS + 1);
    assert!(strokes.iter().all(|stroke| stroke.len() == 2));
    assert!(samples.is_empty());
}

fn feed_pen(
    samples: &mut Vec<(f64, f64)>,
    t: &ViewTransform,
    events: &[egui::Event],
    owns: impl Fn(egui::Pos2) -> bool,
    local: impl Fn(egui::Pos2) -> (f64, f64),
) -> Vec<Vec<(f64, f64)>> {
    // One stroke may already be in flight, in addition to the frame's starts.
    let mut completed = Vec::new();
    for event in events {
        match *event {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                ..
            } if owns(pos) => {
                samples.clear();
                add_pen_sample(samples, t, local(pos));
            }
            egui::Event::PointerMoved(pos) if !samples.is_empty() => {
                add_pen_sample(samples, t, local(pos));
            }
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                ..
            } if !samples.is_empty() => {
                add_pen_sample(samples, t, local(pos));
                completed.push(std::mem::take(samples));
                if completed.len() == STARTS + 1 {
                    break;
                }
            }
            egui::Event::PointerGone | egui::Event::WindowFocused(false) => samples.clear(),
            _ => {}
        }
    }
    completed
}

fn finish_pen_stroke(app: &mut App, samples: Vec<(f64, f64)>) {
    use std::fmt::Write as _;
    let c = app.wb.construction();
    let label = geo_app_core::labels::next_label(Kind::PenStroke, |label| c.id(label).is_some());
    let mut line = format!("{label} = PenStroke(");
    for (i, (x, y)) in samples.into_iter().enumerate() {
        if i != 0 {
            line.push_str(", ");
        }
        let _ = write!(line, "({x}, {y})");
    }
    line.push(')');
    app.apply_outcome(crate::tools::Outcome::Run(vec![line]));
}

const MAX_LIST_TOOL_MEMBERS: usize = 256;
const MAX_LIST_TOOL_WORK: usize = 4096;

/// The visible objects the selection rectangle encloses (`HitDetector
/// .setHits(rect)`), in construction order, leaving the lists out; `None`
/// when the work runs out or more than `MAX_LIST_TOOL_MEMBERS` lie inside.
fn rectangle_list_hits(
    app: &App,
    selection: &geo_app_core::rectangle::Selection,
    t: &ViewTransform,
    work_left: &mut usize,
) -> Option<Vec<Id>> {
    let c = app.wb.construction();
    let palette = app.wb.palette();
    let bounds = selection.bounds();
    let mut hits = Vec::new();
    for id in c.ids() {
        *work_left = work_left.checked_sub(1)?;
        if c.kind(id) != Kind::List
            && app.wb.is_drawn(id)
            && geo_app_core::rectangle::encloses(c, &palette, id, t, bounds, work_left)?
        {
            hits.push(id);
            if hits.len() > MAX_LIST_TOOL_MEMBERS {
                return None;
            }
        }
    }
    Some(hits)
}

fn create_list(app: &mut App, mut ids: Vec<Id>, mut work_left: usize) {
    use geo_kernel::Def;
    if !(2..=MAX_LIST_TOOL_MEMBERS).contains(&ids.len()) {
        return;
    }
    let c = app.wb.construction();
    use geo_kernel::algo::polygon::PolygonDef;
    let selected: std::collections::BTreeSet<_> = ids.iter().copied().collect();
    let Some(mut parents) = app.wb.selected_polygon_outputs(&selected, &mut work_left) else {
        return;
    };
    for &id in &ids {
        match c.def(id) {
            Def::Segment(a, b) | Def::Polygon(PolygonDef::Regular { a, b, .. }) => {
                parents.extend([a, b]);
            }
            Def::Polygon(PolygonDef::Polygon(list) | PolygonDef::PolyLine(list)) => {
                let vertices = c.list(list);
                let Some(left) = work_left.checked_sub(vertices.len()) else {
                    return;
                };
                work_left = left;
                parents.extend(vertices.iter().copied().filter(|id| selected.contains(id)));
            }
            _ => {}
        }
    }
    ids.retain(|id| !parents.contains(id));
    if ids.len() < 2 || ids.iter().map(|&id| c.label(id).len()).sum::<usize>() > 16384 {
        return;
    }
    ids.sort_unstable_by_key(|&id| c.drawing_order(id));
    let label = geo_app_core::labels::next_label(Kind::List, |label| c.id(label).is_some());
    let members = ids
        .iter()
        .map(|&id| c.label(id))
        .collect::<Vec<_>>()
        .join(", ");
    app.apply_outcome(crate::tools::Outcome::Run(vec![format!(
        "{label} = {{{members}}}"
    )]));
}

fn editable_input_box(c: &geo_kernel::Construction, id: Id) -> Option<Id> {
    let geo_kernel::Def::InputBox(Some(link)) = c.def(id) else {
        return None;
    };
    (matches!(
        c.def(link),
        geo_kernel::Def::Number(_) | geo_kernel::Def::Angle(_) | geo_kernel::Def::Boolean(_)
    ) || c.is_independent_text(link))
    .then_some(link)
}

fn input_box_rect(c: &geo_kernel::Construction, id: Id, canvas: Rect) -> Rect {
    let [x, y, width, height] = c.input_box_rect(id).map(|v| v as f32);
    Rect::from_min_size(canvas.min + vec2(x, y), vec2(width, height))
}

fn input_box_name(c: &geo_kernel::Construction, id: Id) -> &str {
    let caption = c.input_box_caption(id);
    if caption.is_empty() {
        c.label(id)
    } else {
        caption
    }
}

fn commit_input_box(wb: &mut crate::workbench::Workbench, label: &str, text: &str) {
    let c = wb.construction();
    let Some((id, link)) = c
        .id(label)
        .and_then(|id| Some((id, editable_input_box(c, id)?)))
    else {
        return;
    };
    if text == c.input_box_value_text(id) {
        return;
    }
    match c.def(link) {
        geo_kernel::Def::Number(_) => {
            if let Some(value) = geo_app_core::app::parse_number(text) {
                wb.set_number(link, value);
            }
        }
        geo_kernel::Def::Angle(_) => {
            if let Some(value) = geo_app_core::app::parse_number(text.trim().trim_end_matches('°'))
            {
                wb.set_number(link, value.to_radians());
            }
        }
        geo_kernel::Def::Boolean(_) => {
            if let Ok(value) = text.trim().parse::<bool>() {
                wb.set_boolean(link, value);
            }
        }
        _ => {
            let literal = geo_kernel::script::text::literal(text);
            let _: Result<(), _> = wb.run_line(&format!("{} = {literal}", c.label(link)));
        }
    }
    // The submitted text is `%0` of the click script (`GeoInputBox.textSubmitted`).
    let _ = wb.click(label, Some(text));
}

// Bound the work of editing and laying out a draft. Long stored values
// keep their preview and may be edited through the algebra panel.
const MAX_INPUT_BOX_EDIT_CHARS: usize = 16_384;

fn input_box_editor(
    app: &mut App,
    ui: &mut Ui,
    canvas: Rect,
    painted_input_boxes: &[(Id, geo_app_core::geom::Rect)],
    clicked: Option<Option<Id>>,
    presses: &[Option<egui::Pos2>; STARTS],
) {
    let mut draft = app.input_box_edit.take();
    if app.tool.tool() != Tool::Move {
        if let Some(edit) = draft.filter(|edit| edit.changed) {
            app.wb
                .run_grouped(|wb| commit_input_box(wb, &edit.label, &edit.text));
        }
        return;
    }

    let c = app.wb.construction();
    let active = draft
        .as_ref()
        .and_then(|edit| c.id(&edit.label))
        .filter(|&id| editable_input_box(c, id).is_some());
    let unpainted = active
        .filter(|id| !painted_input_boxes.iter().any(|(painted, _)| painted == id))
        .map(|id| (id, input_box_rect(c, id, canvas).core()));
    let next = clicked
        .flatten()
        .filter(|&id| app.wb.is_drawn(id) && editable_input_box(c, id).is_some());
    let tab = active.is_some() && ui.input(|i| i.key_pressed(egui::Key::Tab));
    let enter = active.is_some() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut focused = None;
    let mut submitted = None;

    // Register the edit widget in the same position in egui's tab order
    // as its idle widget. Keep the old editor alive for this input frame
    // so that text received with a click is applied before the click commits it.
    for &(id, rect) in painted_input_boxes.iter().chain(unpainted.iter()) {
        if editable_input_box(c, id).is_none() {
            continue;
        }
        let field = ui.scope_id().with(("canvas_input_box", id.index()));
        if Some(id) == active {
            let mut edit = draft.take().unwrap();
            let rect = rect.egui();
            if edit.request_focus {
                // The widget ID can be reused by a later editing session.
                egui::TextEdit::store_state(ui.ctx(), field, Default::default());
            }
            let put = |ui: &mut Ui, text: &mut String| {
                ui.put(
                    rect,
                    egui::TextEdit::singleline(text)
                        .id(field)
                        .char_limit(MAX_INPUT_BOX_EDIT_CHARS)
                        .desired_width(rect.width())
                        .min_size(rect.size()),
                )
            };
            let visible = unpainted.is_none();
            // TextEdit normally handles pointer blur before reading its input
            // events. Let it consume the frame's text first and blur it below.
            let pointer = ui.input(|i| i.pointer.any_pressed() || i.pointer.any_click());
            let previous = pointer.then(|| {
                ui.ctx().options_mut(|options| {
                    std::mem::replace(
                        &mut options.input_options.surrender_focus_on,
                        egui::SurrenderFocusOn::Never,
                    )
                })
            });
            let widget = if visible {
                let widget = put(ui, &mut edit.text);
                widget.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::TextInput, true, input_box_name(c, id))
                });
                widget
            } else {
                ui.scope(|ui| {
                    ui.set_opacity(0.0);
                    put(ui, &mut edit.text)
                })
                .inner
            };
            if let Some(previous) = previous {
                ui.ctx().options_mut(|options| {
                    options.input_options.surrender_focus_on = previous;
                });
            }
            edit.changed |= widget.changed();
            if edit.request_focus && visible {
                widget.request_focus();
                let mut state = egui::TextEdit::load_state(ui.ctx(), field).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::select_all_str(&edit.text)));
                egui::TextEdit::store_state(ui.ctx(), field, state);
            }
            // An outside press ends the edit even when the gesture turns
            // into a drag. The widget has already read the frame's text.
            let pressed_elsewhere = presses.iter().flatten().any(|&pos| !rect.contains(pos));
            if !visible
                || pressed_elsewhere
                || clicked.is_some_and(|hit| hit != Some(id))
                || widget.lost_focus()
                || widget.clicked_elsewhere()
                || tab
                || (widget.has_focus() && enter)
            {
                submitted = edit.changed.then_some(edit);
                if !tab {
                    widget.surrender_focus();
                }
                ui.ctx().request_repaint();
            } else {
                edit.request_focus = false;
                app.input_box_edit = Some(edit);
            }
        } else {
            let widget = ui.interact(rect.egui(), field, egui::Sense::focusable_noninteractive());
            widget.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, input_box_name(c, id))
            });
            if widget.has_focus() {
                focused = Some(id);
            }
        }
    }

    if let Some(edit) = submitted {
        app.wb
            .run_grouped(|wb| commit_input_box(wb, &edit.label, &edit.text));
    }
    if app.input_box_edit.is_none() {
        if let Some(id) = next.or(focused) {
            let c = app.wb.construction();
            let text = c.input_box_value_text(id);
            if text.char_indices().nth(MAX_INPUT_BOX_EDIT_CHARS).is_some() {
                ui.ctx().memory_mut(|memory| {
                    memory.surrender_focus(ui.scope_id().with(("canvas_input_box", id.index())));
                });
                return;
            }
            app.input_box_edit = Some(InputBoxEdit {
                label: c.label(id).to_owned(),
                text: text.into_owned(),
                request_focus: true,
                changed: false,
            });
            ui.ctx().request_repaint();
        }
    }
}

/// The world position of a picked point.
fn pick_position(app: &App, pick: &Pick) -> Option<(f64, f64)> {
    let c = app.wb.construction();
    match c.value(c.id(pick.label())?) {
        geo_kernel::kernel::Value::Point { x, y } => Some((x, y)),
        _ => None,
    }
}

/// New points picked so far, and the object the tool is about to make,
/// drawn from the first pick to the pointer, in the object's own style
/// (spec E7). The free end jumps onto a point under the pointer, by the
/// rule a click uses (spec E6).
fn fills_polygon_preview(tool: Tool, points: usize) -> bool {
    points >= 3 && (tool != Tool::RigidPolygon || points <= 48)
}

#[test]
fn rigid_polygon_preview_bounds_ear_clipping() {
    assert!(fills_polygon_preview(Tool::RigidPolygon, 48));
    assert!(!fills_polygon_preview(Tool::RigidPolygon, 49));
    assert!(fills_polygon_preview(Tool::Polygon, 49));
}

fn preview(
    app: &App,
    painter: &egui::Painter,
    rect: Rect,
    t: &ViewTransform,
    pointer: Option<egui::Pos2>,
) {
    let screen = |(x, y): (f64, f64)| {
        let (sx, sy) = t.world_to_screen(x, y);
        rect.min + vec2(sx as f32, sy as f32)
    };
    if let Some(p) = pointer.filter(|p| rect.contains(*p)) {
        let local = ((p.x - rect.min.x) as f64, (p.y - rect.min.y) as f64);
        let reach = hit::Reach::of(&app.metrics, false);
        if let Some(center) = app.radius_drag_preview(local, &reach) {
            let from = screen(center);
            let stroke = Stroke::new(draw::CURVE_WIDTH, theme::CURVE);
            painter.circle_stroke(from, (p - from).length(), stroke);
            return;
        }
    }
    let picks = app.tool.picks();
    if picks.is_empty() {
        return;
    }
    let pointer = pointer.filter(|p| rect.contains(*p)).map(|p| {
        let local = ((p.x - rect.min.x) as f64, (p.y - rect.min.y) as f64);
        let (x, y) = app.preview_end(t, local, &hit::Reach::of(&app.metrics, false));
        rect.min + vec2(x as f32, y as f32)
    });
    if matches!(app.tool.tool(), Tool::Polygon | Tool::RigidPolygon) {
        // The sides so far and the one following the pointer, lightly filled.
        let mut pts: Vec<egui::Pos2> = picks
            .iter()
            .filter_map(|p| pick_position(app, p).map(screen))
            .collect();
        pts.extend(pointer);
        if fills_polygon_preview(app.tool.tool(), pts.len()) {
            let tris: Vec<(f64, f64)> = pts.iter().map(|p| (p.x as f64, p.y as f64)).collect();
            let mut mesh = egui::Mesh::default();
            for &p in &pts {
                mesh.colored_vertex(p, theme::POLYGON.gamma_multiply(0.1));
            }
            for [a, b, c] in crate::shape::triangulate(&tris) {
                mesh.add_triangle(a as u32, b as u32, c as u32);
            }
            painter.add(egui::Shape::mesh(mesh));
        }
        let stroke = Stroke::new(draw::CURVE_WIDTH, theme::POLYGON);
        painter.add(egui::Shape::line(pts, stroke));
        return;
    }
    let (Some(to), [first]) = (pointer, picks) else {
        return;
    };
    let Some(from) = pick_position(app, first).map(screen) else {
        return;
    };
    let stroke = Stroke::new(draw::CURVE_WIDTH, theme::CURVE);
    let d = to - from;
    match app.tool.tool() {
        Tool::Segment | Tool::Vector => {
            painter.line_segment([from, to], stroke);
        }
        Tool::Line | Tool::Ray if d.length() > 0.5 => {
            let far = d / d.length() * (rect.width() + rect.height());
            let start = if app.tool.tool() == Tool::Line {
                from - far
            } else {
                from
            };
            painter.line_segment([start, from + far], stroke);
        }
        Tool::Circle => {
            painter.circle_stroke(from, d.length(), stroke);
        }
        _ => {}
    }
}

/// The buttons over the drawing area and the tool hint.
fn overlay(app: &mut App, ui: &mut Ui, rect: Rect, w: f64, h: f64, cam: &mut Camera) {
    app.overlays.clear();
    style_bar(app, ui, rect, cam);
    let right = rect.right() - 35.0;
    let bottom = rect.bottom() - 33.0;
    // The home button sits above the others and shows only while the view
    // is not the standard one (`ZoomController`: `onHomePressed` is offered
    // when `!isStandardView()`).
    let home = !cam.is_standard();
    let mut buttons = Vec::new();
    if home {
        buttons.push((Icon::Home, text::label(Label::StandardView)));
    }
    buttons.extend([
        (Icon::Fit, text::label(Label::ShowAllObjects)),
        (Icon::ZoomIn, text::label(Label::ZoomIn)),
        (Icon::ZoomOut, text::label(Label::ZoomOut)),
        (Icon::Fullscreen, text::label(Label::Fullscreen)),
    ]);
    // The play button of the reference sits in the lower left corner while
    // a slider animates (`needToShowAnimationButton`): it pauses and plays.
    if app.wb.has_animation() && app.wb.active_view() == app.view_at() {
        let running = app.wb.is_animating();
        if crate::play_button::in_drawing(ui, &mut app.overlays, rect, running) {
            app.wb.set_animation_running(!running);
        }
    }
    let n = buttons.len();
    for (i, (icon, tip)) in buttons.into_iter().enumerate() {
        let center = pos2(right, bottom - 44.0 * (n - 1 - i) as f32);
        if !floating::round_button(ui, &mut app.overlays, tip, center, icon, true, tip).clicked() {
            continue;
        }
        match icon {
            // Zoom to fit (`onZoomToFitPressed`): the drawn shapes' bounds
            // with 3 per cent free, no ratio kept, and a stored undo step
            // (`setViewShowAllObjects(true, ...)`).
            Icon::Fit => {
                let t = cam.transform(w, h);
                if let Some(fit) = Camera::fit_drawn_of(
                    app.wb.construction(),
                    &t,
                    (w, h),
                    app.rules.scale_limits,
                    |id| app.wb.in_current_view(id),
                ) {
                    let before = *cam;
                    *cam = fit;
                    app.wb.set_camera(*cam);
                    app.wb.record_view_step(before);
                }
            }
            // The zoom buttons (`zoomInOut`): x1.5 about the centre, never
            // an undo step.
            Icon::ZoomIn => {
                cam.zoom_at(ZOOM_BUTTON, 0.5 * w, 0.5 * h, w, h, app.rules.scale_limits)
            }
            Icon::ZoomOut => cam.zoom_at(
                1.0 / ZOOM_BUTTON,
                0.5 * w,
                0.5 * h,
                w,
                h,
                app.rules.scale_limits,
            ),
            // The standard view (`onHomePressed`), stored as a step.
            Icon::Home => {
                let before = *cam;
                *cam = Camera::STANDARD;
                app.wb.set_camera(*cam);
                app.wb.record_view_step(before);
            }
            _ => {
                let full = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
        }
    }
    // The hint of the move tool is for a pointer that cannot hover; any
    // other tool shows its hint with a button that leaves it.
    let other_tool = app.tool.tool() != Tool::Move;
    if app.wb.active_view() != app.view_at() {
        return;
    }
    let tip = other_tool || !app.metrics.hover;
    if let Some(notice) = app.wb.notice.clone() {
        let lift = if tip { 66.0 } else { 0.0 };
        if floating::snackbar(ui, &mut app.overlays, rect, &notice, lift) {
            app.wb.notice = None;
        }
    }
    if tip {
        let close = floating::tool_tip(
            ui,
            &mut app.overlays,
            rect,
            app.tool.caption(),
            app.tool.help(),
            other_tool,
        );
        if other_tool {
            if let Some(e) = app.tool_error.clone() {
                floating::hint_pill(ui, &mut app.overlays, rect, &e, theme::ERROR, 1.0);
            }
        }
        if close.is_some_and(|c| c.clicked()) {
            app.leave_tool();
        }
    }
}

/// The toggle in the top right corner and, when open, the bar with the view
/// settings to its left.
fn style_bar(app: &mut App, ui: &mut Ui, rect: Rect, cam: &mut Camera) {
    if !app.wb.allows_style_bars() {
        return;
    }
    let toggle = Rect::from_min_size(pos2(rect.right() - 44.0, rect.top()), vec2(44.0, 40.0));
    // The toggle sits in the title bar of the reference, so without title
    // bars there is no toggle and the style bar stays open.
    let open = if app.wb.shows_title_bars() {
        let response = floating::square_button(
            ui,
            &mut app.overlays,
            "style_bar",
            toggle,
            Icon::StyleBar,
            app.style_bar,
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, text::label(Label::StyleBar))
        });
        if response.on_hover_text("Pasek stylu").clicked() {
            app.style_bar = !app.style_bar;
        }
        app.style_bar
    } else {
        true
    };
    if !open {
        return;
    }
    if let Some(id) = app
        .wb
        .selected
        .filter(|&id| app.wb.construction().exists(id))
    {
        let r = Rect::from_min_size(
            pos2(toggle.left() - 4.0 * 44.0 - 6.0, rect.top()),
            vec2(44.0, 40.0),
        );
        let response = floating::square_button(
            ui,
            &mut app.overlays,
            "object_properties_button",
            r,
            Icon::Kebab,
            false,
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, crate::properties::TITLE)
        });
        if response.on_hover_text(crate::properties::TITLE).clicked() {
            crate::properties::open(app, id);
        }
    }
    let items = [
        (Icon::Axes, text::label(Label::Axes), app.decor.axes),
        (Icon::Grid, text::label(Label::Grid), app.decor.grid),
        (Icon::Home, text::label(Label::StandardView), false),
    ];
    for (i, (icon, tip, on)) in items.into_iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(
                toggle.left() - 44.0 * (items.len() - i) as f32 - 6.0,
                rect.top(),
            ),
            vec2(44.0, 40.0),
        );
        let response = floating::square_button(ui, &mut app.overlays, tip, r, icon, on);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tip));
        if response.on_hover_text(tip).clicked() {
            match icon {
                Icon::Axes => app.set_decor_as_step(geo_app_core::app::Decor {
                    axes: !app.decor.axes,
                    ..app.decor
                }),
                Icon::Grid => app.set_decor_as_step(geo_app_core::app::Decor {
                    grid: !app.decor.grid,
                    ..app.decor
                }),
                // The standard view, stored as a step like the home button
                // over the drawing (`setStandardView(true)`).
                _ => {
                    let before = *cam;
                    *cam = Camera::STANDARD;
                    app.wb.set_camera(*cam);
                    app.wb.record_view_step(before);
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
fn canvas_remaining_pen_sample_count_is_bounded() {
    let mut samples = Vec::new();
    let view = ViewTransform::new(
        geo_kernel::svg::View {
            xmin: -5.0,
            ymin: -5.0,
            xmax: 5.0,
            ymax: 5.0,
        },
        600.0,
        400.0,
    );
    for i in 0..(MAX_PEN_SAMPLES * 3) {
        add_pen_sample(&mut samples, &view, (i as f64, 0.0));
    }
    assert_eq!(samples.len(), MAX_PEN_SAMPLES);
}
