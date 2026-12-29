//! The undo step of a drag with the mouse, of a stroke of the pen and of the
//! lock in the menu of a text.
//!
//! The reference stores no document for it but the places of what was dragged,
//! before and after (`UpdateActionStore`), the stroke (`EuclidianPen`) or the
//! look (`UpdateStyleActionStore`). Undo and redo set them on the document as
//! it is (`ConstructionActionExecutor`), with the scripts that this runs, and
//! the undo of a later step goes back to the last whole document: before the
//! drag.

use super::{Arc, BTreeSet, Def, Id, Kind, TextPosition, UndoState, Value, Workbench};
use crate::context_menu::lock_field;
use crate::properties::{EditError, Field};
use geo_kernel::algo::point::CoordMode;
use geo_kernel::algo::stroke::{saved_definition, StrokeData};
use geo_kernel::kernel::appearance::Appearance;
use geo_kernel::kernel::control::{CheckboxStyle, InputBoxStyle};
use geo_kernel::kernel::DrawingStyle;
use geo_kernel::script::is_vector_label;
use geo_kernel::script::saved::Property;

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
    /// Whether the place of a slider is locked: the part of its look that
    /// the menu of a text changes (`fixGeo`, `setSliderFixed`).
    SliderLock(bool),
    /// A text: its own position, or its offset from its point.
    Text(Option<TextPosition<&'static str>>, Option<[i32; 2]>),
    /// The whole look of a button, an input box or an object that is locked
    /// (`getStyleXML`).
    Look(Box<Appearance>),
    /// A check box.
    CheckBox([i32; 2]),
    /// An input box.
    Field([i32; 2]),
    /// An object whose definition holds no place, with its line.
    Defined(Option<String>),
    /// A pen stroke; `None` is no stroke.
    Stroke(Option<Box<Stroke>>),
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
    /// The names in `moved` while the drag goes on: a selection can be large.
    names: BTreeSet<String>,
    /// The step holds the document too: undo loads it, then sets the places.
    whole: bool,
}

