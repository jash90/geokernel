// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdLocus.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDispatcher.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLocusND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLocus.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoIntegralODE.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/advanced/AlgoSlopeField.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLocusSliderND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLocusSlider.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLocusND.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLocus.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoNumeric.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/PathMover.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/PathMoverGeneric.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/SliderMover.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSlider.java
//   source/shared/common/src/main/java/org/geogebra/common/util/MyMath.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Locus(Q, P)` and `Locus(Q, slider)`: the path the point `Q` traces while
//! the point `P` runs along its path, or while a slider runs through its
//! interval.
//!
//! GeoGebra copies the part of the construction between the moving object
//! and `Q` into a macro construction and moves the copy (`AlgoLocusND`). This
//! kernel moves the object itself: it saves what sampling changes (the
//! moving object and the objects between it and `Q`), recomputes those
//! objects for each sample in dependency order, and puts everything back
//! afterwards, so no other object sees a sample.
//!
//! The samples are taken as upstream takes them: a parameter runs over the
//! path with a step that halves while the next point of `Q` is too far from
//! the last one and doubles otherwise (`PathMoverGeneric`), and a point is
//! joined to the one before it only when it is close (`lineTo`), so a jump
//! or an undefined stretch of `Q` starts a new piece (`moveTo`). "Close" and
//! "too far" are measured in pixels of the graphics view. Upstream reads the
//! view the locus is shown in. A construction uses the reference headless
//! window until the app supplies its own with [`Construction::set_locus_view`].
//! Upstream also stops sampling when one update of the
//! construction takes longer than 500 ms (`MAX_TIME_FOR_ONE_STEP`); a time
//! limit would make the points depend on the machine, so it is left out, and
//! the kernel instead limits total sampling work, as well as the number
//! of points and steps.
//!
//! A locus does not follow its moving object: upstream leaves it out of the
//! inputs it updates from (`setInputOutput`), so dragging `P` keeps the old
//! points, which start and end at `Q` for the position `P` had when the
//! locus was last computed. It is recomputed when its path or a free object
//! that `Q` depends on changes ([`reads`]).

use crate::algo::calculus::{CalculusDef, Sum};
use crate::algo::conic_nd::ConicType;
use crate::algo::path::{self, inf_function, inverse_inf_function, Geom, PathDef, PathState};
use crate::algo::point::PointDef;
use crate::algo::{Group, Parents, NUMBER_OR_ANGLE, POINT};
use crate::expr::fraction::FunctionFraction;
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// `PathMover.MIN_STEPS`.
const MIN_STEPS: usize = 128;
/// `PathMover.STEP_DECREASE_FACTOR`.
const STEP_DECREASE_FACTOR: f64 = 0.5;
/// `PathMover.STEP_INCREASE_FACTOR`.
const STEP_INCREASE_FACTOR: f64 = 2.0;
/// `PathMover.MIN_STEP_WIDTH`.
const MIN_STEP_WIDTH: f64 = 1e-8;
/// `PathMover.NEG_MIN_STEP_WIDTH`.
const NEG_MIN_STEP_WIDTH: f64 = -1e-8;
/// `PathMover.OPEN_BORDER_OFFSET`.
const OPEN_BORDER_OFFSET: f64 = 1e-5;
/// `PathMover.MAX_POINTS`.
const MAX_POINTS: usize = 10000;
/// Graphics window used by the reference harness.
pub(crate) const HEADLESS_VIEW: [f64; 6] = [-4.3, 11.700000000000001, -5.7, 6.3, 50.0, 50.0];
/// `AlgoLocusND.MAX_X_PIXEL_DIST` and `MAX_Y_PIXEL_DIST`.
const MAX_PIXEL_DIST: f64 = 5.0;

#[path = "locus/copy.rs"]
mod copy;
#[path = "locus/list_trace.rs"]
mod list_trace;
#[path = "locus/numeric.rs"]
mod numeric;
use copy::Place;
pub(crate) use copy::{CopyKey, LocusCopy};
use list_trace::TracePath;
pub(crate) use numeric::NumericLocus;

/// A locus command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LocusDef {
    /// A frozen copy of a locus and all its sampled points.
    Frozen,
    /// `Locus(Q, P)` with `P` a point on a path (`AlgoLocus`).
    Path {
        point: Id,
        mover: Id,
    },
    /// `Locus(Q, a)` with `a` a slider (`AlgoLocusSlider`).
    Slider {
        point: Id,
        slider: Id,
    },
    /// Integral curve of a slope function through a point.
    Ode {
        point: Id,
        source: Id,
    },
    /// A grid of line segments showing the slope at each sample.
    SlopeField(Id),
    /// `Hull(list, number)`: the convex hull of a list of points as a
    /// closed locus (`AlgoConvexHull`); the number is ignored.
    Hull(Id),
    Numeric(NumericLocus),
}

/// One point of a locus (`MyPoint`): drawn with a line from the point before
/// it when `line_to` is set, and starting a new piece otherwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocusPoint {
    pub x: f64,
    pub y: f64,
    pub line_to: bool,
}

/// The points of a locus (`GeoLocus`); empty when the locus is undefined.
#[derive(Clone, Debug, Default)]
pub struct LocusData {
    pub points: Arc<Vec<LocusPoint>>,
    pub defined: bool,
    bounds: Option<[f64; 4]>,
    macro_view: bool,
}

impl LocusData {
    /// The value of a copied locus, with no construction inputs.
    pub fn frozen_definition(&self) -> String {
        use std::fmt::Write as _;
        let mut out = format!("$frozenLocus({}", u8::from(self.defined));
        for point in self.points.iter() {
            let _ = write!(
                out,
                ", {}, {}, {}",
                point.x,
                point.y,
                u8::from(point.line_to)
            );
        }
        out.push(')');
        out
    }

    /// Bounds of the finite samples, in the order xmin, xmax, ymin, ymax.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        self.bounds
    }

    pub(crate) fn value(&self) -> Value {
        if self.defined {
            Value::Locus {
                len: u32::try_from(self.points.len()).unwrap_or(u32::MAX),
            }
        } else {
            Value::Undefined
        }
    }

    /// Bit equality of the points.
    fn same(&self, o: &LocusData) -> bool {
        let b = |a: f64, b: f64| a.to_bits() == b.to_bits();
        self.defined == o.defined
            && (Arc::ptr_eq(&self.points, &o.points)
                || self.points.len() == o.points.len()
                    && self
                        .points
                        .iter()
                        .zip(o.points.iter())
                        .all(|(p, q)| b(p.x, q.x) && b(p.y, q.y) && p.line_to == q.line_to))
    }
}

impl Construction {
    /// Checks the live inputs a graphics tool can use for a tracing locus.
    pub fn can_trace_locus(&self, point: Id, driver: Id) -> bool {
        let def = match self.kind(driver) {
            Kind::Point => LocusDef::Path {
                point,
                mover: driver,
            },
            Kind::Number | Kind::Angle => LocusDef::Slider {
                point,
                slider: driver,
            },
            _ => return false,
        };
        def.check(self).is_ok()
    }

    /// CmdLocus declines a nonfinite driver. On XML read the following
    /// locus element then creates a free, undefined object. Require the
    /// original parent relation even when the algorithm cannot be built.
    pub fn inactive_locus_driver(&self, point: Id, driver: Id) -> bool {
        self.kind(point) == Kind::Point
            && !on_path(self, point)
            && self.kind(driver).is_number()
            && !matches!(self.value(driver), Value::Number(v) if v.is_finite())
            && is_ancestor(self, driver, point)
    }

    /// The points of the locus `id`; `None` for any other object.
    pub fn locus(&self, id: Id) -> Option<&LocusData> {
        let id = self.conditional_source(id)?;
        if let Some((local, output)) = self.tool_source(id) {
            return local.locus(output);
        }
        if let Some(locus) = self.copied_locus(id) {
            return Some(locus);
        }
        match self.defs.get(id.0)? {
            Def::Locus(_) | Def::Discrete(_) => {
                self.locus_slot(id.0).map(|slot| &self.loci[slot].1)
            }
            _ => None,
        }
    }

    pub fn has_loci(&self) -> bool {
        !self.loci.is_empty()
    }

    /// The supplied sampling window and scales, with a second view that of
    /// both views. `None` uses the headless view.
    pub fn locus_view(&self) -> Option<[f64; 6]> {
        self.with_second_view(self.locus_view)
    }

    /// Sets the sampling window and cascades updates from the loci. The
    /// scales are in pixels per world unit. Coincident horizontal bounds let
    /// a transformed function use its default parameter interval.
    pub fn set_locus_view(
        &mut self,
        xmin: f64,
        xmax: f64,
        ymin: f64,
        ymax: f64,
        xscale: f64,
        yscale: f64,
    ) -> bool {
        let view = [xmin, xmax, ymin, ymax, xscale, yscale];
        let valid = view.iter().all(|v| v.is_finite())
            && xmax >= xmin
            && ymax > ymin
            && xscale > 0.0
            && yscale > 0.0;
        if !valid || self.locus_view == Some(view) {
            return false;
        }
        self.locus_view = Some(view);
        if self.view_state.is_none() {
            // Until set_view supplies the primary window, this is its scale.
            self.redraw_density_plots(false);
        }
        self.update_sampled();
        true
    }

    /// Recomputes what the sampling window decides.
    pub(super) fn update_sampled(&mut self) {
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.defs.len());
        for &(i, _) in &self.loci {
            if matches!(self.defs[i], Def::Locus(_)) {
                dirty.insert(i);
            }
        }
        for (i, def) in self.defs.iter().enumerate() {
            if matches!(def, Def::Point(point) if point.reads_view())
                || matches!(
                    def,
                    Def::Vector(crate::algo::vector::VectorDef::ApplyMatrix {
                        kind: Kind::Image,
                        ..
                    }) | Def::Transform(crate::algo::transform::TransformDef::Dilate {
                        kind: Kind::Image,
                        ..
                    }) | Def::Calculus(CalculusDef::Sum {
                        sum: Sum::Lower | Sum::Upper,
                        ..
                    })
                )
                || self.view_state.is_none()
                    && matches!(
                        def,
                        Def::Vector(crate::algo::vector::VectorDef::ApplyMatrix {
                            kind: Kind::Function,
                            ..
                        })
                    )
                // As in update_view_readers, a plot attached to a drawable
                // moves its dots without recomputing the frequency list.
                || self.view_state.is_none()
                    && matches!(def, Def::Chart(chart) if chart.reads_view(self))
                    && self.chart(Id(i)).is_none_or(|chart| chart.dot_views.is_none())
                || matches!(def, Def::Analysis(analysis) if analysis.uses_view())
                || self.tool_reads_view(*def)
            {
                dirty.insert(i);
            }
        }
        // The callers count the moves that recalculate the loci.
        self.resample_loci(dirty);
    }

    /// The graphics window the view-dependent objects read.
    pub fn view(&self) -> [f64; 6] {
        self.view_state.or(self.locus_view).unwrap_or(HEADLESS_VIEW)
    }

    /// The first graphics window as the paths of the implicit curves are
    /// traced in it.
    pub(crate) fn trace_view(&self) -> [f64; 6] {
        self.shown_view().unwrap_or(HEADLESS_VIEW)
    }

    /// Lets the construction that replaces this one be read in `window`, as a
    /// state that was stored in it, instead of the shown window.
    pub fn replay_in(&mut self, window: Option<[f64; 6]>) {
        self.replay_window = window;
    }

    /// The first graphics window. The app publishes the one of the loci only
    /// while there are any.
    pub fn shown_view(&self) -> Option<[f64; 6]> {
        let (first, second) = if self.has_loci() {
            (self.locus_view, self.view_state)
        } else {
            (self.view_state, self.locus_view)
        };
        first.or(second).or(self.replayed_view)
    }

    /// Sets the window the view-dependent objects read (`Corner`,
    /// `AxisStepX`, `AxisStepY`) and recomputes them, as GeoGebra's
    /// `euclidianViewUpdate` does on every view change. Returns whether any
    /// view readers needed an update. Loci follow their own sampling window.
    pub fn set_view(
        &mut self,
        xmin: f64,
        xmax: f64,
        ymin: f64,
        ymax: f64,
        xscale: f64,
        yscale: f64,
    ) -> bool {
        let view = [xmin, xmax, ymin, ymax, xscale, yscale];
        let valid = view.iter().all(|v| v.is_finite())
            && xmax > xmin
            && ymax > ymin
            && xscale > 0.0
            && yscale > 0.0;
        if !valid || self.view_state == Some(view) {
            return false;
        }
        let changed = self.view() != view;
        self.view_state = Some(view);
        changed && (self.redraw_density_plots(false) | self.update_primary_view_readers())
    }

    /// Recomputes the objects that read a graphics window; `false` without
    /// any.
    pub(crate) fn update_view_readers(&mut self) -> bool {
        if self.view_readers.is_empty() {
            return false;
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.fit(self.defs.len());
        for &i in &self.view_readers {
            if self
                .chart(Id(i))
                .is_some_and(|chart| chart.dot_views.is_some())
            {
                continue;
            }
            dirty.insert(i);
        }
        self.propagate_dirty(dirty, 0);
        true
    }

    pub(crate) fn add_frozen_locus(&mut self, label: &str, values: &[f64]) -> Result<Id, String> {
        let Some((&defined, points)) = values.split_first() else {
            return Err("a saved locus needs its defined flag".into());
        };
        let (triples, remainder) = points.as_chunks::<3>();
        if !remainder.is_empty() || triples.len() as u64 > crate::expr::MAX_ELEMENTS {
            return Err("invalid saved locus point count".into());
        }
        let mut data = locus_from_points(
            triples
                .iter()
                .map(|&[x, y, line_to]| LocusPoint {
                    x,
                    y,
                    line_to: line_to != 0.0,
                })
                .collect(),
        );
        data.defined = defined != 0.0;
        let id = self
            .add(label, Def::Locus(LocusDef::Frozen))
            .map_err(|e| e.to_string())?;
        let slot = self.locus_slot(id.0).expect("locus record was just added");
        self.values[id.0] = data.value();
        self.loci[slot].1 = data;
        Ok(id)
    }

    pub(super) fn store_locus(&mut self, id: Id, data: LocusData) -> Value {
        let value = data.value();
        self.loci.push((id.0, data));
        value
    }

    fn locus_slot(&self, i: usize) -> Option<usize> {
        self.loci.binary_search_by_key(&i, |&(owner, _)| owner).ok()
    }

    /// Recomputes the points of the locus `i`; tells whether its children
    /// must follow: whether the points changed, bit for bit.
    #[inline(never)]
    pub(super) fn update_locus(
        &mut self,
        i: usize,
        record: impl FnOnce(&mut Self) -> LocusData,
    ) -> bool {
        let Some(slot) = self.locus_slot(i) else {
            return false;
        };
        let new = record(self);
        if new.same(&self.loci[slot].1) {
            return false;
        }
        self.values[i] = new.value();
        self.loci[slot].1 = new;
        true
    }
}

