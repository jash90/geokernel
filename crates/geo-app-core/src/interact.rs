// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoElement.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Dragging logic with no UI types: view transform, what can move, drag.
//!
//! Screen coordinates are in pixels with the origin at the top-left corner of
//! the drawing area and the y axis pointing down. World coordinates have the
//! y axis pointing up.

use crate::snap::{check_decimal_fraction, Snap};
use crate::tools::Tool;
use geo_kernel::algo::path::PathDef;
use geo_kernel::algo::vector::VectorDef;
use geo_kernel::kernel::text::TextPosition;
use geo_kernel::kernel::{Construction, Def, Id, Kind, Value};
use geo_kernel::svg::View;

/// Maps between world and screen coordinates, with one scale per axis
/// (`EuclidianView.xscale` / `.yscale`, spec D1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewTransform {
    view: View,
    xscale: f64,
    yscale: f64,
    origin: (f64, f64),
    height: f64,
}

impl ViewTransform {
    /// The transform of a `view` in a `width` x `height` area: each axis
    /// fills the area on its own, so the scales come apart when the view
    /// is not as wide as it is high.
    #[inline]
    pub fn new(view: View, width: f64, height: f64) -> Self {
        let vw = (view.xmax - view.xmin).max(f64::MIN_POSITIVE);
        let vh = (view.ymax - view.ymin).max(f64::MIN_POSITIVE);
        let (sx, sy) = (width / vw, height / vh);
        Self::with_scales(
            view,
            sx,
            sy,
            height,
            (-view.xmin * sx, height + view.ymin * sy),
        )
    }

    pub(crate) fn with_scales(
        view: View,
        xscale: f64,
        yscale: f64,
        height: f64,
        origin: (f64, f64),
    ) -> Self {
        ViewTransform {
            view,
            xscale,
            yscale,
            origin,
            height,
        }
    }

    /// A transform fitted to the whole construction, with a margin.
    #[cfg(test)]
    pub fn fit(c: &Construction, width: f64, height: f64) -> Self {
        Self::new(View::fit(c), width, height)
    }

    /// The visible rectangle of the plane this transform was built from.
    #[inline]
    pub fn view(&self) -> View {
        self.view
    }

    /// Pixels per world unit on the x axis.
    #[inline]
    pub fn xscale(&self) -> f64 {
        self.xscale
    }

    /// Pixels per world unit on the y axis.
    #[inline]
    pub fn yscale(&self) -> f64 {
        self.yscale
    }

    /// The screen position of the world origin (EuclidianView.xZero
    /// and yZero). Keep the position supplied by the camera: rebuilding
    /// it from a rounded world extent can leave gaps between adjacent
    /// eraser squares that share an exact pixel edge.
    pub fn origin(&self) -> (f64, f64) {
        self.origin
    }

    pub(crate) fn height(&self) -> f64 {
        self.height
    }

    #[inline]
    pub fn world_to_screen(&self, x: f64, y: f64) -> (f64, f64) {
        (
            (x - self.view.xmin) * self.xscale,
            self.height - (y - self.view.ymin) * self.yscale,
        )
    }

    #[inline]
    pub fn screen_to_world(&self, sx: f64, sy: f64) -> (f64, f64) {
        (
            self.view.xmin + sx / self.xscale,
            self.view.ymin + (self.height - sy) / self.yscale,
        )
    }
}

/// Whether `id` is a free point (`GeoElement.isFreeInputPoint`; the kernel
/// has no points on paths, which the reference app also counts).
fn free_point(c: &Construction, id: Id) -> bool {
    matches!(c.def(id), Def::FreePoint { .. }) && !c.appearance(id).fixed.unwrap_or(false)
}

/// Whether the move tool can move the dependent object `id` by its free
/// input points (`GeoElement.hasMoveableInputPoints`, with
/// `EuclidianController.isElementAllowedToMove`):
///
/// - lines, segments, rays, circles and conics through points: every input
///   is a free point (`hasOnlyFreeInputPoints`);
/// - a circle with a centre and a radius (`AlgoCirclePointRadiusInterface`),
///   polygons and polylines: at least one input is a free point, and only
///   those move;
/// - a vector from point to point (`Vector(A, B)`): both are free points.
///
/// An expression has no inputs (`DependentAlgo` gives no free input
/// points), so it does not move this way. The reference app's other
/// branches of `handleMovedElementDependent` (a translated image moved by
/// its vector, `Vector(A, B)` with a dependent end moved by its start) are
/// not followed: those objects are refused.
fn moves_by_input_points(c: &Construction, id: Id) -> bool {
    let def = c.def(id);
    if def.is_free() {
        return false;
    }
    let all_free = || c.inputs(id).next().is_some() && c.inputs(id).all(|p| free_point(c, p));
    let any_free = || c.inputs(id).any(|p| free_point(c, p));
    match c.kind(id) {
        Kind::Line | Kind::Segment | Kind::Ray => all_free(),
        Kind::Circle | Kind::Conic => match def {
            Def::CircleRadius { .. } => any_free(),
            _ => all_free(),
        },
        Kind::Polygon | Kind::PolyLine => any_free(),
        Kind::Vector => matches!(def, Def::Vector(VectorDef::Between(..))) && all_free(),
        _ => false,
    }
}

/// The free input points of `id`, each once, in the order of its inputs
/// (`AlgoElement.getFreeInputPoints`): what a drag of the dependent object
/// translates. The first one is captured to the grid.
pub fn free_input_points(c: &Construction, id: Id) -> Vec<Id> {
    let mut points: Vec<Id> = Vec::new();
    for p in c.inputs(id) {
        if free_point(c, p) && !points.contains(&p) {
            points.push(p);
        }
    }
    points
}

