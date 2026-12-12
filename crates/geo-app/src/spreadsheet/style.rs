//! The style bar of the spreadsheet: the formats of the selected cells
//! (`SpreadsheetStyleBar`). The saved map draws them; these buttons edit it.

use crate::App;
use eframe::egui::Ui;
use geo_app_core::spreadsheet::{CellAlign, CellBorders, CellFormat};
use geo_kernel::spreadsheet::Address;

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let Some(selection) = app.spreadsheet_selection() else {
        return;
    };
    let (first, last) = selection.bounds();
    let format = app.wb.spreadsheet_cell_format(first);
    ui.horizontal_wrapped(|ui| {
        let (bold, italic) = format.font.unwrap_or_default();
        if ui
            .selectable_label(bold, "B")
            .on_hover_text("Pogrubienie")
            .clicked()
        {
            set_font(app, first, last, !bold, italic);
        }
        if ui
            .selectable_label(italic, "I")
            .on_hover_text("Kursywa")
            .clicked()
        {
            set_font(app, first, last, bold, !italic);
        }
        ui.separator();
        for (align, caption, title) in [
            (CellAlign::Left, "⟵", "Wyrównanie do lewej"),
            (CellAlign::Center, "↔", "Wyśrodkowanie"),
            (CellAlign::Right, "⟶", "Wyrównanie do prawej"),
        ] {
            if ui
                .selectable_label(format.align == Some(align), caption)
                .on_hover_text(title)
                .clicked()
            {
                let value = match format.align {
                    Some(current) if current == align => None,
                    _ => Some(match align {
                        CellAlign::Left => "2",
                        CellAlign::Center => "0",
                        CellAlign::Right => "4",
                    }),
                };
                app.wb.set_spreadsheet_cell_format(first, last, "a", value);
            }
        }
        ui.separator();
        borders(app, ui, first, last, format);
    });
}

fn set_font(app: &mut App, first: Address, last: Address, bold: bool, italic: bool) {
    let value = u8::from(bold) + 2 * u8::from(italic);
    app.wb
        .set_spreadsheet_cell_format(first, last, "f", Some(&value.to_string()));
}

fn borders(app: &mut App, ui: &mut Ui, first: Address, last: Address, format: CellFormat) {
    let current = format.borders.unwrap_or_default();
    let same = |wanted: CellBorders| current == wanted;
    let menu = ui.menu_button("Obramowanie", |ui| {
        let mut chosen = None;
        for (caption, value, on) in [
            ("Brak", None, !has_border(current)),
            (
                "Wszystkie",
                Some(15),
                same(CellBorders {
                    left: true,
                    top: true,
                    right: true,
                    bottom: true,
                }),
            ),
            (
                "Górna",
                Some(2),
                same(CellBorders {
                    top: true,
                    ..Default::default()
                }),
            ),
            (
                "Dolna",
                Some(8),
                same(CellBorders {
                    bottom: true,
                    ..Default::default()
                }),
            ),
            (
                "Lewa",
                Some(1),
                same(CellBorders {
                    left: true,
                    ..Default::default()
                }),
            ),
            (
                "Prawa",
                Some(4),
                same(CellBorders {
                    right: true,
                    ..Default::default()
                }),
            ),
        ] {
            if ui.selectable_label(on, caption).clicked() {
                chosen = Some(value);
                ui.close();
            }
        }
        chosen
    });
    if let Some(value) = menu.inner.flatten() {
        let value = value.map(|value| value.to_string());
        app.wb
            .set_spreadsheet_cell_format(first, last, "b", value.as_deref());
    }
}

fn has_border(borders: CellBorders) -> bool {
    borders.left || borders.top || borders.right || borders.bottom
}
