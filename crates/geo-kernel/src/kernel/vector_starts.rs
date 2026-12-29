// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoVector.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java (updateCascadeLocation)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The start point that a vector was given (`<startPoint>`), for the points
//! on the vector and for what else reads where it starts.

use super::appearance::Appearance;
use super::{Construction, Def, Id, Kind, PathDef, VectorDef};

/// Where a vector starts: `Some(None)` is a start point that is undefined.
type Start = Option<Option<(f64, f64)>>;

/// How often the start points are looked at again after an update. A start
/// point can depend on a point of another vector, and by a circle on one of
/// its own.
const MAX_PASSES: usize = 64;

const TAG: &str = "startPoint";

impl Construction {
    /// The point or the expression that the vector `id` starts at, none when
    /// it was given coordinates or nothing.
    fn start_source(&self, id: Id) -> Option<&str> {
        let attr = self.placement_attributes(id, "vector", TAG);
        attr("exp").or_else(|| attr("label"))
    }

    /// The start point that the vector `id` was given, as the objects see it
    /// that read the vector. An expression is a point of its own that is
    /// computed after them (`ConsElementXMLHandler.processStartPointList`).
    pub(crate) fn given_vector_start(&self, id: Id) -> Start {
        if self.kind(id) != Kind::Vector {
            return None;
        }
        if let Some(&seen) = self.attached_starts.get(&id) {
            if self.start_source(id).is_some_and(|s| self.id(s).is_none()) {
                return seen;
            }
        }
        self.vector_anchor(id)
    }

    /// Whether the start point that a file gave `Vector(A, B)` by coordinates
    /// is gone: `AlgoVector.compute` puts a start point without a name at `A`,
    /// and it runs once the file is read.
    pub(crate) fn start_point_is_replaced(&self, id: Id) -> bool {
        matches!(self.def(id), Def::Vector(VectorDef::Between(..)))
            && !self.appearance(id).file_tags.contains_key(TAG)
            && self.start_source(id).is_none()
    }

    /// `AlgoVector.compute` for the vector `id`: the start point without a
    /// name that the undo of a drag gave it goes back to the first point.
    pub(super) fn reset_unnamed_start(&mut self, id: Id) {
        let named = |tag: &[(String, String)]| tag.iter().any(|(k, _)| k == "exp" || k == "label");
        let Some(style) = self.appearances.get_mut(&id) else {
            return;
        };
        if style.file_tags.get(TAG).is_some_and(|tag| !named(tag)) {
            style.file_tags.remove(TAG);
            self.undrawn_starts.remove(&id);
            // a replay has to give the start point before this update
            self.last_update_requires_replay = true;
        }
    }

    /// The new vector that a new definition of `id` makes has no start point
    /// but the one of its command (`Construction.copyStyleForRedefine`).
    pub(super) fn drop_start_point(&mut self, id: Id) {
        if let Some(style) = self.appearances.get_mut(&id) {
            without_start_point(style);
        }
        self.attached_starts.remove(&id);
        self.unmeasured_paths.remove(&id);
    }

    /// Notes what the look of `id` says about its start.
    pub(super) fn remember_start_point(&mut self, id: Id) {
        if self.kind(id) == Kind::Vector && self.start_source(id).is_some() {
            let seen = self.vector_anchor(id);
            self.attached_starts.insert(id, seen);
        } else {
            self.attached_starts.remove(&id);
        }
    }

    /// After an update: a free vector went with its start point, and what
    /// reads the vector follows (`GeoPoint.update`, `updateCascadeLocation`).
    /// A vector that depends on something goes along by itself, what reads it
    /// waits for its next update.
    pub(super) fn follow_start_points(&mut self) -> usize {
        if self.attached_starts.is_empty() || self.follows_starts {
            return 0;
        }
        self.follows_starts = true;
        let mut recomputed = 0;
        for _ in 0..MAX_PASSES {
            let moved: Vec<(Id, Start)> = self
                .attached_starts
                .iter()
                .filter(|&(&id, _)| self.children[id.0].iter().next().is_some())
                .map(|(&id, &seen)| (id, seen, self.vector_anchor(id)))
                .filter(|(_, seen, now)| seen != now)
                .map(|(id, _, now)| (id, now))
                .collect();
            if moved.is_empty() {
                break;
            }
            for (id, start) in moved {
                self.attached_starts.insert(id, start);
                let mut replay = self.last_update_requires_replay;
                if matches!(self.def(id), Def::Vector(VectorDef::Free { .. })) {
                    recomputed += self.propagate(id);
                } else {
                    replay = true;
                }
                self.last_update_requires_replay |= replay;
            }
        }
        self.follows_starts = false;
        recomputed
    }

