//! The undo step of a drag with the mouse, of a stroke of the pen and of the
//! lock in the menu of a text.
//!
//! The reference stores no document for it but the places of what was dragged,
//! before and after (`UpdateActionStore`), the stroke (`EuclidianPen`) or the
//! look (`UpdateStyleActionStore`). Undo and redo set them on the document as
//! it is (`ConstructionActionExecutor`), with the scripts that this runs, and
//! the undo of a later step goes back to the last whole document: before the
//! drag.

use super::{Arc, Def, Id, Kind, TextPosition, UndoState, Value, Workbench};
use crate::properties::{EditError, Field};
use geo_kernel::algo::point::CoordMode;
use geo_kernel::algo::stroke::{saved_definition, StrokeData};
use geo_kernel::kernel::appearance::Appearance;
use geo_kernel::kernel::DrawingStyle;
use geo_kernel::script::is_vector_label;

/// The place of a dragged object.
#[derive(Clone, Debug)]
pub(super) enum Place {
    /// A point, with the right side it was typed with.
    Point(f64, f64, Option<String>),
    /// A point on a path or in a region: only its value is set.
    OnPath(f64, f64),
    /// A number, with the right side it was typed with.
    Number(f64, Option<String>),
    /// The track of a slider; `None` is its automatic place.
    Track(Option<(f64, f64)>),
    /// A text: its own position, or its offset from its point.
    Text(Option<TextPosition<&'static str>>, Option<[i32; 2]>),
    /// A button or an input box.
    Widget(Box<Appearance>),
    /// An object whose definition holds no place, with its line.
    Defined(Option<String>),
    /// A pen stroke; `None` is no stroke.
    Stroke(Option<Box<Stroke>>),
    /// Whether the object is locked, when it was said.
    Lock(Option<bool>),
}

/// The lines of a stroke, its look and the views it is in.
type Stroke = (StrokeData, Appearance, DrawingStyle, u8);

type Reading = fn(&Workbench, Id) -> Option<Place>;

/// What a drag moved, from where to where.
#[derive(Clone, Debug)]
struct Moved {
    /// Its name when the drag began, for undo.
    label: String,
    /// Its name now, or when the drag was over, for redo.
    now: String,
    read: Reading,
    from: Place,
    to: Place,
}

/// A drag with the mouse, or a stroke of the pen.
#[derive(Clone, Debug)]
pub(super) struct Drag {
    /// The name of what the pointer holds.
    held: Option<String>,
    moved: Vec<Moved>,
    /// The step holds the document too: undo loads it, then sets the places.
    whole: bool,
}

impl Drag {
    fn of(moved: Vec<Moved>) -> Self {
        Drag {
            held: None,
            moved,
            whole: false,
        }
    }
}

impl UndoState {
    /// Undo and redo of the step only set its places.
    pub(super) fn is_action(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| !drag.whole)
    }
}

impl Workbench {
    /// Starts a drag with the mouse, of the object `held`. Its step holds the
    /// places of what it moves, where they are known, and no document.
    pub fn begin_drag(&mut self, held: Option<Id>) {
        let held = held.map(|id| self.construction.label(id).to_owned());
        self.begin_gesture();
        if let Some(gesture) = &mut self.gesture {
            gesture.drag = Some(Drag {
                held: held.filter(|label| !label.is_empty()),
                ..Drag::of(Vec::new())
            });
        }
    }

    /// Starts a drag of the eraser. The reference stores the document for it
    /// and the pen strokes it takes (`ModeDeleteLocus`).
    pub fn begin_rub(&mut self) {
        self.begin_drag(None);
        if let Some(drag) = self.gesture.as_mut().and_then(|g| g.drag.as_mut()) {
            drag.whole = true;
        }
    }

    /// The last step drew the new object `id` with the pen: it holds the
    /// stroke alone (`EuclidianPen.finishStrokePart`).
    pub fn store_new_stroke(&mut self, id: Id) {
        self.store_stroke(id, Place::Stroke(None));
    }

    /// The last step made the pen stroke `id` of what was `from`.
    pub(super) fn store_stroke(&mut self, id: Id, from: Place) {
        if let Some(mut stroke) = self.moved(id, Self::stroke_place) {
            stroke.from = from;
            self.store_drag(Drag::of(vec![stroke]));
        }
    }