/// Whether `id` is a point made by `Point(path)` or `Point(path, t)`
/// (`GeoPointND.getPath() != null`).
fn on_path(c: &Construction, id: Id) -> bool {
    matches!(
        c.def(id),
        Def::Path(PathDef::On { .. } | PathDef::OnParam { .. })
    )
}

/// The path of a point on a path.
pub(crate) fn path_of(c: &Construction, id: Id) -> Option<Id> {
    match c.def(id) {
        Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) => Some(path),
        _ => None,
    }
}

/// Every object `q` depends on, `q` excluded, as flags by index
/// (`GeoElement.getAllPredecessors`).
fn ancestors(c: &Construction, q: Id, follow_slider_bounds: bool) -> Vec<bool> {
    let mut seen = vec![false; c.predecessor_storage_len(q)];
    let mut stack = vec![q];
    while let Some(id) = stack.pop() {
        // Interval listeners change the slider's value separately from the
        // value dependencies that a slider locus uses for invalidation.
        if !follow_slider_bounds && c.def(id).free_scalar().is_some() {
            continue;
        }
        for parent in c.reads(id) {
            if parent.0 < seen.len() && !seen[parent.0] {
                seen[parent.0] = true;
                stack.push(parent);
            }
        }
    }
    seen
}

/// `GeoElement.isParentOf`: whether `b` depends on `a`. An endpoint is no
/// parent of its slider (`GeoNumeric.minMaxListeners`).
fn is_ancestor(c: &Construction, a: Id, b: Id) -> bool {
    c.evaluation_rank(a) < c.evaluation_rank(b) && ancestors(c, b, false)[a.0]
}

/// `isPointerChangeable`: a free object, or a point that can be moved on a
/// path or in a region.
fn pointer_changeable(c: &Construction, id: Id) -> bool {
    let def = c.def(id);
    def.is_free()
        || matches!(
            def,
            Def::Path(PathDef::On { .. } | PathDef::InRegion { .. })
        )
}

/// The objects a locus is recomputed from (`setEfficientDependencies`): for
/// `Locus(Q, P)` the path of `P` and every object `Q` depends on that the
/// pointer can change, except `P` itself; for a slider, every free object
/// `Q` depends on (`isChangeable`), so moving a point on a path that `Q`
/// depends on does not recompute it.
pub(crate) fn reads(c: &Construction, d: LocusDef) -> Vec<Id> {
    let point = match d {
        LocusDef::Frozen => return Vec::new(),
        LocusDef::Ode { point, source } => {
            let mut ids = vec![source, point];
            if let Some(function) = slope_source(c.def(source)) {
                ids.push(function);
            }
            return ids;
        }
        LocusDef::SlopeField(source) => return vec![source],
        LocusDef::Hull(list) => return vec![list],
        LocusDef::Numeric(def) => return def.inputs().collect(),
        LocusDef::Slider { point, .. } | LocusDef::Path { point, .. } => point,
    };
    if point.0 >= c.len() {
        return Vec::new();
    }
    let mut ids = Vec::new();
    if let LocusDef::Path { mover, .. } = d {
        ids.extend(path_of(c, mover));
    }
    for (i, &is) in ancestors(c, point, !matches!(d, LocusDef::Slider { .. }))
        .iter()
        .enumerate()
    {
        let id = Id(i);
        let reads = match d {
            LocusDef::Path { mover, .. } => id != mover && pointer_changeable(c, id),
            LocusDef::Slider { .. } => c.def(id).is_free(),
            LocusDef::Frozen
            | LocusDef::Ode { .. }
            | LocusDef::SlopeField(_)
            | LocusDef::Hull(_)
            | LocusDef::Numeric(_) => unreachable!(),
        };
        if is && reads {
            ids.push(id);
        }
    }
    ids
}

/// The objects that depend on `mover` and that `q` depends on, `q`
/// included, in dependency order: what a sample recomputes.
pub(crate) fn chain(c: &Construction, q: Id, mover: Id) -> Vec<usize> {
    let anc = ancestors(c, q, true);
    let mut desc = vec![false; anc.len()];
    let last = c.evaluation_rank(q);
    let mut stack = vec![mover];
    while let Some(id) = stack.pop() {
        for child in c.children(id) {
            if c.evaluation_rank(child) <= last && !desc[child.0] {
                desc[child.0] = true;
                stack.push(child);
            }
        }
    }
    (0..=last)
        .map(|rank| c.evaluation_id(rank))
        .filter(|&i| desc[i] && (anc[i] || i == q.0))
        .collect()
}

/// `AlgoLocusND.validLocus`: no point between `P` and `Q` is put on a path
/// or in a region by the construction itself.
fn valid(c: &Construction, chain: &[usize], q: Id) -> bool {
    chain.iter().all(|&i| {
        i == q.0
            || !matches!(
                c.def(Id(i)),
                Def::Path(PathDef::On { .. } | PathDef::OnParam { .. } | PathDef::InRegion { .. })
            )
    })
}

/// `Path.isClosedPath`: a full circle or ellipse, a polygon, and a polyline
/// that starts and ends at the same point object.
fn is_closed(c: &Construction, path: Option<Id>, g: &Geom<'_>) -> bool {
    match g {
        Geom::Conic(d) => matches!(d.ty, ConicType::Circle | ConicType::Ellipse),
        Geom::Polygon { .. } => true,
        Geom::PolyLine { .. } => path.is_some_and(|path| {
            let ids: Vec<Id> = c.inputs(path).collect();
            ids.len() > 1 && ids.first() == ids.last()
        }),
        // `GeoLocusND.isClosedPath`: the first and the last point are equal
        // (`MyPoint.isEqual`)
        Geom::Locus { points, .. } => ends_equal(points),
        Geom::Implicit { points, .. } => ends_equal(points),
        Geom::List { order, .. } => order.is_some(),
        _ => false,
    }
}

fn ends_equal(points: &[LocusPoint]) -> bool {
    match (points.first(), points.last()) {
        (Some(a), Some(b)) => {
            let eq = |u: f64, v: f64| u == v || (u - v).abs() < crate::tol::MIN_PRECISION;
            eq(a.x, b.x) && eq(a.y, b.y)
        }
        _ => false,
    }
}

/// What sampling changes, saved to be put back.
pub(crate) struct Saved {
    values: Vec<(usize, Value)>,
    defs: Vec<(usize, Def)>,
    paths: Vec<(usize, PathState)>,
    closest_angles: BTreeMap<usize, f64>,
    bisectors: Vec<(usize, Option<(f64, f64)>)>,
    tangents: BTreeMap<usize, super::TangentState>,
    replay: bool,
    text_boxes: Vec<(usize, crate::kernel::text::TextBox)>,
    conics: Vec<(usize, crate::algo::conic_nd::ConicData)>,
    arcs: Vec<(usize, crate::algo::arc::ArcData)>,
    discrete: Vec<(usize, LocusData)>,
    walks: Vec<(usize, crate::algo::walk::WalkData)>,
    /// The object, its expression and the result to put back.
    expressions: Vec<(usize, crate::expr::ExprDef, crate::expr::SavedResult)>,
    inequality_helpers: BTreeMap<Id, Option<crate::expr::inequality::Helpers>>,
    inequality_helpers_changed: bool,
}

impl Saved {
    pub(crate) fn of(c: &Construction, ids: &[usize]) -> Self {
        let mut s = Saved {
            values: Vec::with_capacity(ids.len()),
            defs: Vec::with_capacity(ids.len()),
            paths: Vec::new(),
            closest_angles: BTreeMap::new(),
            bisectors: Vec::new(),
            tangents: BTreeMap::new(),
            replay: c.last_update_requires_replay,
            text_boxes: Vec::new(),
            conics: Vec::new(),
            arcs: Vec::new(),
            discrete: Vec::new(),
            walks: Vec::new(),
            expressions: Vec::new(),
            inequality_helpers: BTreeMap::new(),
            inequality_helpers_changed: c.inequality_helpers.changed(),
        };
        for &i in ids {
            let def = c.defs[i];
            let value = if def.kind() == Kind::Point {
                c.stored_value(Id(i))
            } else {
                c.values[i]
            };
            s.values.push((i, value));
            s.defs.push((i, def));
            // Both tangent outputs read the same contact points. The helper
            // can belong to a sibling outside the sampled chain.
            if super::TangentDef::of(def).is_some() {
                if let Some(slot) = c.tangent_slot(i) {
                    let helper = c.tangent_outputs[slot].helper;
                    s.tangents
                        .entry(helper)
                        .or_insert(c.tangent_outputs[helper].state);
                }
            }
            if matches!(def, Def::Lines(super::LineDef::AngleBisectorLines { .. })) {
                s.bisectors
                    .push((i, c.hidden_bisector_normals.get(&i).copied()));
            }
            if let Some(&angle) = c.closest_path_parameters.get(&i) {
                s.closest_angles.insert(i, angle);
            }
            if let Some(&drawn) = c.text_boxes.get(&i) {
                s.text_boxes.push((i, drawn));
            }
            if let Def::Point(PointDef::InequalityVertex { owner, .. }) = c.defs[i] {
                s.inequality_helpers
                    .entry(owner)
                    .or_insert_with(|| c.inequality_helpers.history(owner));
            }
            if let Some(slot) = c.path_slot(i) {
                s.paths.push((slot, c.paths[slot].1));
            }
            if let Some(slot) = c.conic_slot(i) {
                s.conics.push((slot, c.conics[slot].1));
            }
            if let Some(slot) = c.arc_slot(i) {
                s.arcs.push((slot, c.arcs[slot].1));
            }
            if matches!(c.defs[i], Def::Discrete(_)) {
                let slot = c.locus_slot(i).expect("recorded discrete locus");
                s.discrete.push((slot, c.loci[slot].1.clone()));
            }
            if matches!(c.defs[i], Def::Walk(_)) {
                if let Some(walk) = c.walk(Id(i)) {
                    s.walks.push((i, walk.clone()));
                }
            }
        }
        s
    }

    pub(crate) fn with_expression_results(c: &Construction, ids: &[usize]) -> Option<Self> {
        let mut expressions = Vec::new();
        for &i in ids {
            if let Def::Expr(d) = c.defs[i] {
                expressions.push((i, d, crate::expr::SavedResult::of(c, d)?));
            }
        }
        let mut saved = Self::of(c, ids);
        saved.expressions = expressions;
        Some(saved)
    }

    fn restore_values(
        c: &mut Construction,
        values: &[(usize, Value)],
        closest_angles: &BTreeMap<usize, f64>,
    ) {
        for &(i, value) in values {
            c.values[i] = if c.defs[i].kind() == Kind::Point {
                c.store_point_coordinates(i, value)
            } else {
                value
            };
            if let Def::Point(PointDef::Closest { .. }) = c.defs[i] {
                if let Some(&angle) = closest_angles.get(&i) {
                    c.closest_path_parameters.insert(i, angle);
                } else {
                    c.closest_path_parameters.remove(&i);
                }
            }
        }
    }

