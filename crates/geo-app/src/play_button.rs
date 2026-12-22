//! The play buttons of the animation: in the corner of the drawing
//! (`EuclidianViewD.drawAnimationButtons`) and in a row of the algebra list.

use crate::icons::{self, Icon};
use crate::theme;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Pos2, Rect, Sense, Ui};
use geo_app_core::layout::Overlays;
use geo_app_core::text::{self, Label};

/// The pointer hits the button within this many pixels of the corner
/// (`hitAnimationButton`).
pub(crate) const HIT: f32 = 27.0;
/// The image starts this far from the left edge and `HIT` above the lower one.
const IMAGE_X: f32 = 3.0;
const IMAGE: f32 = 24.0;
pub(crate) const ROW_WIDTH: f32 = IMAGE;

/// The hit square of the button in the lower left corner of `view`.
pub(crate) fn corner(view: Rect) -> Rect {
    Align2::LEFT_BOTTOM.align_size_within_rect(vec2(HIT, HIT), view)
}

/// The button of the drawing; whether it was clicked.
pub(crate) fn in_drawing(ui: &mut Ui, overlays: &mut Overlays, view: Rect, running: bool) -> bool {
    use crate::geom::ToCore;
    let hit = corner(view);
    overlays.add(hit.core());
    let response = ui.interact(hit, ui.scope_id().with("animation"), Sense::click());
    let tip = tip(running);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let center = pos2(
        view.left() + IMAGE_X + IMAGE / 2.0,
        view.bottom() - HIT + IMAGE / 2.0,
    );
    paint(ui, center, running, response.hovered());
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tip)
        .clicked()
}

/// The button of a row at `center`; whether it was clicked.
pub(crate) fn in_row(ui: &mut Ui, id: egui::Id, center: Pos2, label: &str, playing: bool) -> bool {
    let rect = Rect::from_center_size(center, vec2(IMAGE, IMAGE));
    let response = ui.interact(rect, id.with("play"), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::CheckBox,
            true,
            playing,
            format!("Animacja: {label}"),
        )
    });
    paint(ui, center, playing, response.hovered());
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tip(playing))
        .clicked()
}

fn tip(running: bool) -> &'static str {
    text::label(if running {
        Label::PauseAnimation
    } else {
        Label::PlayAnimation
    })
}

fn paint(ui: &Ui, center: Pos2, running: bool, hovered: bool) {
    let painter = ui.painter();
    let fill = if hovered {
        Color32::from_rgb(0xec, 0xec, 0xec)
    } else {
        theme::WHITE
    };
    painter.circle(
        center,
        IMAGE / 2.0 - 1.0,
        fill,
        egui::Stroke::new(1.0, theme::GRID_MINOR),
    );
    let icon = if running { Icon::Pause } else { Icon::Play };
    icons::paint(painter, icon, center, 7.0, theme::ICON);
}
