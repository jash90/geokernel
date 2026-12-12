//! Argument templates and keyboard behavior of the desktop completion popup
//! (`AutoCompleteTextFieldD` and `CompletionsPopup`).

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{
    Context, Event, FocusDirection, Id, Key, Modifiers, Popup, Rect, Response, TextEdit, Ui,
};
use geo_kernel::Construction;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::OnceLock;

const VISIBLE: usize = 6;

struct Command {
    forms: &'static str,
}

fn catalog() -> &'static BTreeMap<&'static str, Command> {
    static CATALOG: OnceLock<BTreeMap<&'static str, Command>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        include_str!("../../../tools/command-matrix/forms.csv")
            .lines()
            .skip(1)
            .filter_map(|line| {
                let mut fields = line.splitn(4, ',');
                let name = fields.next()?;
                let forms = fields.nth(2)?.trim_matches('"');
                Some((name, Command { forms }))
            })
            .collect()
    })
}

fn signatures(name: &str) -> impl Iterator<Item = String> + '_ {
    // The desktop dictionary lists the segment form before the conic.
    let forms = match name {
        "Midpoint" => "segment | conic | interval | point,point",
        _ => catalog().get(name).map_or("()", |command| command.forms),
    };
    forms.split(" | ").map(move |form| {
        let arguments = form
            .split(',')
            .filter(|argument| !matches!(*argument, "" | "()" | "none"))
            .map(|argument| {
                let mut chars = argument.chars();
                let first = chars.next().unwrap();
                format!("<{}{}>", first.to_uppercase(), chars.as_str())
            })
            .collect::<Vec<_>>()
            .join(", ");
        if arguments.is_empty() {
            format!("{name}()")
        } else {
            format!("{name}( {arguments} )")
        }
    })
}

#[derive(Clone, Copy, Default)]
pub(crate) enum KeyAction {
    #[default]
    None,
    Previous,
    Next,
    PagePrevious,
    PageNext,
    Accept,
}

#[derive(Clone, Copy)]
struct Menu {
    input: Id,
    rect: Rect,
    selected: usize,
}

fn menu_id() -> Id {
    Id::unique("command_completion")
}

fn dismissed_id(input: Id) -> Id {
    input.with("completion_dismissed")
}

// egui may already have released focus by the time the app reads Escape.
pub(crate) fn escape(ctx: &Context) -> bool {
    let Some(menu) = ctx.data(|data| data.get_temp::<Menu>(menu_id())) else {
        return false;
    };
    if !ctx.memory(|memory| memory.has_focus(menu.input) || memory.had_focus_last_frame(menu.input))
        || !ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
    {
        return false;
    }
    ctx.data_mut(|data| {
        data.remove::<Menu>(menu_id());
        data.insert_temp(dismissed_id(menu.input), true);
    });
    ctx.memory_mut(|memory| memory.request_focus(menu.input));
    true
}

pub(crate) fn keys(ui: &Ui, id: Id, draft: &str) -> KeyAction {
    if !ui.memory(|memory| memory.has_focus(id)) {
        return KeyAction::None;
    }
    if ui.data(|data| {
        data.get_temp::<Menu>(menu_id())
            .is_some_and(|menu| menu.input == id)
    }) {
        let action = ui.input_mut(|input| {
            for (key, action) in [
                (Key::ArrowUp, KeyAction::Previous),
                (Key::ArrowDown, KeyAction::Next),
                (Key::PageUp, KeyAction::PagePrevious),
                (Key::PageDown, KeyAction::PageNext),
                (Key::Tab, KeyAction::Next),
                (Key::Enter, KeyAction::Accept),
            ] {
                if input.consume_key(Modifiers::NONE, key) {
                    return action;
                }
            }
            KeyAction::None
        });
        if !matches!(action, KeyAction::None) {
            ui.memory_mut(|memory| memory.move_focus(FocusDirection::None));
        }
        return action;
    }

    if ui.input(|input| input.key_pressed(Key::Tab)) {
        let next = TextEdit::load_state(ui.ctx(), id)
            .and_then(|state| state.cursor.char_range())
            .and_then(|range| next_placeholder(draft, range.sorted_cursors()[1].index.into()));
        if let Some(next) = next {
            if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Tab)) {
                ui.memory_mut(|memory| memory.move_focus(FocusDirection::None));
                select(ui.ctx(), id, next);
            }
        }
    }
    KeyAction::None
}

/// The next argument placeholder from the caret, or the one right after it
/// (`moveToNextArgument(true)`).
fn next_placeholder(draft: &str, caret: usize) -> Option<Range<usize>> {
    placeholder_after(draft, caret).or_else(|| {
        draft
            .char_indices()
            .skip(caret)
            .find_map(|(byte, _)| placeholder_after(draft, draft[..byte].chars().count()))
    })
}

fn placeholder_after(draft: &str, caret: usize) -> Option<Range<usize>> {
    let byte = draft.char_indices().nth(caret)?.0;
    let tail = &draft[byte..];
    let argument = tail
        .strip_prefix(['(', '['])
        .or_else(|| tail.strip_prefix(", "))?;
    let (content, after) = argument.trim_start().strip_prefix('<')?.split_once('>')?;
    if content.is_empty() || !after.trim_start().starts_with([',', ')', ']']) {
        return None;
    }
    let from = caret + tail.len() - argument.len();
    let end = draft[..draft.len() - after.trim_start().len()]
        .chars()
        .count();
    Some(from..end)
}

fn select(ctx: &Context, input: Id, selection: Range<usize>) {
    let mut state = TextEdit::load_state(ctx, input).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(selection.start),
        CCursor::new(selection.end),
    )));
    state.store(ctx, input);
    ctx.memory_mut(|memory| memory.request_focus(input));
}

