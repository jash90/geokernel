// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
// source/shared/common/src/main/java/org/geogebra/common/euclidian/UndoItem.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! The drag of a free vector with the Move tool, by itself or by its start
//! point.

use super::drag::Place;
use super::{Construction, Def, Id, Kind, Log, Setting, Value, Workbench};
use crate::interact::{self, Drag, Hold};
use geo_kernel::algo::vector::VectorDef;
use geo_kernel::kernel::appearance::Appearance;
use geo_kernel::kernel::DrawingStyle;
use geo_kernel::script::saved::Property;

/// The look of a vector as a step of its drag holds it.
#[derive(Clone, Debug)]
pub(super) struct Look {
    /// The start point it was given, as the tag of a saved file.
    start: Option<Vec<(String, String)>>,
    style: Appearance,
    drawing: DrawingStyle,
    views: u8,
    hidden: bool,
    condition: Option<String>,
}

/// What a new start point of a vector updates at once.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// Not even the drawing (`GeoVector.setStartPoint`).
    Nowhere,
    /// The drawing (`GgbAPI.evalXML`).
    Drawn,
    /// The drawing and what reads the vector (`updateCascade`).
    Everywhere,
}

impl Workbench {
    /// A press of the Move tool on the vector `id` at `press` (world, captured
    /// to the grid): what a drag from it holds, when the vector is free. The
    /// press alone gives a vector that it takes by the start, and that has no
    /// start point, one at `(x, x)`, with `x` the abscissa of the press for
    /// both coordinates (`handleMovedElementFree`: `sP.setCoords(xRW, xRW,
    /// 1.0)`). That is in no step, does not ask for saving, and nothing shows
    /// it yet.
    pub fn press_vector(&mut self, id: Id, press: (f64, f64)) -> Option<Drag> {
        let c = &self.construction;
        if !interact::free_vector(c, id) {
            return None;
        }
        let drag = Drag::begin(c, id, press)?;
        if drag.hold() == Hold::VectorStart && c.vector_anchor(id).is_none() {
            self.begin_drag(None);
            self.give_start(id, start_tag(press.0, press.0), Shown::Nowhere);
            self.end_gesture_without_step();
        }
        Some(drag)
    }

    /// The view of the drawing changed and draws all objects again.
    pub fn draw_vector_starts(&mut self) {
        self.version += u64::from(self.construction.draw_vector_starts());
    }

    /// A move of a drag that holds the free vector `id` by itself: its head
    /// goes to `(x, y)` (`moveVector`).
    pub fn drag_vector(&mut self, id: Id, x: f64, y: f64) -> bool {
        if !interact::free_vector(&self.construction, id) {
            return false;
        }
        match interact::vector_start(&self.construction, id) {
            None => self.drag_point(id, x, y),
            Some(Some((sx, sy))) => self.drag_point(id, x - sx, y - sy),
            // no coordinates from a start point that is nowhere
            Some(None) => self.lose_vector(id),
        }
    }

    /// The coordinates of the vector `id` are no numbers any more.
    fn lose_vector(&mut self, id: Id) -> bool {
        self.keep_place(id, Self::vector_place);
        if !self.construction.value(id).is_defined() {
            self.update_unchanged(id);
            return false;
        }
        let label = self.construction.label(id).to_owned();
        let lost = self.save_property(Property::UndefinedValue { label });
        self.trace_updates(&[id]);
        self.fire_update(&[id]);
        lost.is_ok()
    }

    /// A move of a drag that holds the free vector `id` by its start point,
    /// which goes to `(x, y)`; the coordinates stay (`moveVectorStartPoint`).
    pub fn drag_vector_start(&mut self, id: Id, x: f64, y: f64) {
        let c = &self.construction;
        if !interact::free_vector(c, id) || !(x.is_finite() && y.is_finite()) {
            return;
        }
        self.keep_place(id, Self::vector_place);
        self.give_start(id, start_tag(x, y), Shown::Everywhere);
        self.trace_updates(&[id]);
        self.trace_moved = Some(self.construction.label(id).to_owned());
        self.update_unchanged(id);
    }

    /// A move of a drag that holds a vector which depends on `point` by that
    /// point. One without a name, as in `Vector((4, 0))`, is in no step of
    /// its own: the look of the vector is (`UndoItem`).
    pub fn drag_vector_point(&mut self, id: Id, point: Id, x: f64, y: f64) {
        if self.construction.label(point).starts_with('\0') {
            self.keep_place(id, Self::vector_place);
        }
        self.drag_point(point, x, y);
    }

    /// A move of a drag that takes the free points or vectors `points` along,
    /// of which the held or selected objects `ids` are made. The step holds
    /// the points that have names and then the objects
    /// (`UpdateActionStore.storeItems`): a vector made of points without
    /// names, as `Vector((0, 0), (4, 0))`, by the look it had before the drag.
    pub fn drag_by_points(&mut self, ids: &[Id], points: &[Id], by: (f64, f64)) -> bool {
        let unnamed = |id: &Id| {
            let c = &self.construction;
            c.exists(*id)
                && c.kind(*id) == Kind::Vector
                && interact::free_input_points(c, *id)
                    .iter()
                    .any(|&point| c.label(point).starts_with('\0'))
        };
        let vectors: Vec<Id> = ids.iter().copied().filter(unnamed).collect();
        self.keep_places_last(&vectors, Self::vector_place, |w| w.translate(points, by))
    }