    /// Puts the saved state back. Expressions with snapshots keep the
    /// original slots, raw result and retained list state even if sampling
    /// ran out of work. Other records can refresh from the restored inputs,
    /// after which the saved values and geometry are reinstated.
    pub(crate) fn restore(self, c: &mut Construction, chain: &[usize]) {
        for (helper, state) in self.tangents {
            c.tangent_outputs[helper].state = state;
        }
        for &(i, def) in &self.defs {
            c.defs[i] = def;
        }
        for &(slot, st) in &self.paths {
            c.paths[slot].1 = st;
        }
        Self::restore_values(c, &self.values, &self.closest_angles);
        c.text_boxes.extend(self.text_boxes.iter().copied());
        for (slot, data) in self.discrete {
            c.loci[slot].1 = data;
        }
        // Each output's saved value is already back. Recomputing it could
        // choose a helper using the temporary history of a sample.
        if !self.inequality_helpers.is_empty() {
            c.inequality_helpers
                .restore_changed(self.inequality_helpers_changed);
            for (owner, history) in self.inequality_helpers {
                c.inequality_helpers.restore_history(owner, history);
                c.function_roots.remove_inequality(owner);
            }
        }
        let restored_expressions = !self.expressions.is_empty();
        for (i, def, result) in self.expressions {
            result.restore(c, Id(i), def);
        }
        for &i in chain {
            let refresh = match c.defs[i] {
                Def::Expr(_) => !restored_expressions,
                Def::Discrete(_)
                | Def::Number(_)
                | Def::Point(PointDef::InequalityVertex { .. }) => false,
                _ => true,
            };
            if refresh {
                recompute(c, i);
            }
        }
        Self::restore_values(c, &self.values, &self.closest_angles);
        c.text_boxes.extend(self.text_boxes.iter().copied());
        c.last_update_requires_replay = self.replay;
        for (i, normal) in self.bisectors {
            if let Some(normal) = normal {
                c.hidden_bisector_normals.insert(i, normal);
            } else {
                c.hidden_bisector_normals.remove(&i);
            }
        }
        for (slot, st) in self.paths {
            c.paths[slot].1 = st;
        }
        for (slot, r) in self.conics {
            c.conics[slot].1 = r;
        }
        for (slot, r) in self.arcs {
            c.arcs[slot].1 = r;
        }
        for (i, walk) in self.walks {
            c.set_walk(Id(i), walk);
        }
        c.images.clear_frames();
    }
}

/// The live cascade shared by optimizers affected by a trial. Each active
/// search cascades from its own mover, with a guard for each optimizer.
pub(crate) struct OptimizerCascade {
    descendants: BTreeMap<Id, Vec<usize>>,
    running: Vec<(Id, Id)>,
    remaining: [usize; Self::MAX_DEPTH],
    end: u64,
    exhausted: bool,
    refused_work: bool,
}

impl OptimizerCascade {
    const MAX_DEPTH: usize = 8;
    // Count actual recomputations at each depth. Running optimizers
    // return immediately in AlgoOptimize and consume no search visits.
    const MAX_VISITS_PER_DEPTH: usize = 1_000_000;

    pub(crate) fn new(c: &Construction, owner: Id, mover: Id, objective: Id) -> Option<Self> {
        const MAX_EDGES: usize = 16_384;
        let has_peer = c
            .children(mover)
            .take(MAX_EDGES)
            .any(|id| id != owner && matches!(c.def(id), Def::Optimize(_)));
        // A search in the objective's chain needs its own mover cascade
        // while the outer trial is still in effect.
        let has_nested = !has_peer
            && !c.optimizers.is_empty()
            && chain(c, objective, mover)
                .into_iter()
                .any(|i| matches!(c.defs[i], Def::Optimize(d) if d.updates_construction(c)));
        // Restoring a mover can put a projection back at infinity. The
        // final live cascade then uses the last angle from the search.
        if !has_peer
            && !has_nested
            && (c.homogeneous_points.is_empty()
                || !chain(c, objective, mover).into_iter().any(|i| {
                    matches!(
                        c.defs[i],
                        Def::Point(PointDef::Closest { path, point })
                            if c.point_at_infinity(point).is_some()
                                && crate::algo::point::circle_geometry(c, path).is_some()
                    )
                }))
        {
            return None;
        }

        let mut descendants = BTreeMap::new();
        let mut movers = vec![mover];
        let mut remaining = MAX_EDGES;
        let mut exhausted = false;
        while let Some(mover) = movers.pop() {
            if descendants.contains_key(&mover) {
                continue;
            }
            let mut seen = std::collections::HashSet::new();
            let mut pending = vec![mover];
            while let Some(id) = pending.pop() {
                let Some(left) = remaining.checked_sub(c.child_count(id)) else {
                    exhausted = true;
                    break;
                };
                remaining = left;
                for child in c.children(id).filter(|&child| seen.insert(child.0)) {
                    pending.push(child);
                    if let Def::Optimize(d) = c.def(child) {
                        if child != owner {
                            movers.push(d.independent);
                        }
                    }
                }
            }
            if exhausted {
                break;
            }
            let mut children: Vec<_> = seen.into_iter().collect();
            children.sort_unstable_by_key(|&i| c.evaluation_rank(Id(i)));
            descendants.insert(mover, children);
        }
        Some(Self {
            descendants,
            running: Vec::new(),
            remaining: [Self::MAX_VISITS_PER_DEPTH; Self::MAX_DEPTH],
            end: crate::expr::work_done()
                .saturating_add(crate::expr::MAX_EVALUATION_WORK)
                .min(crate::expr::work_deadline()),
            exhausted,
            refused_work: false,
        })
    }

    pub(crate) fn run(
        &mut self,
        c: &mut Construction,
        owner: Id,
        def: crate::algo::optimize::OptimizeDef,
    ) -> Value {
        if self.exhausted {
            return Value::Undefined;
        }
        let mut ids: Vec<_> = self.descendants.values().flatten().copied().collect();
        ids.extend(self.descendants.keys().map(|mover| mover.0));
        ids.sort_unstable_by_key(|&i| c.evaluation_rank(Id(i)));
        ids.dedup();
        crate::expr::with_work_deadline(self.end, || {
            if !crate::expr::reserve_work(2 * ids.len() as u64) {
                return Value::Undefined;
            }
            let Some(saved) = Saved::with_expression_results(c, &ids) else {
                return Value::Undefined;
            };
            self.running.push((owner, def.independent));
            let result = crate::algo::optimize::search(c, def, Some(self));
            self.running.pop();
            if self.exhausted {
                saved.restore(c, &[]);
                // The optimum may already have been found when the final
                // update of the restored mover refused a bulk charge.
                if !self.refused_work {
                    return Value::Undefined;
                }
            }
            result
        })
    }

    pub(crate) fn set_result(&self, c: &mut Construction, value: Value) {
        let &(owner, _) = self.running.last().expect("active optimizer");
        if let Some(slot) = c.values.get_mut(owner.0) {
            *slot = value;
        }
    }

    pub(crate) fn update(&mut self, c: &mut Construction, restore: bool) -> bool {
        if self.exhausted || crate::expr::work_done() >= self.end {
            self.exhausted = true;
            return false;
        }
        let refusals = crate::expr::shared_work_refusals();
        let depth = self.running.len() - 1;
        let (_, mover) = self.running[depth];
        if restore {
            recompute(c, mover.0);
        }
        for index in 0..self.descendants[&mover].len() {
            let i = self.descendants[&mover][index];
            let def = c.defs[i];
            if matches!(def, Def::Optimize(_))
                && (self.running.iter().any(|&(owner, _)| owner == Id(i))
                    || c.optimizer_final_update
                        .is_some_and(|(owner, _)| owner == Id(i)))
            {
                continue;
            }
            let Some(left) = self.remaining[depth].checked_sub(1) else {
                self.exhausted = true;
                break;
            };
            self.remaining[depth] = left;
            if crate::expr::work_done() >= self.end {
                self.exhausted = true;
                break;
            }
            crate::expr::charge(1);
            if let Def::Optimize(def) = def {
                if self.running.len() == Self::MAX_DEPTH {
                    self.exhausted = true;
                    break;
                }
                self.running.push((Id(i), def.independent));
                c.values[i] = crate::algo::optimize::search(c, def, Some(self));
                self.running.pop();
                if self.exhausted {
                    break;
                }
            } else if !matches!(def, Def::Prove(_) | Def::ImplicitCurve(_)) {
                recompute(c, i);
            }
            if crate::expr::shared_work_refusals() != refusals {
                self.refused_work = true;
                self.exhausted = true;
                break;
            }
        }
        self.exhausted |= crate::expr::work_done() >= self.end;
        !self.exhausted
    }
}

/// Recomputes object `i` from its parents, as an update does.
pub(crate) fn recompute(c: &mut Construction, i: usize) {
    let def = c.defs[i];
    if def.kind() == Kind::Image {
        c.images.forget_frame(Id(i));
    }
    match def {
        Def::ToolOutput {
            invocation, output, ..
        } => {
            let epoch = c.begin_tool_update();
            c.update_tool_output(Id(i), invocation, output, epoch);
        }
        Def::Expr(d) => {
            c.update_expr(i, d);
        }
        Def::Number(_) if c.slider_bound_parents(Id(i)).next().is_some() => {
            c.update_slider_bounds(Id(i));
        }
        Def::GeneralConic(d) => {
            c.update_conic(i, d, false);
        }
        Def::Path(d) if d.has_state() => {
            c.update_path(i, d);
        }
        Def::Arc(d) if d.has_record() => {
            c.update_arc(i, d, false);
        }
        // A walk recomputes its elements for each value of its variables,
        // also when a locus chain reads it.
        Def::Walk(d) => {
            c.update_walk(Id(i), d);
        }
        // the tree of a function a command made (`Sequence(Derivative(x^k), ...)`)
        Def::Calculus(d) if d.has_record() => {
            c.update_calculus(i, &d);
        }
        // a locus is never between a moving object and the point of a locus
        Def::Locus(_) => {}
        // The locus copy and an isolated optimizer keep existing optima.
        // A shared optimizer cascade handles this definition separately.
        Def::Optimize(_) => {}
        Def::Discrete(d) => {
            c.update_locus(i, |c| d.record(c, c.locus(Id(i))));
        }
        Def::Analysis(_) => {
            c.analysis.clear();
            c.values[i] = c.compute(def, i);
        }
        _ => {
            let value = match def {
                Def::Point(PointDef::Closest { path, point }) => {
                    c.closest_point(i, path, point, false)
                }
                Def::Lines(
                    super::LineDef::AngleBisectorPoints { .. }
                    | super::LineDef::AngleBisectorLines { .. },
                ) if c.continuous() => c.update_bisector(i, def),
                _ => c.compute(def, i),
            };
            c.values[i] = if def.kind() == Kind::Point {
                c.store_point_coordinates(i, value)
            } else {
                value
            };
        }
    }
}

/// The points of a locus for the current construction. `owner` is the locus
/// object being computed: a line whose start it freezes remembers it, so a
/// rebuild that drops this entry knows what it has to place itself.
pub(crate) fn record(c: &mut Construction, d: LocusDef, owner: Id) -> LocusData {
    // The reference samples a copy of the construction: the remembered
    // states of the live objects stay as they were, and the copy keeps its
    // own between updates.
    let live = c.analysis.enter_copy(c, owner.0);
    let end = crate::expr::work_done().saturating_add(crate::expr::MAX_EVALUATION_WORK);
    let macro_view = uses_macro_view(c, owner);
    let mut data = match d {
        LocusDef::Path { .. } | LocusDef::Slider { .. } => {
            crate::expr::with_work_deadline(end, || record_samples(c, d, owner))
        }
        _ => record_samples(c, d, owner),
    };
    data.macro_view = macro_view;
    c.analysis.leave_copy(owner.0, live);
    data
}

fn uses_macro_view(c: &Construction, owner: Id) -> bool {
    c.tool_depth() > 0
        || c.locus_slot(owner.0)
            .is_some_and(|slot| c.loci[slot].1.macro_view)
}

fn record_samples(c: &mut Construction, d: LocusDef, owner: Id) -> LocusData {
    match d {
        LocusDef::Frozen => LocusData::default(),
        LocusDef::Path { point, mover } => record_path(c, point, mover, owner),
        LocusDef::Slider { point, slider } => record_slider(c, point, slider, owner),
        LocusDef::Ode { point, source } => record_ode(c, point, source),
        LocusDef::SlopeField(source) => record_slope_field(c, source, None, None, None),
        LocusDef::Hull(list) => crate::algo::discrete::DiscreteDef::Points {
            graph: crate::algo::discrete::PointGraph::Hull,
            list,
        }
        .record(c, None),
        LocusDef::Numeric(d) => d.record(c),
    }
}

