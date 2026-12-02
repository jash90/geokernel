//! The text of a widget in its saved font and alignment.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{vec2, Color32, FontId, Painter, Rect};
use geo_app_core::widget::{Align, Look};

/// Paints `text` inside `field` at `size` pixels: aligned as the look
/// says, italic as a slanted face, bold as a second pass shifted by a
/// fraction of a pixel, as the canvas draws bold texts.
pub(super) fn text(
    painter: &Painter,
    field: Rect,
    text: &str,
    look: &Look,
    size: f32,
    color: Color32,
) {
    let mut format = TextFormat::simple(FontId::proportional(size), color);
    format.italics = look.italic;
    let galley = painter.layout_job(LayoutJob::single_section(text.to_owned(), format));
    let inner = field.shrink2(vec2(6.0, 0.0));
    let x = match look.align {
        Align::Left => inner.left(),
        Align::Center => inner.center().x - galley.size().x / 2.0,
        Align::Right => inner.right() - galley.size().x,
    };
    let at = eframe::egui::pos2(x, field.center().y - galley.size().y / 2.0);
    let clipped = painter.with_clip_rect(field.shrink(2.0).intersect(painter.clip_rect()));
    clipped.galley(at, galley.clone(), color);
    if look.bold {
        clipped.galley(at + vec2(0.7, 0.0), galley, color);
    }
}
