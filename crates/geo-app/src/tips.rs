//! The tooltips of the objects in the graphics views, and when the tooltips
//! of the window go away.

use crate::app::App;
use eframe::egui::{self, Order, Response};
use geo_app_core::dock;
use geo_app_core::options::{Opt, TIMEOUTS};
use geo_app_core::tools::Tool;
use geo_kernel::kernel::Id;
use std::time::Duration;

/// The choices of `Opt::Tooltips`.
const ON: &str = "0";
const OFF: &str = "2";

/// When to look again whether the pointer rests.
const REST: Duration = Duration::from_millis(120);

/// The tooltip of `id` under the pointer: with "automatic" the object
/// decides, and one that leaves it open has a tooltip while the algebra view
/// is shown (`GeoElement.showToolTipText`).
pub(crate) fn object(app: &App, response: &Response, id: Id) {
    let setting = app.wb.option_value(Opt::Tooltips);
    if setting == OFF || app.tool.tool() != Tool::Move {
        return;
    }
    let (still, down) = response
        .ctx
        .input(|i| (i.pointer.is_still(), i.pointer.any_down()));
    if down {
        return;
    }
    if !still {
        // not a frame at once, as a tooltip that waits asks for
        response.ctx.request_repaint_after(REST);
        return;
    }
    let c = app.wb.construction();
    let text = |id: Id| format!("{} = {}", c.label(id), crate::describe::object_text(c, id));
    match c.appearance(id).tooltip {
        Some(1) => {
            response.clone().on_hover_ui_at_pointer(|ui| {
                ui.label(text(id));
            });
        }
        Some(2) => {}
        Some(3) => {
            response.clone().on_hover_ui_at_pointer(|ui| {
                ui.label(c.object_caption(id).as_ref());
            });
        }
        Some(4) => {
            if let Some(value) = c.next_cell_tooltip(id) {
                response.clone().on_hover_text_at_pointer(value.as_ref());
            }
        }
        _ if setting == ON || app.shows_panel(dock::ALGEBRA) => {
            response.clone().on_hover_ui_at_pointer(|ui| {
                ui.label(text(id));
            });
        }
        _ => {}
    }
}

/// Takes the tooltips away when the pointer rested as long as the program's
/// timeout says (`ToolTipManager.setDismissDelay`).
pub(crate) fn dismiss(app: &App, ctx: &egui::Context) {
    let timeout = Opt::TooltipTimeout.code(app.wb.options_for(Opt::TooltipTimeout));
    let Some(seconds) = TIMEOUTS
        .get(timeout)
        .and_then(|seconds| seconds.parse::<f32>().ok())
        .filter(|&seconds| seconds > 0.0)
    else {
        return;
    };
    let shown: Vec<_> = ctx
        .memory(|memory| memory.areas().visible_layer_ids())
        .into_iter()
        .filter(|layer| layer.order == Order::Tooltip)
        .collect();
    if shown.is_empty() {
        return;
    }
    let delay = ctx.global_style().interaction.tooltip_delay;
    let left = delay + seconds - ctx.input(|i| i.pointer.time_since_last_movement());
    if left > 0.0 {
        ctx.request_repaint_after(Duration::from_secs_f32(left));
        return;
    }
    ctx.graphics_mut(|graphics| {
        for layer in shown {
            *graphics.entry(layer) = Default::default();
        }
    });
}