fn slope_source(def: Def) -> Option<Id> {
    match def {
        Def::Locus(LocusDef::SlopeField(function)) => Some(function),
        Def::Locus(LocusDef::Numeric(d)) => d.slope_source(),
        _ => None,
    }
}

// AlgoIntegralODE uses classical Runge-Kutta with step 0.02 and integrates
// the numerator and denominator in both time directions for 20 units.
fn record_ode(c: &Construction, point: Id, source: Id) -> LocusData {
    let function = slope_source(c.def(source)).unwrap_or(source);
    let (Some((x, y)), Some(function)) = (c.point(point), FunctionFraction::new(c, function))
    else {
        return LocusData::default();
    };
    let mut points = Vec::with_capacity(2004);
    for direction in [1.0, -1.0] {
        let (mut x, mut y) = (x, y);
        let mut time: f64 = 0.0;
        let end = 20.0 * direction;
        points.push(LocusPoint {
            x,
            y,
            line_to: false,
        });
        for _ in 0..1001 {
            let remaining = end - time;
            let last = remaining.abs() <= 0.02;
            let h = if last { remaining } else { direction * 0.02 };
            let (dy1, dx1) = function.evaluate(x, y);
            let (dy2, dx2) = function.evaluate(x + h * dx1 / 2.0, y + h * dy1 / 2.0);
            let (dy3, dx3) = function.evaluate(x + h * dx2 / 2.0, y + h * dy2 / 2.0);
            let (dy4, dx4) = function.evaluate(x + h * dx3, y + h * dy3);
            x += h * (dx1 + 2.0 * dx2 + 2.0 * dx3 + dx4) / 6.0;
            y += h * (dy1 + 2.0 * dy2 + 2.0 * dy3 + dy4) / 6.0;
            points.push(LocusPoint {
                x,
                y,
                line_to: true,
            });
            time += h;
            if last {
                break;
            }
        }
    }
    locus_from_points(points)
}

fn record_slope_field(
    c: &Construction,
    source: Id,
    count: Option<f64>,
    length_ratio: Option<f64>,
    bounds: Option<[f64; 4]>,
) -> LocusData {
    let Some(function) = FunctionFraction::new(c, source) else {
        return LocusData::default();
    };
    let [xmin, xmax, ymin, ymax, xs, ys] = c.locus_view().unwrap_or(HEADLESS_VIEW);
    let [xmin, xmax, ymin, ymax] = bounds.unwrap_or([xmin, xmax, ymin, ymax]);
    if !(xmin < xmax && ymin < ymax) {
        return locus_from_points(Vec::new());
    }
    let ratio = ys / xs;
    let divisions = count.map_or(39, |n| (n - 1.0) as i32);
    let divisions = if (2..=100).contains(&divisions) {
        divisions
    } else {
        39
    };
    let x_step = (xmax - xmin) / f64::from(divisions);
    let y_step = (ymax - ymin) / f64::from(divisions);
    let factor = length_ratio
        .filter(|n| (0.0..=1.0).contains(n))
        .unwrap_or(0.5);
    let length = x_step.min(y_step * ratio) * factor * 0.5;
    let mut points = Vec::with_capacity((2 * (divisions + 1).pow(2)) as usize);
    let mut x = xmin;
    for _ in 0..=divisions {
        let mut y = ymin;
        for _ in 0..=divisions {
            if function.exhausted() {
                return LocusData::default();
            }
            let (dy, dx) = function.evaluate(x, y);
            let scaled = dy * ratio;
            let norm = (dx * dx + scaled * scaled).sqrt();
            let (dx, dy) = if dx.abs() < crate::tol::STANDARD_PRECISION
                && dy.abs() < crate::tol::STANDARD_PRECISION
            {
                (0.0, 0.0)
            } else {
                (dx * length / norm, dy * length / norm)
            };
            points.push(LocusPoint {
                x: x - dx,
                y: y - dy,
                line_to: false,
            });
            points.push(LocusPoint {
                x: x + dx,
                y: y + dy,
                line_to: true,
            });
            y += y_step;
        }
        x += x_step;
    }
    locus_from_points(points)
}

/// `AlgoLocusND.compute` for `Locus(Q, P)`.
fn record_path(c: &mut Construction, q: Id, p: Id, owner: Id) -> LocusData {
    let (Def::Path(def), Some(path), Some(state)) = (c.def(p), path_of(c, p), c.path_state(p))
    else {
        return LocusData::default();
    };
    let chain = chain(c, q, p);
    if !state.is_defined() || !path::geom(c, path).is_defined() || !valid(c, &chain, q) {
        return LocusData::default();
    }
    let mut trace = PathTrace {
        q,
        p,
        owner,
        def,
        state,
        chain: &chain,
        part: 0,
    };
    let path = TracePath::new(path);
    if c.list_paths.samples_independently(owner) {
        list_trace::record(c, &mut trace, path)
    } else {
        trace.sample(c, &path, MIN_STEPS)
    }
}

struct PathTrace<'a> {
    q: Id,
    p: Id,
    owner: Id,
    def: PathDef,
    state: PathState,
    chain: &'a [usize],
    /// The number of the list element that is sampled, zero without one.
    part: usize,
}

impl PathTrace<'_> {
    fn sample(&self, c: &mut Construction, path: &TracePath, min_steps: usize) -> LocusData {
        let Self {
            q,
            p,
            owner,
            def,
            state,
            chain,
            part,
        } = *self;
        let (min, max, closed, on_points) = {
            let g = path.geometry(c);
            if !g.is_defined() {
                return LocusData::default();
            }
            let (min, max) = g.range();
            (min, max, is_closed(c, path.object(), &g), mover_points(&g))
        };
        let mut ids = chain.to_vec();
        ids.push(p.0);
        let Some(saved) = Saved::with_expression_results(c, &ids) else {
            return LocusData::default();
        };

        // `resetMacroConstruction`: the copy of P takes P's coordinates
        // (`GeoPoint.set`, which puts them on the path again), and
        // `updateConstruction` runs its `AlgoPointOnPath`.
        let mut st = state;
        {
            let g = path.geometry(c);
            let (x, y, z) = state.coords();
            st.set_coords_hom(&g, x, y, z);
        }
        // The macro keeps the original AlgoPointOnPath even when its copy
        // of P has been assigned a different path by AlgoLocusList.
        st = def.update(c, &st);
        let mut copy = PathCopy {
            id: p,
            path,
            st,
            on_points: on_points.clone(),
        };
        let key = (owner.0, part);
        let started = c.start_copy(key, chain, |c, place| {
            let mut copy = copy.clone();
            if let Some(Place::Path(last)) = place {
                copy.st = def.update(c, &last);
            }
            copy.apply(c);
        });
        if !started {
            saved.restore(c, chain);
            return LocusData::default();
        }
        // lines start at 0 rather than at an infinite end
        if !min.is_finite() && 0.0 < max {
            copy.st.set_t(0.0);
        } else {
            copy.st.set_t(min);
        }
        if let Some(id) = path.object() {
            path::freeze_line_start(c, id, owner);
        }
        let mut mover = Mover::new(copy.st.parameter(), min, max, closed, false, min_steps);
        if let Some(points) = on_points {
            mover.points = Some(LocusMoves {
                points,
                no_line_to: false,
                last_no_line_to: false,
            });
        }
        let mut begin = c.copy_begin(key).map(|place| {
            let mut begin = copy.clone();
            match place {
                Some(Place::Path(st)) => begin.st = st,
                _ => begin.st.set_undefined(),
            }
            begin
        });
        let owner = (part == 0).then_some(owner);
        let data = sample(c, (q, owner), chain, (&mut copy, &mut begin), mover, false);
        if let Some(begin) = begin {
            c.finish_copy(key, Place::Path(begin.st), Place::Path(copy.st));
        }
        saved.restore(c, chain);
        data
    }
}

/// `AlgoLocusSliderND.compute` for `Locus(Q, slider)`.
fn record_slider(c: &mut Construction, q: Id, a: Id, owner: Id) -> LocusData {
    let (Some((min, max)), Value::Number(live)) = (c.slider_interval(a), c.value(a)) else {
        return LocusData::default();
    };
    // An assigned infinity widens the interval without end: no step of the
    // mover reaches a defined value (`locus-sliderassign-015`).
    if !min.is_finite() || !max.is_finite() {
        return LocusData::default();
    }
    let mut chain = chain(c, q, a);
    // The macro construction reloads the spline with a fresh point array.
    // When that rejects its degree, the dependent point's algorithm fails
    // to load and only its saved coordinates are available to the copy.
    chain.retain(|&i| {
        !path_of(c, Id(i)).is_some_and(|path| c.analysis.spline_missing_on_copy(path))
    });
    let mut ids = chain.clone();
    ids.push(a.0);
    let Some(saved) = Saved::with_expression_results(c, &ids) else {
        return LocusData::default();
    };
    let mut copy = SliderCopy {
        id: a,
        min,
        max,
        value: min,
    };
    let key = (owner.0, 0);
    let started = c.start_copy(key, &chain, |c, place| {
        let mut copy = copy.clone();
        copy.value = match place {
            Some(Place::Number(last)) => last,
            _ => live,
        };
        copy.apply(c);
    });
    if !started {
        saved.restore(c, &chain);
        return LocusData::default();
    }
    let mover = Mover::new(min, min, max, false, true, MIN_STEPS);
    let mut begin = c.copy_begin(key).map(|place| {
        let mut begin = copy.clone();
        // the value of a new `GeoNumeric`
        let value = if let Some(Place::Number(value)) = place {
            value
        } else {
            0.0
        };
        begin.calc(c, value);
        begin
    });
    let data = sample(
        c,
        (q, Some(owner)),
        &chain,
        (&mut copy, &mut begin),
        mover,
        true,
    );
    if let Some(begin) = begin {
        c.finish_copy(key, Place::Number(begin.value), Place::Number(copy.value));
    }
    saved.restore(c, &chain);
    data
}

/// The copy of the moving object (`copyP`).
trait Moving: Clone {
    /// The parameter the cache of `Q` is keyed by.
    fn key(&self) -> f64;
    /// What `PathMover.init` reads.
    fn start_parameter(&self) -> f64;
    /// Writes the copy into the construction, without updating anything.
    fn apply(&self, c: &mut Construction);
    /// `calcPoint`: moves the copy to `param`.
    fn calc(&mut self, c: &Construction, param: f64);
    /// `copyP.set(startPPos)`.
    fn back_to(&mut self, c: &Construction, start: &Self);
}

#[derive(Clone)]
struct PathCopy<'a> {
    id: Id,
    path: &'a TracePath,
    st: PathState,
    /// The points of a locus path (`GeoLocus`, or the locus of an implicit
    /// curve), which `PathMoverLocus.calcPoint` places the copy between.
    on_points: Option<std::sync::Arc<[LocusPoint]>>,
}

/// The points `PathMoverLocus` moves along: those of a locus, and of the
/// locus of an implicit curve (`GeoImplicitCurve.createPathMover`).
fn mover_points(g: &Geom<'_>) -> Option<std::sync::Arc<[LocusPoint]>> {
    match g {
        Geom::Locus { points, .. } => Some(points.to_vec().into()),
        Geom::Implicit { points, .. } => Some(points.clone()),
        _ => None,
    }
}

pub(crate) fn sample_path_point(
    c: &mut Construction,
    id: Id,
    path: Id,
    state: PathState,
    parameter: f64,
) -> Value {
    let path = TracePath::new(path);
    let mut point = PathCopy {
        id,
        path: &path,
        st: state,
        on_points: None,
    };
    point.calc(c, parameter);
    point.apply(c);
    c.value(id)
}

/// [`sample_path_point`] on the conic record `record` instead of the
/// path's current geometry: a point on a circle that keeps its last record
/// while undefined is still placed on it (`GeoConicND.pathChanged` reads
/// the half axes and midpoint whatever `defined` says).
pub(crate) fn sample_path_point_on(
    c: &mut Construction,
    id: Id,
    record: crate::algo::conic_nd::ConicData,
    mut st: PathState,
    parameter: f64,
) -> Value {
    st.put_t(parameter);
    Geom::Conic(record).path_changed(&mut st);
    st.update_coords();
    if let Some(slot) = c.path_slot(id.0) {
        c.paths[slot].1 = st;
        c.values[id.0] = c.store_point_coordinates(id.0, PathDef::value(&st));
    }
    c.value(id)
}

