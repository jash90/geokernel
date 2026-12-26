//! The options of a drop-down list on the canvas: a click on its box in the
//! Move tool opens them under it, a click on one selects that element.

// Translated from GeoGebra (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/dropdown/DrawOptions.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/dropdown/DrawItems.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/dropdown/ItemSelector.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/dropdown/OptionItem.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/draw/dropdown/OptionTableDimension.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use eframe::egui::{self, Pos2, Rect, Ui};
use geo_app_core::geom::Point;
use geo_kernel::kernel::Id;

use crate::app::App;
use crate::draw::dropdown;
use crate::geom::ToEgui;

/// `DrawOptions.MARGIN`: between the options and the edge of the view.
const MARGIN: f32 = 5.0;
/// `DrawOptions.ROUND`.
const ROUND: f32 = 8.0;
/// `OptionTableDimension.VERTICAL_PADDING`.
const VERTICAL_PADDING: f32 = 8.0;

/// The drop-down list whose box was painted at `pos`; one that may not be
/// selected is not hit (`HitDetector`).
pub(crate) fn box_at(app: &App, pos: Pos2) -> Option<Id> {
    let c = app.wb.construction();
    let at = Point::new(pos.x, pos.y);
    app.input_box_rects
        .iter()
        .rev()
        .find(|(id, rect)| {
            rect.contains(at)
                && geo_app_core::widget::is_drop_down(c, *id)
                && app.wb.selection_allowed(*id)
        })
        .map(|&(id, _)| id)
}

/// A click on the box: its options open, or close when they were open
/// (`DrawDropDownList.onMouseDown`, `toggleOptions`).
pub(crate) fn toggle(app: &mut App, id: Id) {
    app.open_drop_down = (app.open_drop_down != Some(id)).then_some(id);
}

/// Where the arrow keys are in the options of the open list
/// (`ItemSelector.highlighted`), and whether they moved since the last frame.
#[derive(Clone, Copy)]
struct Marked(usize, bool);

fn marked_id() -> egui::Id {
    egui::Id::unique("drop_down_marked")
}

/// The keys on the selected list: any arrow opens it, Up and Down then go
/// through its options, Left and Right also with the press that opens it. The
/// space bar opens it, Space and Enter choose the option the arrows are at,
/// or close the list when they have not moved (`GlobalKeyDispatcher`:
/// `handleUpDownArrowsForDropdown`, `handleLeftRightArrowsForDropdown`,
/// `DrawOptions.toggle`).
pub(crate) fn keys(app: &mut App, ctx: &egui::Context, id: Id) {
    use egui::Key;
    let mut pressed = Vec::new();
    ctx.input_mut(|input| {
        let held = input.pointer.any_down();
        input.events.retain(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            let arrow = [
                Key::ArrowUp,
                Key::ArrowDown,
                Key::ArrowLeft,
                Key::ArrowRight,
            ]
            .contains(key);
            let press = *key == Key::Enter || *key == Key::Space && !held;
            if modifiers.ctrl || modifiers.command || !(arrow || press) {
                return true;
            }
            if arrow || !repeat {
                pressed.push(*key);
            }
            false
        });
    });
    let count = app.wb.construction().elements(id).map_or(0, |l| l.len());
    for key in pressed {
        let open = app.open_drop_down == Some(id);
        let marked = ctx.data(|data| data.get_temp::<Marked>(marked_id()));
        let marked = marked.filter(|_| open).map(|Marked(index, _)| index);
        match key {
            Key::Enter if !open => {}
            Key::Enter | Key::Space => match marked {
                Some(index) => choose(app, id, index),
                None => toggle(app, id),
            },
            Key::ArrowUp | Key::ArrowDown if !open => toggle(app, id),
            _ => {
                app.open_drop_down = Some(id);
                let at = marked.unwrap_or(0);
                let next = match key {
                    Key::ArrowDown | Key::ArrowRight => Some(at + 1).filter(|&next| next < count),
                    _ => at.checked_sub(1),
                };
                if let Some(next) = next {
                    ctx.data_mut(|data| data.insert_temp(marked_id(), Marked(next, true)));
                }
            }
        }
        if app.open_drop_down != Some(id) {
            ctx.data_mut(|data| data.remove::<Marked>(marked_id()));
        }
    }
}

fn choose(app: &mut App, id: Id, index: usize) {
    app.open_drop_down = None;
    if let Err(error) = app.wb.choose_list_item(id, index) {
        app.wb.notice = Some(error);
    }
}

