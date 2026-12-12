//! The one-click spreadsheet editors of buttons and lists.

use crate::{theme, App};
use eframe::egui::{Align2, FontId, Painter, Popup, Rect, Response, ScrollArea};
use geo_kernel::{Construction, Id};

pub(super) fn button(app: &App, c: &Construction, id: Id) -> String {
    let label = c.label(id);
    app.wb
        .saved_style(label)
        .map(|style| style.caption.as_str())
        .filter(|caption| !caption.is_empty())
        .unwrap_or(label)
        .to_owned()
}

pub(super) fn list(
    app: &App,
    c: &Construction,
    id: Id,
    response: &Response,
) -> (String, Option<usize>) {
    let count = c.elements(id).map_or(0, |list| list.len());
    let index = app.wb.selected_index(id) as usize;
    let selected = crate::draw::dropdown::item_text(c, id, index).unwrap_or_default();
    let mut chosen = None;
    if count > 0 {
        Popup::menu(response).show(|ui| {
            let height = ui.spacing().interact_size.y;
            ScrollArea::vertical()
                .max_height(240.0)
                .show_rows(ui, height, count, |ui, rows| {
                    for row in rows {
                        if let Some(text) = crate::draw::dropdown::item_text(c, id, row) {
                            if ui.selectable_label(row == index, text).clicked() {
                                chosen = Some(row);
                                ui.close();
                            }
                        }
                    }
                });
        });
    }
    (format!("{selected} ▾"), chosen)
}

pub(super) fn paint(painter: &Painter, rect: Rect, text: String, font: &FontId, hovered: bool) {
    let fill = if hovered {
        theme::HOVER_ROW
    } else {
        theme::TOOLBAR_BG
    };
    painter.rect_filled(rect.shrink(2.0), 2.0, fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font.clone(),
        theme::TEXT,
    );
}
