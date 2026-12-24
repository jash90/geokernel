//! The keyboard shortcuts and the Edit menu (`geo_app_core::shortcuts`),
//! fed by the events of the window.

use eframe::egui::{self, Event, Modifiers};
use geo_app_core::app::App;
use geo_app_core::shortcuts::{self, Action, Chord, Key};
use geo_app_core::text::{self, Label};

/// The chord of a key event, as the table writes it.
fn chord(event: &Event) -> Option<Chord> {
    let (key, modifiers) = match event {
        Event::Key {
            key,
            physical_key,
            pressed: true,
            modifiers,
            ..
        } => {
            // Shift makes another character of a digit.
            let digit = physical_key
                .filter(|key| modifiers.shift && matches!(key.name().as_bytes(), [b'0'..=b'9']));
            (table_key(digit.unwrap_or(*key))?, *modifiers)
        }
        // Where the key is depends on the keyboard; the character counts.
        Event::Text(text) if text == "/" => (Key::Char('/'), Modifiers::NONE),
        _ => return None,
    };
    let ctrl = modifiers.command;
    // Plus may need Shift.
    let zoom = ctrl && matches!(key, Key::Char('+' | '=' | '-'));
    Some(Chord {
        key,
        ctrl,
        shift: modifiers.shift && !zoom,
        alt: modifiers.alt,
    })
}

fn table_key(key: egui::Key) -> Option<Key> {
    use egui::Key as K;
    Some(match key {
        K::Escape => Key::Escape,
        K::Enter => Key::Enter,
        K::Space => Key::Space,
        K::Tab => Key::Tab,
        K::Delete => Key::Delete,
        K::Backspace => Key::Backspace,
        K::Insert => Key::Insert,
        K::Home => Key::Home,
        K::End => Key::End,
        K::PageUp => Key::PageUp,
        K::PageDown => Key::PageDown,
        K::ArrowUp => Key::Up,
        K::ArrowDown => Key::Down,
        K::ArrowLeft => Key::Left,
        K::ArrowRight => Key::Right,
        K::Plus => Key::Char('+'),
        K::Equals => Key::Char('='),
        K::Minus => Key::Char('-'),
        K::Backtick => Key::Char('`'),
        // The character is a text event.
        K::Slash => return None,
        key => {
            let name = key.name();
            let mut chars = name.chars();
            match (chars.next()?, chars.as_str()) {
                (c, "") => Key::Char(c),
                ('F', number) => Key::F(number.parse().ok()?),
                _ => return None,
            }
        }
    })
}

/// Whether the spreadsheet has the keyboard: its own keys and clipboard.
fn in_spreadsheet(app: &App) -> bool {
    app.show_spreadsheet && app.spreadsheet_focus
}

/// Whether the keys without Ctrl belong to a menu, to the spreadsheet or to
/// the table of the construction protocol.
pub(crate) fn keys_taken(app: &App, ctx: &egui::Context) -> bool {
    in_spreadsheet(app)
        || egui::Popup::is_any_open(ctx)
        || ctx.memory(|memory| memory.has_focus(crate::protocol::table_id()))
}