/// Whether `id` is a free vector: independent, typed or drawn by its
/// coordinates or by an expression of numbers. It moves by itself
/// (`GeoVector.isMoveable`).
pub(crate) fn free_vector(c: &Construction, id: Id) -> bool {
    id.index() < c.len() && matches!(c.def(id), Def::Vector(VectorDef::Free { .. }))
}

/// What a translation of `id` moves (`MoveGeos.addWithSiblingsAndChildNodes`):
/// a free point or vector itself, else the free points that the object is
/// made of. A vector `Vector(A)` goes with `A` here, but Move Rotate does not
/// turn it (`hasMoveableInputPoints` asks for a start point).
pub(crate) fn translated(c: &Construction, id: Id) -> Vec<Id> {
    let free = |id| free_point(c, id) || free_vector(c, id) && !locked(c, id);
    if free(id) {
        vec![id]
    } else if moves_by_input_points(c, id)
        || matches!(c.def(id), Def::Vector(VectorDef::Position(p)) if free_point(c, p))
    {
        free_input_points(c, id)
    } else {
        Vec::new()
    }
}

/// The point that a drag of the vector `id` alone takes with the pointer,
/// though it is no free vector (`handleMovedElementDependent`): `A` of
/// `Vector(A)`, and the start of a vector from a free point to one that is
/// not free. The reference asks only whether that point is independent, so a
/// locked one moves too.
fn point_of_vector(c: &Construction, id: Id) -> Option<Id> {
    let free = |id| matches!(c.def(id), Def::FreePoint { .. });
    match c.def(id) {
        Def::Vector(VectorDef::Position(p)) => free(p).then_some(p),
        Def::Vector(VectorDef::Between(a, b)) => (free(a) && !free(b)).then_some(a),
        _ => None,
    }
}

/// `GeoVector.hasStaticLocation`: the vector has no start point, or one that
/// is independent and has no name (`GeoPoint.isAbsoluteStartPoint`). The
/// pointer moves no other start point.
pub(crate) fn vector_start_is_static(c: &Construction, id: Id) -> bool {
    let tags = crate::properties::file_tags(c, None, id);
    let source = tags
        .attr("startPoint", "exp")
        .or_else(|| tags.attr("startPoint", "label"));
    source.is_none_or(|source| {
        c.id(source).is_none()
            && geo_kernel::expr::arithmetic_point_inputs(c, source)
                .is_some_and(|inputs| inputs.is_empty())
    })
}

/// The start point of the vector `id` as the controller reads it: `Some(None)`
/// is one that is undefined or at infinity, though a vector that starts at
/// infinity is drawn from the origin ([`Construction::vector_anchor`]).
pub(crate) fn vector_start(c: &Construction, id: Id) -> Option<Option<(f64, f64)>> {
    let far = |tag: Option<[f64; 3]>| tag.is_none_or(|[.., z]| z == 0.0);
    match crate::start_point::tag(c, id) {
        Some(tag) if far(tag) => Some(None),
        _ => c.vector_anchor(id),
    }
}

/// What a press at `press` (world, captured to the grid) takes of the free
/// vector `id` (`handleMovedElementFree`): its start point when that is
/// static and nearer than half the length of the vector, else the vector
/// itself.
fn vector_hold(c: &Construction, id: Id, press: (f64, f64)) -> Hold {
    let Value::Vector { x, y } = c.value(id) else {
        return Hold::Vector;
    };
    let start = match vector_start(c, id) {
        None => Some((0.0, 0.0)),
        Some(start) => start.filter(|_| vector_start_is_static(c, id)),
    };
    let near = |(sx, sy): (f64, f64)| 2.0 * (press.0 - sx).hypot(press.1 - sy) < x.hypot(y);
    if start.is_some_and(near) {
        Hold::VectorStart
    } else {
        Hold::Vector
    }
}

/// The free points and vectors that a drag of the selected objects `ids`
/// moves (`MoveGeos.moveObjects`, see [`translated`]), each once. Nothing
/// moves when one of the objects is fixed (`containsLockedGeo`).
pub fn selection_points(c: &Construction, ids: &[Id]) -> Vec<Id> {
    let fixed = |id: Id| id.index() >= c.len() || c.appearance(id).fixed.unwrap_or(false);
    if ids.iter().any(|&id| fixed(id)) {
        return Vec::new();
    }
    let mut points: Vec<Id> = Vec::new();
    for p in ids.iter().flat_map(|&id| translated(c, id)) {
        if !points.contains(&p) {
            points.push(p);
        }
    }
    points
}

/// Whether the move tool can drag the object `id`
/// (`EuclidianController.handleMovedElement`): a free point moves itself
/// (`MoveMode.POINT`), a free vector itself or its start point
/// (`MoveMode.VECTOR`, `MoveMode.VECTOR_STARTPOINT`), a dependent object
/// moves its free input points
/// (`MoveMode.DEPENDENT`, see `moves_by_input_points`). What the press takes
/// hold of is chosen by `hit::pick`; an object it chose that cannot move is
/// refused.
pub fn movable(c: &Construction, id: Id) -> bool {
    id.index() < c.len()
        && !c.appearance(id).fixed.unwrap_or(false)
        && match c.def(id) {
            Def::FreePoint { .. } => matches!(c.value(id), Value::Point { .. }),
            Def::Vector(VectorDef::Free { .. }) => matches!(c.value(id), Value::Vector { .. }),
            _ if point_of_vector(c, id).is_some() => true,
            _ if c.kind(id) == Kind::Text => text_drag_origin(c, id).is_some(),
            _ if on_path(c, id) => true,
            _ => moves_by_input_points(c, id),
        }
}

