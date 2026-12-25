//! The undo step of a drag with the mouse.
//!
//! The reference stores no document for it but the places of what was dragged,
//! before and after (`UpdateActionStore`). Undo and redo set them on the
//! document as it is (`ConstructionActionExecutor`), with the scripts that
//! this runs, and the undo of a later step goes back to the last whole
//! document: before the drag.

use super::{Def, Id, TextPosition, UndoState, Value, Workbench};
use geo_kernel::algo::point::CoordMode;
use geo_kernel::kernel::appearance::Appearance;

/// The place of a dragged object.
#[derive(Clone, Debug)]
pub(super) enum Place {
    /// A point, with the right side it was typed with.
    Point(f64, f64, Option<String>),
    /// A number, with the right side it was typed with.
    Number(f64, Option<String>),
    /// The track of a slider; `None` is its automatic place.
    Track(Option<(f64, f64)>),
    /// A text: its own position, or its offset from its point.
    Text(Option<TextPosition<&'static str>>, Option<[i32; 2]>),
    /// A button or an input box.
    Widget(Box<Appearance>),
    /// An object whose definition holds no place.
    Defined,
}

type Reading = fn(&Workbench, Id) -> Option<Place>;

/// What a drag moved, from where to where.
#[derive(Clone, Debug)]
pub(super) struct Moved {
    label: String,
    read: Reading,
    from: Place,
    to: Place,
}

impl Workbench {
    /// Starts a drag with the mouse. Its step holds the places of what it
    /// moves, where they are known, and no document.
    pub fn begin_drag(&mut self) {
        self.begin_gesture();
        if let Some(gesture) = &mut self.gesture {
            gesture.moved = Some(Vec::new());
        }
    }

    /// Remembers from where the drag in progress takes `id`.
    pub(super) fn keep_place(&mut self, id: Id, read: Reading) {
        // what a script moves is no part of the drag
        if self.in_script_group || id.index() >= self.construction.len() {
            return;
        }
        let Some(moved) = self.gesture.as_ref().and_then(|g| g.moved.as_ref()) else {
            return;
        };
        let label = self.construction.label(id);
        // the reference puts back labelled objects only
        if label.is_empty() || label.starts_with('\0') || moved.iter().any(|m| m.label == label) {
            return;
        }
        let Some(from) = read(self, id) else {
            return;
        };
        let object = Moved {
            label: label.to_owned(),
            read,
            to: from.clone(),
            from,
        };
        if let Some(moved) = self.gesture.as_mut().and_then(|g| g.moved.as_mut()) {
            moved.push(object);
        }
    }

    /// The dragged object itself, when others gave it its place.
    pub(super) fn keep_dragged(&mut self, id: Id) {
        let moved = self.gesture.as_ref().and_then(|g| g.moved.as_ref());
        if moved.is_some_and(|moved| !moved.is_empty()) {
            self.keep_place(id, |_, _| Some(Place::Defined));
        }
    }

    /// The step of the drag that ends holds only places, when they are known.
    pub(super) fn store_places(&mut self) {
        let gesture = self.gesture.as_mut().filter(|g| g.committed);
        let Some(moved) = gesture
            .and_then(|g| g.moved.take())
            .filter(|moved| !moved.is_empty())
        else {
            return;
        };
        let Some(step) = self.undo.last_mut() else {
            return;
        };
        // still a whole document: the undo of the next step goes back to it
        self.unstored_before = Some(step.clone());
        self.unstored_step = false;
        step.moved = Some(moved.into());
        self.keep_later_places();
    }

    /// Reads again where the last drag took its objects.
    pub(super) fn keep_later_places(&mut self) {
        let Some(moved) = self.undo.next_undo().and_then(|s| s.moved.clone()) else {
            return;
        };
        let later = moved
            .iter()
            .map(|object| {
                let id = self.construction.id(&object.label);
                let to = id.and_then(|id| (object.read)(self, id));
                Moved {
                    to: to.unwrap_or_else(|| object.to.clone()),
                    ..object.clone()
                }
            })
            .collect();
        if let Some(step) = self.undo.last_mut() {
            step.moved = Some(later);
        }
    }

