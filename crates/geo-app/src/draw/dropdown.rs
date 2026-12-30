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

use super::widget;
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
            geo_app_core::slope::saved_attr(c, id, "selectedIndex", "val")?
                .parse()
                .ok()
        })
        .and_then(|index| usize::try_from(index).ok())
        .filter(|&index| index < count)
        .unwrap_or(0)
}

/// DrawDropDownList and OptionItem use the same test for formula text.
/// The plain label font supplies the size. CanvasDrawable.shouldBeSerif
/// selects the family from the list, including for a named text item.
pub(crate) fn item_formula(
    painter: &Painter,
    c: &Construction,
    id: Id,
    index: usize,
    text: &str,
    size: f32,
    serif: bool,
) -> Option<std::sync::Arc<crate::latex::Formula>> {
    let list = c.elements(id)?;
    let source = if let Some(latex) = geo_kernel::kernel::control::latex_caption(text) {
        latex
    } else if matches!(list.get(index), Some(Element::Text(_)))
        && (text.contains('_')
            || list
                .object(index)
                .and_then(|object| c.text_presentation(object))
                .is_some_and(|style| style.latex))
    {
        text
    } else {
        return None;
    };
    Some(crate::latex::FormulaCache::new(painter).get_with_serif(
        painter,
        source,
        size,
        geo_latex::Style::Display,
        geo_latex::Face::default(),
        serif || text.starts_with(r"$\math"),
    ))
}

/// `GeoList.getItemDisplayString` of the element `index`: a named point,
/// vector or list by its name. Both the selected item's realTemplate
/// and the options' defaultTemplate use the document's number format.
pub(crate) fn item_text(c: &Construction, id: Id, index: usize) -> Option<String> {
    let list = c.elements(id)?;
    Some(match list.get(index)? {
        Element::Text(text) => text.to_owned(),
        Element::List(_) | Element::Value(Kind::Point | Kind::Vector, _)
            if list.object(index).is_some() =>
        {
            c.label(list.object(index)?).to_owned()
        }
        Element::Value(Kind::Angle, Value::Number(angle)) => geo_app_core::describe::degrees(angle),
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
    pub disabled: bool,
    pub look: geo_app_core::widget::Look,
    pub base_font: f32,
    pub label: Option<&'a str>,
}

/// The box of a drop-down on the canvas (`DrawDropDownList.drawWidget`).
pub(super) fn paint(painter: &Painter, c: &Construction, id: Id, frame: &Frame) -> Option<Rect> {
    let index = selected_index(c, id, c.elements(id)?.len());
    let selected = item_text(c, id, index)?;
    let size = (frame.base_font * frame.look.multiplier as f32).trunc();
    let font = FontId::proportional(size);
    // CanvasDrawable.setLabelFont uses the plain face for non-LaTeX text.
    let layout = |text: &str| painter.layout_no_wrap(text.to_owned(), font.clone(), frame.color);
    let (x, y) = (frame.at.0 as f32, frame.at.1 as f32);
    let label = frame.label.filter(|label| !label.is_empty()).map(layout);
    let formula = item_formula(painter, c, id, index, &selected, size, frame.look.serif);
    let text = formula.is_none().then(|| layout(&selected));
    let measured = match (&formula, &text) {
        (Some(formula), _) => formula.size,
        (_, Some(text)) => text.size(),
        _ => return None,
    };
    // `drawSelectedText` measures the selected text, `getPreferredWidth`
    // adds the margins and the open control, as wide as the text is high.
    let text_height = measured.y.round();
    let padding = if geo_kernel::kernel::control::latex_caption(&selected).is_some() {
        0.0
    } else {
        2.0 * TEXT_MARGIN
    };
    let width = measured.x.trunc() + padding + text_height;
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
    let (fill, border) = widget::frame(frame.background, frame.disabled);
    widget::paint_frame(painter, bounds, BOX_ROUND / 2.0, fill, border, false);
    // the selected element, between the margin and the control
    let at = pos2(
        bounds.left() + TEXT_MARGIN,
        bounds.center().y - measured.y / 2.0,
    );
    if let Some(formula) = formula {
        formula.paint(painter, at, frame.color);
    } else if let Some(text) = text {
        painter.galley(at, text, frame.color);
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
        if frame.disabled {
            widget::NEUTRAL_500
        } else {
            CONTROL
        },
        Stroke::NONE,
    ));
    // `drawLabel`: the label in the object's colour, centred on the box
    if let Some(label) = label {
        let top = bounds.center().y - label.size().y / 2.0;
        painter.galley(pos2(frame.origin.x + x, top), label, frame.color);
    }
    Some(bounds)
}