/// Runs the shortcuts of this frame and takes their events. Nothing that
/// takes text has the focus.
pub fn run(app: &mut App, ctx: &egui::Context) {
    let taken = keys_taken(app, ctx);
    let table = !egui::Popup::is_any_open(ctx)
        && (in_spreadsheet(app)
            || ctx.memory(|memory| memory.has_focus(crate::protocol::table_id())));
    let mut chords = Vec::new();
    let mut clipboard = Vec::new();
    let selected = app.has_selection();
    let spreadsheet = in_spreadsheet(app);
    let seen_id = egui::Id::unique("paste_event_seen");
    let mut paste_seen = ctx.data(|d| d.get_temp::<bool>(seen_id).unwrap_or(false));
    ctx.input_mut(|input| {
        let shift = input.modifiers.shift;
        input.events.retain(|event| {
            // The platform reports the clipboard keys as events of their own.
            // Ctrl+V pastes the copied objects whatever the system clipboard
            // holds (`pasteFromXML`); with nothing there the platform sends
            // no paste, only the release of the key.
            let action = match event {
                Event::Copy if !shift => Some(Action::Copy),
                Event::Cut => Some(Action::Cut),
                Event::Paste(_) => {
                    paste_seen = true;
                    Some(Action::Paste)
                }
                Event::PasteImage(_) if !spreadsheet => {
                    paste_seen = true;
                    Some(Action::Paste)
                }
                Event::Key {
                    key: egui::Key::V,
                    pressed: false,
                    modifiers,
                    ..
                } if modifiers.command && !modifiers.alt && !shift => {
                    let missed = !std::mem::replace(&mut paste_seen, false);
                    (missed && !taken).then_some(Action::Paste)
                }
                _ => None,
            };
            if let Some(action) = action {
                if !spreadsheet {
                    clipboard.push(action);
                }
                return spreadsheet;
            }
            let Some(chord) = chord(event) else {
                return true;
            };
            let Some(action) = shortcuts::action(chord, selected) else {
                return true;
            };
            // A held key opens one window.
            if action == Action::NewWindow && matches!(event, Event::Key { repeat: true, .. }) {
                return false;
            }
            let clipboard = matches!(action, Action::Copy | Action::Cut | Action::Paste);
            let bare = !chord.ctrl && chord.key != Key::Escape;
            // The row that is about to take the focus takes the key with it.
            let entering =
                action == Action::FocusInput && (app.focus_input || app.focus_point_definition);
            // In a table the function keys of the objects and of the
            // construction stay general (`handleSelectedGeosKeys` runs F3,
            // F4 and F5 before it leaves the keys to a `JTable`;
            // `handleGeneralKeys` runs F9 and Shift+F10).
            let general = table
                && matches!(
                    action,
                    Action::InputDefinition
                        | Action::InputValue
                        | Action::InputLabel
                        | Action::Recompute
                        | Action::OpenContextMenu
                );
            if clipboard || entering || (bare && taken && !general) {
                return true;
            }
            chords.push((chord, action));
            false
        });
    });
    ctx.data_mut(|d| d.insert_temp(seen_id, paste_seen));
    for action in clipboard {
        run_action(app, ctx, action);
    }
    for (chord, action) in chords {
        match action {
            Action::Save | Action::CopyBase64 => run_action(app, ctx, action),
            _ => app.press_shortcut(chord),
        };
        // The views take Tab whether an object follows or not
        // (`handleTabDesktop` consumes it): past the last object nothing is
        // selected and the next Tab starts again.
        if chord.key == Key::Tab {
            ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
    }
}

/// Runs an action and what the window does for it.
fn run_action(app: &mut App, ctx: &egui::Context, action: Action) -> bool {
    if action == Action::Save {
        crate::files::save(app);
        return true;
    }
    if action == Action::CopyBase64 {
        // `getGgbApi().getBase64()`: the .ggb file the window would save
        app.save_error = None;
        match crate::app::file_bytes(app) {
            Ok(bytes) => ctx.copy_text(geo_kernel::base64::encode(&bytes)),
            Err(error) => {
                app.save_error = Some(format!("{}\n{error}", text::label(Label::SaveFailed)));
            }
        }
        return true;
    }
    let done = app.run_action(action);
    #[cfg(windows)]
    if action == Action::Paste {
        return crate::office_equations::paste(&mut app.wb) || done;
    }
    done
}

/// The rows of the Edit menu.
pub fn edit_menu(app: &mut App, ui: &mut egui::Ui) {
    let mac = ui.ctx().os().is_mac();
    for row in shortcuts::EDIT_MENU {
        if matches!(row, Some((Action::Properties, _))) {
            crate::files::image_rows(app, ui);
            ui.separator();
        }
        let Some((action, keys)) = *row else {
            ui.separator();
            continue;
        };
        let Some(caption) = shortcuts::caption(action) else {
            continue;
        };
        let button = egui::Button::new(caption).shortcut_text(keys.text(mac));
        if ui.add_enabled(app.action_enabled(action), button).clicked() {
            run_action(app, ui.ctx(), action);
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    #[test]
    fn the_fonts_have_the_signs_of_the_window() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let font = egui::FontId::proportional(14.0);
        let mut missing = String::new();
        for sign in "Σπθ∞−×…°–".chars() {
            if !ctx.fonts_mut(|fonts| fonts.has_glyph(&font, sign)) {
                missing.push(sign);
            }
        }
        assert_eq!(missing, "");
    }
}