    /// The step of a drag holds a vector by its look, which has the start
    /// point and not the coordinates (`UndoItem`: `getStyleXML` of a
    /// `Locateable`).
    pub(super) fn vector_place(&self, id: Id) -> Option<Place> {
        let c = &self.construction;
        let style = c.appearance(id);
        // `AlgoVector` gives the vector a copy of a first point without a name
        let start = match c.def(id) {
            Def::Vector(VectorDef::Between(a, _))
                if c.label(a).starts_with('\0') && c.vector_anchor(id).is_none() =>
            {
                c.point(a).map(|(x, y)| start_tag(x, y))
            }
            _ => given_tag(style),
        };
        let label = c.label(id);
        Some(Place::Vector(Box::new(Look {
            start,
            style: style.clone(),
            drawing: c.drawing_style(id),
            views: self.log.views.get(label),
            hidden: self.log.hidden.contains(label),
            condition: self.log.condition_source(label).map(str::to_owned),
        })))
    }

    /// Undo and redo of a drag give the vector the look it had then
    /// (`GgbAPI.evalXML`). A look without a start point takes none away. No
    /// update script runs, and what reads the vector stays as it is.
    pub(super) fn place_vector(&mut self, id: Id, look: &Look) {
        let now = self.construction.appearance(id);
        let mut style = look.style.clone();
        style.start_point_revision = now.start_point_revision;
        match now.file_tags.get("startPoint") {
            Some(tag) => _ = style.file_tags.insert("startPoint".to_owned(), tag.clone()),
            None => _ = style.file_tags.remove("startPoint"),
        }
        let _ = self.edit_appearance(id, |now| *now = style);
        let _ = self.edit_drawing(id, |now| *now = look.drawing);
        let label = self.construction.label(id).to_owned();
        if self.log.views.get(&label) != look.views {
            self.note_change();
            self.log.views.set(&label, look.views);
            self.version += 1;
        }
        self.set_shown(id, !look.hidden);
        let condition = look.condition.as_deref().unwrap_or_default();
        if self.log.condition_source(&label).unwrap_or_default() != condition {
            self.note_change();
            let c = &mut self.construction;
            let before = c.len();
            let _ = self.log.edit_condition(c, &label, condition);
            self.settle_output_labels();
            if self.construction.len() != before {
                self.objects_changed();
            }
            self.version += 1;
        }
        if let Some(start) = &look.start {
            self.give_start(id, start.clone(), Shown::Drawn);
        }
    }

    fn give_start(&mut self, id: Id, tag: Vec<(String, String)>, shown: Shown) {
        let c = &self.construction;
        let mut style = c.appearance(id).clone();
        // as an edit of the start point in the properties window
        if c.has_path_placement(id) {
            let revision = style.start_point_revision.unwrap_or_default();
            style.start_point_revision = Some(revision.wrapping_add(1));
        }
        // The start point that an undo reads is a new one, also at the same
        // place, but for a point of the construction. The points on the
        // vector are behind it until the next update.
        let named = tag
            .iter()
            .any(|(key, value)| key == "exp" && c.id(value).is_some());
        if named && given_tag(&style).as_ref() == Some(&tag) {
            return;
        }
        let read = shown == Shown::Drawn && !named && c.points_on(id).next().is_some();
        style.file_tags.insert("startPoint".to_owned(), tag);
        // The drawing, or a point on the vector, can still be behind the
        // start point it has.
        let behind = c.start_is_undrawn(id) || c.path_is_unmeasured(id);
        if style == *c.appearance(id) && !behind && !read {
            return;
        }
        self.note_change();
        let c = &mut self.construction;
        let given = c.set_vector_start(id, style.clone(), shown != Shown::Nowhere);
        debug_assert!(given.is_ok(), "a start point changes no colour channel");
        self.log.record_saved_property(Property::Appearance {
            label: self.construction.label(id).to_owned(),
            style: Box::new(style),
        });
        if shown == Shown::Everywhere {
            self.construction.update_vector_readers(id);
        }
        self.version += 1;
    }

    /// The deletion of its start point leaves a free vector without one, and
    /// the points on it go along (`LocateableList.doRemove`). `c` is the
    /// construction without the deleted objects, `log` its journal.
    pub(super) fn detach_vector_starts(&self, c: &mut Construction, log: &mut Log) {
        let old = &self.construction;
        for (vector, point, (x, y)) in old.points_from_attached_starts() {
            let same = |id: Id| c.id(old.label(id));
            let (Some(vector), Some(id)) = (same(vector), same(point)) else {
                continue;
            };
            if c.vector_anchor(vector).is_none() && c.move_point(id, x, y).is_ok() {
                log.record_update(c, old.label(point), Setting::Point(x, y));
            }
        }
    }

    /// A document is read again with the points where they were
    /// (`<coords>`), also those that a new start point of their vector left
    /// behind: `log`, a copy of the journal, gets their coordinates. The
    /// journal itself does not, because the next update of the vector takes
    /// the points along by their parameters.
    pub(super) fn record_points_left_behind(&self, log: &mut Log) {
        let c = &self.construction;
        for id in c.points_left_behind() {
            if let Value::Point { x, y } = c.value(id) {
                log.record_update(c, c.label(id), Setting::Point(x, y));
            }
        }
    }
}

/// The start point that a vector of this look was given, as the tag of a
/// saved file.
fn given_tag(style: &Appearance) -> Option<Vec<(String, String)>> {
    let saved = || {
        let tags = style.saved_tags.as_ref()?;
        let tag = tags.tags.iter().rev().find(|t| t.name == "startPoint")?;
        let attributes = tag.attributes.iter().cloned();
        Some(attributes.map(|[key, value]| (key, value)).collect())
    };
    let edited = style.file_tags.get("startPoint").cloned();
    edited.or_else(saved).filter(|tag| !tag.is_empty())
}

/// `(x, y)` as the start point of a saved file (`appendStartPointXML`).
fn start_tag(x: f64, y: f64) -> Vec<(String, String)> {
    crate::widget::anchor_attributes(false, (x, y))
}