    /// Whether the vector `id` got a start point that nothing shows yet
    /// ([`Self::set_vector_start`]).
    pub fn start_is_undrawn(&self, id: Id) -> bool {
        self.undrawn_starts.contains(&id)
    }

    pub fn path_is_unmeasured(&self, path: Id) -> bool {
        self.unmeasured_paths.contains(&path)
    }

    /// Gives the vector `id` the start point of `style`, which has the rest
    /// of its look, and updates nothing that reads the vector
    /// (`GeoVector.setStartPoint`); [`Self::update_vector_readers`] does.
    /// Unless it is `drawn`, the vector itself is also drawn and hit from the
    /// origin as before, until it is updated or the whole view is
    /// ([`Self::draw_vector_starts`]).
    pub fn set_vector_start(
        &mut self,
        id: Id,
        style: Appearance,
        drawn: bool,
    ) -> Result<(), String> {
        self.set_appearance_inner(id, style, false)?;
        if !drawn {
            self.undrawn_starts.insert(id);
        }
        if self.points_on(id).next().is_some() {
            self.unmeasured_paths.insert(id);
        }
        Ok(())
    }

    /// Computes what reads the vector `id` after [`Self::set_vector_start`]
    /// (`GeoVector.updateCascade`).
    pub fn update_vector_readers(&mut self, id: Id) {
        self.propagate(id);
    }

    /// The points that lie on `path`.
    pub fn points_on(&self, path: Id) -> impl Iterator<Item = Id> + '_ {
        self.direct_dependents(path).filter(move |&id| {
            matches!(self.def(id), Def::Path(
                PathDef::On { path: on } | PathDef::OnParam { path: on, .. }
            ) if on == path)
        })
    }

    /// Where every move of the point `id` puts it while the vector it lies on
    /// has a start point newer than the point: at that start. `GeoVector
    /// .setStartPoint` makes a path of length 0 (`initPathSegment`), which
    /// only the next update of a point on the vector measures
    /// (`pathChanged`).
    pub fn unmeasured_path(&self, id: Id) -> Option<(f64, f64)> {
        let Def::Path(PathDef::On { path }) = self.def(id) else {
            return None;
        };
        self.unmeasured_paths
            .contains(&path)
            .then(|| self.vector_anchor(path).flatten())
            .flatten()
    }

    /// The points that [`Self::unmeasured_path`] tells of.
    pub fn points_left_behind(&self) -> impl Iterator<Item = Id> + '_ {
        let paths = self.unmeasured_paths.iter();
        paths
            .flat_map(|&path| self.points_on(path))
            .filter(|&id| self.unmeasured_path(id).is_some())
    }

    /// The points on free vectors that start at a point of the construction
    /// or at an expression, with their places on the vector as if it started
    /// at the origin: where they go when that start point is deleted
    /// (`LocateableList.doRemove`).
    pub fn points_from_attached_starts(&self) -> impl Iterator<Item = (Id, Id, (f64, f64))> + '_ {
        self.attached_starts
            .iter()
            .flat_map(move |(&vector, seen)| {
                let start = seen.flatten();
                let start = start
                    .filter(|_| matches!(self.def(vector), Def::Vector(VectorDef::Free { .. })));
                self.points_on(vector).filter_map(move |id| {
                    let ((sx, sy), super::Value::Point { x, y }) = (start?, self.value(id)) else {
                        return None;
                    };
                    matches!(self.def(id), Def::Path(PathDef::On { .. })).then_some((
                        vector,
                        id,
                        (x - sx, y - sy),
                    ))
                })
            })
    }

    /// The view draws every object again (`EuclidianView.updateAllDrawables`).
    /// Returns whether a vector moved in the drawing.
    pub fn draw_vector_starts(&mut self) -> bool {
        !std::mem::take(&mut self.undrawn_starts).is_empty()
    }
}

/// Whether the look of an object has a start point.
pub fn has_start_point(style: &Appearance) -> bool {
    match style.file_tags.get(TAG) {
        Some(tag) => !tag.is_empty(),
        None => {
            let saved = style.saved_tags.as_ref();
            saved.is_some_and(|saved| saved.tags.iter().any(|tag| tag.name == TAG))
        }
    }
}

/// Takes the start point away from the look of a vector.
pub fn without_start_point(style: &mut Appearance) {
    let saved = style.saved_tags.as_ref();
    if saved.is_some_and(|saved| saved.tags.iter().any(|tag| tag.name == TAG)) {
        style.file_tags.insert(TAG.to_owned(), Vec::new());
    } else {
        style.file_tags.remove(TAG);
    }
}
