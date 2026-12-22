use super::{caption, child, drawing_of, navigation_under, non_graphics, App};
use crate::{canvas, theme};
use eframe::egui::{self, pos2, vec2, Context, Ui, ViewportBuilder, ViewportClass, ViewportId};
use geo_app_core::dock::{self, PANELS};
use geo_app_core::views::ViewId;

pub(super) fn has_frame(app: &App, id: i32) -> bool {
    app.wb
        .arranged()
        .and_then(|layout| layout.panel(id))
        .is_some_and(|panel| panel.visible && panel.in_frame)
}

pub(super) fn has_frames(app: &App) -> bool {
    PANELS.iter().any(|&id| has_frame(app, id))
}

pub(super) fn show(app: &mut App, ctx: &Context) {
    let parent = ctx.viewport_id();
    for panel in PANELS {
        let Some([x, y, width, height]) = app
            .wb
            .arranged()
            .and_then(|layout| layout.panel(panel))
            .filter(|panel| panel.visible && panel.in_frame)
            .map(|panel| panel.window)
        else {
            continue;
        };
        let id = ViewportId::from_hash_of((parent, "panel", panel));
        let builder = ViewportBuilder::default()
            .with_title(caption(panel))
            .with_position(pos2(x as f32, y as f32))
            .with_inner_size(vec2(
                width.clamp(160, 8192) as f32,
                height.clamp(120, 8192) as f32,
            ));
        ctx.show_viewport_immediate(id, builder, |ui, class| {
            if class != ViewportClass::EmbeddedWindow {
                let (close, bounds) = ui.input(|input| {
                    let info = input.viewport();
                    let origin = info.outer_rect.map(|r| r.min);
                    let size = info.inner_rect.map(|r| r.size());
                    let pixel = |value: f32| value.is_finite().then_some(value.round() as i32);
                    (
                        info.close_requested(),
                        [
                            origin.and_then(|p| pixel(p.x)),
                            origin.and_then(|p| pixel(p.y)),
                            size.and_then(|s| pixel(s.x)),
                            size.and_then(|s| pixel(s.y)),
                        ],
                    )
                });
                app.set_panel_window(panel, bounds);
                if close {
                    app.show_panel(panel, false);
                    if app.shows_panel(panel) {
                        app.set_panel_in_frame(panel, false);
                    }
                    ui.ctx().request_repaint_of(parent);
                    return;
                }
            }
            panel_ui(app, ui, panel, class == ViewportClass::EmbeddedWindow);
            let repaint = ui.input(|input| !input.events.is_empty());
            if repaint {
                ui.ctx().request_repaint_of(parent);
            }
        });
    }
    app.follow_active_view();
}

fn panel_ui(app: &mut App, ui: &mut Ui, panel: i32, embedded: bool) {
    let frame = ui.max_rect();
    ui.painter().rect_filled(frame, 0.0, theme::WHITE);
    let pressed = ui.input(|input| input.pointer.any_pressed());
    if pressed && !app.modal() {
        app.focused_panel = Some(panel);
        app.spreadsheet_focus = panel == dock::SPREADSHEET;
        if let Some(view) = ViewId::of_panel(panel) {
            app.activate_view(view);
        }
    }
    let close = ui
        .horizontal(|ui| {
            if ui.button("Zadokuj widok").clicked() {
                app.set_panel_in_frame(panel, false);
                return true;
            }
            if embedded && ui.button("Zamknij widok").clicked() {
                app.show_panel(panel, false);
                return true;
            }
            false
        })
        .inner;
    if close {
        return;
    }
    if let Some(view) = ViewId::of_panel(panel) {
        let previous = app.turn_to(view);
        let toolbar_height = app.tool_metrics().toolbar_height.min(ui.available_height());
        let (bar, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), toolbar_height),
            egui::Sense::hover(),
        );
        crate::toolbar::show(app, &mut child(ui, bar, ("framed toolbar", panel)));
        let canvas = ui.available_rect_before_wrap();
        let body = navigation_under(app, ui, panel, canvas);
        let mut ui = child(ui, body, ("framed graphics", panel));
        drawing_of(ui.ctx(), view);
        canvas::show(app, &mut ui);
        drawing_of(ui.ctx(), ViewId::First);
        app.turn_to(previous);
    } else {
        non_graphics(app, ui, panel);
    }
}