    /// What follows is in no step: the undo of the next step takes it back
    /// too.
    pub(super) fn leave_out_of_steps(&mut self) {
        if self.unstored_before.is_none() {
            self.unstored_before = Some(self.state(self.copy(&self.log)));
        }
    }

    /// Undo (`back`) or redo of a drag.
    pub(super) fn set_places(&mut self, step: &UndoState, back: bool) {
        self.gesture = None;
        self.forget_frame_step();
        self.leave_out_of_steps();
        let moved = step.moved.clone();
        self.with_scripts_at_once(|wb| {
            for object in moved.iter().flat_map(|moved| moved.iter()) {
                wb.set_place(&object.label, if back { &object.from } else { &object.to });
            }
        });
    }

    fn set_place(&mut self, label: &str, place: &Place) {
        let Some(id) = self.construction.id(label) else {
            return;
        };
        match place {
            Place::Point(x, y, typed) => {
                if !self.type_again(label, typed.as_deref()) {
                    self.drag_point(id, *x, *y);
                }
            }
            Place::Number(v, typed) => {
                if !self.type_again(label, typed.as_deref()) && !self.set_number(id, *v) {
                    self.update_unchanged(id);
                }
                self.update_twice(label);
            }
            Place::Track(position) => self.place_slider(id, *position),
            Place::Text(position, offset) => self.place_text(id, *position, *offset),
            Place::Widget(from) => {
                let start = from.file_tags.get("startPoint").cloned();
                let _ = self.edit_appearance(id, |style| {
                    style.label_offset = from.label_offset;
                    match start {
                        Some(tag) => {
                            style.file_tags.insert("startPoint".into(), tag);
                        }
                        None => {
                            style.file_tags.remove("startPoint");
                        }
                    }
                });
            }
            Place::Defined => self.update_twice(label),
        }
    }

    fn type_again(&mut self, label: &str, typed: Option<&str>) -> bool {
        typed.is_some_and(|typed| self.run_lines(&[format!("{label} = {typed}")]).is_ok())
    }

    /// The reference updates a number and an object with inputs twice more:
    /// it reads the definition again.
    fn update_twice(&mut self, label: &str) {
        if self.scripts_run() {
            for _ in 0..2 {
                self.run_root_update(label);
            }
        }
    }

    pub(super) fn value_place(&self, id: Id) -> Option<Place> {
        let c = &self.construction;
        let typed = c.construction_source(id).map(str::to_owned);
        Some(match c.value(id) {
            Value::Point { x, y } if matches!(c.def(id), Def::FreePoint { .. }) => {
                if typed.is_none() && c.coordinate_mode(id) == Some(CoordMode::Polar) {
                    // the reference writes such a point by its distance and
                    // angle
                    let (r, phi) = (x.hypot(y), y.atan2(x));
                    Place::Point(r * phi.cos(), r * phi.sin(), None)
                } else {
                    Place::Point(x, y, typed)
                }
            }
            // never the source of a point on a path
            Value::Point { x, y } => Place::Point(x, y, None),
            Value::Number(v) => Place::Number(v, typed),
            // such as a free vector
            _ => Place::Defined,
        })
    }

    pub(super) fn track_place(&self, id: Id) -> Option<Place> {
        Some(Place::Track(self.construction.slider_style(id).position))
    }

    pub(super) fn text_place(&self, id: Id) -> Option<Place> {
        let style = self.construction.text_presentation(id)?;
        let position = match style.position {
            TextPosition::Point(_) => return Some(Place::Text(None, Some(style.offset))),
            TextPosition::Origin => TextPosition::Origin,
            TextPosition::World { x, y } => TextPosition::World { x, y },
            TextPosition::Screen { x, y } => TextPosition::Screen { x, y },
            // `move_text` moves no other
            _ => return None,
        };
        Some(Place::Text(Some(position), None))
    }

    pub(super) fn widget_place(&self, id: Id) -> Option<Place> {
        let appearance = self.construction.appearance(id).clone();
        Some(Place::Widget(Box::new(appearance)))
    }
}
