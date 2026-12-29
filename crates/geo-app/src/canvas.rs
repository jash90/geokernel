// Parts of this file (the sampling, smoothing and scaling of the pen) are
// translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianPen.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianView.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLocusStroke.java
//   source/shared/common/src/main/java/org/geogebra/common/util/Smoothing.java
//   source/shared/common/src/main/java/org/geogebra/common/util/DoubleUtil.java
//   source/shared/canvas-base/src/main/java/org/geogebra/common/awt/GPoint2D.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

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
use geo_app_core::toolpress::AxisToMove;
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
    app.script_zoom = None;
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
        // After closing Properties, a second arrow must still move the
        // selected objects. Leave Tab and Escape to focus navigation.
        if focus.has_focus() {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    focus.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        tab: false,
                        escape: false,
                    },
                );
            });
        }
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
    // The pen's eraser takes the moves of the first 100 ms after its press
    // too: the reference asks for no dragging delay in a pen mode
    // (`Gesture::set_pen_mode`).
    gesture.set_pen_mode(app.tool.tool() == Tool::PenStroke);
    let fed = ui.input(|i| {
        gesture.begin_frame(i.time);
        feed(&mut gesture, &i.events, rect, owns)
    });
    if w < 1.0 || h < 1.0 {
        // Nothing can be pressed on an area this small; a press held when
        // it shrank ends as a cancel.
        let intents = gesture.cancel();
        app.gesture = gesture;
        app.overlays.clear();
        end_drag(app, &intents);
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
                if request == Some(ViewRequest::Standard) {
                    app.wb.moves_to_standard_view(before);
                }
                app.wb.set_camera(now);
                app.wb.record_view_step(before);
            }
        }
    }
    forget_rebuilt(app, &mut gesture);
    let mut cam = app.camera.unwrap_or(Camera::STANDARD);
    // A view whose bounds are fixed (`isZoomable` is false) does not zoom.
    let zoomable = app.wb.view_bounds().is_none();
    // A camera that a script set or an undo or redo step restored becomes
    // the view this frame starts from.
    let factor_zoom = app.wb.take_factor_zoom();
    let time = ui.input(|input| input.time);
    if let Some(restored) = app.take_script_view() {
        if factor_zoom && restored != cam {
            app.script_zoom = Some((cam, restored, time));
        } else {
            app.script_zoom = None;
            cam = restored;
        }
        app.view_gesture = Default::default();
        app.pinching = false;
    }
    if let Some((from, to, start)) = app.script_zoom {
        let interrupted = fed.owned.is_some()
            || fed.secondary.is_some()
            || request.is_some()
            || ui.input(|input| {
                input
                    .events
                    .iter()
                    .any(|e| matches!(e, egui::Event::MouseWheel { .. }))
            });
        // CoordSystemAnimationD uses a 10 ms timer for four factor steps.
        let part = ((time - start) / 0.01).floor() / 4.0;
        if !zoomable {
            app.script_zoom = None;
        } else if part >= 1.0 || interrupted {
            cam = to;
            app.script_zoom = None;
        } else {
            let xscale = egui::lerp(from.xscale..=to.xscale, part);
            let yscale = egui::lerp(from.yscale..=to.yscale, part);
            cam = Camera {
                cx: egui::lerp(from.cx * from.xscale..=to.cx * to.xscale, part) / xscale,
                cy: egui::lerp(from.cy * from.yscale..=to.cy * to.yscale, part) / yscale,
                xscale,
                yscale,
            };
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(10));
        }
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
    // pointer while that is over the drawing; a horizontal scroll zooms
    // as a wheel event of its own; Alt strengthens the zoom
    // (`wrapMouseWheelMoved`).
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
                    n += camera::wheel_notches(
                        unit == egui::MouseWheelUnit::Line,
                        delta.y as f64,
                        delta.x as f64,
                    );
                    // The signed count of the events that zoom: only their
                    // sign decides in or out for the reference app.
                    e += camera::wheel_events(delta.y as f64, delta.x as f64);
                    alt |= modifiers.alt;
                }
            }
            (n, e, alt)
        })
    } else {
        (0.0, 0.0, false)
    };
    let wheel = if zoomable && (notches != 0.0 || events != 0.0) {
        camera::wheel_zoom_factor(app.rules.wheel_zoom_fixed_per_event, notches, events, alt)
    } else {
        1.0
    };
    // A trackpad's pinch does nothing: the desktop's view has no listener
    // of the platform's magnification (`EuclidianControllerD` only listens
    // to the mouse and its wheel). Two touch pointers pinch under the
    // fingers.
    let mut zoomed = wheel != 1.0;
    // A zoom by the wheel or the keys marks the document at once, also
    // while its undo step waits (`EuclidianController.wheelZoom`,
    // `GlobalKeyDispatcher` call `setUnsaved`).
    if zoomed || app.key_zoom.is_some() {
        app.wb.mark_unsaved();
    }

    // The zoom the keyboard asked for (Ctrl + plus / minus, spec D14):
    // about the last pointer position, by the wheel factor.
    if let Some(f) = app.key_zoom.take() {
        if zoomable {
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
            app.wb.view_animated();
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
        if let (Some(target), Some(pair)) = (target.as_mut(), latest) {
            if target.moves_geometry() && !app.wb.gesture_open() {
                app.wb.begin_drag(None);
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
        app.wb.view_moved();
    }
    if zoomable && !pinching && zoomed {
        let center = response.hover_pos().unwrap_or(rect.center());
        let (sx, sy) = to_local(center);
        cam.zoom_at(wheel, sx, sy, w, h, app.rules.scale_limits);
    }
    if pinching {
        zoomed = false;
    }

    // A press on a control is one of the Move tool
    // (`wrapMousePressed`: `setMoveModeForFurnitures`).
    if let Some(pos) = fed.owned.or(fed.secondary) {
        let seen = app.view.filter(|(r, _)| r.contains(pos.core()));
        let (r, pt) = seen.unwrap_or_else(|| (rect.core(), cam.transform(w, h)));
        let at = pos - r.min.egui();
        let at = (f64::from(at.x), f64::from(at.y));
        let reach = hit::Reach::of(&app.metrics, gesture.touch_press());
        let tool = app.tool.tool();
        let c = app.wb.construction();
        let shown = |id| app.wb.is_drawn(id) && app.wb.selection_allowed(id);
        let list = crate::drop_down::box_at(app, pos);
        // HitDetector.getHitButton takes the last button at the press.
        // AppD queues its click script before the controller deals with
        // the active tool. Workbench delivers this after drawing the frame.
        let button = if fed.owned.is_some() && list.is_none() && app.wb.has_scripts() {
            let palette = app.wb.palette();
            c.ids()
                .filter(|&id| c.kind(id) == Kind::Button && shown(id))
                .filter(|&id| {
                    let look = geo_app_core::widget::Look::of(c, palette.imported_style(id), id);
                    let [x, y, width, height] = look.screen_rect(c, id, &pt);
                    (x..x + width).contains(&at.0) && (y..y + height).contains(&at.1)
                })
                .last()
        } else {
            None
        };
        // the dialog that is open keeps what was entered
        if tool != Tool::Move
            && app.tool.control_request().is_none()
            && interact::pressed_control(c, &pt, at, &reach, shown, list, |accept| {
                [app.label_at(at), app.text_at(at, None, accept)]
            })
            .is_some_and(|id| interact::leaves_tool(c, id, tool))
        {
            app.select_tool(Tool::Move);
            // Taking back an unfinished tool use rebuilds the construction
            // before the press takes hold of anything.
            forget_rebuilt(app, &mut gesture);
        }
        if let Some(id) = button {
            run_button_script(app, ui, id);
        }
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
        // the freehand tools draw with the secondary button too
        // (`EuclidianPen.isErasingEvent`: not for freehand)
        let secondary = tool != Tool::PenStroke;
        let (strokes, time) = ui.input(|i| {
            (
                feed_pen(
                    (&mut app.pen_samples, &mut app.pen_started),
                    &t,
                    (&i.events, i.time),
                    secondary,
                    owns,
                    to_local,
                ),
                i.time,
            )
        });
        for (samples, started) in strokes {
            if tool == Tool::PenStroke {
                finish_pen_stroke(app, samples, started, time);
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
    // The axes under a press of the move tool; a label comes before them.
    let axis_to_move = |app: &App, pt: &ViewTransform, pos: (f64, f64)| {
        let free = move_tool && app.label_at(pos).is_none();
        free.then(|| app.axis_to_move(pt, pos, &press_reach))
            .flatten()
    };
    // What a press of the move tool at `pos` (in the area as it was, with
    // the transform `pt`) takes hold of.
    let target = |app: &App, pt: &ViewTransform, pos: (f64, f64)| -> Target {
        if let Some(AxisToMove::Alone(_)) = axis_to_move(app, pt, pos) {
            // a finger reaches no farther than the axis
            return Target::Nothing;
        }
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
    let earlier_vector = app.press_vector;
    let tap_before_press = fed.pressed.is_some() && !fed.released;
    if let Some(pos) = fed.pressed {
        app.press_slider = None;
        app.press_vector = None;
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
    // A primary press on the box of a drop-down list opens or closes its
    // options in every tool and selects the list; the tool does not see the
    // press (`wrapMousePressed`: `getComboBoxHit`, `clearSelections`,
    // `onMouseDown`).
    if fed.owned.is_some() || fed.secondary.is_some() {
        app.press_drop_down = false;
    }
    if let Some(id) = fed.owned.and_then(|pos| crate::drop_down::box_at(app, pos)) {
        app.press_drop_down = true;
        app.tool.reset();
        app.select_only(Some(id));
        crate::drop_down::toggle(app, id);
    }
    let owned = fed.owned.filter(|_| !app.press_drop_down);
    if let (true, Some(pos)) = (press_tool, owned) {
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
        if let Some(pos) = owned {
            let ((sx, sy), pt) = at_press(app, pos);
            let c = app.wb.construction();
            let hit = hit::pick(c, &pt, (sx, sy), &press_reach, None, |id| {
                shown(app, id) && (app.rotation_center.is_some() || c.kind(id) == Kind::Point)
            });
            // `rotationLastAngle` reads the press captured to the grid
            // (`transformCoords`).
            let at = app
                .snap(pt.xscale(), pt.yscale())
                .capture(pt.screen_to_world(sx, sy), (0.0, 0.0));
            app.press_rotation = app.rotation_press(hit, at);
        }
    }
    let mut fixed_checkbox = None;
    let mut pressed_vector = None;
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
    let earlier_adds = app.press_adds;
    if fed.owned.is_some() || fed.secondary.is_some() {
        // `handleMousePressedForMoveMode` returns at once then
        app.press_adds = move_tool && fed.owned.is_some() && fed.pressed_mods.command;
        app.press_multiple &= !app.press_adds;
        app.press_object = false;
        app.press_secondary = fed.secondary.is_some();
        app.press_alt = fed.pressed_mods.alt;
        app.press_shift = shift;
    }
    // a secondary press in the move tool presses as the primary one: its drag
    // moves what it is on, or draws a selection rectangle
    // (`wrapMouseDraggedND`: "allow right mouse button to drag points")
    if let (true, Some(pos)) = (move_tool && !app.press_adds, owned.or(fed.secondary)) {
        app.press_multiple = !modifiers_pan && press_on_selection(app, pos);
        if !app.press_multiple {
            app.property_selection.clear();
        }
        let (local, pt) = at_press(app, pos);
        if app.label_at(local).is_some() {
            app.press_object = true;
        } else if let Target::Object(id) = target(app, &pt, local) {
            app.press_object = true;
            if !app.press_multiple {
                app.select_only(Some(id));
            }
            if !modifiers_pan {
                let c = app.wb.construction();
                if c.kind(id) == Kind::Number || hit::is_slider(c, id) {
                    app.press_slider =
                        Drag::slider(c, id, &pt, local, &press_reach, owned.is_none());
                } else if owned.is_some()
                    && c.checkbox_style(id).fixed
                    && c.checkbox_position(id).is_some()
                {
                    fixed_checkbox = Some(id);
                } else if owned.is_some() && !app.press_multiple && c.kind(id) == Kind::Vector {
                    let snap = app.snap(pt.xscale(), pt.yscale());
                    let press = pt.screen_to_world(local.0, local.1);
                    pressed_vector = Some((id, snap.capture(press, (0.0, 0.0))));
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
        input_box_editor(app, ui, rect, &t, &boxes, Some(None), &starts);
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
    // So does a press that gives a vector its start point, before it drags
    // and also when it does not.
    let apply_vector_press = |app: &mut App| {
        if let Some((id, press)) = pressed_vector {
            app.press_vector = app.wb.press_vector(id, press);
        }
    };
    if fed.early_release.is_none() {
        apply_slider_press(app);
        apply_vector_press(app);
    }

    // Which axis the press sits on, within the press's reach
    // (`HitDetector.addXAxis` / `addYAxis`: `< threshold`).
    let ratio_locked = geo_app_core::options::Plane::of(app.wb.options())
        .ratio
        .is_some();
    let axis_under = |app: &App, pt: &ViewTransform, at: (f64, f64), rescale: bool| {
        let options = app.wb.options();
        let plane = geo_app_core::options::Plane::of(options);
        let font = crate::describe::font_size();
        let [near_x, near_y] = plane.axis_distances(pt, font, at, press_reach.threshold);
        let [show_x, show_y] = plane.shown_axes();
        let selectable =
            |shown, option: Opt| !rescale || (app.decor.axes && shown && option.is_on(options));
        let x = near_x.filter(|_| selectable(show_x, Opt::XSelectable));
        let y = near_y.filter(|_| selectable(show_y, Opt::YSelectable));
        match (x, y) {
            (None, None) => None,
            (Some(_), None) => Some(true),
            (None, Some(_)) => Some(false),
            // Both at the origin: the nearer axis.
            (Some(x), Some(y)) => Some(x <= y),
        }
    };
    let mut grabbed = None;
    let mut grabbed_at = (0.0, 0.0);
    let mut refused = None;
    let mut selects = None;
    let mut erase = false;
    let mut axis = None;
    let mut rectangle = None;
    // A drag starts frames after its press: the modifiers are the press's
    // (`shallMoveView` reads them at the press).
    let shift = app.press_shift;
    let modifiers_pan = shift || space;
    let intents = gesture.end_frame(|origin| {
        let ((sx, sy), pt) = at_press(app, origin.egui());
        let c = app.wb.construction();
        if app.press_drop_down && !app.press_secondary {
            return Grab::Nothing;
        }
        // The secondary button drags in every tool as in the move tool: the
        // label or the object it is on, or a selection rectangle from empty
        // space; an object that cannot move takes no rectangle
        // (`wrapMouseDraggedND`: `isRightClick`, `setTempMode(MODE_MOVE)`).
        // Shift neither pans nor scales an axis then: the rectangle zooms
        // where its tool only selects (`processSelectionRectangle`). The
        // pen erases (`EuclidianPen.isErasingEvent`) and the freehand tools
        // draw.
        if app.press_secondary && (!move_tool || modifiers_pan) {
            if tool == Tool::PenStroke {
                erase = true;
                return Grab::Point;
            }
            if tool.draws_stroke() {
                return Grab::Nothing;
            }
            if let Some(id) = app.label_at((sx, sy)) {
                let old = app.wb.label_offset(id).unwrap_or((0.0, 0.0));
                grabbed = Some(Drag::label(id, old, (sx, sy)));
                return Grab::Point;
            }
            return match target(app, &pt, (sx, sy)) {
                Target::Object(id) => {
                    let press = app
                        .snap(pt.xscale(), pt.yscale())
                        .capture(pt.screen_to_world(sx, sy), (0.0, 0.0));
                    grabbed = grab_object(c, id, &pt, (sx, sy), press, &press_reach, true);
                    grabbed_at = press;
                    if grabbed.is_some() {
                        Grab::Point
                    } else {
                        refused = Some(id);
                        Grab::Nothing
                    }
                }
                // the zoom in tool's rectangle zooms (`processZoomRectangle`)
                Target::Nothing
                    if tool == Tool::ZoomIn || (shift && !selects_for_its_tool(app)) =>
                {
                    rectangle = Some(Rectangle::zoom((sx, sy)));
                    Grab::Rect
                }
                Target::Nothing => {
                    rectangle = Some(Rectangle::selection((sx, sy)));
                    Grab::Rect
                }
            };
        }
        if tool.draws_stroke() {
            return Grab::Nothing;
        }
        if tool == Tool::CreateList {
            if app.hits_axis(&pt, (sx, sy), &press_reach) {
                return Grab::Nothing;
            }
            rectangle = Some(Rectangle::selection((sx, sy)));
            return Grab::Rect;
        }
        if tool == Tool::ZoomIn || tool == Tool::ZoomOut {
            // A drag of the zoom in tool over empty space zooms to the
            // rectangle it draws; one that starts on an object zooms
            // nothing, and the zoom out tool has no rectangle.
            let empty =
                hit::pick(c, &pt, (sx, sy), &press_reach, None, |id| shown(app, id)).is_none();
            if tool == Tool::ZoomIn && empty && !app.hits_axis(&pt, (sx, sy), &press_reach) {
                rectangle = Some(Rectangle::zoom((sx, sy)));
                return Grab::Rect;
            }
            return Grab::Nothing;
        }
        // A press on an axis with the view-move tool, or with Shift held
        // (`mousePressedTranslatedView`): the drag rescales that axis.
        if let Some(x_axis) = axis_under(app, &pt, (sx, sy), true).filter(|_| !ratio_locked) {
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
        // the open editor of an input box takes the pointer itself
        if let (Some(edit), Target::Object(id)) = (&app.input_box_edit, target(app, &pt, (sx, sy)))
        {
            if c.id(&edit.label) == Some(id) {
                return Grab::Nothing;
            }
        }
        if move_tool {
            let adds = if fed.early_release.is_some() && fed.owned.is_some() {
                earlier_adds
            } else {
                app.press_adds
            };
            let object = |app: &App| {
                app.label_at((sx, sy)).is_some()
                    || matches!(target(app, &pt, (sx, sy)), Target::Object(_))
            };
            if adds && object(app) {
                return Grab::Nothing;
            }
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
            if let Some(AxisToMove::OnPolygon(axis)) = axis_to_move(app, &pt, (sx, sy)) {
                selects = Some(axis);
                return Grab::Nothing;
            }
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
            let vector = if fed.early_release.is_some() && fed.owned.is_some() {
                earlier_vector
            } else {
                app.press_vector
            };
            grabbed_at = press;
            grabbed = if multiple {
                Some(Drag::selection(id, press))
            } else if let Some(vector) = vector.filter(|_| !app.press_secondary) {
                Some(vector)
            } else {
                let temporary = app.press_secondary;
                grab_object(c, id, &pt, (sx, sy), press, &press_reach, temporary)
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
        // The tool of a control drags its kind, the Text tool a text, as the
        // move tool does (`wrapMouseDraggedND`).
        if let Target::Object(id) = target(app, &pt, (sx, sy)) {
            let own = match c.kind(id) {
                Kind::Boolean => tool == Tool::Checkbox,
                Kind::Button => tool == Tool::Button,
                Kind::InputBox => tool == Tool::InputBox,
                Kind::Text => tool == Tool::Text,
                _ => tool == Tool::Slider && hit::is_slider(c, id),
            };
            // the Text tool only when nothing else is hit, not even an axis
            if own && tool == Tool::Text {
                let layer = c.drawing_style(id).layer;
                let other = |other: Id| {
                    other != id
                        && shown(app, other)
                        && app.wb.selection_allowed(other)
                        && c.kind(other) != Kind::List
                        && c.drawing_style(other).layer == layer
                };
                let at = (sx, sy);
                if !hit::hits(c, &pt, at, &press_reach, other).is_empty()
                    || app.label_at(at).is_some_and(other)
                    || app.text_at(at, None, other).is_some()
                    || layer == 0 && axis_under(app, &pt, at, false).is_some()
                {
                    return Grab::Nothing;
                }
            }
            if own {
                let press = app
                    .snap(pt.xscale(), pt.yscale())
                    .capture(pt.screen_to_world(sx, sy), (0.0, 0.0));
                grabbed = grab_object(c, id, &pt, (sx, sy), press, &press_reach, true);
                if grabbed.is_some() {
                    selects = Some(id);
                    return Grab::Point;
                }
            }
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
            if hit::pick(c, &pt, (sx, sy), &press_reach, None, |id| shown(app, id)).is_none()
                && !app.hits_axis(&pt, (sx, sy), &press_reach)
            {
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
            app.wb.begin_rub();
        }
        if selects.is_some() {
            app.select_only(selects);
        }
        app.drag = grabbed;
        if let Some(drag) = grabbed {
            // The secondary button presses with the first move of its drag
            // (`wrapMouseDraggedND`: `handleMousePressedForMoveMode`).
            if app.press_secondary && drag.hold() == Hold::VectorStart {
                app.wb.press_vector(drag.id(), grabbed_at);
            }
            let new = app.tool_press.filter(|press| press.made);
            if new.and_then(|press| press.point) == Some(drag.id()) {
                app.wb.begin_gesture_in_last_step();
            } else if !matches!(drag.hold(), Hold::Slider) || !app.wb.gesture_open() {
                app.wb.begin_drag(Some(drag.id()));
            }
            // A rotation keeps only its centre selected once it turns.
            if !matches!(
                drag.hold(),
                Hold::Label { .. } | Hold::Selection { .. } | Hold::Rotation { .. }
            ) {
                app.select_only(Some(drag.id()));
            }
        }
        // A drag that only changes the view (a pan, an axis rescale, a
        // zoom rectangle) holds no object.
        app.axis = axis;
        app.rectangle = rectangle;
    }
    // wrapMouseDraggedND uses the first accepted move to switch
    // tools. It returns before updating the mouse position.
    let temporary_button = temporarily_moving_button(app);
    let first_move_presses = first_move_presses(app);
    let moves = intents
        .released
        .map_or_else(|| app.gesture.accepted_moves(), |r| r.moves);
    let drag_to = intents.drag_to.filter(|_| !first_move_presses || moves > 1);
    if let (Some(pos), Some(mut drag)) = (drag_to, app.drag) {
        // A drag that a pinch suspended and that now goes on is a gesture
        // of its own (the pinch's step lies between).
        if !app.wb.gesture_open() {
            app.wb.begin_drag(Some(drag.id()));
        }
        let at = pos.egui();
        let (sx, sy) = to_local(
            if matches!(
                drag.hold(),
                Hold::Point | Hold::Vector | Hold::VectorStart | Hold::VectorPoint { .. }
            ) {
                rect.clamp(at)
            } else {
                at
            },
        );
        let now = cam.transform(w, h);
        match drag.step(&now, &app.snap(now.xscale(), now.yscale()), sx, sy) {
            Step::Point { x, y } => {
                app.wb.drag_point(drag.id(), x, y);
            }
            Step::Translate { dx, dy } => {
                let points = interact::free_input_points(app.wb.construction(), drag.id());
                app.wb.drag_by_points(&[drag.id()], &points, (dx, dy));
            }
            Step::TranslateSelection { dx, dy } => {
                let ids = app.selected_ids();
                let points = interact::selection_points(app.wb.construction(), &ids);
                app.wb.drag_by_points(&ids, &points, (dx, dy));
            }
            Step::Rotate { center, angle } => {
                app.wb.rotate(drag.id(), center, angle);
            }
            Step::Vector { x, y } => {
                app.wb.drag_vector(drag.id(), x, y);
            }
            Step::VectorStart { x, y } => app.wb.drag_vector_start(drag.id(), x, y),
            Step::VectorPoint { point, x, y } => {
                app.wb.drag_vector_point(drag.id(), point, x, y);
            }
            Step::Label { x, y } => app.wb.set_label_offset(drag.id(), (x, y)),
            Step::Text(movement) => app.wb.move_text(drag.id(), movement),
            Step::Slider { x, y } => slider_pointer(app, drag.id(), &now, (x, y), false),
            Step::SliderPosition { x, y } => app.wb.drag_track(drag.id(), (x, y)),
            Step::CheckboxPosition { x, y } => app.wb.place_checkbox(drag.id(), [x, y]),
            Step::ButtonPosition { x, y, screen } => app.wb.drag_widget(drag.id(), x, y, screen),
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
        app.wb.view_moved();
    }
    // The rectangle the drag pulls out, for its preview: the pointer only
    // moves its corner.
    if let (Some(pos), Some(rectangle)) = (intents.drag_to, app.rectangle.as_mut()) {
        rectangle.drag_to(to_local(pos.egui()));
    }
    // The eraser deletes what it meets once the pointer went beyond the
    // click threshold (`draggingBeyondThreshold`), at each position the
    // frame delivers.
    //
    // The pen's eraser (the secondary button) does not wait for the
    // threshold and takes pen strokes only: `wrapMouseDragged` hands every
    // drag event of a pen mode to `EuclidianPen.handleMouseDraggedForPenMode`
    // and returns before `draggingBeyondThreshold` is looked at, and that
    // calls `handleMouseDraggedForDelete(e, true)` (`forceOnlyStrokes`). So
    // its first accepted move already erases, which is not a move that only
    // switches to a temporary move mode as in the other tools.
    if let (Some(pos), true) = (intents.drag_to, app.erasing) {
        let pen = pen_erasing(app);
        if pen || app.gesture.beyond_threshold() {
            let radius = f64::from(draw::FREE_POINT_RADIUS);
            let at = to_local(pos.egui());
            // The pen goes on with its last stroke unless that one is
            // gone (`EuclidianPen.remove`), whatever else was deleted.
            let group = app
                .pen_group
                .filter(|group| group.2 == app.wb.rebuilds())
                .map(|group| (group, app.wb.construction().label(group.0).to_owned()));
            let took = if pen {
                app.erase_strokes_at(&t, at, radius)
            } else {
                app.erase_at(&t, at, radius)
            };
            if took {
                // The eraser holds no ids, so its own deletions leave the
                // stroke going (unlike a rebuild under a drag).
                app.seen_rebuilds = app.wb.rebuilds();
                app.label_rects.borrow_mut().clear();
                app.text_rects.borrow_mut().clear();
                app.hovered = None;
                app.pen_group = group.and_then(|((_, view, _, released), label)| {
                    let id = app.wb.construction().id(&label)?;
                    Some((id, view, app.wb.rebuilds(), released))
                });
            }
        }
    }
    if let Some((dx, dy)) = intents.pan {
        cam.pan_pixels(dx as f64, dy as f64);
        app.wb.view_moved();
    }
    // What the rectangle of a drag that ended is for (`processZoomRectangle`,
    // `processSelectionRectangle`): the zoom in tool's zooms the view to
    // it, from 30 px on in both directions; a selection rectangle hands
    // what it encloses to its tool, once it exists. The release has to be
    // beyond the click threshold, except for the create list tool, which
    // also takes a drag of a single move.
    if intents.end_drag {
        let dragged = intents.released.is_some_and(|r| r.beyond_threshold);
        // A secondary release takes the rectangle when its tool allows one
        // or when it hits nothing; over an object it is the object's menu
        // (`processRightReleased`).
        let taken = |app: &App, to: (f64, f64)| {
            let c = app.wb.construction();
            !app.press_secondary
                || allows_selection_rectangle(app)
                || hit::pick(c, &t, to, &press_reach, None, |id| shown(app, id)).is_none()
        };
        if let Some(rectangle) = app.rectangle.take() {
            match rectangle {
                Rectangle::Zoom { from, to } if zoomable && dragged && taken(app, to) => {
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
                        app.wb.view_animated();
                    }
                }
                Rectangle::Selection(selection) if selection.started() => {
                    let t = cam.transform(w, h);
                    let dragged = dragged && taken(app, selection.to());
                    match tool {
                        Tool::CreateList => {
                            let mut work_left = MAX_LIST_TOOL_WORK;
                            if let Some(hits) =
                                rectangle_list_hits(app, &selection, &t, &mut work_left)
                            {
                                // the members stay selected
                                // (`processSelectionRectangle`: `setAppSelectedGeos`)
                                if let Some(members) = create_list(app, hits, work_left) {
                                    app.select_objects(&members);
                                }
                            }
                        }
                        Tool::FitLine if dragged => app.fit_line_rectangle(&t, &selection),
                        Tool::Relation if dragged => app.relation_rectangle(&t, &selection),
                        Tool::Move if dragged => app.move_rectangle(&t, &selection),
                        _ if dragged && app.tool.takes_selection_rectangle() => {
                            app.transform_rectangle(&t, &selection)
                        }
                        // the secondary button's rectangle in the other
                        // tools selects (`processSelectionRectangle`, its
                        // default branch, after `clearSelections`)
                        _ if dragged && app.press_secondary => {
                            app.tool.reset();
                            app.move_rectangle(&t, &selection);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    end_drag(app, &intents);
    // The automaton alone decides a click (egui's click rules take no part
    // in the drawing); the release must still be over the drawing, not over
    // a button on it.
    let tap = intents.tap.filter(|p| {
        !temporary_button
            && rect.contains(p.egui())
            && !app.overlays.contains(*p)
            && !app.button_overlays.contains(*p)
    });
    if let Some(pos) = tap.map(ToEgui::egui) {
        let local = to_local(pos);
        match tool {
            // the press opened or closed a drop-down list
            _ if app.press_drop_down => {}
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
                    app.text_latex = false;
                    app.text_detect_latex = true;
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
            Tool::CreateList if app.hits_axis(&t, local, &press_reach) => {
                let hits = app.hits_with_axis(&t, local, &press_reach);
                create_list(app, hits, MAX_LIST_TOOL_WORK);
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
            Tool::Checkbox if app.tool.control_request().is_some() => {
                // `CheckboxCreationDialog.geoElementSelected`: the object
                // clicked joins the list of the open dialog
                let c = app.wb.construction();
                let picked = hit::pick(c, &t, local, &press_reach, None, |id| {
                    shown(app, id) && geo_app_core::properties::Field::Condition.supports(c, id)
                })
                .map(|id| c.label(id).to_owned());
                if let Some(label) = picked {
                    if !app.checkbox_targets.contains(&label) {
                        app.checkbox_targets.push(label);
                    }
                }
            }
            Tool::Slider | Tool::Checkbox | Tool::InputBox | Tool::Button => {
                if app.tool.control_request().is_none() {
                    app.control_fields = if tool == Tool::Slider {
                        let [min, max] = app.wb.default_slider_bounds(false);
                        [min, max, crate::tools::SliderOptions::NUMBER.2].map(|v| v.to_string())
                    } else {
                        Default::default()
                    };
                    app.slider_integer = false;
                    app.slider_angle = false;
                    app.slider_width = "200".into();
                    app.slider_fixed = false;
                    // the list starts with the selected objects that can be hidden
                    let c = app.wb.construction();
                    let targets = app
                        .selected_ids()
                        .into_iter()
                        .filter(|&id| geo_app_core::properties::Field::Condition.supports(c, id))
                        .map(|id| c.label(id).to_owned())
                        .collect();
                    app.checkbox_targets = targets;
                    app.tool.begin_control(local);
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
                let axes = axis_to_move(app, &pt, local);
                let hit = if move_tool {
                    let slider = if tap_before_press {
                        earlier_slider
                    } else {
                        app.press_slider
                    };
                    match (slider, axes) {
                        (Some(drag), _) => Target::Object(drag.id()),
                        (None, Some(AxisToMove::OriginOnPolygon)) => Target::Nothing,
                        _ => target(app, &pt, local),
                    }
                } else {
                    let c = app.wb.construction();
                    let accept = |id| {
                        shown(app, id)
                            && (tool != Tool::FunctionInspector || app.accepts_tool_hit(id))
                    };
                    let text = app.text_at(local, None, accept);
                    match hit::pick_with_text(c, &pt, local, &press_reach, None, text, accept) {
                        Some(id) if !app.behind_axis(&pt, local, &press_reach, id) => {
                            Target::Object(id)
                        }
                        _ => Target::Nothing,
                    }
                };
                let adds = if tap_before_press {
                    earlier_adds
                } else {
                    app.press_adds
                };
                match hit {
                    Target::Object(id) => {
                        let label = app.wb.construction().label(id).to_owned();
                        click(app, &pt, local, Some(id), adds);
                        if response.double_clicked() {
                            if let Some(id) = app.wb.construction().id(&label) {
                                app.double_click_object(id);
                            }
                        }
                        input_box_click = Some(Some(id));
                    }
                    Target::Nothing
                        if tool == Tool::ShowHide && app.hide_axis_at(&pt, local, &press_reach) => {
                    }
                    Target::Nothing => {
                        match axes {
                            // at the origin what is selected stays selected
                            Some(AxisToMove::Alone(None)) => app.set_style_bar(false),
                            Some(AxisToMove::Alone(axis)) => {
                                click(app, &pt, local, None, false);
                                app.select_only(axis);
                            }
                            _ => click(app, &pt, local, None, false),
                        }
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
        apply_vector_press(app);
    }
    // A fixed checkbox toggles on a primary press, even if the pointer then
    // drags.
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
    let resized = app
        .view
        .is_some_and(|(r, _)| (r.width(), r.height()) != (rect.width(), rect.height()));
    if cam != cam0 || resized {
        app.wb.draw_vector_starts();
    }
    if app.script_zoom.is_none() {
        app.wb.set_camera(cam);
    }
    app.wb.set_decor(app.decor);
    app.wb
        .set_view_size(f64::from(rect.width()), f64::from(rect.height()));
    if app.wb.view_change_waits() {
        ui.ctx().request_repaint();
    }
    if intents.started.is_some_and(|g| {
        matches!(g, Grab::Pan | Grab::Axis)
            || (g == Grab::Rect && matches!(app.rectangle, Some(Rectangle::Zoom { .. })))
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

    let erasing = app.eraser_square.filter(|_| app.erasing);
    let cursor = match tool {
        // the square of the eraser takes the place of the pointer
        _ if erasing.is_some() => Some(egui::CursorIcon::None),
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
    // A secondary click opens the context menu (`processRightReleased`);
    // the freehand tools draw with that button.
    if active && response.secondary_clicked() && !tool.draws_stroke() {
        if let Some(pos) = response.interact_pointer_pos() {
            let c = app.wb.construction();
            let hit = hit::pick(c, &t, to_local(pos), &press_reach, None, |id| {
                shown(app, id)
            });
            app.open_context_menu_at(hit, (pos.x, pos.y));
        }
    }
    // Shift+F10: at the first selected object, else in the corner of the view.
    if active && std::mem::take(&mut app.context_menu_request) {
        let c = app.wb.construction();
        let at_object = app
            .selected_ids()
            .first()
            .and_then(|&id| match c.value(id) {
                geo_kernel::Value::Point { x, y } if x.is_finite() && y.is_finite() => {
                    let (sx, sy) = t.world_to_screen(x, y);
                    Some((rect.min.x + sx as f32, rect.min.y + sy as f32))
                }
                _ => None,
            });
        app.open_context_menu_by_key((rect.min.x, rect.min.y), at_object);
    }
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
            input_box_rects: Some(&input_boxes),
        },
        &mut list_items_left,
    );
    let input_boxes = input_boxes.into_inner();
    if active && !submit_before_slider {
        input_box_editor(app, ui, rect, &t, &input_boxes, input_box_click, &starts);
    }
    app.input_box_rects = input_boxes;
    if active {
        crate::drop_down::options(app, ui, rect);
    }
    app.selection_buffer = also_selected;
    if app.pen_samples.len() >= 2 {
        // the points of the pen are in pixels (`penPreviewLine.drawPolyline`
        // of `penPoints`), the samples of the freehand tools are not
        let pixels = app.tool.tool() == Tool::PenStroke;
        let samples = app
            .pen_samples
            .iter()
            .map(|&(x, y)| {
                let (x, y) = if pixels {
                    (x, y)
                } else {
                    t.world_to_screen(x, y)
                };
                rect.min + vec2(x as f32, y as f32)
            })
            .collect();
        // `EuclidianPen.setStyleAndRepaint`: as thick as the stroke it makes
        let width = geo_app_core::workbench::PEN_SIZE as f32 / 2.0;
        painter.add(egui::Shape::line(samples, Stroke::new(width, theme::CURVE)));
    }
    paint_inspector(app, &painter, rect, &t);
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
    // selection rectangle once the pointer went far enough for it. The move
    // tool's rectangle stays drawn after the release until something ends it
    // (`view.setSelectionRectangle` is not cleared by the release).
    let drawn = match app.rectangle {
        Some(Rectangle::Zoom { from, to }) => Some(camera::zoom_rectangle(from, to, w, h)),
        Some(Rectangle::Selection(selection)) => selection.started().then_some(selection.bounds()),
        None => app.kept_rectangle.map(|(_, selection)| selection.bounds()),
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
    // `EuclidianView.colDeletionSquare`, a line of one pixel
    if let Some((x, y)) = erasing {
        let corner = rect.min + vec2(x as f32, y as f32);
        painter.rect_stroke(
            Rect::from_min_size(corner, egui::Vec2::splat(app.wb.eraser_size() as f32)),
            0.0,
            Stroke::new(1.0, egui::Color32::from_rgb(128, 0, 0)),
            egui::StrokeKind::Middle,
        );
    }
    construction_buttons(app, ui, rect, &t, true);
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
    construction_buttons(app, ui, rect, &t, false);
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
/// document are allowed. A picture of the drawing (`live` is false) shows them
/// alone.
fn construction_buttons(app: &mut App, ui: &mut Ui, canvas: Rect, t: &ViewTransform, live: bool) {
    struct Button<'a> {
        id: Id,
        text: std::borrow::Cow<'a, str>,
        picture: Option<std::sync::Arc<geo_kernel::kernel::image::RasterAsset>>,
        font: egui::FontId,
        italic: bool,
        formula: Option<std::sync::Arc<crate::latex::Formula>>,
        rect: [f32; 4],
        /// What a slanted caption adds to the painted width.
        slant: f32,
        fill: egui::Color32,
        color: egui::Color32,
    }

    let active = live && app.tool.tool() == Tool::Move && !app.modal() && app.wb.has_scripts();
    // The buttons stand over the drawing as the press found them: the click of
    // a press that took the Move tool runs the script too.
    let settled = live && !app.gesture.pressed();
    if settled {
        app.button_overlays.clear();
    }
    let mut buttons = Vec::new();
    let mut formulas = None;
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
            let rect = look.screen_rect(c, id, t).map(|v| v as f32);
            let caption = look.button_caption(c, id);
            let source = look.button_formula(c, caption);
            // `drawString` breaks no lines
            let text = if source.is_none() && caption.contains(['\n', '\r']) {
                std::borrow::Cow::from(caption.replace(['\n', '\r'], ""))
            } else {
                caption.into()
            };
            let picture = geo_app_core::fill::image(c, palette.imported_style(id), id)
                .and_then(|image| image.widget_raster());
            let color = palette.color(id).egui();
            let font = |size| theme::canvas_font(size, look.serif, look.bold);
            let mut formula_at = |size| {
                source.map(|source| {
                    let painter = ui.painter();
                    formulas
                        .get_or_insert_with(|| crate::latex::FormulaCache::new(painter))
                        .get(
                            painter,
                            source,
                            size,
                            geo_latex::Style::Display,
                            look.formula_face(),
                        )
                })
            };
            let size = look.fitted_button_font_size(|size| {
                if let Some(formula) = formula_at(size) {
                    [formula.size.x, formula.size.y]
                } else {
                    let width = ui
                        .painter()
                        .layout_no_wrap(text.to_string(), font(size), color)
                        .size()
                        .x;
                    [width, size]
                }
            });
            let formula = formula_at(size);
            let fill = palette
                .text_background(id)
                .map(|[r, g, b, a]| egui::Color32::from_rgba_unmultiplied(r, g, b, a))
                .unwrap_or(egui::Color32::WHITE);
            buttons.push(Button {
                id,
                picture,
                font: font(size),
                italic: look.italic,
                slant: look.button_slant(&text, size.into()) as f32,
                text,
                formula,
                rect,
                fill,
                color,
            });
        }
    }
    // The last button under a press is the pressed one (`wrapMousePressed`).
    let bounds_of = |[x, y, width, height]: [f32; 4]| {
        Rect::from_min_size(canvas.min + vec2(x, y), vec2(width, height))
    };
    let pressed = ui
        .input(|i| i.pointer.press_origin())
        .filter(|_| live && app.gesture.pressed())
        .and_then(|at| buttons.iter().rfind(|b| bounds_of(b.rect).contains(at)))
        .map(|button| button.id);
    let selected = if live && !buttons.is_empty() {
        app.selected_ids()
    } else {
        Vec::new()
    };
    let painter = ui.painter_at(canvas);
    let mut clicked = None;
    let mut menu = None;
    for Button {
        id,
        text,
        picture,
        font,
        italic,
        formula,
        rect,
        slant,
        fill,
        color,
    } in buttons
    {
        let bounds = bounds_of(rect);
        let mut pressed = pressed == Some(id);
        let mut highlighted = selected.contains(&id) || live && app.hovered == Some(id);
        if live {
            let sense = if active {
                Sense::click()
            } else {
                Sense::hover()
            };
            let rect = bounds.intersect(canvas);
            let response =
                ui.interact(rect, ui.scope_id().with(("construction button", id)), sense);
            // A button without a caption still has an accessible name.
            let name = if text.is_empty() {
                app.wb.construction().button_caption(id)
            } else {
                &text
            };
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, active, name));
            pressed |= response.is_pointer_button_down_on();
            highlighted |= response.has_focus() || active && response.hovered();
            // without its script a button is an object like the others
            if active && settled {
                app.button_overlays.add(rect.core());
            }
            // The pointer already delivered its script on the press.
            // Keep keyboard and accessibility activation on this widget.
            if response.clicked() && !response.clicked_by(egui::PointerButton::Primary) {
                clicked = Some(id);
            }
            if response.secondary_clicked() {
                menu = response.interact_pointer_pos().map(|pos| (id, pos));
            }
        }
        // `DrawButtonWidget.paintComponent`
        let [width, height] = [bounds.width() + slant, bounds.height()];
        let radius = (bounds.width().min(height) * 0.2).round() * 0.5;
        let outline = |grown: f32| {
            let rect = Rect::from_min_size(bounds.min, vec2(width - 1.0, height - 1.0));
            let mut path = Vec::new();
            egui::epaint::tessellator::path::rounded_rectangle(
                &mut path,
                egui::epaint::RoundedRect::new(rect.expand(grown), radius),
            );
            path
        };
        if highlighted && !pressed && app.tool.tool() != Tool::ShowHide {
            // `Drawable.drawHighlightRectangle`
            let frame = egui::Color32::from_rgb(0x51, 0x45, 0xa8);
            for (grown, width, color) in [(3.0, 3.0, frame), (1.5, 2.0, egui::Color32::WHITE)] {
                painter.add(egui::Shape::closed_line(
                    outline(grown),
                    Stroke::new(width, color),
                ));
            }
        }
        let paint = if !pressed {
            fill
        } else if fill == egui::Color32::WHITE {
            egui::Color32::from_gray(230)
        } else {
            // `GColor.darker`, which is opaque
            let [r, g, b, _] = fill.to_srgba_unmultiplied();
            let [r, g, b] = [r, g, b].map(|part| (f64::from(part) * 0.7) as u8);
            egui::Color32::from_rgb(r, g, b)
        };
        painter.add(egui::Shape::convex_polygon(
            outline(0.0),
            paint,
            Stroke::new(1.0, egui::Color32::BLACK),
        ));
        // `drawText` and `drawImage` place in whole pixels
        let left = |text_width: f32| bounds.left() + ((width - text_width) * 0.5).trunc();
        let text_height = match &formula {
            Some(formula) => formula.size.y,
            None if text.is_empty() => 0.0,
            None => font.size,
        };
        let top = if let Some(asset) = picture {
            let tint = (fill != color).then_some(color);
            let center = draw::paint_button_picture(&painter, bounds, &asset, text_height, tint);
            Some(center.y - text_height * 0.5)
        } else {
            None
        };
        if let Some(formula) = formula {
            let top = top.unwrap_or_else(|| bounds.top() + ((height - text_height) * 0.5).trunc());
            let left = bounds.left() + ((bounds.width() - formula.size.x) * 0.5).trunc();
            formula.paint(&painter, egui::pos2(left, top), color);
        } else if !text.is_empty() {
            let ascent = geo_app_core::widget::caption_ascent(&text, font.size.into()) as f32;
            let baseline = match top {
                Some(top) => (top + ascent).trunc(),
                None => bounds.top() + ((height + ascent) * 0.5).trunc(),
            };
            let mut format = egui::text::TextFormat::simple(font, color);
            format.italics = italic;
            let galley = painter.layout_job(egui::text::LayoutJob::single_section(
                text.into_owned(),
                format,
            ));
            let row = galley.rows.first();
            let above = row.map_or(0.0, |row| {
                row.pos.y + row.glyphs.first().map_or(0.0, |glyph| glyph.pos.y)
            });
            let at = egui::pos2(left(galley.size().x), baseline - above);
            painter.galley(at, galley, color);
        }
    }
    if let Some((id, pos)) = menu {
        app.open_context_menu_at(Some(id), (pos.x, pos.y));
    }
    if let Some(id) = clicked {
        run_button_script(app, ui, id);
    }
}

fn run_button_script(app: &mut App, ui: &Ui, id: Id) {
    let label = app.wb.construction().label(id).to_owned();
    if let Err(error) = app.wb.click(&label, None) {
        app.wb.notice = Some(geo_app_core::errors::polish(&error));
    }
    ui.ctx().request_repaint();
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
    if app.wb.view_bounds().is_some() {
        return;
    }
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
    app.wb.view_animated();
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
    app.wb.set_text_layout_font(crate::describe::font_size());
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

/// Ids are only valid until the construction is rebuilt (undo, redo, delete,
/// open): a drag or a half-finished tool must not outlive that.
fn forget_rebuilt(app: &mut App, gesture: &mut Gesture) {
    if app.seen_rebuilds == app.wb.rebuilds() {
        return;
    }
    app.script_zoom = None;
    app.seen_rebuilds = app.wb.rebuilds();
    app.drop_drag();
    app.tool_press = None;
    app.touch_target = None;
    app.pinch = None;
    app.label_rects.borrow_mut().clear();
    app.text_rects.borrow_mut().clear();
    gesture.forget_target();
    // A tool's picks are labels: they outlive the rebuild unless they went (a
    // change from outside takes an unfinished tool use back, a failed one
    // puts it back as it was).
    app.drop_lost_picks();
}

/// Puts back or ends the drag that the automaton ended.
/// A script of this frame may have rebuilt the construction: the ids the
/// frame still holds go (the next frame does the rest, `seen_rebuilds`).
fn forget_stale_ids(app: &mut App) {
    if app.seen_rebuilds != app.wb.rebuilds() {
        app.hovered = None;
        app.drop_drag();
        app.touch_target = None;
    }
}

fn temporarily_moving_button(app: &App) -> bool {
    (app.press_secondary || app.tool.tool() == Tool::Button)
        && app.drag.is_some_and(|drag| {
            matches!(drag.hold(), Hold::Button { .. })
                && drag.id().index() < app.wb.construction().len()
                && app.wb.construction().kind(drag.id()) == Kind::Button
        })
}

/// Whether the first accepted move of the drag in progress only takes hold
/// of the object and leaves it where it is (`wrapMouseDraggedND` returns
/// after `handleMousePressedForMoveMode`).
fn first_move_presses(app: &App) -> bool {
    let vector = |drag: Drag| {
        matches!(
            drag.hold(),
            Hold::Vector | Hold::VectorStart | Hold::VectorPoint { .. }
        )
    };
    temporarily_moving_button(app) || app.press_secondary && app.drag.is_some_and(vector)
}

/// Whether the eraser's drag in progress is the pen's, with the secondary
/// button (`EuclidianPen.isErasingEvent`), and not the delete tool's. An
/// eraser's drag starts only in these two tools and a change of the tool
/// ends it (`App::reset_tool`), so the tool tells them apart for as long as
/// `erasing` is set.
fn pen_erasing(app: &App) -> bool {
    app.erasing && app.tool.tool() == Tool::PenStroke
}

fn end_drag(app: &mut App, intents: &Intents) {
    if intents.cancel_drag {
        app.cancel_drag();
        if app.erasing {
            app.wb.cancel_gesture();
        }
        app.erasing = false;
        app.eraser_square = None;
    }
    if intents.end_drag {
        let held = |wanted: fn(Hold) -> bool| app.drag.is_some_and(|drag| wanted(drag.hold()));
        // The reference skips short drags, except of a slider. The owner
        // keeps one step for any drag that changed an object.
        let short = intents.released.is_some_and(|r| {
            if first_move_presses(app) {
                !r.beyond_after_first
            } else {
                !r.beyond_threshold
            }
        }) && !held(|hold| matches!(hold, Hold::Slider));
        // A rotation sets no moved object, so its release stores no step
        // (`labeledGeoMoved` in `wrapMouseReleasedND`) and runs no script.
        let rotation = held(|hold| matches!(hold, Hold::Rotation { .. }));
        // The pen's eraser took strokes from its first move on, so its
        // release stores them whatever the distance: `wrapMouseReleasedND`
        // calls `storeUndoAfterDrag` whenever the deletion rectangle is set,
        // before it reaches the pen and without asking for the threshold.
        // A drag that took nothing has no change and stores no step.
        let keep_step = !(short || rotation) || app.rules.every_drag_is_a_step || pen_erasing(app);
        let dragged = app
            .drag
            .filter(|drag| !matches!(drag.hold(), Hold::Label { .. }) && !rotation)
            .map(|drag| drag.id());
        if held(|hold| matches!(hold, Hold::Selection { .. })) {
            for id in app.selected_ids() {
                app.wb.keep_dragged(id);
            }
        }
        app.wb.end_drag(dragged, keep_step);
        app.drag = None;
        app.erasing = false;
        app.eraser_square = None;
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

/// Whether the tool hands a selection rectangle to a branch of its own
/// (`processSelectionRectangle`), rather than selecting what it encloses.
fn selects_for_its_tool(app: &App) -> bool {
    matches!(
        app.tool.tool(),
        Tool::CreateList | Tool::FitLine | Tool::Relation | Tool::ZoomIn
    ) || app.tool.takes_selection_rectangle()
}

/// `allowSelectionRectangle`: the tools whose rectangle is taken wherever
/// the secondary button is released.
fn allows_selection_rectangle(app: &App) -> bool {
    match app.tool.tool() {
        Tool::Move => app.press_alt,
        Tool::MoveRotate => app.rotation_center.is_some(),
        Tool::ZoomIn
        | Tool::FitLine
        | Tool::CreateList
        | Tool::CopyVisualStyle
        | Tool::Relation
        | Tool::Checkbox
        | Tool::Button
        | Tool::InputBox => true,
        _ => app.tool.takes_selection_rectangle(),
    }
}

/// What a drag that starts on `id` takes hold of: a text, a checkbox, a
/// slider, or the object (`handleMousePressedForMoveMode`); in a `temporary`
/// move mode also a control that is locked.
fn grab_object(
    c: &geo_kernel::kernel::Construction,
    id: Id,
    pt: &ViewTransform,
    at: (f64, f64),
    press: (f64, f64),
    reach: &hit::Reach,
    temporary: bool,
) -> Option<Drag> {
    match c.kind(id) {
        Kind::Text => Drag::text(c, id, at, press),
        Kind::Boolean => Drag::checkbox(c, id, at, temporary),
        Kind::Button | Kind::InputBox => Drag::button(c, id, pt, at, temporary),
        _ if c.kind(id) == Kind::Number || hit::is_slider(c, id) => {
            Drag::slider(c, id, pt, at, reach, temporary)
        }
        _ => Drag::begin(c, id, press),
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
/// position; any other press only moves the pointer. Moves outside the
/// drawing `canvas` stay at its edge (`setMouseLocation`).
fn feed(
    gesture: &mut Gesture,
    events: &[egui::Event],
    canvas: Rect,
    owns: impl Fn(egui::Pos2) -> bool,
) -> Fed {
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
            egui::Event::PointerMoved(pos) => {
                gesture.place(!canvas.contains(pos));
                gesture.event(GestureEvent::Move {
                    pos: canvas.clamp(pos).core(),
                    id: MOUSE,
                });
            }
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
        app.wb.begin_drag(Some(id));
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

/// A click on the drawing area, with the object under it. With the key that
/// `adds` to the selection it selects the object too or deselects it
/// (`handleSelectClick`: `toggleSelectedGeoWithGroup`).
fn click(app: &mut App, t: &ViewTransform, pos: (f64, f64), hit: Option<Id>, adds: bool) {
    if app.tool.tool() == Tool::Move {
        match hit.filter(|_| adds) {
            Some(id) => app.select_algebra_object(id, true),
            None => app.select_only(hit),
        }
        // an update script of the checkbox may rebuild the construction
        let label = hit.map(|id| app.wb.construction().label(id).to_owned());
        if let Some(id) = hit.filter(|&id| !app.wb.construction().checkbox_style(id).fixed) {
            toggle_checkbox(app, id);
        }
        app.set_style_bar(false);
        // A click on an object runs its click script (`runScriptsIfNeeded`);
        // the script of an input box runs when its text is submitted.
        if let Some(label) = label.filter(|label| {
            let c = app.wb.construction();
            !app.modal()
                && c.id(label)
                    .is_some_and(|id| !matches!(c.kind(id), Kind::Button | Kind::InputBox))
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

/// The pen ignores a point this close, in pixels, to the one before it
/// (`EuclidianPen.MIN_POINT_DIST`).
const MIN_PEN_POINT_DIST: f64 = 3.0;
/// A step of the pen longer than this is never smoothed away
/// (`EuclidianPen.MAX_POINT_DIST`).
const MAX_PEN_POINT_DIST: f64 = 30.0;
/// The most angles one sample of the pen compares while it looks for the
/// start of its tail. The reference has no such bound and compares up to a
/// square of the points that lie within 60 px; an ordinary stroke needs two
/// comparisons, and a scribble that needs more than these gets a point of
/// its own, as it does where the reference finds no tail.
const MAX_PEN_TAIL_WORK: usize = 4096;

/// `GPoint2D.distance` of two pen points, in pixels (`Math.hypot`).
fn pen_distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// `EuclidianPen.angle`: whether `a` and `c` are not on one line with `b`
/// within 5 degrees (`MAX_POINT_COS`); points that coincide are not.
fn pen_turns(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
    let (dx1, dy1) = (a.0 - b.0, a.1 - b.1);
    let (dx2, dy2) = (c.0 - b.0, c.1 - b.1);
    let cos = (dx1 * dx2 + dy1 * dy2).abs() / dx1.hypot(dy1) / dx2.hypot(dy2);
    cos.is_nan() || cos < (std::f64::consts::PI / 36.0).cos()
}

/// `EuclidianPen.tailStart`: whether an earlier point, from the third last
/// back to the second, starts a straight tail that ends at `new`. The search
/// ends without one at the first point further than 60 px from `new`.
fn pen_has_tail(points: &[(f64, f64)], new: (f64, f64)) -> bool {
    let n = points.len();
    let mut work = MAX_PEN_TAIL_WORK;
    for i in 3..n {
        let current = points[n - i];
        if pen_distance(current, new) > 2.0 * MAX_PEN_POINT_DIST {
            return false;
        }
        let mut straight = true;
        for j in 1..i {
            let Some(left) = work.checked_sub(1) else {
                return false;
            };
            work = left;
            // the reference tests the rest too, with the same outcome
            if pen_turns(new, points[n - j], current) {
                straight = false;
                break;
            }
        }
        if straight {
            return true;
        }
    }
    false
}

/// Adds the position of the pointer, in pixels of the drawing, to the points
/// of the pen as `EuclidianPen.addPointPenMode` does. The points stay in
/// pixels until the release, as in the reference, so that the halving below
/// is exact and its result does not depend on the scale of the view:
/// - a position within 3 px of the last point is ignored;
/// - a step of more than 30 px, the second point, and a position that no
///   straight tail leads to add a point;
/// - otherwise the last point moves to the position, and the one before it
///   to the middle between itself and the old last point.
///
/// Not more than `MAX_PEN_SAMPLES` points are kept: later positions are
/// ignored, as by `add_pen_sample`.
fn add_pen_point(points: &mut Vec<(f64, f64)>, new: (f64, f64)) {
    let n = points.len();
    let Some(&last) = points.last() else {
        points.push(new);
        return;
    };
    if n >= MAX_PEN_SAMPLES {
        return;
    }
    let dist = pen_distance(last, new);
    if dist > MIN_PEN_POINT_DIST {
        if dist > MAX_PEN_POINT_DIST || n < 2 || !pen_has_tail(points, new) {
            points.push(new);
        } else {
            let before = points[n - 2];
            points[n - 2] = ((last.0 + before.0) / 2.0, (last.1 + before.1) / 2.0);
            points[n - 1] = new;
        }
    }
}

/// The points of the pen in the coordinates of the drawing
/// (`GeoLocusStroke.scalePoints`): the terms of
/// `EuclidianView.toRealWorldCoordX` and `toRealWorldCoordY`, in their
/// order, with the origin of the camera (`xZero`, `yZero`) and the inverse
/// scales (`invXscale`, `invYscale`), and each coordinate cleaned as the
/// reference cleans it (`DoubleUtil.checkDecimalFraction`).
fn pen_world_points(points: &mut [(f64, f64)], t: &ViewTransform) {
    use geo_app_core::snap::check_decimal_fraction;
    let (x_zero, y_zero) = t.origin();
    let (inv_x_scale, inv_y_scale) = (t.xscale().recip(), t.yscale().recip());
    for point in points {
        let x = (point.0 - x_zero) * inv_x_scale;
        let y = (y_zero - point.1) * inv_y_scale;
        *point = (check_decimal_fraction(x), check_decimal_fraction(y));
    }
}

/// `Smoothing.SCALE`: the lengths below are pixels.
const PEN_SMOOTHING_SCALE: f64 = 1.0;
/// The `streamline` of `Smoothing.getStrokePoints`.
const PEN_STREAMLINE: f64 = 0.0;

/// `Smoothing.transform` of the points of one gesture of the pen, in pixels,
/// which `GeoLocusStroke.appendPointArray` applies before it scales them.
/// `None` stands for the empty list the reference returns for fewer than
/// three points: the caller then keeps the points as they are, as the
/// reference does (`addSegment` of the unchanged points).
///
/// First (`getStrokePoints`) every point but the last is replaced by the
/// interpolation from the point kept before it, with a weight that is 1 at
/// this streamline, and gets the unit vector back to that point and the
/// length drawn so far; the points before 3 px of length are left out. The
/// length counts the steps to such left out points too, as in the reference.
/// The reference compares the points there with `Objects.equals`, which is
/// the identity for `GPoint2D` and never holds for two points of the pen, so
/// equal coordinates are not skipped here either: their vector is NaN, which
/// every comparison below takes for no corner.
///
/// Then (`getStrokeOutlinePoints`) the points within 3 px of length of the
/// end but the last are left out, a point where the vectors turn by more
/// than a right angle is a corner, written twice after the point kept before
/// it (twice more where the turn is only found behind the corner), and of
/// the other points, but the first two and the last, only those further than
/// 2 px from the point written last are kept.
///
/// The work is linear and the lists are bounded: an input of more than
/// `MAX_PEN_SAMPLES` points is not smoothed, and neither is a scribble whose
/// corners would make more than that many points (the reference has no such
/// bound); both keep the unchanged points, as `None` says.
fn pen_smooth(points: &[(f64, f64)]) -> Option<Vec<(f64, f64)>> {
    /// A point with its unit vector to the point before and its length.
    struct Smooth {
        at: (f64, f64),
        direction: (f64, f64),
        length: f64,
    }
    // `dpr`
    let dot = |a: (f64, f64), b: (f64, f64)| a.0 * b.0 + a.1 * b.1;
    if !(3..=MAX_PEN_SAMPLES).contains(&points.len()) {
        return None;
    }
    let min_length = 3.0 / PEN_SMOOTHING_SCALE;
    let weight = 0.15 + (1.0 - PEN_STREAMLINE) * 0.85;
    let max = points.len() - 1;
    let mut stroke = Vec::with_capacity(points.len());
    stroke.push(Smooth {
        at: points[0],
        direction: (1.0, 1.0),
        length: 0.0,
    });
    let mut reached_min_length = false;
    let mut length = 0.0;
    let mut previous = points[0];
    for (i, &input) in points.iter().enumerate().skip(1) {
        let at = if i == max {
            input
        } else {
            // `lrp`: `add(A, mul(sub(B, A), t))`
            (
                previous.0 + (input.0 - previous.0) * weight,
                previous.1 + (input.1 - previous.1) * weight,
            )
        };
        length += pen_distance(previous, at);
        if i < max && !reached_min_length {
            if length < min_length {
                continue;
            }
            reached_min_length = true;
        }
        // `uni(sub(prev.point, point))`
        let (dx, dy) = (previous.0 - at.0, previous.1 - at.1);
        let norm = dx.hypot(dy);
        stroke.push(Smooth {
            at,
            direction: (dx / norm, dy / norm),
            length,
        });
        previous = at;
    }
    // the last point is always kept, so that there are two
    stroke[0].direction = stroke[1].direction;

    let last = stroke.len() - 1;
    let total = stroke[last].length;
    // one step adds three points at most
    let mut outline = Vec::with_capacity(MAX_PEN_SAMPLES + 3);
    let mut previous_direction = stroke[0].direction;
    let mut written = stroke[0].at;
    let mut kept = written;
    let mut previous_is_corner = false;
    for (i, point) in stroke.iter().enumerate() {
        if i < last && total - point.length < min_length {
            continue;
        }
        let next_dot = if i < last {
            dot(point.direction, stroke[i + 1].direction)
        } else {
            1.0
        };
        let is_corner = dot(point.direction, previous_direction) < 0.0 && !previous_is_corner;
        let next_is_corner = next_dot.is_finite() && next_dot < 0.0;
        if is_corner || next_is_corner {
            outline.push(kept);
            written = kept;
            if next_is_corner {
                outline.extend([point.at, point.at]);
                previous_is_corner = true;
            } else {
                outline.push(kept);
            }
        } else {
            previous_is_corner = false;
            if i == last {
                outline.push(point.at);
            } else {
                kept = point.at;
                let (dx, dy) = (kept.0 - written.0, kept.1 - written.1);
                if i <= 1 || dx * dx + dy * dy > (2.0 / PEN_SMOOTHING_SCALE).powi(2) {
                    outline.push(kept);
                    written = kept;
                }
                previous_direction = point.direction;
            }
        }
        if outline.len() > MAX_PEN_SAMPLES {
            return None;
        }
    }
    Some(outline)
}

/// The points `GeoLocusStroke.appendPointArray` adds to a stroke for one
/// gesture of the pen, already in the coordinates of the drawing; `scale` is
/// the width of a pixel (`getInvXscale`).
///
/// Fewer than three points are a move to the first and a line to the last,
/// which is the same point for a click (`addSegment`), and nothing else: the
/// reference goes on past the `ensureTrailingNaN` that ends a longer gesture.
/// Otherwise (`processContinuous`) the points but the first and the last are
/// control points of quadratic pieces that meet in the middle between two of
/// them, written as cubic pieces; a piece whose control point is on the line
/// of its ends is a line. The stroke ends with a line to the last point and a
/// break. The terms are combined in the order of the reference, which decides
/// the last bits.
///
/// The points are those `pen_smooth` (`Smoothing.transform`) leaves, which
/// the reference applies first: a corner comes twice among them, and makes
/// the pieces meet in it.
fn pen_path(points: &[(f64, f64)], scale: f64) -> Vec<geo_kernel::algo::stroke::StrokePoint> {
    use geo_kernel::algo::stroke::{Segment, StrokePoint};
    let at = |(x, y): (f64, f64), segment| StrokePoint { x, y, segment };
    // `MyPoint.barycenter(1 / 3.0, to)`
    let third = |from: (f64, f64), to: (f64, f64)| {
        let t = 1.0 / 3.0;
        ((1.0 - t) * from.0 + t * to.0, (1.0 - t) * from.1 + t * to.1)
    };
    let (Some(&start), Some(&end)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    if points.len() < 3 {
        return vec![at(start, Segment::Move), at(end, Segment::Line)];
    }
    let mut path = Vec::with_capacity(3 * points.len());
    let mut control = points[1];
    let mut last = (
        (points[1].0 + points[2].0) / 2.0,
        (points[1].1 + points[2].1) / 2.0,
    );
    path.extend([
        at(start, Segment::Move),
        at(third(control, start), Segment::Control),
        at(third(control, last), Segment::Control),
        at(last, Segment::Curve),
    ]);
    for pair in points[2..].windows(2) {
        let (a, b) = (pair[0], pair[1]);
        control = (2.0 * last.0 - control.0, 2.0 * last.1 - control.1);
        let next = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
        // `areCollinear`
        let cross =
            (last.0 - control.0) * (last.1 - next.1) - (last.0 - next.0) * (last.1 - control.1);
        if -(scale * scale) < cross && cross < scale * scale {
            path.push(at(next, Segment::Line));
            last = next;
            continue;
        }
        path.push(at(third(control, last), Segment::Control));
        last = next;
        path.push(at(third(control, last), Segment::Control));
        path.push(at(last, Segment::Curve));
    }
    path.push(at(end, Segment::Line));
    path.push(at((f64::NAN, f64::NAN), Segment::Line));
    path
}

/// Measured in the reference at 112919f (desktop, 50 px a unit, the origin
/// at (506, 424)): a press at (-3, 2), ten evenly spaced drags to (-1, 2)
/// and the release there.
#[cfg(test)]
#[test]
fn pen_input_is_sampled_and_curved_as_the_reference_does() {
    use geo_kernel::algo::stroke::Segment::{Control, Curve, Line, Move};
    // the same view, whose origin is not at a whole pixel to the last bit
    let t = ViewTransform::new(
        geo_kernel::svg::View {
            xmin: -10.12,
            ymin: -8.48,
            xmax: 10.12,
            ymax: 8.48,
        },
        1012.0,
        848.0,
    );
    let pointer = |x: f32, pressed| egui::Event::PointerButton {
        pos: pos2(x, 324.0),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut events = vec![pointer(356.0, true)];
    events.extend(
        (1..=10u8).map(|i| egui::Event::PointerMoved(pos2(356.0 + 10.0 * f32::from(i), 324.0))),
    );
    let pen = |events: &[egui::Event], samples: &mut PenSamples| {
        feed_pen(
            (samples, &mut 0.0),
            &t,
            (events, 0.0),
            false,
            |_| true,
            |pos| (f64::from(pos.x), f64::from(pos.y)),
        )
    };
    // before the release: the points of the pen in pixels, which the
    // preview joins, to the last bit
    let mut samples = Vec::new();
    assert!(pen(&events, &mut samples).is_empty());
    let pixels = [356.0, 366.0, 406.625, 438.5, 456.0].map(|x| (x, 324.0));
    assert_eq!(samples, pixels);
    // the release at the last position adds nothing
    let strokes = pen(&[pointer(456.0, false)], &mut samples);
    assert!(samples.is_empty());
    assert_eq!(strokes.len(), 1);
    let world = &strokes[0].0;
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9;
    let wanted = [-3.0, -2.8, -1.9875, -1.35, -1.0];
    assert_eq!(world.len(), wanted.len(), "{world:?}");
    for (point, x) in world.iter().zip(wanted) {
        assert!(near(point.0, x) && near(point.1, 2.0), "{world:?}");
    }

    let path = pen_path(world, 1.0 / t.xscale());
    let expected = [
        (Move, -3.0),
        (Control, -2.866_666_666_666_666_7),
        (Control, -2.664_583_333_333_333_3),
        (Curve, -2.393_75),
        (Line, -1.668_750_000_000_000_2),
        (Line, -1.175),
        (Line, -1.0),
    ];
    assert_eq!(path.len(), expected.len() + 1, "{path:?}");
    for (point, (segment, x)) in path.iter().zip(expected) {
        assert!(
            point.segment == segment && near(point.x, x) && near(point.y, 2.0),
            "{point:?}, expected {segment:?} at {x}"
        );
    }
    assert!(!path[expected.len()].is_defined(), "the break that ends it");
    // points that are exact decimal fractions give the bits of the reference
    let exact = pen_path(&wanted.map(|x| (x, 2.0)), 0.02);
    for (point, (_, x)) in exact.iter().zip(expected) {
        assert_eq!((point.x.to_bits(), point.y), (x.to_bits(), 2.0));
    }

    // a point, and a segment (`addSegment`)
    for points in [&[(1.0, 2.0)][..], &[(1.0, 2.0), (3.0, 4.0)][..]] {
        let path = pen_path(points, 0.02);
        let end = points[points.len() - 1];
        assert_eq!(path.len(), 2);
        assert_eq!((path[0].segment, path[0].x, path[0].y), (Move, 1.0, 2.0));
        assert_eq!(
            (path[1].segment, path[1].x, path[1].y),
            (Line, end.0, end.1)
        );
    }
    assert!(pen_path(&[], 0.02).is_empty());

    // a corner is kept: a step back is no straight tail
    let mut corner = Vec::new();
    for at in [
        (0.0, 0.0),
        (10.0, 0.0),
        (20.0, 0.0),
        (30.0, 0.0),
        (30.0, 10.0),
    ] {
        add_pen_point(&mut corner, at);
    }
    assert_eq!(corner.len(), 5);
    // within 3 px nothing changes; a step of more than 30 px adds a point
    add_pen_point(&mut corner, (30.0, 13.0));
    assert_eq!(corner.len(), 5);
    add_pen_point(&mut corner, (30.0, 41.0));
    assert_eq!(corner.last(), Some(&(30.0, 41.0)));
    assert_eq!(corner.len(), 6);
}

/// `Smoothing.transform` at 112919f, followed by hand for each input: short
/// gestures, a sampled line, noise at the ends and sharp turns.
#[cfg(test)]
#[test]
fn pen_points_are_smoothed_as_the_reference_does() {
    // fewer than three points: the empty list, the points stay as they are
    assert_eq!(pen_smooth(&[]), None);
    assert_eq!(pen_smooth(&[(1.0, 2.0)]), None);
    assert_eq!(pen_smooth(&[(1.0, 2.0), (30.0, 40.0)]), None);

    // three points on 3 px: the middle one is before the least length, and
    // the two that are left make a segment (`addSegment`)
    assert_eq!(
        pen_smooth(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]),
        Some(vec![(0.0, 0.0), (2.0, 0.0)])
    );
    // less than 3 px in all: the start is within the noise of the end too
    assert_eq!(
        pen_smooth(&[(0.0, 0.0), (1.0, 0.0), (1.5, 0.0)]),
        Some(vec![(1.5, 0.0)])
    );

    // the sampled line of the stroke measured in the reference is unchanged,
    // to the last bit: the weight of the interpolation is 1
    let line = [356.0, 366.0, 406.625, 438.5, 456.0].map(|x| (x, 324.0));
    assert_eq!(pen_smooth(&line), Some(line.to_vec()));

    // a point within 3 px of length of the end, and one within 2 px of the
    // point written last, are left out
    let on_x = |xs: &[f64]| xs.iter().map(|&x| (x, 0.0)).collect::<Vec<_>>();
    assert_eq!(
        pen_smooth(&on_x(&[0.0, 10.0, 20.0, 28.0, 30.0])),
        Some(on_x(&[0.0, 10.0, 20.0, 30.0]))
    );
    assert_eq!(
        pen_smooth(&on_x(&[0.0, 10.0, 11.5, 20.0, 30.0])),
        Some(on_x(&[0.0, 10.0, 20.0, 30.0]))
    );

    // a sharp turn (the vectors of the steps have a negative product): the
    // point kept before the corner once more, then the corner twice
    let (a, b, c, d, e) = (
        (0.0, 0.0),
        (10.0, 0.0),
        (20.0, 0.0),
        (14.0, 8.0),
        (8.0, 16.0),
    );
    assert_eq!(
        pen_smooth(&[a, b, c, d, e]),
        Some(vec![a, b, b, c, c, d, e])
    );
    // a right angle is no corner
    let (up, far) = ((20.0, 10.0), (20.0, 20.0));
    assert_eq!(
        pen_smooth(&[a, b, c, up, far]),
        Some(vec![a, b, c, up, far])
    );
    // a hook of less than 3 px back at the end: the point before the end is
    // left out as noise, so the turn is only found at the end, which the
    // reference replaces by the point kept last, twice
    assert_eq!(
        pen_smooth(&on_x(&[0.0, 10.0, 20.0, 18.0])),
        Some(on_x(&[0.0, 10.0, 10.0, 10.0]))
    );
    // equal points are not skipped (`Objects.equals` is the identity there)
    // and their undefined vector makes no corner
    assert_eq!(
        pen_smooth(&on_x(&[0.0, 10.0, 10.0, 20.0, 30.0])),
        Some(on_x(&[0.0, 10.0, 20.0, 30.0]))
    );

    // the bounds: no more points than the pen keeps go in or come out
    let long = vec![(0.0, 0.0); MAX_PEN_SAMPLES + 1];
    assert_eq!(pen_smooth(&long), None);
    let zigzag: Vec<_> = (0..MAX_PEN_SAMPLES)
        .map(|i| (40.0 * (i % 2) as f64, 0.0))
        .collect();
    assert_eq!(pen_smooth(&zigzag), None);
    let straight: Vec<_> = (0..MAX_PEN_SAMPLES)
        .map(|i| (4.0 * i as f64, 0.0))
        .collect();
    let smoothed = pen_smooth(&straight);
    assert_eq!(smoothed, Some(straight));
}

/// A gesture with a corner, from the events to the path: the points of the
/// pen are smoothed in pixels and then scaled, and the release adds no point
/// (`EuclidianPen.handleMouseReleasedForPenMode`), while a move of the frame
/// of the release is kept.
#[cfg(test)]
#[test]
fn pen_gesture_is_smoothed_before_it_is_scaled_and_ends_at_the_last_move() {
    use geo_kernel::algo::stroke::Segment::{Curve, Line, Move};
    // 50 px a unit, the origin at (506, 424)
    let t = ViewTransform::new(
        geo_kernel::svg::View {
            xmin: -10.12,
            ymin: -8.48,
            xmax: 10.12,
            ymax: 8.48,
        },
        1012.0,
        848.0,
    );
    let button = |x: f32, y: f32, pressed| egui::Event::PointerButton {
        pos: pos2(x, y),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let moved = |x: f32, y: f32| egui::Event::PointerMoved(pos2(x, y));
    let pen = |events: &[egui::Event], samples: &mut PenSamples| {
        feed_pen(
            (samples, &mut 0.0),
            &t,
            (events, 0.0),
            false,
            |_| true,
            |pos| (f64::from(pos.x), f64::from(pos.y)),
        )
    };
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9;
    let same = |points: &[(f64, f64)], wanted: &[(f64, f64)]| {
        points.len() == wanted.len()
            && points
                .iter()
                .zip(wanted)
                .all(|(a, b)| near(a.0, b.0) && near(a.1, b.1))
    };

    // steps of more than 30 px, each a point of the pen; the last move
    // comes in the frame of the release, which is at another position
    let mut samples = Vec::new();
    let first = [
        button(100.0, 100.0, true),
        moved(140.0, 100.0),
        moved(180.0, 100.0),
        moved(148.0, 140.0),
    ];
    assert!(pen(&first, &mut samples).is_empty());
    assert_eq!(samples.len(), 4);
    let strokes = pen(
        &[moved(116.0, 180.0), button(300.0, 300.0, false)],
        &mut samples,
    );
    assert!(samples.is_empty());
    assert_eq!(strokes.len(), 1);
    let world = &strokes[0].0;
    // the corner at (180, 100) twice, after the point before it once more
    let (a, b, c, d, e) = (
        (-8.12, 6.48),
        (-7.32, 6.48),
        (-6.52, 6.48),
        (-7.16, 5.68),
        (-7.8, 4.88),
    );
    assert!(same(world, &[a, b, b, c, c, d, e]), "{world:?}");

    // the pieces meet in the corner (`processContinuous`)
    let path = pen_path(world, 1.0 / t.xscale());
    assert_eq!(path[0].segment, Move);
    assert!(near(path[0].x, a.0) && near(path[0].y, a.1), "{path:?}");
    assert!(
        path.iter()
            .any(|p| p.segment != Move && near(p.x, c.0) && near(p.y, c.1)),
        "{path:?}"
    );
    let end = &path[path.len() - 2];
    assert_eq!(end.segment, Line);
    assert!(near(end.x, e.0) && near(end.y, e.1), "{path:?}");
    assert!(!path[path.len() - 1].is_defined());
    assert!(path.iter().any(|p| p.segment == Curve), "{path:?}");

    // a short gesture is the segment of its two points; the release alone
    // adds none, and a press with a release is a single point
    let strokes = pen(
        &[
            button(100.0, 100.0, true),
            moved(140.0, 100.0),
            button(180.0, 100.0, false),
            button(100.0, 100.0, true),
            button(180.0, 100.0, false),
        ],
        &mut samples,
    );
    assert_eq!(strokes.len(), 2);
    assert!(same(&strokes[0].0, &[a, b]), "{strokes:?}");
    assert!(same(&strokes[1].0, &[a]), "{strokes:?}");

    // the freehand tools still take the release as a sample
    let events: &[egui::Event] = &[button(100.0, 100.0, true), button(180.0, 100.0, false)];
    let strokes = feed_pen(
        (&mut samples, &mut 0.0),
        &t,
        (events, 0.0),
        true,
        |_| true,
        |pos| (f64::from(pos.x), f64::from(pos.y)),
    );
    assert_eq!(strokes.len(), 1);
    assert_eq!(strokes[0].0.len(), 2);
}

/// The points of the pen are bounded as the samples of the other tools.
#[cfg(test)]
#[test]
fn pen_point_count_is_bounded() {
    let mut points = Vec::new();
    for i in 0..(MAX_PEN_SAMPLES * 3) {
        // steps of 40 px: every one adds a point
        add_pen_point(&mut points, (40.0 * (i % 2) as f64, 0.0));
    }
    assert_eq!(points.len(), MAX_PEN_SAMPLES);
    // a full list is left as it is
    let full = points.clone();
    add_pen_point(&mut points, (40.0, 7.0));
    assert_eq!(points, full);
    // points that coincide start no tail (`angle` is undefined there)
    assert!(!pen_has_tail(&[(10.0, 10.0); 8], (14.0, 10.0)));
}

#[cfg(test)]
#[test]
fn closing_pen_frame_limits_repeated_presses_at_one_position() {
    let start = pos2(100.0, 100.0);
    let end = pos2(120.0, 100.0);
    // A press followed by a release without a pointer move is one dot.
    for (moved, length) in [(false, 1), (true, 2)] {
        let mut events = Vec::new();
        for _ in 0..20 {
            for (pos, pressed) in [(start, true), (end, false)] {
                if moved && !pressed {
                    // the pen ends where it was moved to: the release adds no
                    // point (`handleMouseReleasedForPenMode`)
                    events.push(egui::Event::PointerMoved(pos));
                }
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
            (&mut samples, &mut 0.0),
            &t,
            (&events, 0.0),
            false,
            |_| true,
            |pos| (f64::from(pos.x), f64::from(pos.y)),
        );
        assert_eq!(strokes.len(), STARTS + 1);
        assert!(strokes.iter().all(|(stroke, _)| stroke.len() == length));
        assert!(samples.is_empty());
    }
}

type PenSamples = Vec<(f64, f64)>;

fn feed_pen(
    (samples, started): (&mut PenSamples, &mut f64),
    t: &ViewTransform,
    (events, time): (&[egui::Event], f64),
    secondary: bool,
    owns: impl Fn(egui::Pos2) -> bool,
    local: impl Fn(egui::Pos2) -> (f64, f64),
) -> Vec<(PenSamples, f64)> {
    // The pen (the tool that does not draw with the secondary button) keeps
    // its points in pixels and samples them as `EuclidianPen` does; the
    // freehand tools keep their samples in the coordinates of the drawing.
    let sample = |samples: &mut PenSamples, at: (f64, f64)| {
        if secondary {
            add_pen_sample(samples, t, at);
        } else {
            add_pen_point(samples, at);
        }
    };
    // One stroke may already be in flight, in addition to the frame's starts.
    let mut completed = Vec::new();
    for event in events {
        match *event {
            egui::Event::PointerButton {
                pos,
                button,
                pressed: true,
                ..
            } if owns(pos) && pen_button(button, secondary) => {
                samples.clear();
                *started = time;
                sample(samples, local(pos));
            }
            egui::Event::PointerMoved(pos) if !samples.is_empty() => {
                sample(samples, local(pos));
            }
            egui::Event::PointerButton {
                pos,
                button,
                pressed: false,
                ..
            } if !samples.is_empty() && pen_button(button, secondary) => {
                // The release is no point of the pen
                // (`handleMouseReleasedForPenMode` does not read its
                // position): the stroke ends at the last move, and a move
                // of the frame of the release comes before it among the
                // events and is taken above. The freehand tools take the
                // release as before.
                if secondary {
                    add_pen_sample(samples, t, local(pos));
                }
                let mut stroke = std::mem::take(samples);
                if !secondary {
                    // `GeoLocusStroke.appendPointArray`: smoothed in pixels,
                    // then scaled; too few points are scaled as they are
                    if let Some(smoothed) = pen_smooth(&stroke) {
                        stroke = smoothed;
                    }
                    pen_world_points(&mut stroke, t);
                }
                completed.push((stroke, *started));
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

fn pen_button(button: egui::PointerButton, secondary: bool) -> bool {
    button == egui::PointerButton::Primary
        || (secondary && button == egui::PointerButton::Secondary)
}

pub(crate) fn finish_pen_stroke(app: &mut App, samples: PenSamples, started: f64, released: f64) {
    let view = app.view_at();
    let revision = app.wb.rebuilds();
    // The points of a gesture, smoothed by `feed_pen`, are not the vertices
    // that the command `PenStroke` smooths, and get no break that the
    // reference does not add: the stroke, its journal line and the file hold
    // what those of the reference do.
    let x_scale = match app.view {
        Some((_, t)) => t.xscale(),
        None => app.wb.construction().view()[4],
    };
    let path = pen_path(&samples, x_scale.recip());
    // EuclidianPen stops the timer on press and restarts it on release.
    if let Some((id, previous_view, previous_revision, previous_time)) = app.pen_group.take() {
        if (0.0..1.5).contains(&(started - previous_time))
            && view == previous_view
            && revision == previous_revision
            && app.wb.extend_pen_path(id, &path)
        {
            app.pen_group = Some((id, view, revision, released));
            app.select_only(Some(id));
            return;
        }
    }
    let c = app.wb.construction();
    let label = geo_app_core::labels::next_label(Kind::PenStroke, |label| c.id(label).is_some());
    // the frozen points, as the journal keeps a stroke that was added to
    let stroke = geo_kernel::algo::stroke::StrokeData {
        points: std::sync::Arc::new(path),
        defined: true,
    };
    let definition = geo_kernel::algo::stroke::saved_definition(&stroke);
    let line = format!("{label} = {definition}");
    app.apply_outcome(crate::tools::Outcome::Run(vec![line]));
    if let Some(id) = app.wb.construction().id(&label) {
        app.wb.store_new_stroke(id);
        app.pen_group = Some((id, view, app.wb.rebuilds(), released));
    }
}

const MAX_LIST_TOOL_MEMBERS: usize = 256;
const MAX_LIST_TOOL_WORK: usize = 4096;

/// The visible objects the selection rectangle encloses (`HitDetector
/// .setHits(rect)`), in construction order. `None`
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
        if !app.wb.is_drawn(id) || !app.wb.selection_allowed(id) {
            continue;
        }
        let inside = geo_app_core::rectangle::encloses(c, &palette, id, t, bounds, work_left)?;
        if inside {
            hits.push(id);
            if hits.len() > MAX_LIST_TOOL_MEMBERS {
                return None;
            }
        }
    }
    Some(hits)
}

fn create_list(app: &mut App, mut ids: Vec<Id>, mut work_left: usize) -> Option<Vec<Id>> {
    use geo_kernel::Def;
    if !(2..=MAX_LIST_TOOL_MEMBERS).contains(&ids.len()) {
        return None;
    }
    let c = app.wb.construction();
    use geo_kernel::algo::polygon::PolygonDef;
    let selected: std::collections::BTreeSet<_> = ids.iter().copied().collect();
    let mut parents = app.wb.selected_polygon_outputs(&selected, &mut work_left)?;
    for &id in &ids {
        if matches!(c.kind(id), Kind::Arc | Kind::Sector) {
            parents.extend(c.inputs(id).filter(|&input| c.kind(input) == Kind::Point));
            continue;
        }
        match c.def(id) {
            Def::Segment(a, b) | Def::Polygon(PolygonDef::Regular { a, b, .. }) => {
                parents.extend([a, b]);
            }
            Def::Polygon(PolygonDef::Polygon(list) | PolygonDef::PolyLine(list)) => {
                let vertices = c.list(list);
                work_left = work_left.checked_sub(vertices.len())?;
                parents.extend(vertices.iter().copied().filter(|id| selected.contains(id)));
            }
            _ => {}
        }
    }
    ids.retain(|id| !parents.contains(id));
    if ids.len() < 2 || ids.iter().map(|&id| c.label(id).len()).sum::<usize>() > 16384 {
        return None;
    }
    // the axes are hit last (`HitDetector.setHits`)
    ids.sort_by_key(|&id| {
        let axis = id.index() >= c.len();
        (axis, (!axis).then(|| c.drawing_order(id)), id)
    });
    let label = geo_app_core::labels::next_label(Kind::List, |label| c.id(label).is_some());
    let members = ids
        .iter()
        .map(|&id| c.label(id))
        .collect::<Vec<_>>()
        .join(", ");
    app.apply_outcome(crate::tools::Outcome::Run(vec![format!(
        "{label} = {{{members}}}"
    )]));
    Some(ids)
}

fn editable_input_box(c: &geo_kernel::Construction, id: Id) -> Option<Id> {
    c.editable_input_box_link(id)
}

fn input_box_rect(c: &geo_kernel::Construction, id: Id, canvas: Rect, t: &ViewTransform) -> Rect {
    let [x, y, width, height] = geo_app_core::widget::Look::of(c, None, id)
        .input_field(c, None, id, t)
        .rect
        .map(|v| v as f32);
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
    let Some(id) = c
        .id(label)
        .filter(|&id| editable_input_box(c, id).is_some())
    else {
        return;
    };
    if c.input_box_temporary_text(id).is_none() && text == c.input_box_value_text(id) {
        wb.clear_input_box_draft(label);
        return;
    }
    // the box shows a wrong text, and its script runs all the same
    let symbolic = c.symbolic_mode(id);
    let submit = if symbolic {
        wb.submit_editor(id, text)
    } else {
        wb.submit_input_box(id, text)
    };
    if submit.is_ok() {
        wb.clear_input_box_draft(label);
    }
    // Only the plain text field calls GeoInputBox.textSubmitted.
    // SymbolicEditor.applyChanges calls updateLinkedGeo alone.
    if !symbolic {
        let _ = wb.click(label, Some(text));
    }
}

// Bound the work of editing and laying out a draft. Long stored values
// keep their preview and may be edited through the algebra panel.
const MAX_INPUT_BOX_EDIT_CHARS: usize = 16_384;

/// Delimiters in the symbolic editor create a nested field. The submission
/// still goes through the linked object's normal algebra parser.
fn edit_math_input(
    text: &mut String,
    selection: std::ops::Range<usize>,
    input: &str,
) -> Option<usize> {
    let byte = |index| {
        text.char_indices()
            .nth(index)
            .map_or(text.len(), |(byte, _)| byte)
    };
    let start = byte(selection.start);
    let end = byte(selection.end);
    if selection.is_empty() && matches!(input, ")" | "]" | "}") && text[end..].starts_with(input) {
        return Some(selection.end + 1);
    }
    let (open, close) = match input {
        "(" => ("(", ")"),
        "[" => ("[", "]"),
        "{" => ("{", "}"),
        "^" => ("^(", ")"),
        "/" => ("/(", ")"),
        "√" => ("sqrt(", ")"),
        _ => return None,
    };
    if text.chars().count() + open.len() + close.len() > MAX_INPUT_BOX_EDIT_CHARS {
        return Some(selection.end);
    }
    text.insert_str(end, close);
    text.insert_str(start, open);
    Some(if selection.is_empty() {
        selection.start + open.len()
    } else {
        selection.end + open.len() + close.len()
    })
}

#[cfg(test)]
#[test]
fn symbolic_input_places_the_caret_inside_a_nested_field() {
    let mut text = "π".to_owned();
    assert_eq!(edit_math_input(&mut text, 1..1, "^"), Some(3));
    assert_eq!(text, "π^()");
    text.insert(4, '2');
    assert_eq!(edit_math_input(&mut text, 4..4, ")"), Some(5));
    assert_eq!(text, "π^(2)");
    assert_eq!(edit_math_input(&mut text, 0..5, "("), Some(7));
    assert_eq!(text, "(π^(2))");
}

mod input_buffer;

fn input_box_editor(
    app: &mut App,
    ui: &mut Ui,
    canvas: Rect,
    t: &ViewTransform,
    painted_input_boxes: &[(Id, geo_app_core::geom::Rect)],
    clicked: Option<Option<Id>>,
    presses: &[Option<egui::Pos2>; STARTS],
) {
    let mut draft = app.input_box_edit.take();
    let script_focus = app.wb.take_script_input_box_focus();
    if app
        .wb
        .take_input_box_reset(draft.as_ref().map(|edit| edit.label.as_str()))
    {
        if let Some((edit, id)) = draft.as_mut().and_then(|edit| {
            let id = app.wb.construction().id(&edit.label)?;
            Some((edit, id))
        }) {
            edit.text = app.wb.construction().input_box_edit_text(id).into_owned();
            edit.changed = false;
        }
    }
    // a script opens the editor whatever the tool is (`CmdSelectObjects`)
    if app.tool.tool() != Tool::Move && script_focus.is_none() && draft.is_none() {
        return;
    }

    let c = app.wb.construction();
    let active = draft
        .as_ref()
        .and_then(|edit| c.id(&edit.label))
        .filter(|&id| editable_input_box(c, id).is_some());
    let unpainted = active
        .filter(|id| !painted_input_boxes.iter().any(|(painted, _)| painted == id))
        .map(|id| (id, input_box_rect(c, id, canvas, t).core()));
    let script_target = script_focus.and_then(|label| c.id(&label)).filter(|id| {
        painted_input_boxes
            .iter()
            .any(|&(painted, _)| painted == *id)
    });
    let clicked = script_target.map(Some).or(clicked);
    let next = clicked
        .flatten()
        .filter(|&id| app.wb.is_drawn(id) && editable_input_box(c, id).is_some());
    let tab = active.is_some() && ui.input(|i| i.key_pressed(egui::Key::Tab));
    let enter = active.is_some() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut focused = None;
    let mut submitted = None;
    let mut editor_change = None;
    let mut entered_unchanged = None;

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
            let look = geo_app_core::widget::Look::of(c, app.wb.palette().imported_style(id), id);
            let watched = c.symbolic_mode(id)
                && c.ggbscript(&edit.label, geo_kernel::kernel::control::CHANGE)
                    .is_some();
            let linked = c.input_box_link(id).map(|id| c.kind(id));
            let math = c.symbolic_mode(id) && linked.is_some_and(|kind| kind != Kind::Text);
            if edit.request_focus {
                // The widget ID can be reused by a later editing session.
                egui::TextEdit::store_state(ui.ctx(), field, Default::default());
            }
            let mut input = input_buffer::Buffer::new(
                std::mem::take(&mut edit.text),
                watched,
                math,
                math && linked == Some(Kind::Angle),
            );
            let put = |ui: &mut Ui, text: &mut input_buffer::Buffer| {
                let mut field = egui::TextEdit::singleline(text)
                    .id(field)
                    .char_limit(MAX_INPUT_BOX_EDIT_CHARS)
                    .desired_width(rect.width())
                    .align(egui::Align2::LEFT_CENTER)
                    .min_size(rect.size());
                if look.serif || look.multiplier != 1.0 {
                    field = field.font(theme::canvas_font(
                        look.input_font_size() as f32,
                        look.serif,
                        false,
                    ));
                }
                ui.put(rect, field)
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
                let widget = put(ui, &mut input);
                widget.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::TextInput, true, input_box_name(c, id))
                });
                widget
            } else {
                ui.scope(|ui| {
                    ui.set_opacity(0.0);
                    put(ui, &mut input)
                })
                .inner
            };
            if let Some(previous) = previous {
                ui.ctx().options_mut(|options| {
                    options.input_options.surrender_focus_on = previous;
                });
            }
            edit.changed |= widget.changed();
            let (text, changes) = input.finish();
            edit.text = text;
            editor_change = changes.map(|changes| (edit.label.clone(), changes));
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
                // Enter hands the text to the linked object even unchanged
                // (`InputFieldKeyListener.keyReleased`).
                if !edit.changed && enter && (widget.has_focus() || widget.lost_focus()) {
                    entered_unchanged = Some(id);
                }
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

    // An On Change script runs before submission and can remove a
    // field. Resolve focus by label again after it has run.
    let mut target = next.or(focused);
    if let Some((original, changes)) = editor_change {
        let wanted = target.map(|id| c.label(id).to_owned());
        let mut label = original.clone();
        let generation = app.wb.rebuilds();
        changes.dispatch(|text| {
            app.wb.editor_key_in_box(&mut label, text).is_ok()
                && app.wb.construction().id(&label).is_some()
        });
        if app.wb.rebuilds() != generation {
            forget_stale_ids(app);
        }
        let c = app.wb.construction();
        target = wanted.and_then(|name| c.id(if name == original { &label } else { &name }));
        let current = c
            .id(&label)
            .filter(|&id| editable_input_box(c, id).is_some());
        if current.is_none() {
            app.input_box_edit = None;
            submitted = None;
            entered_unchanged = None;
        } else {
            for edit in submitted.iter_mut().chain(&mut app.input_box_edit) {
                edit.label.clone_from(&label);
            }
            if entered_unchanged.is_some() {
                entered_unchanged = current;
            }
        }
    }
    if let Some(edit) = submitted {
        app.wb
            .run_grouped(|wb| commit_input_box(wb, &edit.label, &edit.text));
    }
    let c = app.wb.construction();
    if let Some((id, link)) =
        entered_unchanged.and_then(|id| Some((id, editable_input_box(c, id)?)))
    {
        if let Some(text) = c
            .input_box_rounded_number(id, link)
            .filter(|text| *text != c.input_box_value_text(id))
        {
            let label = c.label(id).to_owned();
            app.wb.run_grouped(|wb| commit_input_box(wb, &label, &text));
        } else {
            app.wb.update_unchanged(link);
        }
    }
    if app.input_box_edit.is_none() {
        if let Some(id) = target {
            if !edit_input_box(app, ui.ctx(), id) {
                ui.ctx().memory_mut(|memory| {
                    memory.surrender_focus(ui.scope_id().with(("canvas_input_box", id.index())));
                });
            }
        }
    }
}

/// Opens the editor of the input box `id`, with all of its text selected
/// (`focusAndShowTextField`). Returns whether it is one that can be edited.
pub(crate) fn edit_input_box(app: &mut App, ctx: &egui::Context, id: Id) -> bool {
    let c = app.wb.construction();
    if !app.wb.is_drawn(id) || editable_input_box(c, id).is_none() {
        return false;
    }
    let saved = app.wb.saved_style(c.label(id));
    let text = geo_app_core::widget::input_box_draft(c, saved, id)
        .map_or_else(|| c.input_box_edit_text(id), |(_, eval)| eval.into());
    if text.char_indices().nth(MAX_INPUT_BOX_EDIT_CHARS).is_some() {
        return false;
    }
    app.input_box_edit = Some(InputBoxEdit {
        label: c.label(id).to_owned(),
        text: text.into_owned(),
        request_focus: true,
        changed: false,
    });
    ctx.request_repaint();
    true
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

/// The Function Inspector's objects in the view (`updateGeos`): the test
/// point and what goes with it on the point tab, the graph over the interval,
/// its integral, its ends and its extremes on the interval tab.
fn paint_inspector(app: &App, painter: &egui::Painter, rect: Rect, t: &ViewTransform) {
    use geo_app_core::editor::Mark;
    let Some(inspector) = &app.inspector else {
        return;
    };
    let overlay = inspector.overlay(&app.wb);
    let screen = |(x, y): (f64, f64)| {
        let (sx, sy) = t.world_to_screen(x, y);
        rect.min + vec2(sx as f32, sy as f32)
    };
    let color = theme::INSPECTOR;
    if overlay.interval.is_some() {
        let graph = inspector.interval_graph(&app.wb, rect.width() as usize);
        let axis = screen((0.0, 0.0)).y;
        // `integralGeo`: the region between the graph and the x-axis
        let mut mesh = egui::Mesh::default();
        let shade = color.gamma_multiply(0.25);
        for pair in graph.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(screen);
            if !(a.is_finite() && b.is_finite()) {
                continue;
            }
            let first = mesh.vertices.len() as u32;
            for at in [a, b, pos2(b.x, axis), pos2(a.x, axis)] {
                mesh.colored_vertex(at, shade);
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        }
        painter.add(mesh);
        let stroke = Stroke::new(draw::CURVE_WIDTH + 5.0, color);
        for run in graph
            .split(|p| !(p.0.is_finite() && p.1.is_finite()))
            .filter(|run| run.len() > 1)
        {
            painter.add(egui::Shape::line(
                run.iter().copied().map(screen).collect(),
                stroke,
            ));
        }
    }
    for [a, b] in overlay.dashed {
        // `LINE_TYPE_DASHED_SHORT`, thickness 3
        draw::styled_path(
            painter,
            vec![screen(a), screen(b)],
            Stroke::new(3.0, color),
            10,
        );
    }
    let stroke = Stroke::new(draw::CURVE_WIDTH, color);
    if let Some([a, b, c]) = overlay.tangent {
        let norm = a.hypot(b);
        let (w, h) = (rect.width() as f64, rect.height() as f64);
        let (cx, cy) = t.screen_to_world(w / 2.0, h / 2.0);
        let corner = t.screen_to_world(0.0, 0.0);
        let reach = (corner.0 - cx).hypot(corner.1 - cy);
        let off = (a * cx + b * cy + c) / (norm * norm);
        let (px, py) = (cx - off * a, cy - off * b);
        let (dx, dy) = (-b / norm * reach, a / norm * reach);
        let ends = [(px - dx, py - dy), (px + dx, py + dy)].map(screen);
        if ends.iter().all(|p| p.is_finite()) {
            painter.line_segment(ends, stroke);
        }
    }
    if let Some(((cx, cy), r)) = overlay.circle {
        const SIDES: usize = 128;
        let points: Vec<egui::Pos2> = (0..SIDES)
            .map(|i| {
                let angle = std::f64::consts::TAU * i as f64 / SIDES as f64;
                screen((cx + r * angle.cos(), cy + r * angle.sin()))
            })
            .collect();
        if points.iter().all(|p| p.is_finite()) {
            painter.add(egui::Shape::closed_line(points, stroke));
        }
    }
    for (x, y, mark) in overlay.points {
        let at = screen((x, y));
        if !at.is_finite() {
            continue;
        }
        match mark {
            Mark::Test | Mark::End => draw::point_shape(painter, at, color, 4.0),
            Mark::Table => draw::point_shape(painter, at, theme::INSPECTOR_TABLE, 3.0),
            Mark::Extremum => {
                // `POINT_STYLE_FILLED_DIAMOND`
                let r = 4.0 * std::f32::consts::SQRT_2;
                let corners = vec![
                    at + vec2(0.0, -r),
                    at + vec2(r, 0.0),
                    at + vec2(0.0, r),
                    at + vec2(-r, 0.0),
                ];
                painter.add(egui::Shape::convex_polygon(
                    corners,
                    theme::INSPECTOR_EXTREMUM,
                    Stroke::NONE,
                ));
            }
        }
    }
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
            // an undo step. A fixed-bounds view does not zoom.
            Icon::ZoomIn | Icon::ZoomOut if app.wb.view_bounds().is_none() => {
                let factor = match icon {
                    Icon::ZoomIn => ZOOM_BUTTON,
                    _ => 1.0 / ZOOM_BUTTON,
                };
                cam.zoom_at(factor, 0.5 * w, 0.5 * h, w, h, app.rules.scale_limits);
                app.wb.view_animated();
            }
            // The standard view (`onHomePressed`), stored as a step.
            Icon::Home => {
                let before = *cam;
                app.wb.moves_to_standard_view(before);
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
    app.settle_undefined_result_notice();
    if let Some(notice) = app
        .wb
        .notice
        .as_ref()
        .filter(|_| app.wb.script_error().is_none())
    {
        let lift = if tip { 66.0 } else { 0.0 };
        if floating::snackbar(ui, &mut app.overlays, rect, notice, lift) {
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

/// `Small`, `Medium` and `Large` of the reference's Polish texts.
pub(crate) const ERASER_SIZE_NAMES: [&str; 3] = ["Mały", "Średnia", "duży"];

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
            app.set_style_bar(!app.style_bar);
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
    // `EuclidianStyleBarD`: the delete tool has the sizes of its square
    // (`btnDeleteSize`) in the place of the buttons of the view.
    if app.tool.tool() == Tool::Delete {
        let icons = [Icon::EraserSmall, Icon::EraserMedium, Icon::EraserLarge];
        let sizes = icons
            .into_iter()
            .zip(ERASER_SIZE_NAMES)
            .zip(geo_app_core::toolpress::ERASER_SIZES);
        for (i, ((icon, tip), size)) in sizes.enumerate() {
            let left = toggle.left() - 44.0 * (3 - i) as f32 - 6.0;
            let r = Rect::from_min_size(pos2(left, rect.top()), vec2(44.0, 40.0));
            let on = app.wb.eraser_size() == f64::from(size);
            let response = floating::square_button(ui, &mut app.overlays, tip, r, icon, on);
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tip));
            if response.on_hover_text(tip).clicked() {
                app.wb.set_eraser_size(size);
            }
        }
        return;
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
