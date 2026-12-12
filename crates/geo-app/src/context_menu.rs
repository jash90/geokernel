//! The context menus of the graphics view and the rename dialog; what the
//! rows do is in `geo_app_core::context_menu`.

use crate::App;
use eframe::egui::{self, Context, Id, Order};

/// Draws the open context menu; a click outside it or Escape closes it.
pub(crate) fn show(app: &mut App, ctx: &Context) {
    let Some(menu) = app.context_menu.as_ref() else {
        return;
    };
    let at = egui::pos2(menu.at.0, menu.at.1);
    let title = app.context_menu_title();
    let items = app.context_menu_items();
    let mut chosen = None;
    let area = egui::Area::new(Id::unique("context_menu"))
        .order(Order::Foreground)
        .fixed_pos(at)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_min_width(160.0);
                ui.label(egui::RichText::new(&title).strong());
                ui.separator();
                for (item, state) in &items {
                    let clicked = match state {
                        Some(on) => {
                            let mut on = *on;
                            ui.checkbox(&mut on, item.caption()).clicked()
                        }
                        None => ui.button(item.caption()).clicked(),
                    };
                    if clicked {
                        chosen = Some(*item);
                    }
                }
            });
        });
    if let Some(item) = chosen {
        app.run_context_item(item);
        return;
    }
    let outside = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !area.response.rect.contains(p))
    });
    if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.context_menu = None;
    }
}

/// The rename dialog (`RenameDialog`): OK renames, Cancel closes.
pub(crate) fn rename_dialog(app: &mut App, ctx: &Context) {
    let Some(dialog) = app.rename.as_mut() else {
        return;
    };
    let mut ok = false;
    let mut cancel = false;
    let mut open = true;
    egui::Window::new("Zmień nazwę")
        .id(Id::unique("rename_dialog"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            let message = ui.label(format!("Nowa nazwa dla {}", dialog.label));
            let field = ui
                .add(
                    egui::TextEdit::singleline(&mut dialog.text)
                        .id(Id::unique("rename_field"))
                        .desired_width(240.0),
                )
                .labelled_by(message.id);
            if !field.has_focus() && !field.lost_focus() {
                field.request_focus();
            }
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                ok = true;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
            if let Some(error) = &dialog.error {
                ui.colored_label(crate::theme::ERROR, error);
            }
            ui.horizontal(|ui| {
                ok |= ui.button("OK").clicked();
                cancel |= ui.button("Anuluj").clicked();
            });
        });
    if cancel || !open {
        app.rename = None;
    } else if ok {
        app.submit_rename();
    }
}
