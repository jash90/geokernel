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
use geo_kernel::algo::stroke::{fits_saved_limit, saved_coords, saved_definition, StrokeData};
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
    /// A vector: its look, with the start point it was given.
    Vector(Box<super::vector_drag::Look>),
    /// An object whose definition holds no place, with its line.
    Defined(Option<String>),
    /// A stroke that the pen drew or went on with, with its look; `None` is
    /// no stroke.
    Stroke(Option<Box<Stroke>>),
    /// The lines of a stroke that the eraser met.
    Lines(StrokeData),
    /// A copy of a stroke that the eraser met.
    Copied,
}

/// The lines of a stroke, its look and the views it is in.
type Stroke = (StrokeData, Appearance, DrawingStyle, u8);

pub(super) type Reading = fn(&Workbench, Id) -> Option<Place>;

/// The thickness of the lines of the pen (`EuclidianConstants
/// .DEFAULT_PEN_SIZE`).
pub const PEN_SIZE: i32 = 6;

/// What a drag of the eraser takes, from the first object it meets until the
/// button goes up (`ModeDeleteLocus.penDeleteMode` and `objDeleteMode`, which
/// `mousePressed` clears).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RubMode {
    /// It met a pen stroke first: other objects stay.
    Strokes,
    /// It met another object first: strokes and other objects go.
    Objects,
}

/// What the square of the eraser left of a pen stroke
/// (`GeoLocusStroke.deletePart`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rubbed {
    /// The stroke is as it was.
    Nothing,
    /// The stroke lost what was under the square and is still an object.
    Part,
    /// Nothing visible is left: the stroke is to be deleted.
    All,
}

/// Whether two strokes have the same points. The breaks between the lines
/// are points that equal nothing, so `==` would call every stroke changed.
fn same_points(a: &StrokeData, b: &StrokeData) -> bool {
    Arc::ptr_eq(&a.points, &b.points) && a.defined == b.defined
        || a.has_lines_of(b, |x, y| x.to_bits() == y.to_bits())
}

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
    /// While the drag goes on, this marks a drag of the eraser.
    whole: bool,
    /// What a drag of the eraser takes, once it met something.
    mode: Option<RubMode>,
    /// A drag of the eraser deleted an object, so its step keeps the document
    /// (`DeletionExecutor.hasDeletedElements`).
    deleted: bool,
}