impl Moving for PathCopy<'_> {
    fn key(&self) -> f64 {
        self.st.parameter()
    }

    fn start_parameter(&self) -> f64 {
        self.st.parameter()
    }

    fn apply(&self, c: &mut Construction) {
        if let Some(slot) = c.path_slot(self.id.0) {
            c.paths[slot].1 = self.st;
            c.values[self.id.0] = c.store_point_coordinates(self.id.0, PathDef::value(&self.st));
        }
    }

    fn calc(&mut self, c: &Construction, param: f64) {
        if let Some(points) = &self.on_points {
            // `PathMoverLocus.calcPoint`: between the two points around the
            // parameter, without `pathChanged`
            self.st.put_t(param);
            if points.is_empty() {
                self.st.set_undefined();
                return;
            }
            let last = points.len() as f64 - 1.0;
            let left = param.floor().max(0.0) as usize;
            let right = param.ceil().min(last) as usize;
            let (a, b) = (&points[left], &points[right]);
            let t1 = param - left as f64;
            let t2 = 1.0 - t1;
            self.st
                .set_coords_2d(t2 * a.x + t1 * b.x, t2 * a.y + t1 * b.y, 1.0);
            self.st.update_coords();
            return;
        }
        // `pp.t = param; path.pathChanged(p); p.updateCoords()`
        self.st.put_t(param);
        self.path.geometry(c).path_changed(&mut self.st);
        self.st.update_coords();
    }

    fn back_to(&mut self, c: &Construction, start: &Self) {
        // `GeoPoint.set` copies the path parameter, then `setCoords` puts
        // the coordinates on the path again
        self.st = start.st;
        let (x, y, z) = start.st.coords();
        self.st.set_coords_hom(&self.path.geometry(c), x, y, z);
    }
}

#[derive(Clone)]
struct SliderCopy {
    id: Id,
    min: f64,
    max: f64,
    value: f64,
}

impl Moving for SliderCopy {
    fn key(&self) -> f64 {
        self.value
    }

    fn start_parameter(&self) -> f64 {
        self.value
    }

    fn apply(&self, c: &mut Construction) {
        c.defs[self.id.0] = Def::Number(self.value);
        c.values[self.id.0] = Value::Number(self.value);
    }

    fn calc(&mut self, _c: &Construction, param: f64) {
        // `GeoNumeric.setValue` keeps the value in the interval
        self.value = if param.is_nan() {
            f64::NAN
        } else if param < self.min {
            self.min
        } else if param > self.max {
            self.max
        } else {
            param
        };
    }

    fn back_to(&mut self, _c: &Construction, start: &Self) {
        self.value = start.value;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Bounds {
    Fixed,
    Infinite,
    FixedInfinite,
    InfiniteFixed,
}

/// `PathMoverGeneric`, and `SliderMover` when `slider` is set.
struct Mover {
    slider: bool,
    closed: bool,
    path_min: f64,
    path_max: f64,
    min_steps: usize,
    mode: Bounds,
    start: f64,
    start_up: f64,
    curr: f64,
    last: f64,
    min: f64,
    max: f64,
    max_step: f64,
    step: f64,
    offset: f64,
    max_border: bool,
    min_border: bool,
    last_max_border: bool,
    last_min_border: bool,
    /// `PathMoverLocus`: the points of the locus path.
    points: Option<LocusMoves>,
}

/// The state `PathMoverLocus` adds to `PathMoverGeneric`.
struct LocusMoves {
    points: std::sync::Arc<[LocusPoint]>,
    no_line_to: bool,
    last_no_line_to: bool,
}

impl LocusMoves {
    fn is_move_to(&self, i: usize) -> bool {
        !self.points[i].line_to
    }

    fn last(&self) -> f64 {
        self.points.len() as f64 - 1.0
    }

    /// `noLineTo`: whether a piece starts between the two parameters.
    fn no_line_to(&self, curr: f64, new: f64, min: f64, max: f64) -> bool {
        if new >= max || new <= min {
            return false;
        }
        let (from, to) = if curr < new {
            (curr, new)
        } else if curr > new {
            (new, curr)
        } else {
            return false;
        };
        let left = from.floor().max(0.0) as usize;
        let right = to.ceil().min(self.last()) as usize;
        (left + 1..=right).any(|i| self.is_move_to(i))
    }
}

impl Mover {
    fn new(
        param: f64,
        path_min: f64,
        path_max: f64,
        closed: bool,
        slider: bool,
        min_steps: usize,
    ) -> Self {
        let mut m = Mover {
            slider,
            closed,
            path_min,
            path_max,
            min_steps,
            mode: Bounds::Fixed,
            start: 0.0,
            start_up: 0.0,
            curr: 0.0,
            last: 0.0,
            min: 0.0,
            max: 0.0,
            max_step: 0.0,
            step: 0.0,
            offset: 0.0,
            max_border: false,
            min_border: false,
            last_max_border: false,
            last_min_border: false,
            points: None,
        };
        m.init(param);
        m
    }

    /// `init(double param)`.
    fn init(&mut self, param: f64) {
        let mut start = param;
        let (mut min, mut max) = (self.path_min, self.path_max);
        if !self.slider && min > max {
            // case should not happen, by the way
            std::mem::swap(&mut min, &mut max);
        }
        // make sure start is between min and max
        if start < min || start > max {
            let extent = max - min;
            start = (start - min) % extent;
            if start < min {
                start += extent;
            }
        }
        if min == f64::NEG_INFINITY {
            if max == f64::INFINITY {
                self.mode = Bounds::Infinite;
                min = -1.0 + OPEN_BORDER_OFFSET;
                max = 1.0 - OPEN_BORDER_OFFSET;
                start = inverse_inf_function(start);
            } else {
                self.mode = Bounds::InfiniteFixed;
                start = 0.0;
                self.offset = max;
                min = -1.0 + OPEN_BORDER_OFFSET;
                max = 0.0;
            }
        } else if max == f64::INFINITY {
            self.mode = Bounds::FixedInfinite;
            start = 0.0;
            self.offset = min;
            min = 0.0;
            max = 1.0 - OPEN_BORDER_OFFSET;
        } else {
            self.mode = Bounds::Fixed;
        }
        let extent = max - min;
        self.min = min;
        self.max = max;
        self.start = start;
        self.start_up = start + extent;
        self.max_step = extent / self.min_steps as f64;
        if !self.slider
            && (self.max_step < MIN_STEP_WIDTH
                || self.max_step.is_nan()
                || self.max_step.is_infinite())
        {
            self.max_step = MIN_STEP_WIDTH;
        }
        self.reset_start();
    }

    /// `resetStartParameter`.
    fn reset_start(&mut self) {
        if let Some(l) = &mut self.points {
            l.no_line_to = false;
            l.last_no_line_to = false;
        }
        self.curr = self.start;
        self.last = self.start;
        self.max_border = false;
        self.last_max_border = false;
        self.min_border = false;
        self.last_min_border = false;
        self.step = self.max_step;
    }

    /// `getNext` without `calcPoint`: the step to the next parameter; false
    /// when it jumped from one end of the parameter range to the other
    /// (always for a slider, only on an open path for a point on a path).
    fn next(&mut self) -> bool {
        if self.points.is_some() {
            return self.next_on_points();
        }
        let mut line_to = true;
        self.last = self.curr;
        self.last_max_border = self.max_border;
        self.last_min_border = self.min_border;
        if self.max_border {
            self.curr = self.min;
            line_to = !self.slider && self.closed;
            self.max_border = false;
        } else if self.min_border {
            self.curr = self.max;
            line_to = !self.slider && self.closed;
            self.min_border = false;
        } else {
            let mut new = self.curr + self.step;
            if new >= self.max {
                // slow down by making smaller steps
                while new >= self.max && self.smaller() {
                    new = self.curr + self.step;
                }
                if new >= self.max {
                    new = self.max;
                    self.max_border = true;
                }
            } else if new <= self.min {
                while new <= self.min && self.smaller() {
                    new = self.curr + self.step;
                }
                if new <= self.min {
                    new = self.min;
                    self.min_border = true;
                }
            }
            self.curr = new;
        }
        line_to
    }

    /// The parameter of the path or the value of the slider for the
    /// current position (`calcPoint`).
    fn param(&self) -> f64 {
        match self.mode {
            Bounds::Fixed => self.curr,
            Bounds::Infinite => inf_function(self.curr),
            Bounds::FixedInfinite | Bounds::InfiniteFixed => self.offset + inf_function(self.curr),
        }
    }

    /// `hasNext`: whether the next step stays before the start parameter.
    /// Both sampling algorithms advance the parameter in positive order.
    fn has_next(&self) -> bool {
        if let Some(l) = &self.points {
            return self.has_next_on_points(l);
        }
        let next = self.curr + self.step;
        !(self.curr < self.start && next >= self.start
            || self.curr < self.start_up && next >= self.start_up)
    }

    fn smaller(&mut self) -> bool {
        self.change_step(self.step * STEP_DECREASE_FACTOR)
    }

    fn bigger(&mut self) -> bool {
        self.change_step(self.step * STEP_INCREASE_FACTOR)
    }

    /// `changeStep`.
    fn change_step(&mut self, new_step: f64) -> bool {
        if new_step < MIN_STEP_WIDTH && new_step > NEG_MIN_STEP_WIDTH {
            if new_step > 0.0 {
                if self.step == MIN_STEP_WIDTH {
                    return false;
                }
                self.step = MIN_STEP_WIDTH;
                return true;
            } else if new_step < -0.0 {
                if self.step == NEG_MIN_STEP_WIDTH {
                    return false;
                }
                self.step = NEG_MIN_STEP_WIDTH;
                return true;
            }
            if self.step == NEG_MIN_STEP_WIDTH || self.step == MIN_STEP_WIDTH {
                return false;
            }
            self.step = if self.step >= 0.0 {
                MIN_STEP_WIDTH
            } else {
                NEG_MIN_STEP_WIDTH
            };
            true
        } else if new_step.abs() > self.max_step {
            if new_step >= 0.0 {
                if self.step == self.max_step {
                    return false;
                }
                self.step = self.max_step;
                return true;
            }
            if self.step == -self.max_step {
                return false;
            }
            self.step = -self.max_step;
            true
        } else {
            self.step = new_step;
            true
        }
    }

    /// `PathMoverLocus.getNext` without `calcPoint`.
    fn next_on_points(&mut self) -> bool {
        let mut line_to = true;
        self.last = self.curr;
        self.last_max_border = self.max_border;
        self.last_min_border = self.min_border;
        let (no_line_to, max, min) = {
            let l = self.points.as_mut().expect("a locus mover");
            l.last_no_line_to = l.no_line_to;
            (l.no_line_to, self.max, self.min)
        };
        if self.max_border {
            self.curr = self.min;
            line_to = self.closed;
            self.max_border = false;
        } else if self.min_border {
            self.curr = self.max;
            line_to = self.closed;
            self.min_border = false;
        } else if no_line_to {
            self.curr = self.border_param(self.curr);
            line_to = false;
            self.set_no_line_to(false);
        } else {
            let blocked = |m: &Mover, new: f64| {
                m.points
                    .as_ref()
                    .is_some_and(|l| l.no_line_to(m.curr, new, min, max))
            };
            let mut new = self.curr + self.step;
            if new >= max {
                while (new >= max || blocked(self, new)) && self.smaller() {
                    new = self.curr + self.step;
                }
                if new >= max {
                    new = max;
                    self.max_border = true;
                } else if blocked(self, new) {
                    new = self.border_param(new);
                    self.set_no_line_to(true);
                }
            } else if new <= min {
                while (new <= min || blocked(self, new)) && self.smaller() {
                    new = self.curr + self.step;
                }
                if new <= min {
                    new = min;
                    self.min_border = true;
                } else if blocked(self, new) {
                    new = self.border_param(new);
                    self.set_no_line_to(true);
                }
            } else if blocked(self, new) {
                while blocked(self, new) && self.smaller() {
                    new = self.curr + self.step;
                }
                if blocked(self, new) {
                    new = self.border_param(new);
                    self.set_no_line_to(true);
                }
            }
            self.curr = new;
        }
        line_to
    }

    fn set_no_line_to(&mut self, value: bool) {
        if let Some(l) = &mut self.points {
            l.no_line_to = value;
        }
    }

    /// `PathMoverLocus.borderParam` (the orientation is positive).
    fn border_param(&mut self, param: f64) -> f64 {
        let l = self.points.as_ref().expect("a locus mover");
        let last = l.last();
        if self.curr < param {
            return self.curr.ceil().min(last);
        } else if self.curr > param {
            return self.curr.floor().max(0.0);
        }
        // `(int) Math.round(param)`, clamped to the points
        let index = ((param + 0.5).floor().max(0.0) as usize).min(l.points.len() - 1);
        for i in index + 2..l.points.len() {
            if !l.is_move_to(i) {
                return (i - 1) as f64;
            }
        }
        self.max_border = true;
        self.max
    }

    /// `PathMoverLocus.hasNext` (the orientation is positive).
    fn has_next_on_points(&self, l: &LocusMoves) -> bool {
        if l.points.is_empty() {
            return false;
        }
        let n = l.points.len();
        let mut next = self.curr + self.step;
        let skip = |from: usize, fallback: f64| {
            (from + 1..n)
                .find(|&i| !l.is_move_to(i))
                .map_or(fallback, |i| (i - 1) as f64)
        };
        if next < self.max {
            let right = next.ceil().min(l.last()) as usize;
            if l.is_move_to(right) {
                next = skip(right, self.max);
            }
        } else if next > self.max {
            let little = next - n as f64 + 1.0;
            let right = little.ceil().min(l.last()).max(0.0) as usize;
            let little = if l.is_move_to(right) {
                skip(right, self.max)
            } else {
                little
            };
            next = little + n as f64 - 1.0;
        }
        !(self.curr < self.start && next >= self.start
            || self.curr < self.start_up && next >= self.start_up)
    }

    /// `stepBack`.
    fn step_back(&mut self) {
        if let Some(l) = &mut self.points {
            l.no_line_to = l.last_no_line_to;
        }
        self.curr = self.last;
        self.max_border = self.last_max_border;
        self.min_border = self.last_min_border;
    }
}

/// The graphics views a locus measures its steps in: upstream's three
/// (two graphics views and the 3D view), of which only the first is shown.
/// The others keep their zero-initialised bounds, which upstream still
/// consults (see [`Run::distance_ok`]).
pub(crate) struct View {
    visible: [bool; 3],
    max_x: [f64; 3],
    max_y: [f64; 3],
    far_xmin: [f64; 3],
    far_xmax: [f64; 3],
    far_ymin: [f64; 3],
    far_ymax: [f64; 3],
}

impl View {
    /// `updateScreenBorders` and `setMaxDistances` for the first view.
    fn new(window: [f64; 6]) -> Self {
        let mut v = View {
            visible: [true, false, false],
            max_x: [0.0; 3],
            max_y: [0.0; 3],
            far_xmin: [0.0; 3],
            far_xmax: [0.0; 3],
            far_ymin: [0.0; 3],
            far_ymax: [0.0; 3],
        };
        v.set_window(0, window);
        v
    }

    fn set_window(&mut self, i: usize, [xmin, xmax, ymin, ymax, xscale, yscale]: [f64; 6]) {
        self.max_x[i] = MAX_PIXEL_DIST / xscale;
        self.max_y[i] = MAX_PIXEL_DIST / yscale;
        // a bit more than the screen, so that a locus that leaves and
        // enters it again is not lost too often
        let width = xmax - xmin;
        let height = ymax - ymin;
        self.far_xmin[i] = xmin - width / 2.0;
        self.far_xmax[i] = xmax + width / 2.0;
        self.far_ymin[i] = ymin - height / 2.0;
        self.far_ymax[i] = ymax + height / 2.0;
    }

    /// How many views show the locus (`views`).
    fn count(&self) -> usize {
        let mut n = if self.visible[0] && self.visible[1] {
            2
        } else {
            1
        };
        if self.visible[2] {
            n += 1;
        }
        n
    }
}

/// `MyMath.intervalsIntersect`.
fn intervals_intersect(s1: f64, e1: f64, s2: f64, e2: f64) -> bool {
    (s1 <= s2 && s2 <= e1) || (s1 <= e2 && e2 <= e1) || (s2 <= s1 && s1 <= e2)
}

/// The cache of the last three parameters and the points of `Q` they gave
/// (`paramCache`, `qcopyCache`).
struct Cache {
    params: [f64; 3],
    points: [Option<(f64, f64)>; 3],
    index: usize,
}

impl Cache {
    fn get(&self, param: f64) -> Option<Option<(f64, f64)>> {
        (0..3)
            .find(|&i| param == self.params[i])
            .map(|i| self.points[i])
    }

    fn put(&mut self, param: f64, q: Option<(f64, f64)>) {
        self.index = (self.index + 1) % 3;
        self.params[self.index] = param;
        self.points[self.index] = q;
    }
}

/// Keep the branch chosen at the previous sample without advancing the
/// live document's intersection solvers. A later output of the same pair
/// can own the current permutation even if it is outside the locus chain.
#[derive(Default)]
struct Branches {
    lines: BTreeMap<usize, super::LineConicState>,
    pairs: BTreeMap<usize, super::PairState>,
}

impl Branches {
    // Copy the live ordering before the mover changes the center line.
    // The local solver may advance without affecting the document.
    fn start(c: &Construction, chain: &[usize]) -> Option<Self> {
        let mut branches = Self::default();
        if c.continuous() {
            for &i in chain {
                if let Def::IntersectCircles {
                    c1,
                    c2,
                    which,
                    special: Some(false),
                } = c.defs[i]
                {
                    if !crate::expr::reserve_work(1) {
                        return None;
                    }
                    let d = super::PairDef::indexed(c1, c2, which);
                    let state = c.indexed_circles.get(&(c1, c2)).map_or_else(
                        || d.create(c, None, true),
                        |(_, state)| state.as_ref().clone(),
                    );
                    branches.pairs.insert(i, state);
                }
            }
        }
        Some(branches)
    }

    fn step(&mut self, c: &mut Construction, i: usize) {
        let def = c.defs[i];
        // The pair has the state of the copy (`start_copy`), from which
        // Intersect(tangent, conic) reads the contact. Saved puts the live
        // state back even on work exhaustion.
        if let Some(d) = super::TangentDef::of(def) {
            c.update_tangent(i, d);
            return;
        }
        if !c.continuous() {
            return recompute(c, i);
        }
        let value = if let Def::IntersectConics(d) = def {
            let state = self.pairs.entry(i).or_insert_with(|| {
                let slot = c.conic_intersection_slot(i).expect("conic pair output");
                let own = &c.conic_intersections[slot].1;
                d.previous(c)
                    .and_then(|id| c.conic_intersection_slot(id.0))
                    .map_or_else(
                        || own.clone(),
                        |latest| c.conic_intersections[latest].1.for_output(own),
                    )
            });
            state.refresh(d, c, true);
            state.value(d, c)
        } else if let Def::IntersectCircles {
            c1,
            c2,
            which,
            special: Some(false),
        } = def
        {
            let swap = c.intersection_swaps.contains(&(c1, c2));
            let d = super::PairDef::indexed(c1, c2, which ^ u8::from(swap));
            let state = self.pairs.get_mut(&i).expect("seeded circle pair");
            state.refresh(d, c, true);
            state.value(d, c)
        } else {
            let d = match def {
                Def::IntersectLineConic(d) => d,
                _ => match super::LineConicDef::from_indexed(def) {
                    Some(d) => d,
                    None => return recompute(c, i),
                },
            };
            let state = self.lines.entry(i).or_insert_with(|| {
                let slot = c.line_conic_slot(i).expect("line/conic output");
                let mut state = c.line_conic_outputs[c.line_conic_pairs[&d.key()]].state;
                state.set_nearest(c.line_conic_outputs[slot].state.nearest());
                state
            });
            state.refresh(d, c, true, false);
            state.value(d, c)
        };
        c.values[i] = value.unwrap_or(Value::Undefined);
    }
}

/// One run of the sampling loop (`compute` with its fields).
struct Run<'a, M> {
    q: Id,
    chain: &'a [usize],
    exhausted: bool,
    view: View,
    mover: Mover,
    cache: Cache,
    branches: Branches,
    points: Vec<LocusPoint>,
    last: (f64, f64),
    last_far: [bool; 3],
    found: bool,
    start: Option<M>,
    start_q: (f64, f64),
}

impl<M: Moving> Run<'_, M> {
    /// `insertPoint`.
    fn insert(&mut self, (x, y): (f64, f64), line_to: bool) {
        self.points.push(LocusPoint { x, y, line_to });
        self.last = (x, y);
        for i in 0..3 {
            self.last_far[i] = self.far((x, y), i);
        }
    }

