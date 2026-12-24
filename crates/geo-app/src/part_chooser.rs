//! The buttons that choose the bar or slice of a chart the fields of the Color
//! or the Style tab are for (`ColorPanel.addSelectionBar`,
//! `FillingPanelD.addSelectionBar`).

use eframe::egui::{self, Button, ScrollArea, TextStyle, TextWrapMode, Ui, WidgetText};

const COLUMNS: usize = 3;
const MAX_HEIGHT: f32 = 140.0;

/// The answer is the part chosen now, counted from 1; 0 stands for all of the
/// `count` parts.
pub(crate) fn show(ui: &mut Ui, pie: bool, count: usize, part: usize) -> usize {
    let [title, all, one] = if pie {
        ["Zaznaczony wycinek", "Wszystkie wycinki", "Wycinek"]
    } else {
        ["Zaznaczona kolumna", "Wszystkie kolumny", "Kolumna"]
    };
    ui.separator();
    ui.label(title);
    let buttons = count + 1;
    let text = ui.text_style_height(&TextStyle::Body);
    let no_wrap = Some(TextWrapMode::Extend);
    let widest = WidgetText::from(all).into_galley(ui, no_wrap, f32::INFINITY, TextStyle::Body);
    let spacing = ui.spacing();
    let widest = widest.size().x + 2.0 * spacing.button_padding.x;
    let gap = spacing.item_spacing.x;
    let height = (text + 2.0 * spacing.button_padding.y).max(spacing.interact_size.y);
    let mut chosen = part;
    ScrollArea::vertical()
        .id_salt("chart_parts")
        .max_height(MAX_HEIGHT)
        .show_rows(ui, height, buttons.div_ceil(COLUMNS), |ui, rows| {
            let width = ((ui.available_width() + gap) / COLUMNS as f32 - gap).max(widest);
            for row in rows {
                ui.horizontal(|ui| {
                    for index in row * COLUMNS..buttons.min((row + 1) * COLUMNS) {
                        let text = if index == 0 {
                            all.to_owned()
                        } else {
                            format!("{one} {index}")
                        };
                        let button = Button::selectable(index == part, text)
                            .frame_when_inactive(true)
                            .min_size(egui::vec2(width, height));
                        let response = ui.add(button);
                        if response.gained_focus() {
                            response.scroll_to_me(None);
                        }
                        if response.clicked() {
                            chosen = index;
                        }
                    }
                });
            }
        });
    chosen
}