    /// Locks or frees objects from their menu. For a text, a picture or a
    /// button the reference stores no document (`fixObjectCmd`).
    pub(crate) fn lock(&mut self, labels: &[String], value: &str) -> Result<(), EditError> {
        use Kind::{Button, Image, InputBox, Text};
        let c = &self.construction;
        let ids: Vec<Id> = labels.iter().filter_map(|label| c.id(label)).collect();
        let kind = ids.first().map(|&id| c.kind(id));
        let objects = ids
            .iter()
            .filter_map(|&id| self.moved(id, Self::lock_place));
        let locks = Drag::of(objects.collect());
        let steps = self.stored_steps();
        self.edit_property(labels, Field::Fixed, value, None)?;
        if matches!(kind, Some(Button | Image | InputBox | Text)) && self.stored_steps() > steps {
            self.store_drag(locks);
        }
        Ok(())
    }

    /// Whether a script deleted what the pointer holds: the reference stores
    /// no such drag.
    pub(super) fn lost(&self, drag: Option<&Drag>) -> bool {
        let held = drag.and_then(|drag| drag.held.as_deref());
        held.is_some_and(|label| self.construction.id(label).is_none())
    }

    /// A script renamed objects: the drag goes on with their new names.
    pub(super) fn follow_renames(&mut self, pairs: &[(String, String)]) {
        let drag = match &mut self.gesture {
            Some(gesture) => gesture.drag.as_mut(),
            None if self.scripting.release => {
                let step = self.undo.last_mut();
                step.and_then(|s| s.drag.as_mut()).map(Arc::make_mut)
            }
            None => None,
        };
        let Some(drag) = drag else {
            return;
        };
        let moved = drag.moved.iter_mut().map(|object| &mut object.now);
        for name in moved.chain(&mut drag.held) {
            if let Some((_, new)) = pairs.iter().find(|(label, _)| label == name) {
                name.clone_from(new);
            }
        }
    }

    /// Remembers from where the drag in progress takes `id`.
    pub(super) fn keep_place(&mut self, id: Id, read: Reading) {
        // what a script moves is no part of the drag
        if self.in_script_group || id.index() >= self.construction.len() {
            return;
        }
        let Some(drag) = self.gesture.as_ref().and_then(|g| g.drag.as_ref()) else {
            return;
        };
        let label = self.construction.label(id);
        // the reference puts back labelled objects only
        if label.is_empty() || label.starts_with('\0') || drag.moved.iter().any(|m| m.now == label)
        {
            return;
        }
        let object = self.moved(id, read);
        if let Some(drag) = self.gesture.as_mut().and_then(|g| g.drag.as_mut()) {
            drag.moved.extend(object);
        }
    }

    /// The object `id` where it is now.
    fn moved(&self, id: Id, read: Reading) -> Option<Moved> {
        let label = self.construction.label(id).to_owned();
        let from = read(self, id)?;
        Some(Moved {
            now: label.clone(),
            label,
            read,
            to: from.clone(),
            from,
        })
    }

    /// The dragged object itself, when others gave it its place.
    pub(super) fn keep_dragged(&mut self, id: Id) {
        let drag = self.gesture.as_ref().and_then(|g| g.drag.as_ref());
        if drag.is_some_and(|drag| !drag.moved.is_empty()) {
            self.keep_place(id, Self::definition_place);
        }
    }

    /// The step of the drag that ends holds only places, when they are known.
    pub(super) fn store_places(&mut self) {
        let gesture = self.gesture.as_mut().filter(|g| g.committed);
        let drag = gesture.and_then(|g| g.drag.take());
        if let Some(drag) = drag.filter(|drag| !drag.moved.is_empty()) {
            self.store_drag(drag);
        }
    }

    fn store_drag(&mut self, drag: Drag) {
        let Some(step) = self.undo.last_mut() else {
            return;
        };
        if !drag.whole {
            // still a whole document: the undo of the next step goes back to
            // it
            self.unstored_before = Some(step.clone());
            self.unstored_step = false;
        }
        step.drag = Some(Arc::new(drag));
        self.keep_later_places();
    }