/// Whether `id` is a point made by `Point(path)`: it moves along its path
/// (`GeoPoint.isPointOnPath`, `MoveMode.POINT`; the kernel projects the
/// position, `Path.pointChanged`). Spec C5.
fn on_path(c: &Construction, id: Id) -> bool {
    matches!(
        c.def(id),
        Def::Path(
            PathDef::On { .. }
                | PathDef::InRegion { .. }
                | PathDef::FixedEndpoint { .. }
                | PathDef::RigidEndpoint { .. }
                | PathDef::RigidCopyEndpoint { .. }
        )
    )
}

/// A refused drag of a point that depends on other objects shows a short
/// notice, once per press, when `true`. `false` refuses silently, as the
/// reference app does (`isElementAllowedToMove`). The window reads it
/// through `app::OwnerRules`.
pub const REFUSED_DRAG_NOTICE: bool = false;

/// When `true` every drag that changed something is one undo step, however
/// short (spec F2). The reference app, followed with `false`, skips the
/// step when the drag stayed within the click threshold
/// (`wrapMouseReleasedND` stores the undo info only when
/// `draggingBeyondThreshold`); a shorter drag keeps its motion with no step
/// of its own. The window reads it through `app::OwnerRules`.
pub const EVERY_DRAG_IS_A_STEP: bool = false;

/// What a drag holds, and the state its moves need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// A free point, or a point on a path (which the kernel puts on the
    /// path): it goes under the pointer, captured to the grid
    /// (`MoveMode.POINT`; `handleMovedElementFreePoint` sets no offset).
    Point,
    /// A dependent object: its free input points are translated by the
    /// pointer's motion from `start` (`MoveMode.DEPENDENT`, `moveDependent`),
    /// with the first of them captured to the grid through `offset` (that
    /// point minus the press position, `initOffsetFrom`).
    Dependent {
        start: (f64, f64),
        offset: (f64, f64),
    },
    /// One of several selected objects: the free points they move by follow
    /// the pointer's motion from `start` (`MoveMode.MULTIPLE_OBJECTS`,
    /// `moveMultipleObjects`).
    Selection {
        start: (f64, f64),
    },
    Rotation {
        center: (f64, f64),
        angle: f64,
    },
    /// A free vector by itself: its head goes under the pointer, captured to
    /// the grid, and its start stays (`MoveMode.VECTOR`, `moveVector`).
    Vector,
    /// A free vector by its start point, which goes under the pointer,
    /// captured to the grid; the coordinates stay
    /// (`MoveMode.VECTOR_STARTPOINT`, `moveVectorStartPoint`).
    VectorStart,
    /// The point that a dependent vector is made of (`point_of_vector`): it
    /// keeps its `offset` from the pointer, which no grid captures
    /// (`MoveMode.POINT_WITH_OFFSET`, `movePointWithOffset`).
    VectorPoint {
        point: Id,
        offset: (f64, f64),
    },
    /// The object's label: its offset in pixels is the one it had (`old`)
    /// plus the pointer's motion from the press (`start`, in pixels)
    /// (`MoveMode.LABEL`, `moveLabel`). No undo step, no selection.
    Label {
        old: (f64, f64),
        start: (f64, f64),
    },
    /// The placement of a text before dragging, and the world or screen press.
    Text {
        old: TextMove,
        start: (f64, f64),
    },
    Checkbox {
        old: (f64, f64),
        start: (f64, f64),
    },
    Button {
        old: (f64, f64),
        start: (f64, f64),
        screen: bool,
    },
    Slider,
    SliderTrack {
        old: (f64, f64),
        start: (f64, f64),
        absolute: bool,
    },
}

/// A drag in progress: which object is held, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    id: Id,
    hold: Hold,
}

