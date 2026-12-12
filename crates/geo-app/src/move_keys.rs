//! The keys that change the selected objects (`Workbench::press_move_key`,
//! `Workbench::press_space`).

use eframe::egui;
use geo_app_core::app::App;
use geo_app_core::workbench::keys::{KeyModifiers, MoveKey};

const KEYS: [(egui::Key, MoveKey); 11] = [
    (egui::Key::ArrowUp, MoveKey::Up),
    (egui::Key::ArrowDown, MoveKey::Down),
    (egui::Key::ArrowLeft, MoveKey::Left),
    (egui::Key::ArrowRight, MoveKey::Right),
    (egui::Key::Plus, MoveKey::Plus),
    (egui::Key::Minus, MoveKey::Minus),
    (egui::Key::Equals, MoveKey::Equals),
    (egui::Key::Home, MoveKey::Home),
    (egui::Key::End, MoveKey::End),
    (egui::Key::PageUp, MoveKey::PageUp),
    (egui::Key::PageDown, MoveKey::PageDown),
];

/// Key presses taken from one frame: a slow frame does not queue more work.
const MAX_PRESSES_PER_FRAME: usize = 8;

fn move_key(key: egui::Key) -> Option<MoveKey> {
    KEYS.iter()
        .find_map(|&(from, to)| (from == key).then_some(to))
}

/// Takes the key presses of this frame while no text field has the keyboard.
pub(crate) fn handle(app: &mut App, ctx: &egui::Context) {
    let mut presses = Vec::new();
    let mut space = false;
    ctx.input(|i| {
        for event in &i.events {
            let egui::Event::Key {
                key,
                pressed,
                repeat,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if modifiers.ctrl || modifiers.command {
                // the zoom keys
                continue;
            }
            if *key == egui::Key::Space {
                space |= *pressed && !*repeat;
            }
            let Some(key) = move_key(*key) else {
                continue;
            };
            presses.push(pressed.then_some((
                key,
                KeyModifiers {
                    shift: modifiers.shift,
                    alt: modifiers.alt,
                },
            )));
        }
    });
    // A drag holds the objects, and so does an open dialog.
    let elsewhere = crate::shortcuts::keys_taken(app, ctx);
    if elsewhere || app.drag.is_some() || app.properties.is_some() || app.wb.gesture_open() {
        app.key_run = None;
        return;
    }
    let mut pressed = 0;
    for press in presses {
        let Some((key, modifiers)) = press else {
            app.key_run = None;
            continue;
        };
        pressed += 1;
        if pressed > MAX_PRESSES_PER_FRAME {
            continue;
        }
        // Several sliders take their keys in the order they were selected
        // (`handleArrowKeysForGeos`).
        let ids = app.selected_ids();
        let c = app.wb.construction();
        let labels: Vec<String> = ids.iter().map(|&id| c.label(id).to_owned()).collect();
        let run = app.key_run;
        if let Some(run) = app.wb.press_move_key(&labels, key, modifiers, run) {
            app.key_run = Some(run);
        }
    }
    // While the pointer is down the space bar moves the view.
    if space && !ctx.input(|i| i.pointer.any_down()) {
        if let [label] = app.selected_labels().as_slice() {
            if let Some(id) = app.wb.construction().id(label) {
                // an edit that is refused changes nothing
                let _ = app.wb.press_space(id);
            }
        }
    }
}