    /// Reads again where the last drag took its objects.
    pub(super) fn keep_later_places(&mut self) {
        let Some(mut drag) = self.undo.next_undo().and_then(|s| s.drag.clone()) else {
            return;
        };
        if self.lost(Some(&drag)) {
            // shortcut: the redo steps from before this drag are gone, keep
            // them with the step if a script at the end of a drag may do this
            // after an undo
            self.undo.discard_last();
            return;
        }
        for object in &mut Arc::make_mut(&mut drag).moved {
            let id = self.construction.id(&object.now);
            if let Some(to) = id.and_then(|id| (object.read)(self, id)) {
                object.to = to;
            }
        }
        if let Some(step) = self.undo.last_mut() {
            step.drag = Some(drag);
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
        let drag = step.drag.clone();
        self.with_scripts_at_once(|wb| {
            for object in drag.iter().flat_map(|drag| &drag.moved) {
                if back {
                    wb.set_place(&object.label, &object.from);
                } else {
                    wb.set_place(&object.now, &object.to);
                }
            }
        });
    }

    fn set_place(&mut self, label: &str, place: &Place) {
        if let Place::Stroke(stroke) = place {
            return self.set_stroke(label, stroke.as_deref());
        }
        let Some(id) = self.construction.id(label) else {
            // the line of an object that is gone makes a new one
            self.type_again(label, place);
            return;
        };
        match place {
            Place::Point(x, y, typed) => {
                if typed.is_none() || !self.type_again(label, place) {
                    self.drag_again(id, *x, *y);
                }
            }
            Place::OnPath(x, y) => self.drag_again(id, *x, *y),
            Place::Number(v, typed) => {
                let typed = typed.is_some() && self.type_again(label, place);
                if !typed && !self.set_number(id, *v) {
                    self.trace_updates(&[id]);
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
            Place::Defined(_) => self.update_twice(label),
            Place::Lock(on) => _ = self.edit_appearance(id, |style| style.fixed = *on),
            Place::Stroke(_) => {}
        }
    }

    fn set_stroke(&mut self, label: &str, stroke: Option<&Stroke>) {
        let id = self.construction.id(label);
        let Some((lines, look, drawing, views)) = stroke else {
            if let Some(id) = id {
                self.delete(id);
            }
            return;
        };
        let definition = saved_definition(lines);
        let line = format!("{label} = {definition}");
        // the lines are kept apart by points that equal nothing
        let same = |now: &StrokeData| saved_definition(now) == definition;
        match id {
            None => _ = self.run_lines(&[line]),
            Some(id) if !self.construction.stroke(id).is_some_and(same) => {
                if let Some(next) = self.log.replaced(label, &line) {
                    self.log = next;
                    self.construction.set_pen_stroke(id, lines.clone());
                    self.version += 1;
                }
            }
            Some(_) => {}
        }
        let Some(id) = self.construction.id(label) else {
            return;
        };
        // a new object has the default look and is in the active view
        let _ = self.edit_appearance(id, |style| style.clone_from(look));
        let _ = self.edit_drawing(id, |style| *style = *drawing);
        self.fresh_in_first_view.remove(label);
        self.log.views.set(label, *views);
    }

    fn type_again(&mut self, label: &str, place: &Place) -> bool {
        let line = match place {
            // the plain line of a lower-case name makes a vector
            Place::Point(x, y, Some(typed)) if is_vector_label(label) => {
                format!("{label} = $saved($point({x}, {y}), {typed})")
            }
            Place::Point(.., Some(typed)) | Place::Number(_, Some(typed)) => {
                format!("{label} = {typed}")
            }
            Place::Point(x, y, None) => format!("{label} = $point({x}, {y})"),
            Place::Number(v, None) => format!("{label} = {v}"),
            Place::Defined(Some(line)) => line.clone(),
            _ => return false,
        };
        let typed = self.run_lines(&[line]).is_ok();
        if let Some(id) = self.construction.id(label).filter(|_| typed) {
            self.trace_updates(&[id]);
        }
        typed
    }

    /// An update that moves nothing writes the rows of the traces too.
    fn drag_again(&mut self, id: Id, x: f64, y: f64) {
        if !self.drag_point(id, x, y) {
            self.trace_updates(&[id]);
        }
    }

    /// The reference updates a number and an object with inputs twice more:
    /// it reads the definition again.
    fn update_twice(&mut self, label: &str) {
        for _ in 0..2 {
            if let Some(id) = self.construction.id(label) {
                self.trace_update(id);
            }
            if self.scripts_run() {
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
            Value::Point { x, y } => Place::OnPath(x, y),
            Value::Number(v) => Place::Number(v, typed),
            // such as a free vector
            _ => return self.definition_place(id),
        })
    }

    fn definition_place(&self, id: Id) -> Option<Place> {
        let label = self.construction.label(id);
        let line = self
            .redefinition_head(label)
            .zip(self.definition(label))
            .map(|(head, definition)| format!("{head} {definition}"));
        Some(Place::Defined(line))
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

    pub(super) fn stroke_place(&self, id: Id) -> Option<Place> {
        let c = &self.construction;
        let lines = c.stroke(id)?.clone();
        let views = self.log.views.get(c.label(id));
        let look = c.appearance(id).clone();
        let stroke = (lines, look, c.drawing_style(id), views);
        Some(Place::Stroke(Some(Box::new(stroke))))
    }

    fn lock_place(&self, id: Id) -> Option<Place> {
        Some(Place::Lock(self.construction.appearance(id).fixed))
    }

    pub(super) fn widget_place(&self, id: Id) -> Option<Place> {
        let appearance = self.construction.appearance(id).clone();
        Some(Place::Widget(Box::new(appearance)))
    }
}
