//! Let TextEdit handle selection, navigation and input methods. Keep the
//! individual edits it actually applies, including several keys in a frame.

use super::{edit_math_input, MAX_INPUT_BOX_EDIT_CHARS};
use eframe::egui::{
    text::{CCursor, CharIndex, CharRange},
    TextBuffer,
};
use geo_app_core::workbench::{editor_add_degree, MAX_DEFERRED_SCRIPT_EVENTS};

/// Character ranges in the edit widget are converted to byte ranges before
/// the edit. Retain one initial draft and the replacements, so a sequence
/// of keys doesn't keep a whole copy of the input for every event.
struct Change {
    cut: std::ops::Range<usize>,
    replacement: String,
    degree: bool,
}

pub(super) struct Changes {
    initial: String,
    steps: Vec<Change>,
}

impl Changes {
    pub(super) fn dispatch(self, mut send: impl FnMut(&str) -> bool) {
        let mut text = self.initial;
        for change in self.steps {
            text.replace_range(change.cut, &change.replacement);
            // addDegree emits the extra event before the original digit.
            if (change.degree && !send(&text)) || !send(&text) {
                break;
            }
        }
    }
}

struct Removal {
    cut: std::ops::Range<usize>,
    removed: String,
}

pub(super) struct Buffer {
    text: String,
    math: bool,
    angle: bool,
    removed: Option<Removal>,
    changes: Option<Changes>,
}

impl Buffer {
    pub(super) fn new(text: String, watch: bool, math: bool, angle: bool) -> Self {
        let changes = watch.then(|| Changes {
            initial: text.clone(),
            steps: Vec::new(),
        });
        Self {
            text,
            math,
            angle,
            removed: None,
            changes,
        }
    }

    pub(super) fn finish(mut self) -> (String, Option<Changes>) {
        self.flush_delete();
        (
            self.text,
            self.changes.filter(|changes| !changes.steps.is_empty()),
        )
    }

    fn note(&mut self, cut: std::ops::Range<usize>, added: usize, degree: bool) {
        let Some(changes) = &mut self.changes else {
            return;
        };
        if changes.steps.len() < MAX_DEFERRED_SCRIPT_EVENTS {
            changes.steps.push(Change {
                replacement: self.text[cut.start..cut.start + added].to_owned(),
                cut,
                degree,
            });
        }
    }

    fn flush_delete(&mut self) {
        if let Some(removed) = self.removed.take() {
            self.note(removed.cut, 0, false);
        }
    }
}

impl TextBuffer for Buffer {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        &self.text
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Self>()
    }

    fn replace_with(&mut self, text: &str) {
        // TextEdit restores a draft this way on undo and redo. An
        // already edited digit or delimiter is not another typed key.
        self.flush_delete();
        let end = self.text.len();
        self.text.replace_with(text);
        self.note(0..end, self.text.len(), false);
    }

    fn delete_char_range(&mut self, selection: CharRange) {
        self.flush_delete();
        let start = self.byte_index_from_char_index(selection.start).0;
        let end = self.byte_index_from_char_index(selection.end).0;
        let cut = start..end;
        let removed = self.text[cut.clone()].to_owned();
        self.text.delete_char_range(selection.clone());
        // TextEdit removes the selection just before insertion. Those
        // two calls represent one keystroke, even for an empty selection.
        self.removed = Some(Removal { cut, removed });
    }

    fn delete_previous_char(&mut self, cursor: CCursor) -> CCursor {
        // A handled Backspace or Delete still dispatches at the boundary.
        let start = CharIndex(cursor.index.0.saturating_sub(1));
        self.delete_char_range(start..cursor.index);
        CCursor::new(start.0)
    }

    fn insert_text(&mut self, text: &str, at: CharIndex) -> usize {
        let mut cursor = CCursor::new(at.0);
        self.insert_text_at(&mut cursor, text, MAX_INPUT_BOX_EDIT_CHARS);
        cursor.index.0.saturating_sub(at.0)
    }

    fn insert_text_at(&mut self, cursor: &mut CCursor, text: &str, limit: usize) {
        let start = self.byte_index_from_char_index(cursor.index).0;
        if self.removed.as_ref().is_some_and(|r| r.cut.start != start) {
            self.flush_delete();
        }
        let removed = self.removed.take();
        let cut = removed.as_ref().map_or(start..start, |r| r.cut.clone());
        let before = self.text.len();
        if self.math && matches!(text, "(" | "[" | "{" | "^" | "/" | "√" | ")" | "]" | "}") {
            let from = cursor.index.0;
            let to = removed.map_or(from, |r| {
                self.text.insert_str(start, &r.removed);
                from + r.removed.chars().count()
            });
            if let Some(at) = edit_math_input(&mut self.text, from..to, text) {
                *cursor = CCursor::new(at);
                self.note(cut, self.text.len() - before, false);
                return;
            }
            self.text.delete_char_range(CharIndex(from)..CharIndex(to));
        }
        self.text.insert_text_at(cursor, text, limit);
        let degree = self.angle
            && self.text.chars().count() < limit
            && cursor.index.0 == self.text.chars().count()
            && editor_add_degree(&mut self.text, text);
        self.note(cut, self.text.len() - before, degree);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_preserves_utf8_selections_delimiters_and_restored_digits() {
        let mut buffer = Buffer::new("xπβ".into(), true, true, true);
        let mut expected = Vec::new();
        buffer.delete_char_range(CharIndex(1)..CharIndex(3));
        buffer.insert_text("√", CharIndex(1));
        assert_eq!(buffer.as_str(), "xsqrt(πβ)");
        expected.push(buffer.as_str().to_owned());
        buffer.delete_char_range(CharIndex(6)..CharIndex(7));
        buffer.insert_text("/", CharIndex(6));
        expected.push(buffer.as_str().to_owned());
        buffer.delete_previous_char(CCursor::new(8));
        expected.push(buffer.as_str().to_owned());
        buffer.replace_with("5");
        expected.push(String::from("5"));
        buffer.replace_with("(");
        expected.push(String::from("("));
        buffer.replace_with("9");
        expected.push(String::from("9"));
        let (text, changes) = buffer.finish();
        assert_eq!(text, "9");
        let mut drafts = vec![];
        changes.unwrap().dispatch(|draft| {
            drafts.push(draft.to_owned());
            true
        });
        assert_eq!(drafts, expected);
    }
}