/// Shows the options of the open list under its box, as one column; the
/// rows outside the view scroll. A click on an option selects it and closes
/// them, a click elsewhere or Escape closes them.
pub(crate) fn options(app: &mut App, ui: &mut Ui, canvas: Rect) {
    let Some(id) = app.open_drop_down else {
        ui.data_mut(|data| data.remove::<Marked>(marked_id()));
        return;
    };
    let c = app.wb.construction();
    let painted = app
        .input_box_rects
        .iter()
        .find(|(painted, _)| *painted == id)
        .map(|&(_, rect)| rect.egui());
    let count = c.elements(id).map_or(0, |list| list.len());
    let (Some(bounds), true) = (painted, geo_app_core::widget::is_drop_down(c, id)) else {
        app.open_drop_down = None;
        return;
    };
    let selected = dropdown::selected_index(c, id, count);
    // the options in the size of the box's text
    let look = geo_app_core::widget::Look::of(c, app.wb.palette().imported_style(id), id);
    let size = (geo_app_core::describe::font_size() * look.multiplier as f32).trunc();
    let font = egui::FontId::proportional(size);
    let row = ui.fonts_mut(|fonts| fonts.row_height(&font)) + 2.0 * MARGIN;
    let top = bounds.bottom();
    let room = (canvas.bottom() - top - MARGIN - 2.0 * VERTICAL_PADDING).max(row);
    let marked = ui.data(|data| data.get_temp::<Marked>(marked_id()));
    let mut scroll = egui::ScrollArea::vertical().max_height(room);
    if let Some(Marked(index, true)) = marked {
        ui.data_mut(|data| data.insert_temp(marked_id(), Marked(index, false)));
        let step = row + ui.spacing().item_spacing.y;
        scroll = scroll.vertical_scroll_offset((index as f32 * step - room / 2.0).max(0.0));
    }
    let shown = marked.map_or(selected, |Marked(index, _)| index);
    let mut chosen = None;
    let area = egui::Area::new(ui.scope_id().with(("drop_down_options", id.index())))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(bounds.left(), top))
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .corner_radius(ROUND)
                .inner_margin(egui::Margin::symmetric(0, VERTICAL_PADDING as i8))
                .show(ui, |ui| {
                    ui.set_min_width(bounds.width());
                    scroll.show_rows(ui, row, count, |ui, rows| {
                        for index in rows {
                            let text = dropdown::item_text(c, id, index).unwrap_or_default();
                            let formula = dropdown::item_formula(
                                ui.painter(),
                                c,
                                id,
                                index,
                                &text,
                                size,
                                look.serif,
                            );
                            let width = formula.as_ref().map_or(ui.available_width(), |f| {
                                ui.available_width().max(f.size.x + 2.0 * MARGIN)
                            });
                            let label =
                                egui::RichText::new(if formula.is_some() { "" } else { &text })
                                    .font(font.clone());
                            let item = egui::Button::selectable(index == shown, label)
                                .min_size(egui::vec2(width, row));
                            let response = ui.add(item);
                            if let Some(formula) = formula {
                                let at = egui::pos2(
                                    response.rect.left() + MARGIN,
                                    response.rect.center().y - formula.size.y / 2.0,
                                );
                                let painter = ui
                                    .painter()
                                    .with_clip_rect(response.rect.intersect(ui.clip_rect()));
                                formula.paint(&painter, at, ui.visuals().text_color());
                            }
                            if response.clicked() {
                                chosen = Some(index);
                            }
                        }
                    });
                })
        });
    if let Some(index) = chosen {
        choose(app, id, index);
    } else {
        // the box's own click toggles the options in the canvas
        let on_box = ui.input(|i| i.pointer.interact_pos().is_some_and(|p| bounds.contains(p)));
        if area.response.clicked_elsewhere() && !on_box {
            app.open_drop_down = None;
        }
    }
}

#[cfg(test)]
#[test]
fn list_fonts_paint_the_open_formula_option_in_the_lists_serif_face() {
    use crate::headless::{Headless, Profile};
    use crate::workbench::Workbench;
    use geo_app_core::properties::Field;
    let mut wb = Workbench::from_script(r#"L = {"plain", "$42$"}"#).unwrap();
    for field in [Field::ListAsCombo, Field::TextBold, Field::TextItalic] {
        wb.edit_property(&["L".to_owned()], field, "true", None)
            .unwrap();
    }
    let id = wb.construction().id("L").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1400.0, 900.0), 1.0);
    h.frame(1.0 / 60.0, vec![]);
    h.app.open_drop_down = Some(id);
    for (serif, family) in [
        ("true", egui::FontFamily::Name("DejaVu Serif".into())),
        ("false", egui::FontFamily::Proportional),
    ] {
        h.app
            .wb
            .edit_property(&["L".to_owned()], Field::TextSerif, serif, None)
            .unwrap();
        for _ in 0..3 {
            h.frame(1.0 / 60.0, vec![]);
        }
        let bounds = h
            .app
            .input_box_rects
            .iter()
            .find(|(list, _)| *list == id)
            .unwrap()
            .1
            .egui();
        let mut digits = String::new();
        for shape in &h.last_output().unwrap().shapes {
            let egui::Shape::Text(text) = &shape.shape else {
                continue;
            };
            // Formula ink is clipped to its option row. The axes also paint
            // "2" and "4" below the box, with the entire canvas as their clip.
            if shape.clip_rect.top() < bounds.bottom() || text.pos.x < bounds.left() {
                continue;
            }
            let item = text.galley.text();
            assert_ne!(item, "$42$");
            if matches!(item, "42" | "4" | "2") {
                let format = &text.galley.job.sections[0].format;
                assert_eq!(format.font_id.family, family);
                assert!(!format.italics);
                digits.push_str(item);
            }
        }
        assert_eq!(digits, "42");
    }
}
