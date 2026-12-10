//! A list drawn as a drop-down: its box with the selected element, the
//! control that opens it and its label.

// Translated from GeoGebra (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/dropdown/DrawDropDownList.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/dropdown/DrawSelectedItem.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/CanvasDrawable.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoList.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{pos2, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};
use geo_kernel::expr::Element;
use geo_kernel::kernel::{Construction, Id, Kind, Value};

/// `DrawDropDownList.COMBO_TEXT_MARGIN`.
const TEXT_MARGIN: f32 = 5.0;
/// `DrawDropDownList.LABEL_COMBO_GAP`.
const LABEL_GAP: f32 = 10.0;
/// `DropDownList.BOX_ROUND`, the arc width of the corners.
const BOX_ROUND: f32 = 2.0;
/// `DropDownList.MAX_WIDTH`.
const MAX_CONTROL: i32 = 40;
/// `GeoGebraColorConstants.NEUTRAL_500`, the border on white.
const BORDER: Color32 = Color32::from_rgb(0xB4, 0xB3, 0xBA);
/// `GeoGebraColorConstants.NEUTRAL_700`, the open control.
const CONTROL: Color32 = Color32::from_rgb(0x6E, 0x6D, 0x73);

/// Whether the list `id` is drawn as a drop-down (`<comboBox val="true"/>`).
pub(super) fn is_drop_down(c: &Construction, id: Id) -> bool {
    geo_app_core::widget::is_drop_down(c, id)
}

/// `GeoList.getSelectedIndex`: the edited index, else the saved one, and
/// the first element when there is no such element.
pub(crate) fn selected_index(c: &Construction, id: Id, count: usize) -> usize {
    c.appearance(id)
        .selected_index
        .or_else(|| {
            super::slope::saved_attr(c, id, "selectedIndex", "val")?
                .parse()
                .ok()
        })
        .and_then(|index| usize::try_from(index).ok())
        .filter(|&index| index < count)
        .unwrap_or(0)
}

/// `GeoList.getItemDisplayString` of the selected element.
fn selected_text(c: &Construction, id: Id) -> Option<String> {
    let count = c.elements(id)?.len();
    item_text(c, id, selected_index(c, id, count))
}

/// `GeoList.getItemDisplayString` of the element `index`: a named point,
/// vector or list by its name, a value by its full value.
pub(crate) fn item_text(c: &Construction, id: Id, index: usize) -> Option<String> {
    let list = c.elements(id)?;
    Some(match list.get(index)? {
        Element::Text(text) => text.to_owned(),
        Element::List(_) | Element::Value(Kind::Point | Kind::Vector, _)
            if list.object(index).is_some() =>
        {
            c.label(list.object(index)?).to_owned()
        }
        Element::Value(_, Value::Number(n)) if list.object(index).is_none() => {
            format!("{n}")
        }
        Element::Value(_, value) => match list.object(index) {
            Some(object) => geo_app_core::describe::object_text(c, object),
            None => geo_app_core::describe::value_text(&value),
        },
        Element::List(_) => String::new(),
    })
}

/// What a drop-down needs from the frame around it.
pub(super) struct Frame<'a> {
    pub origin: Pos2,
    /// `labelOffset`, where the widget starts.
    pub at: (f64, f64),
    pub color: Color32,
    pub background: Option<[u8; 4]>,
    pub look: geo_app_core::widget::Look,
    pub base_font: f32,
    pub label: Option<&'a str>,
}

/// The box of a drop-down on the canvas (`DrawDropDownList.drawWidget`).
pub(super) fn paint(painter: &Painter, c: &Construction, id: Id, frame: &Frame) -> Option<Rect> {
    let selected = selected_text(c, id)?;
    let size = (frame.base_font * frame.look.multiplier as f32).trunc();
    let font = FontId::proportional(size);
    // the saved face: italic as a slanted face, bold as a second pass
    let layout = |text: &str| {
        let mut format = TextFormat::simple(font.clone(), frame.color);
        format.italics = frame.look.italic;
        painter.layout_job(LayoutJob::single_section(text.to_owned(), format))
    };
    let (x, y) = (frame.at.0 as f32, frame.at.1 as f32);
    let label = frame.label.filter(|label| !label.is_empty()).map(layout);
    let text = layout(&selected);
    // `drawSelectedText` measures the selected text, `getPreferredWidth`
    // adds the margins and the open control, as wide as the text is high.
    let text_height = text.size().y.round();
    let width = text.size().x.trunc() + 2.0 * TEXT_MARGIN + text_height;
    let margin = if label.is_some() {
        2.0 * TEXT_MARGIN
    } else {
        TEXT_MARGIN
    };
    let height = text_height + margin;
    // `CanvasDrawable.calculateBoxBounds`
    let left = x + label.as_ref().map_or(0.0, |label| label.size().x.trunc()) + LABEL_GAP;
    let bounds = Rect::from_min_size(frame.origin + vec2(left, y), vec2(width, height));
    // `DrawSelectedItem.drawBounds`
    let background = frame.background.map_or(Color32::WHITE, |[r, g, b, a]| {
        Color32::from_rgba_unmultiplied(r, g, b, a)
    });
    let border = if background == Color32::WHITE {
        BORDER
    } else {
        border_from(background)
    };
    painter.rect(
        bounds,
        BOX_ROUND / 2.0,
        background,
        Stroke::new(1.0, border),
        eframe::egui::StrokeKind::Middle,
    );
    // the selected element, between the margin and the control
    let at = pos2(
        bounds.left() + TEXT_MARGIN,
        bounds.center().y - text.size().y / 2.0,
    );
    painter.galley(at, text.clone(), frame.color);
    if frame.look.bold {
        painter.galley(at + vec2(0.7, 0.0), text, frame.color);
    }
    // `DrawSelectedItem.drawTriangle`, in whole pixels
    let side = height as i32;
    let control_left = (left + width) as i32 - side;
    let w = side.min(MAX_CONTROL);
    let (tw, th) = (w / 4, w / 6);
    let middle_x = control_left + side / 2;
    let middle_y = y as i32 + side / 2 - (f64::from(th) * 1.5).round() as i32;
    let point = |px: i32, py: i32| frame.origin + vec2(px as f32, py as f32);
    painter.add(Shape::convex_polygon(
        vec![
            point(middle_x - tw, middle_y + th),
            point(middle_x + tw, middle_y + th),
            point(middle_x, middle_y + 2 * tw),
        ],
        CONTROL,
        Stroke::NONE,
    ));
    // `drawLabel`: the label in the object's colour, centred on the box
    if let Some(label) = label {
        let top = bounds.center().y - label.size().y / 2.0;
        painter.galley(pos2(frame.origin.x + x, top), label, frame.color);
    }
    Some(bounds)
}

/// `GColor.getBorderColorFrom` without its contrast steps: the background
/// 0.3 darker in lightness when it is light, else 0.2.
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
    let channel = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(channel(r), channel(g), channel(b))
}