/// `moveToNextArgument`: a comma typed before the one that ends a
/// placeholder, or Right pressed before a placeholder, selects it instead
/// of being typed or moving the caret.
pub(crate) fn argument_keys(ui: &Ui, id: Id, draft: &str) {
    let Some(range) =
        TextEdit::load_state(ui.ctx(), id).and_then(|state| state.cursor.char_range())
    else {
        return;
    };
    let caret: usize = range.sorted_cursors()[1].index.into();
    let Some(next) = placeholder_after(draft, caret) else {
        return;
    };
    let before_comma = draft[caret..].starts_with(',');
    let mut take = false;
    ui.input_mut(|input| {
        input.events.retain(|event| match event {
            Event::Text(text) if text == "," && before_comma => {
                take = true;
                false
            }
            Event::Key {
                key: Key::ArrowRight,
                pressed: true,
                modifiers,
                ..
            } if modifiers.is_none() => {
                take = true;
                false
            }
            _ => true,
        });
    });
    if take {
        select(ui.ctx(), id, next);
    }
}

pub(crate) fn show(
    field: &Response,
    draft: &mut String,
    construction: &Construction,
    minimum_prefix: usize,
    enabled: bool,
    action: KeyAction,
) -> Option<usize> {
    let ctx = &field.ctx;
    let reset = field.changed() || field.lost_focus();
    let previous = ctx.data_mut(|data| {
        let previous = data
            .get_temp::<Menu>(menu_id())
            .filter(|menu| menu.input == field.id);
        if previous.is_some() {
            data.remove::<Menu>(menu_id());
        }
        if reset {
            data.remove::<bool>(dismissed_id(field.id));
        }
        previous
    });
    let over_popup = previous.is_some_and(|menu| {
        ctx.pointer_latest_pos()
            .is_some_and(|point| menu.rect.contains(point))
    });
    if !enabled
        || !(field.has_focus() || over_popup)
        || ctx.data(|data| {
            data.get_temp::<bool>(dismissed_id(field.id))
                .unwrap_or_default()
        })
    {
        return None;
    }
    let state = TextEdit::load_state(ctx, field.id)?;
    let range = state.cursor.char_range()?;
    if !range.is_empty() {
        return None;
    }
    let caret = draft
        .char_indices()
        .nth(range.primary.index.into())
        .map_or(draft.len(), |(byte, _)| byte);
    let name_char = |c: char| c.is_alphanumeric() || c == '_';
    let word = draft[..caret].rsplit(|c| !name_char(c)).next()?;
    if word.chars().count() < minimum_prefix || construction.id(word).is_some() {
        return None;
    }
    let from = caret - word.len();
    let suffix = draft[caret..].split(|c| !name_char(c)).next()?;
    let to = caret + suffix.len();
    let existing_args = draft[to..].trim_start().starts_with(['(', '[']);
    let mut options = Vec::new();
    for &name in geo_app_core::commands::NAMES {
        if !name
            .get(..word.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(word))
        {
            continue;
        }
        if existing_args {
            if name.len() > word.len() {
                options.push((name, name.to_owned()));
            }
        } else {
            options.extend(signatures(name).map(|signature| (name, signature)));
        }
    }
    if options.is_empty() {
        return None;
    }
    let mut at = previous
        .filter(|_| !field.changed())
        .map_or(0, |menu| menu.selected)
        .min(options.len() - 1);
    match action {
        KeyAction::Previous => at = (at + options.len() - 1) % options.len(),
        KeyAction::Next => at = (at + 1) % options.len(),
        KeyAction::PagePrevious => at = at.saturating_sub(VISIBLE - 1),
        KeyAction::PageNext => at = (at + VISIBLE - 1).min(options.len() - 1),
        _ => {}
    }
    let start = at.saturating_sub(VISIBLE - 1);
    let popup = Popup::from_response(field)
        .id(field.id.with("command_completion"))
        .show(|ui| {
            options
                .iter()
                .enumerate()
                .skip(start)
                .take(VISIBLE)
                .find_map(|(i, (_, form))| {
                    ui.selectable_label(i == at, form).clicked().then_some(i)
                })
        })?;
    let picked = popup
        .inner
        .or_else(|| matches!(action, KeyAction::Accept).then_some(at));
    let Some(picked) = picked else {
        ctx.data_mut(|data| {
            data.insert_temp(
                menu_id(),
                Menu {
                    input: field.id,
                    rect: popup.response.rect,
                    selected: at,
                },
            );
        });
        return None;
    };

    let (name, form) = &options[picked];
    draft.replace_range(from..to, form);
    let end = draft[..from].chars().count() + name.len();
    let cursor = if existing_args {
        end
    } else {
        end + form[name.len()..].chars().count()
    };
    let selection = placeholder_after(draft, end).unwrap_or(cursor..cursor);
    let cursor = selection.start;
    select(ctx, field.id, selection);
    ctx.request_repaint();
    Some(cursor)
}

#[cfg(test)]
mod tests {
    use super::next_placeholder;

    #[test]
    fn tab_finds_the_next_placeholder_after_the_caret() {
        let draft = "=Midpoint( <Point>, <Point> )";
        // Inside the first placeholder: the next one is found.
        let range = next_placeholder(draft, 13).unwrap();
        assert_eq!(draft[range.clone()].trim(), "<Point>");
        assert!(range.start >= draft.find(", <Point>").unwrap());
        // Right after the bracket: the first one.
        assert_eq!(
            next_placeholder(draft, 9).map(|range| draft[range].trim().to_owned()),
            Some("<Point>".to_owned())
        );
        // After the last one there is none.
        assert_eq!(next_placeholder(draft, draft.chars().count() - 3), None);
    }
}
