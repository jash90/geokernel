//! One cell of the grid: its format and its value
//! (`SpreadsheetCellRendererD`).

use crate::theme;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{pos2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};
use geo_app_core::spreadsheet::{CellAlign, CellFormat};

/// The space beside the text.
const PADDING: f32 = 5.0;

pub(super) fn background(painter: &Painter, rect: Rect, format: CellFormat, selected: bool) {
    if let Some([r, g, b]) = format.background {
        let mut color = Color32::from_rgb(r, g, b);
        if selected {
            // `Color.darker`
            color = color.lerp_to_gamma(Color32::BLACK, 0.3);
        }
        // the lines of the grid stay
        let inside = Rect::from_min_max(rect.min, rect.max - eframe::egui::vec2(1.0, 1.0));
        painter.rect_filled(inside, 0.0, color);
    }
}

pub(super) fn borders(painter: &Painter, rect: Rect, format: CellFormat) {
    let Some(borders) = format.borders else {
        return;
    };
    let stroke = Stroke::new(1.0, theme::TEXT);
    let (x, y) = (rect.x_range(), rect.y_range());
    if borders.left {
        painter.vline(rect.left(), y, stroke);
    }
    if borders.right {
        painter.vline(rect.right() - 0.5, y, stroke);
    }
    if borders.top {
        painter.hline(x, rect.top(), stroke);
    }
    if borders.bottom {
        painter.hline(x, rect.bottom() - 0.5, stroke);
    }
}

pub(super) fn text(
    painter: &Painter,
    rect: Rect,
    text: String,
    font: &FontId,
    align: CellAlign,
    format: CellFormat,
) {
    let (bold, italics) = format.font.unwrap_or_default();
    let galley = painter.layout_job(LayoutJob::single_section(
        text,
        TextFormat {
            font_id: font.clone(),
            color: theme::TEXT,
            italics,
            ..Default::default()
        },
    ));
    let size = galley.size();
    let x = match align {
        CellAlign::Left => rect.left() + PADDING,
        CellAlign::Center => rect.center().x - size.x / 2.0,
        CellAlign::Right => rect.right() - PADDING - size.x,
    };
    let at = pos2(x, rect.center().y - size.y / 2.0);
    if bold {
        painter.galley(
            at + eframe::egui::vec2(0.6, 0.0),
            galley.clone(),
            theme::TEXT,
        );
    }
    painter.galley(at, galley, theme::TEXT);
}

pub(super) fn checkbox(painter: &Painter, center: Pos2, checked: bool, enabled: bool) {
    let frame = Rect::from_center_size(center, eframe::egui::vec2(12.0, 12.0));
    let color = if enabled { theme::TEXT } else { theme::MUTED };
    painter.rect_stroke(frame, 2.0, Stroke::new(1.0, color), StrokeKind::Inside);
    if checked {
        let points = vec![
            frame.lerp_inside([0.2, 0.5]),
            frame.lerp_inside([0.45, 0.75]),
            frame.lerp_inside([0.8, 0.25]),
        ];
        painter.add(Shape::line(points, Stroke::new(1.5, color)));
    }
}