    /// `isFarAway`.
    fn far(&self, (x, y): (f64, f64), i: usize) -> bool {
        let v = &self.view;
        x > v.far_xmax[i] || x < v.far_xmin[i] || y > v.far_ymax[i] || y < v.far_ymin[i]
    }

    /// `distanceSmall`.
    fn distance_small(&self, (x, y): (f64, f64), or_instead_of_and: bool) -> bool {
        let v = &self.view;
        let small: [bool; 3] = std::array::from_fn(|i| {
            (x - self.last.0).abs() < v.max_x[i] && (y - self.last.1).abs() < v.max_y[i]
        });
        if or_instead_of_and {
            (0..3).any(|i| small[i] && v.visible[i])
        } else {
            !(0..3).any(|i| !small[i] && v.visible[i])
        }
    }

    /// `distanceOK(Q)`: the step to `q` needs no refinement. A step between
    /// two points far outside a view is fine unless the box around it meets
    /// the area near the view. Upstream asks this of all three views, also
    /// of those that do not show the locus, whose area is the origin: a
    /// step far from the shown view whose box contains the origin is
    /// refined too.
    fn distance_ok(&self, q: (f64, f64)) -> bool {
        (0..3).all(|i| {
            if self.last_far[i] && self.far(q, i) {
                self.distance_ok_in(q, i)
            } else {
                self.distance_small(q, false)
            }
        })
    }

    /// `distanceOK(Q, i)`.
    fn distance_ok_in(&self, (qx, qy): (f64, f64), i: usize) -> bool {
        let v = &self.view;
        let (mut min_x, mut min_y) = self.last;
        let (mut max_x, mut max_y) = (qx, qy);
        if qx < min_x {
            min_x = qx;
            max_x = self.last.0;
        }
        if qy < min_y {
            min_y = qy;
            max_y = self.last.1;
        }
        !intervals_intersect(min_x, max_x, v.far_xmin[i], v.far_xmax[i])
            || !intervals_intersect(min_y, max_y, v.far_ymin[i], v.far_ymax[i])
    }

    /// `Q` for the copy's position with the optimizers of the chain searched,
    /// which keep their optimum in every other sample.
    fn optimized(&mut self, c: &mut Construction, copy: &M) -> Option<(f64, f64)> {
        let kept: Vec<_> = self
            .chain
            .iter()
            .filter(|&&i| matches!(c.defs[i], Def::Optimize(_)))
            .map(|&i| (i, c.values[i]))
            .collect();
        copy.apply(c);
        for &i in self.chain {
            match c.defs[i] {
                Def::Optimize(d) => c.values[i] = crate::algo::optimize::search(c, d, None),
                Def::Number(_) => {}
                _ => self.branches.step(c, i),
            }
        }
        let q = c.point(self.q);
        for (i, value) in kept {
            c.values[i] = value;
        }
        q.filter(|_| crate::expr::work_done() < crate::expr::work_deadline())
    }

    /// `pcopyUpdateCascade`: `Q` for the copy's position, from the cache
    /// when the parameter is one of the last three; the first defined point
    /// starts the locus there.
    fn update(&mut self, c: &mut Construction, copy: &M) -> Option<(f64, f64)> {
        let key = copy.key();
        // The same parameter can select a different branch on the next turn.
        let cached = if c.continuous() {
            None
        } else {
            self.cache.get(key)
        };
        let q = match cached {
            Some(q) => q,
            None => {
                copy.apply(c);
                for &i in self.chain {
                    // ConsElementXMLHandler.handleSlider skips slider tags
                    // in the macro construction. The mover still takes
                    // its sampled value, but other sliders keep theirs.
                    if !crate::expr::reserve_work(1) {
                        self.exhausted = true;
                        return None;
                    }
                    if !matches!(c.defs[i], Def::Number(_)) {
                        self.branches.step(c, i);
                    }
                }
                if crate::expr::work_done() >= crate::expr::work_deadline() {
                    self.exhausted = true;
                    return None;
                }
                // GeoPoint tests the homogeneous weight for infinity. A
                // Cartesian coordinate can overflow even with weight one.
                let q = match c.stored_value(self.q) {
                    Value::Point { x, y } => Some((x, y)),
                    Value::HomogeneousPoint { x, y, z }
                        if !crate::kernel::point_at_infinity(x, y, z) =>
                    {
                        let (x, y) = (x / z, y / z);
                        (!(x.is_nan() || y.is_nan())).then_some((x, y))
                    }
                    _ => None,
                };
                self.cache.put(key, q);
                q
            }
        };
        if !self.found {
            if let Some(v) = q {
                self.mover.init(copy.start_parameter());
                self.start = Some(copy.clone());
                self.start_q = v;
                self.found = true;
                self.insert(v, false);
            }
        }
        q
    }
}