/// What one move of a drag does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Put the held free point at `(x, y)`.
    Point {
        x: f64,
        y: f64,
    },
    /// Translate the free input points of the held object by `(dx, dy)`.
    Translate {
        dx: f64,
        dy: f64,
    },
    /// Translate the free points of every selected object by `(dx, dy)`.
    TranslateSelection {
        dx: f64,
        dy: f64,
    },
    Rotate {
        center: (f64, f64),
        angle: f64,
    },
    /// Put the head of the held free vector at `(x, y)`.
    Vector {
        x: f64,
        y: f64,
    },
    /// Put the start point of the held free vector at `(x, y)`.
    VectorStart {
        x: f64,
        y: f64,
    },
    /// Put the free point `point`, which the held vector is made of, at
    /// `(x, y)`.
    VectorPoint {
        point: Id,
        x: f64,
        y: f64,
    },
    /// Set the held object's label offset to `(x, y)` pixels.
    Label {
        x: f64,
        y: f64,
    },
    /// Move a text or update its offset from a named anchor.
    Text(TextMove),
    Slider {
        x: f64,
        y: f64,
    },
    CheckboxPosition {
        x: i32,
        y: i32,
    },
    ButtonPosition {
        x: f64,
        y: f64,
        screen: bool,
    },
    SliderPosition {
        x: f64,
        y: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextMove {
    World { x: f64, y: f64 },
    Screen { x: i32, y: i32 },
    Offset([i32; 2]),
}

/// The location or offset that the text's drag can change.
fn text_drag_origin(c: &Construction, id: Id) -> Option<TextMove> {
    let style = c.text_presentation(id)?;
    if c.appearance(id).fixed.unwrap_or(style.fixed) {
        return None;
    }
    Some(match style.position {
        TextPosition::Origin => TextMove::World { x: 0.0, y: 0.0 },
        TextPosition::World { x, y } => TextMove::World { x, y },
        TextPosition::Screen { x, y } => TextMove::Screen {
            x: x as i32,
            y: y as i32,
        },
        TextPosition::Point(_) => TextMove::Offset(style.offset),
        TextPosition::ScreenPoint(_) | TextPosition::Undefined => return None,
    })
}

/// Limit the number of free parents a rotate gesture can update in one move.
const MAX_ROTATION_INPUTS: usize = 256;
const MAX_ROTATION_DEPENDENCIES: usize = 2048;

/// The control that a press at `pos` is on: the first object there when it is
/// a check box, a button, an input box, a drop-down list or a slider
/// (`HitDetector`: what is hit by its label, then by its outline, then by its
/// inside). `shown` leaves out what is not drawn or may not be selected,
/// `drop_down` is the list whose box is there, `label_and_text` finds the
/// label and the text.
pub fn pressed_control(
    c: &Construction,
    t: &ViewTransform,
    pos: (f64, f64),
    reach: &crate::hit::Reach,
    shown: impl Fn(Id) -> bool,
    drop_down: Option<Id>,
    label_and_text: impl FnOnce(&dyn Fn(Id) -> bool) -> [Option<Id>; 2],
) -> Option<Id> {
    use crate::hit::{hit, hits, is_slider, HitType};
    let is_control = |id| {
        matches!(c.kind(id), Kind::Boolean | Kind::Button | Kind::InputBox)
            || drop_down == Some(id)
            || is_slider(c, id)
    };
    let accept = |id| shown(id) && c.kind(id) != Kind::List;
    let mut found = hits(c, t, pos, reach, accept);
    found.extend(drop_down);
    if !found.iter().any(|&id| is_control(id)) {
        return None;
    }
    let [label, text] = label_and_text(&accept);
    let label = label.filter(|&id| accept(id) && !found.contains(&id));
    found.extend(label.into_iter().chain(text));
    let top = found.iter().map(|&id| c.drawing_style(id).layer).max()?;
    let place = |&id: &Id| {
        // `GeoElement.getTypePriority`
        let (inside, priority) = match c.kind(id) {
            Kind::Boolean => (true, 20),
            Kind::Image => (false, 20),
            Kind::List => (true, 40),
            Kind::Polygon => (true, 50),
            Kind::FunctionNVar => (true, 102),
            Kind::Text => (true, 150),
            Kind::Button | Kind::InputBox => (true, 155),
            _ if is_slider(c, id) => (false, 130),
            kind => {
                let at = |threshold| hit(c, id, t, pos, threshold, reach);
                let found = at(reach.threshold).or_else(|| reach.retry.and_then(at));
                let priority = match kind {
                    Kind::Point | Kind::Locus | Kind::PenStroke => 140,
                    _ => 100,
                };
                (found == Some(HitType::Filling), priority)
            }
        };
        (label != Some(id), inside, priority, id)
    };
    found
        .iter()
        .filter(|&&id| c.drawing_style(id).layer == top)
        .min_by_key(|id| place(id))
        .copied()
        .filter(|&id| is_control(id))
}

/// Whether a press of `tool` on the control `id` takes the Move tool instead
/// (`setMoveModeForFurnitures`): not the tool that makes such controls, nor
/// the one that deletes them.
pub fn leaves_tool(c: &Construction, id: Id, tool: Tool) -> bool {
    let own = match c.kind(id) {
        Kind::Boolean => tool == Tool::Checkbox,
        Kind::Button => tool == Tool::Button,
        Kind::InputBox => tool == Tool::InputBox,
        Kind::List => false,
        _ => matches!(tool, Tool::Slider | Tool::Locus),
    };
    !own && tool != Tool::Delete
}

/// Whether `id` is locked for the pointer (`GeoElement.isLocked`): its
/// fixed flag, which an equation the user typed has unless it is cleared
/// (`AlgebraProcessor.setEquationLabelAndVisualStyle`).
fn locked(c: &Construction, id: Id) -> bool {
    c.appearance(id)
        .fixed
        .unwrap_or(matches!(c.def(id), Def::Equation(_)))
}

/// Whether Move Rotate turns `id` by its own definition: independent,
/// unlocked and `Rotatable` (`isRotateMoveable`, `rotateElement`), as a
/// free vector or a line or conic given by an equation that reads no
/// object. A free point turns by its coordinates ([`rotation_points`]).
pub(crate) fn turns_itself(c: &Construction, id: Id) -> bool {
    id.index() < c.len() && c.turns_by_definition(id) && !locked(c, id)
}

/// Whether the centre depends on `id` (`isParentOf`), with the walk
/// bounded by [`MAX_ROTATION_DEPENDENCIES`]: a centre whose independence
/// cannot be proved counts as a dependent.
fn is_parent_of(c: &Construction, id: Id, center: Id) -> bool {
    let mut pending = vec![id];
    let mut seen = std::collections::HashSet::new();
    let mut remaining = MAX_ROTATION_DEPENDENCIES;
    while let Some(next) = pending.pop() {
        if next == center {
            return true;
        }
        if seen.insert(next) {
            for dependent in c.direct_dependents(next) {
                if remaining == 0 {
                    return true;
                }
                remaining -= 1;
                pending.push(dependent);
            }
        }
    }
    false
}

pub(crate) fn rotation_points(c: &Construction, id: Id) -> Option<Vec<Id>> {
    if c.appearance(id).fixed.unwrap_or(false) {
        return None;
    }
    if free_point(c, id) {
        return Some(vec![id]);
    }
    if c.inputs(id).take(MAX_ROTATION_INPUTS + 1).count() > MAX_ROTATION_INPUTS {
        return None;
    }
    // `Hits.getMoveables(ROTATEMOVEABLE)` asks `hasMoveableInputPoints`,
    // which also takes an arc or sector whose inputs are all free points
    // (`CONICPART`).
    let all_free = || c.inputs(id).next().is_some() && c.inputs(id).all(|p| free_point(c, p));
    let conic_part = matches!(c.kind(id), Kind::Arc | Kind::Sector) && all_free();
    if !conic_part && !moves_by_input_points(c, id) {
        return None;
    }
    Some(free_input_points(c, id))
}

/// Refuse a rotation if any point it would move can change the centre.
pub(crate) fn can_rotate(c: &Construction, id: Id, center: Id) -> bool {
    if turns_itself(c, id) {
        return !is_parent_of(c, id, center);
    }
    let Some(mut pending) = rotation_points(c, id) else {
        return false;
    };
    pending.retain(|&point| point != center);
    // Walk the existing dependency graph, charging edges before adding them
    // to the queue. A centre whose independence cannot be proved stays put.
    let mut seen = std::collections::HashSet::new();
    let mut remaining = MAX_ROTATION_DEPENDENCIES;
    while let Some(point) = pending.pop() {
        if point == center {
            return false;
        }
        if seen.insert(point) {
            for dependent in c.direct_dependents(point) {
                if remaining == 0 {
                    return false;
                }
                remaining -= 1;
                pending.push(dependent);
            }
        }
    }
    !seen.is_empty()
}

impl Drag {
    pub fn rotation(
        c: &Construction,
        id: Id,
        center_id: Id,
        center: (f64, f64),
        at: (f64, f64),
    ) -> Option<Drag> {
        if !can_rotate(c, id, center_id) {
            return None;
        }
        Some(Drag {
            id,
            hold: Hold::Rotation {
                center,
                angle: (at.1 - center.1).atan2(at.0 - center.0),
            },
        })
    }
    /// Starts dragging `id`, when the move tool can drag it. `press` is the
    /// world position of the press, captured to the grid with no offset
    /// (`wrapMousePressed` calls `transformCoords` first; the offset is reset
    /// at every release).
    pub fn begin(c: &Construction, id: Id, press: (f64, f64)) -> Option<Drag> {
        if !movable(c, id) {
            return None;
        }
        if free_point(c, id) || on_path(c, id) {
            return Some(Drag {
                id,
                hold: Hold::Point,
            });
        }
        if free_vector(c, id) {
            return Some(Drag {
                id,
                hold: vector_hold(c, id, press),
            });
        }
        if let Some(point) = point_of_vector(c, id) {
            let Value::Point { x, y } = c.value(point) else {
                return None;
            };
            return Some(Drag {
                id,
                hold: Hold::VectorPoint {
                    point,
                    offset: (press.0 - x, press.1 - y),
                },
            });
        }
        // `handleMovedElementDependentInitMode`: the offset comes from the
        // first free input point, and the start is the press position.
        let first = free_input_points(c, id).first().copied()?;
        let Value::Point { x, y } = c.value(first) else {
            return None;
        };
        Some(Drag {
            id,
            hold: Hold::Dependent {
                start: press,
                offset: (x - press.0, y - press.1),
            },
        })
    }

    /// Starts dragging the selected objects by `id`, one of them, from the
    /// press at `press` (`handleMovedElementMultiple`).
    pub fn selection(id: Id, press: (f64, f64)) -> Drag {
        Drag {
            id,
            hold: Hold::Selection { start: press },
        }
    }

    /// Starts dragging the label of `id`, whose offset is `old`, from the
    /// press at `press` (pixels).
    pub fn label(id: Id, old: (f64, f64), press: (f64, f64)) -> Drag {
        Drag {
            id,
            hold: Hold::Label { old, start: press },
        }
    }

    /// A knob or a locked track changes value; an unlocked track moves. With
    /// the secondary button or the tool of the object (`temporary`, the move
    /// tool for one drag: `tempRightClick`) a locked one moves too, like the
    /// other controls.
    pub fn slider(
        c: &Construction,
        id: Id,
        t: &ViewTransform,
        press: (f64, f64),
        reach: &crate::hit::Reach,
        temporary: bool,
    ) -> Option<Drag> {
        let slider = c.slider_geometry(id, (t.xscale(), t.yscale()), |(x, y)| {
            t.world_to_screen(x, y)
        })?;
        let style = c.slider_style(id);
        let hold = if style.fixed && !temporary
            || !crate::hit::slider_track_grab(c, id, slider, press, reach.threshold)
        {
            Hold::Slider
        } else {
            Hold::SliderTrack {
                old: c.slider_position(id, style),
                start: if style.absolute {
                    press
                } else {
                    t.screen_to_world(press.0, press.1)
                },
                absolute: style.absolute,
            }
        };
        Some(Drag { id, hold })
    }

    /// Keeps the pointer's offset from the checkbox's screen position.
    pub fn checkbox(c: &Construction, id: Id, start: (f64, f64), temporary: bool) -> Option<Drag> {
        let old = c.checkbox_position(id)?;
        (temporary || !c.checkbox_style(id).fixed).then_some(Drag {
            id,
            hold: Hold::Checkbox { old, start },
        })
    }

    /// Starts dragging a button or an input box.
    pub fn button(
        c: &Construction,
        id: Id,
        t: &ViewTransform,
        at: (f64, f64),
        temporary: bool,
    ) -> Option<Drag> {
        let tags = crate::properties::file_tags(c, None, id);
        if locked(c, id) && !temporary
            || tags.attr("startPoint", "exp").is_some()
            || tags.attr("startPoint", "label").is_some()
        {
            return None;
        }
        let (screen, old) = crate::widget::placement(c, id);
        let start = if screen {
            at
        } else {
            t.screen_to_world(at.0, at.1)
        };
        Some(Drag {
            id,
            hold: Hold::Button { old, start, screen },
        })
    }

    /// Starts dragging a text using its placement's coordinate system.
    pub fn text(
        c: &Construction,
        id: Id,
        press_screen: (f64, f64),
        press_world: (f64, f64),
    ) -> Option<Drag> {
        let old = text_drag_origin(c, id)?;
        let start = match old {
            TextMove::World { .. } => press_world,
            _ => (press_screen.0.trunc(), press_screen.1.trunc()),
        };
        Some(Drag {
            id,
            hold: Hold::Text { old, start },
        })
    }

    /// The object being dragged.
    #[inline]
    pub fn id(&self) -> Id {
        self.id
    }

    /// What the drag holds.
    #[inline]
    pub fn hold(&self) -> Hold {
        self.hold
    }

    /// The move for the pointer at `(sx, sy)` (`wrapMouseDraggedND` calls
    /// `transformCoords`, then moves what is held).
    pub fn step(&mut self, t: &ViewTransform, snap: &Snap, sx: f64, sy: f64) -> Step {
        match &mut self.hold {
            Hold::Checkbox { old, start } => Step::CheckboxPosition {
                x: (old.0 + sx - start.0).round() as i32,
                y: (old.1 + sy - start.1).round() as i32,
            },
            Hold::Button { old, start, screen } => {
                // moveAbsoluteLocatable captures the widget's corner,
                // preserving the offset of the pointer within the widget.
                let (x, y) = if *screen {
                    let corner = t.screen_to_world(old.0 + sx - start.0, old.1 + sy - start.1);
                    let (x, y) = snap.capture(corner, (0.0, 0.0));
                    t.world_to_screen(x, y)
                } else {
                    let (x, y) = t.screen_to_world(sx, sy);
                    (old.0 + x - start.0, old.1 + y - start.1)
                };
                Step::ButtonPosition {
                    x,
                    y,
                    screen: *screen,
                }
            }
            Hold::Slider => Step::Slider { x: sx, y: sy },
            Hold::SliderTrack {
                old,
                start,
                absolute,
            } => {
                let (x, y) = if *absolute {
                    (sx, sy)
                } else {
                    t.screen_to_world(sx, sy)
                };
                let (x, y) = (old.0 + (x - start.0), old.1 + (y - start.1));
                Step::SliderPosition { x, y }
            }

            Hold::Rotation { center, angle } => {
                // `rotateObject` reads the pointer captured to the grid
                let (x, y) = snap.capture(t.screen_to_world(sx, sy), (0.0, 0.0));
                let next = (y - center.1).atan2(x - center.0);
                let delta = next - *angle;
                *angle = next;
                Step::Rotate {
                    center: *center,
                    angle: delta,
                }
            }
            Hold::Point => {
                let (x, y) = snap.apply(t.screen_to_world(sx, sy));
                Step::Point { x, y }
            }
            Hold::Vector => {
                let (x, y) = snap.capture(t.screen_to_world(sx, sy), (0.0, 0.0));
                Step::Vector { x, y }
            }
            Hold::VectorStart => {
                let (x, y) = snap.capture(t.screen_to_world(sx, sy), (0.0, 0.0));
                Step::VectorStart { x, y }
            }
            Hold::VectorPoint { point, offset } => {
                let (x, y) = t.screen_to_world(sx, sy);
                Step::VectorPoint {
                    point: *point,
                    x: check_decimal_fraction(x - offset.0),
                    y: check_decimal_fraction(y - offset.1),
                }
            }
            Hold::Dependent { start, offset } => {
                let (x, y) = snap.capture(t.screen_to_world(sx, sy), *offset);
                let (dx, dy) = (x - start.0, y - start.1);
                *start = (x, y);
                Step::Translate { dx, dy }
            }
            Hold::Selection { start } => {
                let (x, y) = snap.capture(t.screen_to_world(sx, sy), (0.0, 0.0));
                let (dx, dy) = (x - start.0, y - start.1);
                *start = (x, y);
                Step::TranslateSelection { dx, dy }
            }
            Hold::Label { old, start } => Step::Label {
                x: old.0 + sx - start.0,
                y: old.1 + sy - start.1,
            },
            Hold::Text { old, start } => {
                let pixels = |x: i32, y: i32| {
                    (
                        x.saturating_add((sx.trunc() - start.0) as i32),
                        y.saturating_add((sy.trunc() - start.1) as i32),
                    )
                };
                Step::Text(match *old {
                    TextMove::World { x, y } => {
                        let offset = (x - start.0, y - start.1);
                        let pointer = snap.capture(t.screen_to_world(sx, sy), offset);
                        TextMove::World {
                            x: pointer.0 + offset.0,
                            y: pointer.1 + offset.1,
                        }
                    }
                    TextMove::Screen { x, y } => {
                        let (x, y) = pixels(x, y);
                        TextMove::Screen { x, y }
                    }
                    TextMove::Offset([x, y]) => {
                        let (x, y) = pixels(x, y);
                        TextMove::Offset([x, y])
                    }
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle() -> Construction {
        geo_kernel::script::load(include_str!("../../../examples/triangle.geo")).unwrap()
    }

    fn screen_of(c: &Construction, t: &ViewTransform, label: &str) -> (f64, f64) {
        let Value::Point { x, y } = c.value(c.id(label).unwrap()) else {
            panic!("{label} is not a point");
        };
        t.world_to_screen(x, y)
    }

    #[test]
    fn transform_round_trips() {
        let c = triangle();
        let t = ViewTransform::fit(&c, 800.0, 500.0);
        for (x, y) in [(0.0, 0.0), (6.0, 5.0), (-1.5, 3.25)] {
            let (sx, sy) = t.world_to_screen(x, y);
            let (rx, ry) = t.screen_to_world(sx, sy);
            assert!((rx - x).abs() < 1e-9 && (ry - y).abs() < 1e-9);
        }
    }

    #[test]
    fn y_axis_points_up() {
        let t = ViewTransform::new(
            View {
                xmin: 0.0,
                ymin: 0.0,
                xmax: 10.0,
                ymax: 10.0,
            },
            100.0,
            100.0,
        );
        assert_eq!(t.world_to_screen(0.0, 0.0), (0.0, 100.0));
        assert_eq!(t.world_to_screen(10.0, 10.0), (100.0, 0.0));
    }

    #[test]
    fn fit_contains_all_points() {
        let c = triangle();
        let t = ViewTransform::fit(&c, 640.0, 480.0);
        for id in c.ids() {
            if let Value::Point { x, y } = c.value(id) {
                let (sx, sy) = t.world_to_screen(x, y);
                assert!((0.0..=640.0).contains(&sx) && (0.0..=480.0).contains(&sy));
            }
        }
    }

    /// Where a point drag puts the point for the pointer at `(sx, sy)`.
    fn point_step(drag: &mut Drag, t: &ViewTransform, snap: &Snap, sx: f64, sy: f64) -> (f64, f64) {
        match drag.step(t, snap, sx, sy) {
            Step::Point { x, y } => (x, y),
            other => panic!("not a point drag: {other:?}"),
        }
    }

    #[test]
    fn free_points_are_movable_and_dependent_points_are_not() {
        let c = triangle();
        assert!(movable(&c, c.id("A").unwrap()));
        assert!(!c.def(c.id("O").unwrap()).is_free());
        assert!(!movable(&c, c.id("O").unwrap()));
        assert!(!movable(&c, c.id("Mc").unwrap()));
    }

    #[test]
    fn drag_moves_point_and_dependents() {
        let mut c = triangle();
        let t = ViewTransform::fit(&c, 800.0, 600.0);
        let mc = c.id("Mc").unwrap();
        let before = c.value(mc);
        let (ax, ay) = screen_of(&c, &t, "A");
        let mut drag = Drag::begin(&c, c.id("A").unwrap(), (0.0, 0.0)).expect("grab A");
        let (tx, ty) = point_step(&mut drag, &t, &Snap::OFF, ax - 60.0, ay - 40.0);
        let recomputed = c.move_point(drag.id(), tx, ty).unwrap();
        assert!(recomputed > 0);
        let (nx, ny) = screen_of(&c, &t, "A");
        assert!((nx - (ax - 60.0)).abs() < 1e-6 && (ny - (ay - 40.0)).abs() < 1e-6);
        assert_ne!(c.value(mc), before);
        let Value::Point { x, y } = c.value(mc) else {
            panic!("Mc must stay a point");
        };
        let Value::Point { x: bx, y: by } = c.value(c.id("B").unwrap()) else {
            panic!();
        };
        let Value::Point { x: axw, y: ayw } = c.value(c.id("A").unwrap()) else {
            panic!();
        };
        assert!((x - 0.5 * (axw + bx)).abs() < 1e-9 && (y - 0.5 * (ayw + by)).abs() < 1e-9);
    }

    #[test]
    fn drag_does_not_start_on_a_dependent_point() {
        let c = triangle();
        assert!(Drag::begin(&c, c.id("O").unwrap(), (0.0, 0.0)).is_none());
    }

    /// Was `target_keeps_the_grab_offset`: the point jumps to the pointer
    /// (`handleMovedElementFreePoint`, no grab offset).
    #[test]
    fn the_target_is_under_the_pointer() {
        let c = triangle();
        let t = ViewTransform::fit(&c, 800.0, 600.0);
        let (ax, ay) = screen_of(&c, &t, "A");
        let mut drag = Drag::begin(&c, c.id("A").unwrap(), (0.0, 0.0)).unwrap();
        let (x, y) = point_step(&mut drag, &t, &Snap::OFF, ax + 3.0, ay - 2.0);
        let (wx, wy) = t.screen_to_world(ax + 3.0, ay - 2.0);
        assert!((x - wx).abs() < 1e-12 && (y - wy).abs() < 1e-12);
        assert!(x.abs() > 1e-6, "not where A was");
    }

    /// `transformCoords` runs on every drag move: near a grid crossing the
    /// point lands on it.
    #[test]
    fn the_target_is_captured_to_the_grid() {
        let c = triangle();
        let t = crate::view::Camera::STANDARD.transform(800.0, 600.0);
        let mut drag = Drag::begin(&c, c.id("A").unwrap(), (0.0, 0.0)).unwrap();
        let snap = Snap::new(
            &crate::metrics::Metrics::desktop(),
            t.xscale(),
            t.yscale(),
            true,
        );
        let (sx, sy) = t.world_to_screen(3.0, 2.0);
        assert_eq!(
            point_step(&mut drag, &t, &snap, sx + 5.0, sy - 5.0),
            (3.0, 2.0)
        );
        // 8 px is outside the 6.25 px box.
        let (x, _) = point_step(&mut drag, &t, &snap, sx + 8.0, sy);
        assert!((x - 3.16).abs() < 1e-9, "{x}");
    }

    fn load(src: &str) -> Construction {
        geo_kernel::script::load(src).unwrap()
    }

    /// `hasMoveableInputPoints`: lines, segments and circles through free
    /// points, polygons with a free vertex and circles with a free centre
    /// move by their points; a line through a point perpendicular to
    /// another, an expression and a dependent point do not. `Vector(A)` takes
    /// `A` along (`handleMovedElementDependent`; recorded:
    /// `vector_start_of_point`, `vector_keys_of_point`).
    #[test]
    fn dependent_objects_move_by_their_free_input_points() {
        let c = load(
            "A = (1, 1)\nB = (3, 2)\nC = (1, 4)\nf = Line(A, B)\ns = Segment(A, B)\n\
             k = Circle(A, B)\nr = 2\nm = Circle(A, r)\nM = Midpoint(A, B)\n\
             p = Polygon(A, B, C)\nq = Polygon(M, B, C)\nn = Polygon(M, M, M)\n\
             g = PerpendicularLine(C, f)\nh = Line(M, C)\nv = Vector(A, B)\nw = Vector(A)\n",
        );
        let id = |l: &str| c.id(l).unwrap();
        for l in ["f", "s", "k", "m", "p", "q", "v", "w"] {
            assert!(movable(&c, id(l)), "{l} does not move");
        }
        for l in ["g", "h", "M", "n", "r"] {
            assert!(!movable(&c, id(l)), "{l} moves");
        }
        assert_eq!(free_input_points(&c, id("q")), [id("B"), id("C")]);
        assert_eq!(free_input_points(&c, id("m")), [id("A")]);
    }

    fn translate(drag: &mut Drag, t: &ViewTransform, snap: &Snap, at: (f64, f64)) -> (f64, f64) {
        let (sx, sy) = t.world_to_screen(at.0, at.1);
        match drag.step(t, snap, sx, sy) {
            Step::Translate { dx, dy } => (dx, dy),
            other => panic!("not a dependent drag: {other:?}"),
        }
    }

    fn near(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
    }

    /// `moveDependent`: the free points follow the pointer's motion from the
    /// press, captured to the grid with no offset (the circle's press at
    /// (1, 3.01) counts from (1, 3); scenario A5), and every move counts
    /// from the last.
    #[test]
    fn a_dependent_drag_counts_from_the_captured_press() {
        let c = load("A = (1, 1.01)\nB = (3, 1.01)\nk = Circle(A, B)\n");
        let t = crate::view::Camera::STANDARD.transform(892.0, 747.0);
        let snap = Snap::new(
            &crate::metrics::Metrics::desktop(),
            t.xscale(),
            t.yscale(),
            true,
        );
        let press = snap.capture((1.0, 3.01), (0.0, 0.0));
        assert_eq!(press, (1.0, 3.0));
        let mut drag = Drag::begin(&c, c.id("k").unwrap(), press).unwrap();
        let d = translate(&mut drag, &t, &snap, (1.6, 2.6));
        assert!(near(d, (0.6, -0.4)), "{d:?}");
        let d = translate(&mut drag, &t, &snap, (2.2, 2.21));
        assert!(near(d, (0.6, -0.39)), "{d:?}");
    }

    /// `initOffsetFrom`: the first free input point is captured to the grid
    /// (per the source; not measured). The line through A = (1, 1.01) and B
    /// pressed at (2, 1.51): at the pointer (2.08, 1.456667) A would be at
    /// (1.08, 0.956667), within the box of (1, 1), so A lands on (1, 1).
    #[test]
    fn a_dependent_drag_captures_its_first_free_point() {
        let c = load("A = (1, 1.01)\nB = (3, 2.01)\nf = Line(A, B)\n");
        let t = crate::view::Camera::STANDARD.transform(892.0, 747.0);
        let snap = Snap::new(
            &crate::metrics::Metrics::desktop(),
            t.xscale(),
            t.yscale(),
            true,
        );
        let press = snap.capture((2.0, 1.51), (0.0, 0.0));
        assert_eq!(press, (2.0, 1.51));
        let mut drag = Drag::begin(&c, c.id("f").unwrap(), press).unwrap();
        let d = translate(&mut drag, &t, &snap, (2.08, 1.456667));
        assert!(near((1.0 + d.0, 1.01 + d.1), (1.0, 1.0)), "{d:?}");
        // Out of the box again: A follows the pointer exactly.
        let d2 = translate(&mut drag, &t, &snap, (3.2, 0.71));
        let a = (1.0 + d.0 + d2.0, 1.01 + d.1 + d2.1);
        assert!(near(a, (2.2, 0.21)), "{a:?}");
    }

    /// `moveLabel`: the offset is the old one plus the pointer's motion in
    /// pixels, whatever the zoom.
    #[test]
    fn a_label_drag_moves_the_offset_by_the_pointer() {
        let c = load("A = (1, 1)\n");
        let t = crate::view::Camera::STANDARD.transform(892.0, 747.0);
        let mut drag = Drag::label(c.id("A").unwrap(), (5.0, -2.0), (100.0, 200.0));
        assert_eq!(
            drag.step(&t, &Snap::OFF, 140.0, 230.0),
            Step::Label { x: 45.0, y: 28.0 }
        );
    }
}

#[cfg(test)]
#[test]
fn a_rotate_drag_rejects_objects_with_too_many_inputs() {
    use std::fmt::Write as _;
    let mut lines = String::from("C = (0, 0)\n");
    let mut vertices = Vec::new();
    for i in 0..=MAX_ROTATION_INPUTS {
        let label = format!("P{i}");
        writeln!(lines, "{label} = ({i}, {})", i % 7).unwrap();
        vertices.push(label);
    }
    writeln!(lines, "poly = PolyLine({})", vertices.join(", ")).unwrap();
    let c = geo_kernel::script::load(&lines).unwrap();
    let poly = c.id("poly").unwrap();
    assert!(movable(&c, poly));
    assert!(Drag::rotation(&c, poly, c.id("C").unwrap(), (0.0, 0.0), (1.0, 3.0)).is_none());
}

#[cfg(test)]
#[test]
fn a_rotate_drag_takes_an_arc_or_sector_of_free_points() {
    // `hasMoveableInputPoints` lets `CONICPART` rotate by its free inputs
    let c = geo_kernel::script::load(
        "C = (0, 0)\nA = (1, 0)\nB = (2, 0)\nD = (2, 1)\nM = (5, 5)\n\
         arc = CircularArc(A, B, D)\nsector = CircularSector(A, B, D)\n\
         N = Midpoint(A, M)\ndep = CircularArc(N, B, D)",
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let center = c.id("C").unwrap();
    for label in ["arc", "sector"] {
        let id = c.id(label).unwrap();
        assert_eq!(rotation_points(&c, id).map(|p| p.len()), Some(3), "{label}");
        assert!(Drag::rotation(&c, id, center, (0.0, 0.0), (1.0, 3.0)).is_some());
    }
    // an input that is not a free point keeps the arc in place
    assert!(rotation_points(&c, c.id("dep").unwrap()).is_none());
}