impl Drag {
    fn of(moved: Vec<Moved>) -> Self {
        Drag {
            held: None,
            moved,
            names: BTreeSet::new(),
            whole: false,
            mode: None,
            deleted: false,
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

    /// The drag of the eraser in progress.
    fn rub(&mut self) -> Option<&mut Drag> {
        let drag = self.gesture.as_mut().and_then(|g| g.drag.as_mut());
        drag.filter(|drag| drag.whole)
    }

    /// What the drag of the eraser in progress takes; `None` before it met
    /// anything, and when no such drag is open.
    pub fn rub_mode(&self) -> Option<RubMode> {
        let drag = self.gesture.as_ref().and_then(|g| g.drag.as_ref());
        drag.filter(|drag| drag.whole).and_then(|drag| drag.mode)
    }

    /// Keeps what the drag of the eraser in progress takes until it ends.
    pub fn set_rub_mode(&mut self, mode: RubMode) {
        if let Some(drag) = self.rub() {
            drag.mode = Some(mode);
        }
    }

    /// The eraser deleted an object: the step of its drag holds the document.
    /// What a script deletes is no part of the drag.
    pub(super) fn rubbed_out(&mut self) {
        if self.in_script_group {
            return;
        }
        if let Some(drag) = self.rub() {
            drag.deleted = true;
        }
    }

    /// Keeps the stroke `id`, which the square of the eraser hit, for the
    /// step of the drag of the eraser in progress, and makes that drag a
    /// step. Nothing of the document changes.
    fn keep_hit_stroke(&mut self, id: Id) {
        if self.rub().is_none() {
            return;
        }
        let label = self.construction.label(id).to_owned();
        self.keep_place(id, Self::rubbed_place);
        // an unlabelled stroke and one that a script rubs are in no step
        if self.rub().is_some_and(|drag| drag.names.contains(&label)) {
            self.note_change();
        }
    }

    /// Makes `lines` the lines of the pen stroke `id`, also in the journal,
    /// and keeps its name, its look and its views.
    pub(super) fn put_stroke(&mut self, id: Id, lines: StrokeData) -> bool {
        let label = self.construction.label(id).to_owned();
        let line = format!("{label} = {}", saved_definition(&lines));
        // as a deletion does: the line takes the place of the old one in the
        // journal as the document is now
        let mut journal = self.copy(&self.log);
        journal.record_random_values(&self.construction);
        let Some(next) = journal.repositioned([(label, line)].into()) else {
            return false;
        };
        self.log = next;
        self.construction.set_pen_stroke(id, lines);
        self.version += 1;
        true
    }

    /// Leaves `left` of the stroke `id`, which the eraser cut, and keeps it as
    /// it was for the step of the drag.
    fn cut_stroke(&mut self, id: Id, left: StrokeData) -> bool {
        self.finish_style_edits();
        self.keep_place(id, Self::rubbed_place);
        self.note_change();
        let cut = if matches!(self.construction.def(id), Def::PenStroke) {
            self.put_stroke(id, left)
        } else {
            // The copy of a stroke in another view: only its points change,
            // and its command makes it whole again.
            let cut = self.construction.cut_stroke_copy(id, left);
            self.version += u64::from(cut);
            cut
        };
        // the redo has the lines of now, also when a script deletes the
        // stroke before the button goes up
        let label = self.construction.label(id).to_owned();
        let now = self.rubbed_place(id);
        let moved = self.rub().map(|drag| &mut drag.moved);
        if let Some((object, now)) = moved
            .and_then(|moved| moved.iter_mut().find(|object| object.now == label))
            .zip(now)
        {
            object.to = now;
        }
        cut
    }

    /// Nothing visible is left of the stroke `id`: whether it stays without
    /// points, because it is a fixed cell or a fixed cell reads it
    /// (`GeoElement.removeOrSetUndefinedIfHasFixedDescendent`).
    fn empty_stroke(&mut self, id: Id) -> bool {
        let fixed = self.protected(id);
        if !fixed && !self.holds_fixed_cell(id) {
            return false;
        }
        let label = self.construction.label(id).to_owned();
        self.cut_stroke(id, StrokeData::default());
        self.rubbed_out();
        if let Some(id) = self.construction.id(&label).filter(|_| !fixed) {
            // `setUndefined` and `updateRepaint`
            self.fire_stroke_hit(id);
        }
        true
    }

    /// Takes from the pen stroke `id`, which the square of the eraser hit,
    /// what the square covers: `rect` is its left, its bottom, its width and
    /// its height in the coordinates of the drawing, as `ModeDeleteLocus
    /// .deletePartOfPenStroke` hands it to `GeoLocusStroke.deletePart`. The
    /// points that stay are the frozen ones, and the name, the look and the
    /// views of the stroke stay. `Rubbed::All` changes nothing here: the
    /// caller deletes the stroke, as the reference's drag does after it went
    /// over its hits. A stroke that a fixed cell keeps from that loses its
    /// points here. Each hit runs the update scripts of the stroke and of
    /// what reads it.
    ///
    /// Inside a drag of the eraser the stroke is kept as it was for the undo
    /// of the drag, once for all moves (`UpdateActionStore.addIfNotPresent`).
    /// The drawn width counts for the hit, so the square may hold none of the
    /// points. The stroke stays as it is then, and the drag is a step all the
    /// same (`ModeDeleteLocus.storeUndoAfterDrag`). A square that is none and
    /// a rest too long to be saved change nothing and make no step.
    pub fn rub_stroke(&mut self, id: Id, rect: [f64; 4]) -> Rubbed {
        if id.index() >= self.construction.len() {
            return Rubbed::Nothing;
        }
        let Some(stroke) = self.construction.stroke(id).filter(|s| s.defined) else {
            return Rubbed::Nothing;
        };
        let left = match stroke.erase_rect(rect) {
            Ok(left) => left.filter(|left| left.defined && left.defined_points().next().is_some()),
            // a square that is no square, or a rest that is too long to be
            // kept: the stroke stays whole rather than being lost
            Err(_) => return Rubbed::Nothing,
        };
        let Some(left) = left else {
            let label = self.construction.label(id).to_owned();
            self.fire_stroke_hit(id);
            // the script may have deleted it
            return match self.construction.id(&label) {
                Some(id) if self.empty_stroke(id) => Rubbed::Part,
                _ => Rubbed::All,
            };
        };
        // A rest that a file could not hold is never written to the journal.
        let unchanged = same_points(stroke, &left);
        if !fits_saved_limit(&left) {
            return Rubbed::Nothing;
        }
        if unchanged {
            self.keep_hit_stroke(id);
        } else if !self.cut_stroke(id, left) {
            return Rubbed::Nothing;
        }
        self.fire_stroke_hit(id);
        if unchanged {
            Rubbed::Nothing
        } else {
            Rubbed::Part
        }
    }

    /// The last step drew the new object `id` with the pen: it has the look
    /// of the pen, whatever the default lines look like (`EuclidianPen
    /// .updateMode`, `addPointsToPolyLine`), and the step holds the stroke
    /// alone (`finishStrokePart`).
    pub fn store_new_stroke(&mut self, id: Id) {
        const COLOR: [u8; 3] = [28, 28, 31];
        const TOOLTIP_OFF: i32 = 2;
        let label = self.construction.label(id).to_owned();
        let drawing = Property::DrawingStyle {
            label: label.clone(),
            style: DrawingStyle {
                line_thickness: PEN_SIZE,
                color: Some(COLOR),
                ..self.construction.drawing_style(id)
            },
        };
        let look = Property::Appearance {
            label,
            style: Box::new(Appearance {
                line_opacity: Some(255),
                line_type: Some(0),
                tooltip: Some(TOOLTIP_OFF),
                ..self.construction.appearance(id).clone()
            }),
        };
        for property in [drawing, look] {
            if property.apply(&mut self.construction).is_ok() {
                self.log.record_saved_property(property);
            }
        }
        self.version += 1;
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

    /// Remembers from where `change` takes `ids`, after what it moves itself:
    /// undo and redo set the places in this order.
    pub(super) fn keep_places_last<T>(
        &mut self,
        ids: &[Id],
        read: Reading,
        change: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let kept = |w: &Self| {
            let drag = w.gesture.as_ref().and_then(|g| g.drag.as_ref());
            drag.map_or(0, |drag| drag.moved.len())
        };
        let first = kept(self);
        for &id in ids {
            self.keep_place(id, read);
        }
        let added = kept(self) - first;
        let out = change(self);
        if let Some(drag) = self.gesture.as_mut().and_then(|g| g.drag.as_mut()) {
            if let Some(moved) = drag.moved.get_mut(first..).filter(|m| m.len() > added) {
                moved.rotate_left(added);
            }
        }
        out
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
        if let Some(mut drag) = drag.filter(|drag| !drag.moved.is_empty()) {
            // An eraser that only took parts of strokes stores the strokes
            // alone, before and after, as the pen stores a stroke: the
            // reference keeps the document only when the drag deleted an
            // object (`ModeDeleteLocus.storeUndoAfterDrag`:
            // `setStitching(hasDeletedElements())`, and
            // `DefaultDeletionExecutor.storeUndoAction` stores nothing
            // without a deletion).
            drag.whole &= drag.deleted;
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
        match place {
            Place::Stroke(stroke) => return self.set_stroke(label, stroke.as_deref()),
            Place::Lines(lines) => return self.set_lines(label, lines),
            _ => {}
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
            Place::Vector(look) => self.place_vector(id, look),
            Place::Defined(_) => self.update_twice(label),
            // a fixed cell takes no new definition
            Place::Copied if self.protected(id) => {}
            Place::Copied => {
                if self.construction.update_stroke_copy(id) {
                    self.version += 1;
                }
                // The command gives the definition that is there, so it is
                // only updated (`Construction.replace`): it is computed, which
                // has a cascade of its own, told, and has another cascade.
                let labels = [label.to_owned()];
                self.fire_update_labels(&labels);
                self.run_root_update(label);
                self.fire_update_labels(&labels);
            }
            Place::Stroke(_) | Place::Lines(_) => {}
        }
    }

    /// The step of the pen holds the XML of the stroke (`EuclidianPen
    /// .finishStrokePart`), with its look.
    fn set_stroke(&mut self, label: &str, stroke: Option<&Stroke>) {
        let Some((lines, look, drawing, views)) = stroke else {
            if let Some(id) = self.construction.id(label) {
                self.delete(id);
            }
            return;
        };
        let read = lines.read_again();
        let lines = read.as_ref().unwrap_or(lines);
        match self.construction.id(label) {
            Some(id) => _ = self.put_stroke(id, lines.clone()),
            None => self.draw_again(label, lines),
        }
        let Some(id) = self.construction.id(label) else {
            return;
        };
        // a new object has the default look and is in the active view
        let _ = self.edit_appearance(id, |style| style.clone_from(look));
        let _ = self.edit_drawing(id, |style| *style = *drawing);
        self.fresh_in_first_view.remove(label);
        self.log.views.set(label, *views);
        // The reader updates the stroke (`setBezierCoords`), and then the
        // construction. A new stroke has no script.
        self.run_loaded_updates(id);
        self.fire_update_labels(&[label.to_owned()]);
    }

    /// Types the stroke `label`, which is gone, as a new object.
    fn draw_again(&mut self, label: &str, lines: &StrokeData) {
        let line = format!("{label} = {}", saved_definition(lines));
        let _ = self.run_lines(&[line]);
    }

    /// The step of the eraser holds the command of the stroke
    /// (`UndoItem.getDefinition`: `stroke1:PenStrokeBezier[...]`). It gives a
    /// stroke that is there its lines, and one that is not is a new object.
    /// The command has the lines as a file has them. When these are the lines
    /// of the stroke, `Construction.replace` keeps its exact points and only
    /// updates it. A fixed cell takes no new definition.
    fn set_lines(&mut self, label: &str, lines: &StrokeData) {
        let read = lines.read_again();
        let lines = read.as_ref().unwrap_or(lines);
        let Some(id) = self.construction.id(label) else {
            self.draw_again(label, lines);
            return;
        };
        if self.protected(id) {
            return;
        }
        let there = self.construction.stroke(id).is_some_and(|now| {
            now.defined == lines.defined && saved_coords(now) == saved_coords(lines)
        });
        if there {
            self.run_root_update(label);
        } else {
            self.put_stroke(id, lines.clone());
        }
        self.fire_update_labels(&[label.to_owned()]);
    }

    /// The strokes of a document that the reference reads from its XML again:
    /// at the undo or redo of a step that holds the document, and at a new
    /// definition of an object that others read (`Construction
    /// .buildConstruction`). No file has the cut of a copy.
    pub(super) fn read_strokes_again(&mut self) {
        let ids: Vec<Id> = self.construction.ids().collect();
        self.read_strokes(&ids);
        let cut: Vec<Id> = self.construction.cut_stroke_copies().collect();
        for copy in cut {
            self.construction.update_stroke_copy(copy);
            self.version += 1;
        }
    }

    /// Reads the strokes among `ids` from their XML, which has five digits of
    /// every number and a break behind every line (`GeoLocusStroke
    /// .appendBezierCoords`, `setBezierCoords`).
    pub(super) fn read_strokes(&mut self, ids: &[Id]) {
        let c = &self.construction;
        let mut read = Vec::new();
        let mut lines = std::collections::BTreeMap::new();
        for &id in ids {
            // the line of a pinned stroke has the points of its source
            let source = c
                .attached_stroke_source(id)
                .filter(|&source| c.label(source).starts_with('\0'))
                .unwrap_or(id);
            let label = c.label(id);
            if label.starts_with('\0') || c.def(source) != Def::PenStroke {
                continue;
            }
            let Some(stroke) = c.stroke(source).and_then(StrokeData::read_again) else {
                continue;
            };
            let line = self
                .log
                .head_of(label)
                .zip(self.log.rhs_of(label))
                .and_then(|(head, rhs)| {
                    geo_kernel::script::with_stroke(&format!("{head} {rhs}"), &stroke)
                });
            if let Some(line) = line {
                lines.insert(label.to_owned(), line);
                read.push((source, stroke));
            }
        }
        if read.is_empty() {
            return;
        }
        if let Some(log) = self.log.repositioned(lines) {
            self.log = log;
            for (id, stroke) in read {
                self.construction.set_pen_stroke(id, stroke);
            }
            self.version += 1;
        }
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
            _ => return self.definition_place(id),
        })
    }

    fn definition_place(&self, id: Id) -> Option<Place> {
        if self.construction.kind(id) == Kind::Vector {
            return self.vector_place(id);
        }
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

    /// What the step of the eraser keeps of a stroke.
    pub(super) fn rubbed_place(&self, id: Id) -> Option<Place> {
        let c = &self.construction;
        let lines = c.stroke(id)?;
        Some(if matches!(c.def(id), Def::PenStroke) {
            Place::Lines(lines.clone())
        } else {
            Place::Copied
        })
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
