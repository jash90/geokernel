//! The text of a widget in its saved font and alignment, and the frame of its
//! field.

// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/inputfield/AutoCompleteTextFieldD.java
//   source/shared/canvas-base/src/main/java/org/geogebra/common/awt/GColor.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use eframe::egui::epaint::RectShape;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use geo_app_core::tooltip::luminance;
use geo_app_core::widget::{Align, Look};
use geo_kernel::kernel::{Construction, Id};

/// `GeoGebraColorConstants.NEUTRAL_300`, the border of a disabled field.
const NEUTRAL_300: Color32 = Color32::from_rgb(0xE6, 0xE6, 0xEB);
/// The border on white, and the text of a disabled field.
pub(super) const NEUTRAL_500: Color32 = Color32::from_rgb(0xB4, 0xB3, 0xBA);
/// The default colour of a control.
const NEUTRAL_900: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1F);
/// `GeoGebraColorConstants.ERROR_RED_BACKGROUND`
pub(super) const WRONG_BACKGROUND: [u8; 4] = [0xF1, 0xD1, 0xD7, 0xFF];
/// `EuclidianStyleConstants.LINE_TYPE_DASHED_SHORT`
const DASHED_SHORT: i32 = 10;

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
    let mut format = TextFormat::simple(crate::theme::canvas_font(size, look.serif, false), color);
    format.italics = look.italic;
    let galley = painter.layout_job(LayoutJob::single_section(text.to_owned(), format));
    let at = text_position(field, look.align, galley.size());
    let clipped = painter.with_clip_rect(field.shrink(2.0).intersect(painter.clip_rect()));
    clipped.galley(at, galley.clone(), color);
    if look.bold {
        clipped.galley(at + vec2(0.7, 0.0), galley, color);
    }
}

/// The background and the border of an input box or a drop-down list
/// (`AutoCompleteTextFieldD.drawBounds`, `DrawSelectedItem.drawBounds`).
pub(super) fn frame(background: Option<[u8; 4]>, disabled: bool) -> (Color32, Color32) {
    let [r, g, b, a] = background.unwrap_or([255; 4]);
    let fill = Color32::from_rgba_unmultiplied(r, g, b, a);
    let border = if disabled {
        NEUTRAL_300
    } else if fill == Color32::WHITE {
        NEUTRAL_500
    } else {
        border_from(Color32::from_rgb(r, g, b))
    };
    (fill, border)
}

/// `GeoElement.usesDisabledStyle`: an object that cannot be selected, on
/// white and in the default colour.
pub(super) fn is_disabled(
    c: &Construction,
    palette: &geo_app_core::style::Palette,
    id: Id,
    color: Color32,
) -> bool {
    color == NEUTRAL_900
        && !c
            .appearance(id)
            .selection_allowed
            .or_else(|| palette.imported_style(id)?.selection_allowed)
            .unwrap_or(true)
        && palette
            .text_background(id)
            .is_none_or(|[r, g, b, _]| [r, g, b] == [255; 3])
}

/// Paints the frame of a field, a pixel wide on its edges: dashed around a
/// wrong input.
pub(super) fn paint_frame(
    painter: &Painter,
    field: Rect,
    rounding: f32,
    fill: Color32,
    border: Color32,
    wrong: bool,
) {
    let stroke = Stroke::new(1.0, border);
    let edge = if wrong { Stroke::NONE } else { stroke };
    // half of the line on either side of the edge, as Java2D antialiases it
    painter.add(
        RectShape::new(field, rounding, fill, edge, StrokeKind::Middle).with_round_to_pixels(false),
    );
    if wrong {
        let corners = [
            field.left_top(),
            field.right_top(),
            field.right_bottom(),
            field.left_bottom(),
        ];
        super::dash::path(painter, corners.into(), true, stroke, DASHED_SHORT);
    }
}

/// `GColor.getBorderColorFrom`: the background 0.3 darker in lightness when
/// it is light, else 0.2, and darker again in at most five steps until its
/// contrast to the background is 2.
fn border_from(background: Color32) -> Color32 {
    let [r, g, b, _] = background.to_array().map(|v| f64::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    let saturation = if delta == 0.0 {
        0.0
    } else {
        delta / (1.0 - (2.0 * lightness - 1.0).abs())
    };
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let lightness = (lightness - if lightness > 0.4 { 0.3 } else { 0.2 }).max(0.0);
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let x = chroma * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match (hue / 60.0) as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = lightness - chroma / 2.0;
    let mut border = [r, g, b].map(|v| ((v + m) * 256.0).clamp(0.0, 255.0) as u8);
    let [r, g, b, _] = background.to_array();
    let behind = luminance([r, g, b]) + 0.05;
    let contrast = |color| {
        let ratio = (luminance(color) + 0.05) / behind;
        ratio.max(1.0 / ratio)
    };
    let mut now = contrast(border);
    for _ in 0..5 {
        let darker = border.map(|v| (f64::from(v) * 0.7) as u8);
        let next = contrast(darker);
        if now >= 2.0 || next <= now {
            break;
        }
        (border, now) = (darker, next);
    }
    let [r, g, b] = border;
    Color32::from_rgb(r, g, b)
}

pub(super) fn text_position(field: Rect, align: Align, size: Vec2) -> Pos2 {
    // `DrawInputBox.TF_PADDING_HORIZONTAL`
    let inner = field.shrink2(vec2(2.0, 0.0));
    let x = match align {
        Align::Left => inner.left(),
        Align::Center => inner.center().x - size.x / 2.0,
        Align::Right => inner.right() - size.x,
    };
    pos2(x, field.center().y - size.y / 2.0)
}