impl Drag {
    fn of(moved: Vec<Moved>) -> Self {
        Drag {
            held: None,
            moved,
            names: BTreeSet::new(),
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

    /// `lock_field` for an object of this document: `GeoNumeric.isSlider`
    /// needs a slider that is shown.
    pub fn lock_field(&self, id: Id) -> Option<Field> {
        lock_field(&self.construction, id)
            .filter(|&field| field != Field::SliderFixed || self.is_visible(id))
    }

    /// Locks or frees objects from their menu, as the row of the first of
    /// them does in the reference (`ContextMenuGeoElementD.addForAllItems`):
    ///
    /// - a text, a picture or a control (`fixObjectCmd`, `fixGeo`): every
    ///   object that is `isFixable` takes the lock of the object, a slider
    ///   that is shown (not `isFixable`) the lock of its place, and nothing
    ///   else changes. The step stores no document but the looks
    ///   (`UpdateStyleActionStore`), so its undo and redo set them all.
    /// - a slider (`fixObjectNumericCmd`): every slider takes the lock of
    ///   its place. On other objects `setFixed` checks `isFixable` when
    ///   locking and always allows unlocking. The step stores the document
    ///   (`storeUndoInfo`).
    /// - a check box (`fixCheckboxCmd`): see `lock_check_boxes`.
    ///
    /// The objects keep the order of the selection in each edit.
    pub(crate) fn lock(&mut self, ids: &[Id]) -> Result<(), EditError> {
        let Some((first, field)) = ids
            .first()
            .and_then(|&first| Some((first, self.lock_field(first)?)))
        else {
            return Ok(());
        };
        if field == Field::CheckboxFixed {
            return self.lock_check_boxes(ids);
        }
        let value = (self.property_value(first, field) != "true").to_string();
        let c = &self.construction;
        let (mut objects, mut tracks) = (Vec::new(), Vec::new());
        // `GeoElement.setFixed(false)` asks no `isFixable`: only its `true`
        // branch does. `fixObjectNumericCmd` calls it for every object that
        // is no number, so the row of a slider that frees also takes the
        // lock from an object that can no longer be given one (a check box
        // that was locked while hidden and is shown now). `fixGeo`, the row
        // of a text, asks `isFixable` before both and leaves such a lock.
        let unlock = value == "false";
        let mut freed = Vec::new();
        for &id in ids.iter().filter(|&&id| c.exists(id)) {
            // `isFixable`: no Boolean value with a definition, no check box
            // or slider that is shown (`Field::supports`, `offers_to`)
            let fixable = Field::Fixed.supports_with(c, self.saved_style(c.label(id)), id)
                && self.offers_to(Field::Fixed, id);
            let numeric = matches!(c.kind(id), Kind::Number | Kind::Angle);
            let slider = numeric && Field::SliderFixed.supports(c, id);
            match field {
                // `fixGeo` asks `isFixable` first, then `isGeoNumeric`
                Field::Fixed if fixable => objects.push(id),
                Field::Fixed if slider => tracks.push(id),
                Field::Fixed => {}
                // `fixObjectNumericCmd` asks `isGeoNumeric` first
                _ if slider => tracks.push(id),
                _ if !numeric && fixable => objects.push(id),
                // `setFixed(false)` of what is not `isFixable`
                _ if !numeric && unlock && self.fixed(id) => freed.push(c.label(id).to_owned()),
                _ => {}
            }
        }
        let labels =
            |ids: &[Id]| -> Vec<String> { ids.iter().map(|&id| c.label(id).to_owned()).collect() };
        let edits = [
            (labels(&objects), Field::Fixed),
            (labels(&tracks), Field::SliderFixed),
        ];
        // the looks before, for the step that stores no document
        let looks = objects
            .iter()
            .filter_map(|&id| self.moved(id, Self::look_place));
        let places = tracks
            .iter()
            .filter_map(|&id| self.moved(id, Self::slider_lock_place));
        let locks = Drag::of(looks.chain(places).collect());
        let steps = self.stored_steps();
        // both fields are one step; a refused edit leaves the other
        let result = self.run_grouped(|wb| {
            let mut edits = edits.iter().filter(|(labels, _)| !labels.is_empty());
            let result = edits
                .try_for_each(|(labels, field)| wb.edit_property(labels, *field, &value, None));
            // the properties window has no such field for these objects
            for label in &freed {
                wb.free_unfixable_object(label);
            }
            result
        });
        if field == Field::Fixed && self.stored_steps() > steps {
            self.store_drag(locks);
        }
        result
    }

    /// `GeoElement.setFixed(false)` of an object that is not `isFixable`:
    /// the lock of the object goes, the lock of its place stays as it is.
    fn free_unfixable_object(&mut self, label: &str) {
        let Some(id) = self.construction.id(label) else {
            return;
        };
        let mut style = self.construction.appearance(id).clone();
        style.fixed = Some(false);
        if style != *self.construction.appearance(id) {
            self.set_control(Property::Appearance {
                label: label.to_owned(),
                style: Box::new(style),
            });
        }
    }

    /// The row of a check box (`fixCheckboxCmd`): each check box changes by
    /// itself, also a Boolean value with a definition, which has the row
    /// too. The reference goes from the last object to the first and casts
    /// each to `GeoBoolean`; at an object of another kind the cast throws,
    /// so the objects before it stay as they are and no undo step is stored
    /// (`storeUndoInfo` is not reached). Here nothing fails: the check boxes
    /// after the last object of another kind change, in no step of their
    /// own, and the undo of the next step takes the change back too.
    fn lock_check_boxes(&mut self, ids: &[Id]) -> Result<(), EditError> {
        let c = &self.construction;
        let other = |&id: &Id| !c.exists(id) || c.kind(id) != Kind::Boolean;
        let stop = ids.iter().rposition(other);
        let boxes = &ids[stop.map_or(0, |at| at + 1)..];
        if boxes.is_empty() {
            return Ok(());
        }
        let (mut on, mut off, mut defined) = (Vec::new(), Vec::new(), Vec::new());
        for &id in boxes {
            let locked = c.checkbox_style(id).fixed;
            let label = c.label(id).to_owned();
            if !Field::CheckboxFixed.supports(c, id) {
                // the properties window has no such field for it
                defined.push((label, !locked));
            } else if locked {
                on.push(label);
            } else {
                off.push(label);
            }
        }
        let change = |wb: &mut Self| -> Result<(), EditError> {
            for (labels, value) in [(&on, "false"), (&off, "true")] {
                if !labels.is_empty() {
                    wb.edit_property(labels, Field::CheckboxFixed, value, None)?;
                }
            }
            for (label, fixed) in &defined {
                wb.lock_defined_check_box(label, *fixed);
            }
            Ok(())
        };
        match stop {
            None => self.run_grouped(change),
            Some(_) => self.without_checkpoint(|wb| wb.run_grouped(change)),
        }
    }

    /// `GeoBoolean.setCheckboxFixed` of a Boolean value with a definition.
    fn lock_defined_check_box(&mut self, label: &str, fixed: bool) {
        let Some(id) = self.construction.id(label) else {
            return;
        };
        let style = CheckboxStyle {
            fixed,
            ..self.construction.checkbox_style(id)
        };
        if style != self.construction.checkbox_style(id) {
            self.set_control(Property::CheckboxStyle {
                label: label.to_owned(),
                style,
            });
        }
    }

    fn slider_lock_place(&self, id: Id) -> Option<Place> {
        Some(Place::SliderLock(self.construction.slider_style(id).fixed))
    }

    /// Undo or redo of the lock of a slider's place among locked texts.
    fn lock_slider(&mut self, id: Id, fixed: bool) {
        let mut style = self.construction.slider_style(id).clone();
        if style.fixed != fixed {
            style.fixed = fixed;
            self.set_control(Property::SliderStyle {
                label: self.construction.label(id).to_owned(),
                style,
            });
        }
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
        drag.names = drag.moved.iter().map(|object| object.now.clone()).collect();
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
        if label.is_empty() || label.starts_with('\0') || drag.names.contains(label) {
            return;
        }
        let object = self.moved(id, read);
        if let Some(drag) = self.gesture.as_mut().and_then(|g| g.drag.as_mut()) {
            drag.names
                .extend(object.iter().map(|object| object.now.clone()));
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

    /// A dragged object itself, when others gave it its place.
    pub fn keep_dragged(&mut self, id: Id) {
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
            self.undo.discard_last();
            if let Some(redo) = self.scripting.redo.take() {
                self.undo.put_redo(redo);
            }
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
        self.notice = None;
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
            Place::SliderLock(fixed) => self.lock_slider(id, *fixed),
            Place::Text(position, offset) => self.place_text(id, *position, *offset),
            Place::Look(look) => _ = self.edit_appearance(id, |style| style.clone_from(look)),
            Place::Field(position) => self.place_field(id, *position),
            Place::CheckBox(position) => self.place_checkbox(id, *position),
            Place::Defined(_) => self.update_twice(label),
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

    pub(super) fn look_place(&self, id: Id) -> Option<Place> {
        let look = self.construction.appearance(id).clone();
        Some(Place::Look(Box::new(look)))
    }

    /// Moves a check box, also one that is locked in its place.
    pub fn place_checkbox(&mut self, id: Id, position: [i32; 2]) {
        let [x, y] = position.map(f64::from);
        let old = self.construction.checkbox_position(id);
        if old.is_none_or(|old| old == (x, y)) {
            return;
        }
        self.keep_place(id, Self::check_box_place);
        self.set_control(Property::CheckboxStyle {
            label: self.construction.label(id).to_owned(),
            style: CheckboxStyle {
                position: Some(position),
                ..self.construction.checkbox_style(id)
            },
        });
    }

    /// Moves a slider by its track, also one that is locked in its place.
    pub fn drag_track(&mut self, id: Id, (x, y): (f64, f64)) {
        let style = self.construction.slider_style(id);
        if !style.fixed {
            return self.move_slider(id, (x, y));
        }
        let position = if style.absolute {
            (x.round().max(0.0), y.round().max(0.0))
        } else {
            (x, y)
        };
        let known = self.construction.slider_interval(id).is_some();
        if known && position != self.construction.slider_position(id, style) {
            self.keep_place(id, Self::track_place);
            self.place_slider(id, Some(position));
        }
    }

    /// Moves a button or an input box.
    pub fn drag_widget(&mut self, id: Id, x: f64, y: f64, screen: bool) {
        let c = &self.construction;
        if c.kind(id) != Kind::InputBox || crate::start_point::tag(c, id).is_some() {
            return self.move_button(id, x, y, screen);
        }
        let position = [x, y].map(|side| side.round() as i32);
        if position != c.input_box_style(id).position {
            self.keep_place(id, Self::field_place);
            self.place_field(id, position);
        }
    }

    fn field_place(&self, id: Id) -> Option<Place> {
        Some(Place::Field(self.construction.input_box_style(id).position))
    }

    fn place_field(&mut self, id: Id, position: [i32; 2]) {
        self.set_control(Property::InputBoxStyle {
            label: self.construction.label(id).to_owned(),
            style: InputBoxStyle {
                position,
                ..self.construction.input_box_style(id)
            },
        });
    }

    fn set_control(&mut self, style: Property) {
        self.note_change();
        if style.apply(&mut self.construction).is_ok() {
            self.log.record_saved_property(style);
            self.version += 1;
        }
    }

    pub(super) fn check_box_place(&self, id: Id) -> Option<Place> {
        let (x, y) = self.construction.checkbox_position(id)?;
        Some(Place::CheckBox([x as i32, y as i32]))
    }
}