/// The sampling loop of `AlgoLocusND.compute` and, with `slider`,
/// `AlgoLocusSliderND.compute`. All turns share the work and point limits.
/// `begin` is where the last curve through tangents began (`startPPos`), to
/// which `copy` goes back when the point is defined nowhere.
fn sample<M: Moving>(
    c: &mut Construction,
    (q, owner): (Id, Option<Id>),
    chain: &[usize],
    (copy, begin): (&mut M, &mut Option<M>),
    mover: Mover,
    slider: bool,
) -> LocusData {
    // MacroKernel delegates overall bounds to its parent, but the
    // per-view bounds read by AlgoLocusND remain zero.
    let view = if c.tool_depth() > 0 || owner.is_some_and(|owner| uses_macro_view(c, owner)) {
        View::new([0.0; 6])
    } else {
        let mut view = View::new(c.locus_view.unwrap_or(HEADLESS_VIEW));
        if let Some((shown, window)) = owner.and_then(|owner| c.locus_views(owner)) {
            view.visible[0] = shown[0];
            if let Some(window) = window.filter(|_| shown[1]) {
                view.visible[1] = true;
                view.set_window(1, window);
            }
        }
        view
    };
    let views = view.count();
    let Some(branches) = Branches::start(c, chain) else {
        return LocusData::default();
    };
    let mut run = Run {
        q,
        chain,
        exhausted: false,
        view,
        mover,
        branches,
        cache: Cache {
            params: [f64::NAN; 3],
            points: [None; 3],
            index: 0,
        },
        points: Vec::new(),
        last: (f64::MAX, f64::MAX),
        last_far: [false; 3],
        found: false,
        start: None,
        start_q: (0.0, 0.0),
    };
    // a point on a path is joined when either coordinate step is small
    // enough in a shown view, a point of a slider when both are
    let either = !slider;
    let mut prev_defined = run.update(c, copy).is_some();
    let max_loops = 2 * MAX_POINTS * views;
    let mut loops = 0;
    // GeoLocusND.MAX_PATH_RUNS uses a strict bound with a one-based counter.
    const MAX_PATH_RUNS: usize = 10;
    let mut turns = 1;
    let v = loop {
        let mut finished = false;
        while !run.exhausted
            && !finished
            && run.points.len() <= MAX_POINTS * views
            && loops <= max_loops
        {
            loops += 1;
            // lineTo may be false due to a parameter jump
            let jump = !run.mover.next();
            copy.calc(c, run.mover.param());
            let mut step_changed = false;
            let mut qv = run.update(c, copy);
            if let Some(v) = qv {
                if !jump {
                    // make steps smaller until the distance to the last point
                    // is fine
                    let mut cur = v;
                    while !run.distance_ok(cur) {
                        if !run.mover.smaller() {
                            break;
                        }
                        step_changed = true;
                        run.mover.step_back();
                        run.mover.next();
                        copy.calc(c, run.mover.param());
                        qv = run.update(c, copy);
                        match qv {
                            Some(next) => cur = next,
                            None => break,
                        }
                    }
                    if let Some(v) = qv {
                        let line_to = run.distance_small(v, either);
                        run.insert(v, line_to);
                        prev_defined = true;
                    }
                } else {
                    let line_to = !slider && run.distance_small(v, true);
                    run.insert(v, line_to);
                    prev_defined = true;
                }
            } else if prev_defined && !jump {
                // from defined to undefined: step back and try a smaller step
                run.mover.step_back();
                if !run.mover.smaller() {
                    prev_defined = false;
                } else {
                    step_changed = true;
                }
            }
            if !step_changed {
                run.mover.bigger();
            }
            // end of run: the next step would pass the start position
            if !run.mover.has_next() {
                if run.distance_small(run.start_q, either) {
                    // draw a line back to the first point when it is close
                    let start_q = run.start_q;
                    run.insert(start_q, true);
                    finished = true;
                } else {
                    // decrease the step until another step is possible
                    while !run.mover.has_next() && run.mover.smaller() {}
                    if !run.mover.has_next() {
                        finished = true;
                    }
                }
            }
        }
        if run.exhausted {
            return LocusData::default();
        }
        let Some(start) = run.start.as_ref().or(begin.as_ref()) else {
            return LocusData::default();
        };
        // put the copy back at its start and look at Q there; an undefined Q
        // differs from any point, as its NaN coordinates do upstream
        copy.back_to(c, start);
        let v = run.update(c, copy).unwrap_or((f64::NAN, f64::NAN));
        if run.exhausted {
            return LocusData::default();
        }
        if v.0 != run.last.0 || v.1 != run.last.1 {
            let line_to = run.distance_small(v, either);
            run.insert(v, line_to);
        }
        turns += 1;
        if !c.continuous()
            || turns >= MAX_PATH_RUNS
            || loops > max_loops
            || run.points.len() > MAX_POINTS * views
            || ((v.0 - run.start_q.0).abs() < crate::tol::MIN_PRECISION
                && (v.1 - run.start_q.1).abs() < crate::tol::MIN_PRECISION)
        {
            break v;
        }
        run.mover.reset_start();
    };
    if !run.found {
        return LocusData::default();
    }
    if begin.is_some() {
        begin.clone_from(&run.start);
    }
    // An optimizer of the copy moves the live number it searches over, so
    // the first sample updates this locus again while it is being sampled:
    // the points above are those of that inner run. The outer run goes on
    // with the optimum of its first sample, where the inner one left the
    // mover, at the start with no step left.
    if v.0.is_finite() && v.1.is_finite() && moves_live_number(c, chain) {
        if let Some(first) = run.optimized(c, copy) {
            let line_to = run.distance_small(first, either);
            run.insert(first, line_to);
            run.mover.bigger();
            if !run.mover.has_next() && run.distance_small(run.start_q, either) {
                let start_q = run.start_q;
                run.insert(start_q, true);
            }
            if v.0 != run.last.0 || v.1 != run.last.1 {
                let line_to = run.distance_small(v, either);
                run.insert(v, line_to);
            }
        }
    }
    locus_from_points(run.points)
}

/// Whether a sample runs a `Maximize` or `Minimize` over a number outside
/// the copy.
fn moves_live_number(c: &Construction, chain: &[usize]) -> bool {
    chain.iter().any(|&i| {
        matches!(c.defs[i], Def::Optimize(d)
            if d.updates_construction(c) && !chain.contains(&d.independent.0))
    })
}

pub(crate) fn locus_from_points(points: Vec<LocusPoint>) -> LocusData {
    let mut bounds: Option<[f64; 4]> = None;
    for p in &points {
        if p.x.is_finite() && p.y.is_finite() {
            bounds = Some(match bounds {
                Some([xmin, xmax, ymin, ymax]) => {
                    [xmin.min(p.x), xmax.max(p.x), ymin.min(p.y), ymax.max(p.y)]
                }
                None => [p.x, p.x, p.y, p.y],
            });
        }
    }
    LocusData {
        points: Arc::new(points),
        defined: true,
        bounds,
        macro_view: false,
    }
}

impl Group for LocusDef {
    fn kind(&self) -> Kind {
        Kind::Locus
    }

    fn parents(&self) -> Parents {
        match *self {
            LocusDef::Frozen => Parents::none(),
            LocusDef::Path { point, mover }
            | LocusDef::Slider {
                point,
                slider: mover,
            }
            | LocusDef::Ode {
                point,
                source: mover,
            } => Parents::of(&[point, mover]),
            LocusDef::SlopeField(source) => Parents::of(&[source]),
            LocusDef::Hull(list) => Parents::of(&[list]),
            LocusDef::Numeric(d) => d.parents(),
        }
    }

    /// `AlgoDispatcher.locusCheck`: the moving object is a point on a path
    /// or a slider, `Q` is not on a path, and `Q` depends on the moving
    /// object.
    fn check(&self, c: &Construction) -> Result<(), Error> {
        let (point, mover) = match *self {
            LocusDef::Frozen => return Ok(()),
            LocusDef::Ode { point, source } => {
                c.expect(point, POINT)?;
                return if slope_source(c.def(source)).is_some() {
                    Ok(())
                } else {
                    c.expect(source, &[Kind::Function, Kind::FunctionNVar])
                };
            }
            LocusDef::SlopeField(source) => {
                return c.expect(source, &[Kind::Function, Kind::FunctionNVar])
            }
            LocusDef::Hull(list) => return c.expect(list, &[Kind::List]),
            LocusDef::Numeric(d) => return d.check(c),
            LocusDef::Path { point, mover }
            | LocusDef::Slider {
                point,
                slider: mover,
            } => (point, mover),
        };
        c.expect(point, POINT)?;
        let wrong = |expected| Error::WrongKind {
            label: c.label(mover).to_owned(),
            expected,
            found: c.kind(mover),
        };
        match self {
            LocusDef::Path { .. } => {
                c.expect(mover, POINT)?;
                if !on_path(c, mover) {
                    return Err(wrong(POINT));
                }
            }
            LocusDef::Slider { .. } => {
                c.expect(mover, NUMBER_OR_ANGLE)?;
                if !c.is_free_scalar(mover)
                    || !c
                        .slider_interval(mover)
                        .is_some_and(|(min, max)| min <= max)
                    || !matches!(c.value(mover),Value::Number(n) if n.is_finite())
                {
                    return Err(wrong(NUMBER_OR_ANGLE));
                }
            }
            LocusDef::Frozen
            | LocusDef::Ode { .. }
            | LocusDef::SlopeField(_)
            | LocusDef::Hull(_)
            | LocusDef::Numeric(_) => unreachable!(),
        }
        if on_path(c, point) || !is_ancestor(c, mover, point) {
            return Err(Error::WrongKind {
                label: c.label(point).to_owned(),
                expected: POINT,
                found: c.kind(point),
            });
        }
        Ok(())
    }

    /// The points are kept by the construction (see
    /// [`Construction::locus`]); a locus has no value of its own outside it.
    fn compute(&self, _c: &Construction) -> Option<Value> {
        None
    }

    /// `CmdLocus` with two arguments. Of two points, the one on a path
    /// moves; a number must be a slider.
    fn parse(c: &Construction, func: &str, args: &[&str]) -> Option<Result<Self, String>> {
        if let ("SlopeField", [source]) = (func, args) {
            return Some(crate::script::object(c, source).map(LocusDef::SlopeField));
        }
        if func == "Hull" {
            return Some(match args {
                [list, number] => parse_hull(c, list, number),
                _ => Err(format!("`Hull` does not take {} argument(s)", args.len())),
            });
        }
        // `ConvexHull(list)` is the same algorithm with the list alone
        // (`CmdConvexHull` extends `CmdOneListFunction`).
        if func == "ConvexHull" {
            return Some(match args {
                [list] => crate::script::object(c, list)
                    .map(LocusDef::Hull)
                    .and_then(|def| def.check(c).map_err(|e| e.to_string()).map(|_| def)),
                _ => Err(format!(
                    "`ConvexHull` does not take {} argument(s)",
                    args.len()
                )),
            });
        }
        if func != "Locus" {
            return None;
        }
        Some(parse_locus(c, args))
    }
}

fn parse_locus(c: &Construction, args: &[&str]) -> Result<LocusDef, String> {
    let [a, b] = args else {
        return Err(format!("`Locus` does not take {} argument(s)", args.len()));
    };
    let first = crate::script::object(c, a)?;
    let second = crate::script::object(c, b)?;
    let def = match (c.kind(first), c.kind(second)) {
        (Kind::Point, Kind::Point) if on_path(c, second) => LocusDef::Path {
            point: first,
            mover: second,
        },
        (Kind::Point, Kind::Point) => LocusDef::Path {
            point: second,
            mover: first,
        },
        (Kind::Point, Kind::Number | Kind::Angle) => LocusDef::Slider {
            point: first,
            slider: second,
        },
        (Kind::Function | Kind::FunctionNVar | Kind::Locus, Kind::Point) => LocusDef::Ode {
            point: second,
            source: first,
        },
        (x, y) => return Err(format!("`Locus` of a {x} and a {y} is not supported")),
    };
    def.check(c).map_err(|_| match def {
        LocusDef::Path { .. } => {
            format!("`Locus({a}, {b})` needs a point on a path and a point that depends on it")
        }
        LocusDef::Slider { .. } => {
            format!("`Locus({a}, {b})` needs a point that depends on the slider `{b}`")
        }
        LocusDef::Ode { .. } => {
            format!("`Locus({a}, {b})` needs a slope function or field and a point")
        }
        LocusDef::Frozen | LocusDef::SlopeField(_) | LocusDef::Hull(_) | LocusDef::Numeric(_) => {
            unreachable!()
        }
    })?;
    Ok(def)
}

/// `CmdHull`: exactly a list and a number, and the number is only there to
/// be ignored (the command once had a parameter, and `AlgoConvexHull` runs
/// without it).
fn parse_hull(c: &Construction, list: &str, number: &str) -> Result<LocusDef, String> {
    let list = crate::script::object(c, list)?;
    if c.kind(list) != Kind::List {
        return Err(format!(
            "`Hull` needs a list of points, found `{}`",
            c.label(list)
        ));
    }
    let number_is_numeric = crate::expr::plain_number(number).is_some()
        || c.id(number).is_some_and(|id| c.kind(id) == Kind::Number);
    if !number_is_numeric {
        return Err(format!(
            "`Hull` needs a number as its second argument, found `{number}`"
        ));
    }
    Ok(LocusDef::Hull(list))
}

#[cfg(test)]
mod tests {

    /// The window publishes no view for the loci without any, but the path of
    /// an implicit curve is traced in the one it shows (recorded: the point
    /// stays where it is put).
    #[test]
    fn a_point_on_an_implicit_curve_is_put_on_the_path_in_the_shown_window() {
        let mut c = crate::script::load("c: x^4 + y^4 = 1000\nA = Point(c)\n").unwrap();
        let a = c.id("A").unwrap();
        c.set_view(-8.92, 8.92, -7.47, 7.47, 50.0, 50.0);
        c.move_point(a, -5.0, 4.4).unwrap();
        let (x, y) = c.point(a).unwrap();
        assert!((x + 5.0).hypot(y - 4.4) < 0.02, "({x}, {y})");
        // a replay of the construction keeps the window, whatever window the
        // file was saved with
        let mut replay = c.empty_with_same_random();
        assert_eq!(replay.trace_view(), c.trace_view());
        crate::script::exec(&mut replay, "$samplingView(-0.5, 4, -0.7, 3, 200, 200)").unwrap();
        assert_eq!(replay.trace_view(), c.trace_view());
    }

    #[test]
    fn an_integral_locus_accepts_inline_slope_and_point_arguments() {
        let c = crate::script::load(
            "a = Locus(x + y, Point(x^2 + y^2 = 1))\n\
             b = Locus(SlopeField(x / y), Point(x^2 + y^2 = 1))\n\
             d = Locus(x + y, (0, 0))",
        )
        .unwrap();
        for label in ["a", "b", "d"] {
            let id = c.id(label).unwrap();
            assert!(matches!(
                c.def(id),
                crate::Def::Locus(super::LocusDef::Ode { .. })
            ));
            assert!(
                c.locus(id).is_some_and(|locus| !locus.points.is_empty()),
                "{label}"
            );
        }
    }

    #[test]
    fn a_slider_copy_keeps_the_position_of_a_point_whose_spline_does_not_reload() {
        let mut c =
            crate::script::load("a = Slider(2, 4)\ns = Spline(Sequence((k, k), k, 1, 6 - a))")
                .unwrap();
        c.set_number(c.id("a").unwrap(), 4.0).unwrap();
        for line in [
            "P = Point(s, 0.5)",
            "Q = Midpoint(P, (0, 0))",
            "l = Locus(Q, a)",
        ] {
            crate::script::exec(&mut c, line).unwrap();
        }
        let locus = c.locus(c.id("l").unwrap()).unwrap();
        assert!(locus.defined);
        assert_eq!(locus.points.len(), 129);
        for (i, point) in locus.points.iter().enumerate() {
            assert_eq!((point.x, point.y), (0.75, 0.75));
            assert_eq!(point.line_to, i != 0);
        }
        assert_eq!(c.point(c.id("Q").unwrap()), Some((0.75, 0.75)));
    }

    #[test]
    fn continuous_locus_tracks_both_turns_of_a_bisector() {
        for continuous in [false, true] {
            let mut c = crate::script::load(
                "A=(1,0)\nO=(0,0)\nk=Circle(O,1)\nP=Point(k,0)\n\
                 g=AngularBisector(A,O,P)\nd=Direction(g)\nQ=(x(d),y(d))",
            )
            .unwrap();
            c.set_conic_intersections_continuous(continuous);
            let g = c.id("g").unwrap();
            let saved = c.value(g);
            crate::script::exec(&mut c, "l=Locus(Q,P)").unwrap();
            let trace = c.locus(c.id("l").unwrap()).unwrap();
            assert!(trace.defined);
            assert!(trace.points.iter().any(|p| p.x > 0.99));
            assert_eq!(trace.points.iter().any(|p| p.x < -0.99), continuous);
            assert_eq!(trace.points.len(), if continuous { 259 } else { 130 });
            assert_eq!(
                trace.points.iter().filter(|p| !p.line_to).count(),
                if continuous { 1 } else { 2 }
            );
            assert!(super::ends_equal(&trace.points));
            assert!(c.value(g).identical(&saved));
        }
    }

    #[test]
    fn refused_continuous_locus_restores_the_other_tangents_helper() {
        let mut c = crate::script::load(
            "a=Slider(-3,3,0.1)\nO=(0,0)\nP=(a,2)\nm=Circle(O,1)\ng=Tangent(P,m)\nQ=Intersect(g_2,m,1)",
        ).unwrap();
        c.set_conic_intersections_continuous(true);
        let slider = c.id("a").unwrap();
        let q = c.id("Q").unwrap();
        let helper = c.resolve_label("g_1").unwrap();
        let snapshot =
            |c: &crate::Construction| format!("{:?}", c.intersection_state(helper).unwrap());
        let before = snapshot(&c);
        let point = c.value(q);
        for allowance in 96..=104 {
            let end = crate::expr::work_done() + allowance;
            let data =
                crate::expr::with_work_deadline(end, || super::record_slider(&mut c, q, slider, q));
            assert!(!data.defined);
            // The last reserved visit can still evaluate (a, 2), at
            // most three nodes. No further cascade visit can start.
            assert!((end..=end + 3).contains(&crate::expr::work_done()));
            assert_eq!(snapshot(&c), before);
            assert!(c.value(q).identical(&point));
        }
        assert!(super::record_slider(&mut c, q, slider, q).defined);
        assert_eq!(snapshot(&c), before);
    }

    #[test]
    fn refused_fixed_locus_restores_the_tangent_at_a_path_point() {
        let mut c = crate::script::load(
            "O=(0,0)\nm=Circle(O,1)\nP=Point(m)\ng=Tangent(P,m)\nQ=Intersect(g,m,1)",
        )
        .unwrap();
        let mover = c.id("P").unwrap();
        let q = c.id("Q").unwrap();
        let helper = c.resolve_label("g").unwrap();
        let snapshot =
            |c: &crate::Construction| format!("{:?}", c.intersection_state(helper).unwrap());
        let before = snapshot(&c);
        let point = c.value(q);
        let start = crate::expr::work_done();
        assert!(super::record_path(&mut c, q, mover, q).defined);
        let work = crate::expr::work_done() - start;
        assert_eq!(snapshot(&c), before);
        assert!(c.value(q).identical(&point));
        // stop at each visit of a few cascades in the middle of the interval
        for allowance in work / 2..work / 2 + 9 {
            let end = crate::expr::work_done() + allowance;
            let data =
                crate::expr::with_work_deadline(end, || super::record_path(&mut c, q, mover, q));
            assert!(!data.defined);
            assert_eq!(snapshot(&c), before);
            assert!(c.value(q).identical(&point));
        }
    }

    #[test]
    fn slider_locus_charges_cascade_visits() {
        let mut c =
            crate::script::load("r = Slider(1, 3)\nO = (0, 0)\nk = Circle(O, r)\nQ = Point(k, 0)")
                .unwrap();
        let (q, slider) = (c.id("Q").unwrap(), c.id("r").unwrap());
        let saved = c.value(q);
        let before = crate::expr::work_done();
        let data = crate::expr::with_work_deadline(before + 16, || {
            super::record_slider(&mut c, q, slider, q)
        });
        assert!(!data.defined);
        assert_eq!(crate::expr::work_done() - before, 16);
        assert_eq!(c.number(slider), Some(1.0));
        assert!(c.value(q).identical(&saved));
        assert!(super::record_slider(&mut c, q, slider, q).defined);
    }

    #[test]
    fn refused_slider_locus_preserves_live_list() {
        let mut c =
            script::load("a = Slider(1,3)\nB = Sequence(a*k,k,1,4)\nQ = (Element(B,1),a)").unwrap();
        let [a, list, q] = ["a", "B", "Q"].map(|label| c.id(label).unwrap());
        for allowance in [0, 100] {
            let end = crate::expr::work_done() + allowance;
            let data =
                crate::expr::with_work_deadline(end, || super::record_slider(&mut c, q, a, q));
            assert!(!data.defined);
            assert_eq!(c.number(a), Some(1.0));
            assert_eq!(c.point(q), Some((1.0, 1.0)));
            let list = c.elements(list).unwrap();
            assert_eq!(list.len(), 4);
            for (i, entry) in list.iter().enumerate() {
                assert!(matches!(
                    entry,
                    crate::expr::Element::Value(crate::Kind::Number, Value::Number(n))
                        if n == (i + 1) as f64
                ));
            }
        }
    }

    #[test]
    fn sampled_spanning_tree_charges_graph_work() {
        // locus-sampledgraph-001 records 16 points. GeoGebra rebuilds the
        // tree after each of the 999 edge batches in this 1,000-point case,
        // so the full recording does not finish in the harness.
        let mut c = script::load(
            "a = Slider(0,1)\nT = MinimumSpanningTree(Sequence((k,a*k),k,1,1000))\nQ = (a,Length(T)/1000)",
        )
        .unwrap();
        let [a, tree, q] = ["a", "T", "Q"].map(|label| c.id(label).unwrap());
        let start = crate::expr::work_done();
        super::recompute(&mut c, tree.0);
        assert!(crate::expr::work_done() - start >= 2_000_000);

        let end = crate::expr::work_done() + 1_000_000;
        let data = crate::expr::with_work_deadline(end, || super::record_slider(&mut c, q, a, q));
        assert!(!data.defined);
        assert_eq!(crate::expr::work_done(), end);
        assert_eq!(c.locus(tree).unwrap().points.len(), 1998);
        assert_eq!(c.point(q), Some((0.0, 1.998)));
    }

    use super::OptimizerCascade;
    use crate::{script, Def, Value};

    #[test]
    fn optimizer_visit_limit_restores_values() {
        let mut c =
            script::load("a = Slider(0, 6)\nf = (a - 3)^2\nm = Minimize(f, a)\nn = Minimize(f, a)")
                .unwrap();
        let [a, f, m, n] = ["a", "f", "m", "n"].map(|label| c.id(label).unwrap());
        c.set_number(a, 4.0).unwrap();

        let Def::Optimize(def) = c.def(n) else {
            panic!("expected an optimizer");
        };
        let mut cascade = OptimizerCascade::new(&c, n, a, f).unwrap();
        // Spend the last visit at this depth, then stop before the next.
        assert_eq!(cascade.remaining[0], OptimizerCascade::MAX_VISITS_PER_DEPTH);
        cascade.remaining[0] = 1;
        assert_eq!(cascade.run(&mut c, n, def), Value::Undefined);
        assert!(cascade.exhausted);
        assert_eq!(cascade.remaining[0], 0);
        assert_eq!(cascade.remaining[1], OptimizerCascade::MAX_VISITS_PER_DEPTH);
        assert_eq!(c.value(a), Value::Number(4.0));
        assert_eq!(c.value(f), Value::Number(1.0));
        assert_eq!(c.value(m), Value::Number(3.0));
    }

    #[test]
    fn slider_bounds_do_not_clamp_a_second_slider_during_a_trace() {
        for (source, mover, endpoint, coordinate) in [
            ("t = Slider(0, 4)", "t", "t", "t"),
            (
                "A = (0, 0)\nB = (4, 0)\ng = Segment(A, B)\nP = Point(g)",
                "P",
                "x(P)",
                "x(P)",
            ),
        ] {
            let mut c = script::load(&format!("{source}\ns = Slider(0, {endpoint})")).unwrap();
            let driver = c.id(mover).unwrap();
            let s = c.id("s").unwrap();
            if mover == "t" {
                c.set_number(driver, 4.0).unwrap();
            } else {
                c.move_point(driver, 4.0, 0.0).unwrap();
            }
            c.set_number(s, 3.0).unwrap();
            script::exec(&mut c, &format!("Q = ({coordinate}, s)")).unwrap();
            script::exec(&mut c, &format!("L = Locus(Q, {mover})")).unwrap();
            let points = &c.locus(c.id("L").unwrap()).unwrap().points;
            assert!(points.len() > 1);
            assert!(points.iter().all(|p| p.y == 3.0));
            assert_eq!(c.value(s), Value::Number(3.0));
            if mover == "t" {
                c.set_number(driver, 2.0).unwrap();
            } else {
                c.move_point(driver, 2.0, 0.0).unwrap();
            }
            assert_eq!(c.value(s), Value::Number(2.0));
        }
    }

    /// A locus samples a copy of the construction in the reference: a
    /// sample where the `SVD` input is undefined must not make the live
    /// result undefined for good (case `funcrest-svd-025`).
    #[test]
    fn locus_sampling_leaves_svd_defined() {
        let mut c = script::load(
            "c = Circle((0, 0), 2)\nA = Point(c)\nm = If(x(A) > 0, {{x(A), 1}, {2, 3}})\n\
             s = SVD(m)\nQ = (Length(s), y(A))\nL = Locus(Q, A)\n",
        )
        .unwrap();
        let (a, s) = (c.id("A").unwrap(), c.id("s").unwrap());
        c.move_point(a, 1.2, 1.6).unwrap();
        assert!(matches!(c.value(s), Value::List { len: 3 }));
        c.move_point(a, 2.0, 0.0).unwrap();
        assert!(matches!(c.value(s), Value::List { len: 3 }));
        // an ordinary update with an undefined input still sticks
        c.move_point(a, -2.0, 0.0).unwrap();
        c.move_point(a, 2.0, 0.0).unwrap();
        assert!(!c.value(s).is_defined());
    }
}
