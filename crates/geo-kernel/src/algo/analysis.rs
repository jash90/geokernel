//! Live outputs of the numerical function-analysis commands.

mod asymptote;
mod curvature;
mod roots;
mod spline;

use super::{Group, Parents, NUMBER, POINT};
use crate::kernel::locus::LocusData;
use crate::{Construction, Def, Error, Id, Kind, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

pub(crate) use asymptote::asymptotes;
pub(crate) use curvature::CurvatureKind;
pub(crate) use roots::Mode;
pub(crate) use spline::Spline;
pub use spline::SplineFault;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct RootInput {
    function: Id,
    mode: Mode,
    removes_outputs: bool,
}

impl RootInput {
    /// Whether the roots are those `ComplexRoot` gives, which are complex
    /// numbers whatever their imaginary part (`AlgoComplexRootsPolynomial`).
    pub(crate) fn is_complex(self) -> bool {
        self.mode == Mode::Complex
    }

    pub(crate) fn grows(self) -> bool {
        !matches!(self.mode, Mode::Seed(_) | Mode::SingleInterval(..))
    }

    pub(super) fn removes_outputs(self) -> bool {
        self.removes_outputs
    }

    pub(crate) fn result_count(self, c: &Construction) -> usize {
        c.analysis.roots(c, self, <[Point]>::len)
    }

    pub(crate) fn slot(self, slot: usize) -> Option<Def> {
        Some(Def::Analysis(AnalysisDef::Root {
            input: self,
            slot: u32::try_from(slot).ok()?,
        }))
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SplineInput {
    pub points: Id,
    pub degree: Option<u32>,
    pub weight: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnalysisDef {
    Root {
        input: RootInput,
        slot: u32,
    },
    Curvature {
        point: Id,
        source: Id,
        output: CurvatureKind,
    },
    ParametricDerivative(Id),
    Spline(SplineInput),
}

type Point = (f64, f64);

pub(crate) struct SplineState {
    input: SplineInput,
    points: usize,
    /// The functions of the last solve that gave a result
    /// (`spline.setFun`): one solution per object, replaced by the next
    /// one and dropped with the object or its definition. The solution is
    /// immutable; it is read through this object's state only, never
    /// through another spline with the same inputs.
    expression: Option<Arc<Spline>>,
    /// Whether the reference's curve is defined after the last `compute`
    /// of this object. A `compute` that throws writes neither the defined
    /// flag nor the functions, so it leaves this as it was.
    defined: bool,
    /// Whether `defined` and `expression` are those of a `compute` of this
    /// object. A construction copy starts with states that are not, and
    /// computes only the splines that depend on what moves.
    computed: bool,
    missing_on_copy: bool,
    /// The exception the reference's last `compute` of this object ended
    /// with. A later `compute` that returns normally clears it, as the
    /// reference's next update does not throw again.
    fault: Option<SplineFault>,
    history: SplineHistory,
}

/// What a journal has to know of the updates of a spline to leave out all
/// but the last of several sets of one object.
#[derive(Clone, Copy, Debug)]
struct SplineHistory {
    /// The lowest point count that an update started with since the last
    /// one that is `ordered`; `usize::MAX` when there was none.
    lowest: usize,
    /// Whether the check accepted the degree since then.
    accepted: bool,
    /// The last update gives another result when the one before it is left
    /// out.
    ordered: bool,
}

/// What an update that passed the check did to the curve.
#[derive(Clone, Copy, Debug)]
enum Solved {
    /// It has new functions.
    Replaced,
    /// It is undefined and keeps its functions.
    Undefined,
    /// It is as it was: the system threw.
    Kept,
}

impl SplineHistory {
    const NEW: Self = Self {
        lowest: usize::MAX,
        accepted: false,
        ordered: false,
    };

    /// An update that starts with the count `points`: what the check did
    /// with the degree, and `None` when it refused it or there was no list.
    fn update(&mut self, points: usize, accepted: Option<(usize, Solved)>) {
        let lowest = self.lowest.min(points);
        let ordered = match accepted {
            // only an accepted update changes the count and the functions
            None => self.accepted,
            Some((degree, solved)) => {
                lowest < degree
                    || match solved {
                        Solved::Replaced => false,
                        Solved::Undefined => self.accepted,
                        Solved::Kept => self.lowest != usize::MAX,
                    }
            }
        };
        *self = if ordered {
            Self {
                ordered,
                ..Self::NEW
            }
        } else {
            Self {
                lowest,
                accepted: self.accepted || accepted.is_some(),
                ordered,
            }
        };
    }
}

impl SplineState {
    /// Whether the state is that of the object `owner` as it is defined now,
    /// not one an earlier definition left.
    fn is_of(&self, c: &Construction, owner: usize) -> bool {
        owner < c.len()
            && matches!(c.def(Id(owner)), Def::Analysis(AnalysisDef::Spline(input)) if input == self.input)
    }

    /// Whether the next `compute` changes the object although its inputs
    /// stay the same: it follows one that threw, or it refuses the degree
    /// for the count that the last accepted solve left.
    fn is_unsettled(&self, c: &Construction) -> bool {
        self.fault.is_some()
            || self.defined
                && spline_degree(c, self.input).is_some_and(|degree| degree > self.points)
    }
}

type SplineStates = HashMap<usize, SplineState>;

/// A solve of the pass: the spline, no result, or the reference's exception.
type SplineSolve = Result<Option<Arc<Spline>>, SplineFault>;

/// Separate output slots share a solve in the current propagation pass.
/// The construction clears these entries before updates or rollback.
#[derive(Default)]
pub(crate) struct AnalysisCache {
    roots: Mutex<HashMap<RootInput, Vec<Point>>>,
    splines: Mutex<HashMap<SplineInput, SplineSolve>>,
    /// For each spline object (owner index and definition), the number of
    /// points of its last solve that passed the degree check. Unlike the
    /// solves it outlives the propagation pass; rollback drops the entries
    /// of removed objects.
    spline_points: Mutex<SplineStates>,
    /// The spline states of the construction copy each locus samples, by
    /// the locus's index; a copy starts with fresh objects.
    copy_spline_points: Mutex<HashMap<usize, SplineStates>>,
    /// How many copies are being sampled, one inside the other, and the
    /// first exception of a spline in them.
    copies: Mutex<(usize, Option<SplineFault>)>,
    ode_systems: Mutex<HashMap<[u32; 4], Vec<LocusData>>>,
}

impl AnalysisCache {
    pub(crate) fn clear(&mut self) {
        self.roots.get_mut().expect("root cache").clear();
        self.splines.get_mut().expect("spline cache").clear();
        self.ode_systems
            .get_mut()
            .expect("ODE system cache")
            .clear();
    }

    pub(crate) fn ode_system(
        &self,
        args: [u32; 4],
        slot: usize,
        solve: impl FnOnce() -> Vec<LocusData>,
    ) -> LocusData {
        self.ode_systems
            .lock()
            .expect("ODE system cache")
            .entry(args)
            .or_insert_with(solve)
            .get(slot)
            .cloned()
            .unwrap_or_default()
    }

    fn roots<T>(&self, c: &Construction, input: RootInput, read: impl FnOnce(&[Point]) -> T) -> T {
        if let Some(points) = self.roots.lock().expect("root cache").get(&input) {
            return read(points);
        }
        let points = roots::solve(c, input);
        let result = read(&points);
        self.roots.lock().expect("root cache").insert(input, points);
        result
    }

    /// Puts the spline states of the construction copy of the locus
    /// `owner` in place of the live ones (`AlgoLocusSliderND` samples its
    /// own copy, whose objects keep their states between updates) and
    /// returns the live ones. The copy is made when the locus first
    /// samples: each spline of it starts as a new object with the list as
    /// it is then.
    pub(crate) fn enter_copy(&self, c: &Construction, owner: usize) -> SplineStates {
        self.copies.lock().expect("copies").0 += 1;
        let mut live = self.spline_points.lock().expect("spline states");
        let copy = self
            .copy_spline_points
            .lock()
            .expect("copy spline states")
            .remove(&owner)
            .unwrap_or_else(|| {
                live.iter()
                    .map(|(&spline, state)| {
                        let input = state.input;
                        let points = c.elements(input.points).map_or(0, |l| l.len());
                        (
                            spline,
                            SplineState {
                                input,
                                points,
                                expression: None,
                                defined: false,
                                computed: false,
                                missing_on_copy: spline_degree(c, input)
                                    .is_some_and(|degree| degree > points),
                                // a fresh object has not computed yet
                                fault: None,
                                history: SplineHistory::NEW,
                            },
                        )
                    })
                    .collect()
            });
        std::mem::replace(&mut *live, copy)
    }

    pub(crate) fn spline_missing_on_copy(&self, id: Id) -> bool {
        self.spline_points
            .lock()
            .expect("spline states")
            .get(&id.index())
            .is_some_and(|state| state.missing_on_copy)
    }

    /// Restores the live spline states and keeps the copy's for the next
    /// sampling of the locus `owner`.
    pub(crate) fn leave_copy(&self, owner: usize, live: SplineStates) {
        self.copies.lock().expect("copies").0 -= 1;
        let copy = std::mem::replace(
            &mut *self.spline_points.lock().expect("spline states"),
            live,
        );
        self.copy_spline_points
            .lock()
            .expect("copy spline states")
            .insert(owner, copy);
    }

    /// The exception that ends the sampling of a locus in the reference.
    pub(crate) fn take_copy_exception(&self) -> Option<SplineFault> {
        self.copies.lock().expect("copies").1.take()
    }

    /// Drops the spline states of the objects from `len` on.
    pub(crate) fn truncate(&mut self, len: usize) {
        self.spline_points
            .get_mut()
            .expect("spline states")
            .retain(|&owner, _| owner < len);
        let copies = self
            .copy_spline_points
            .get_mut()
            .expect("copy spline states");
        copies.retain(|&owner, _| owner < len);
        for states in copies.values_mut() {
            states.retain(|&owner, _| owner < len);
        }
    }

    /// The value of the spline object `owner`. `AlgoSpline.compute` checks
    /// the degree against the size of its point array, which it resizes
    /// only after the check passed: the number of points of the last solve
    /// that passed, or of the list when the command was created. A spline
    /// whose list shrank below the degree and grew again stays undefined.
    ///
    /// Where `getLinearSystemParametric` throws, `compute` is left before
    /// `spline.setUndefined()`, `setFun` or `setInterval` run: the curve
    /// keeps the defined flag and the functions of its previous `compute`
    /// (measured at the pin: `n = 6`, degree 5, then `n = 3` leaves
    /// `evaluateCurve` unchanged). The array was resized before the throw,
    /// so the next `compute` checks the degree against the new count.
    pub(crate) fn spline_object(
        &self,
        c: &Construction,
        owner: usize,
        input: SplineInput,
    ) -> Option<Value> {
        let Some(list) = c.elements(input.points) else {
            // `compute` returns at the undefined list: nothing is thrown
            if let Some(state) = self
                .spline_points
                .lock()
                .expect("spline states")
                .get_mut(&owner)
            {
                state.fault = None;
                state.defined = false;
                state.history.update(state.points, None);
            }
            return None;
        };
        let points = list.len();
        let mut states = self.spline_points.lock().expect("spline states");
        // The first solve of an object (its creation, or a new definition)
        // sizes the array.
        let fresh = || SplineState {
            input,
            points,
            expression: None,
            defined: false,
            computed: true,
            missing_on_copy: false,
            fault: None,
            history: SplineHistory::NEW,
        };
        let state = states.entry(owner).or_insert_with(fresh);
        if state.input != input {
            *state = fresh();
        }
        // Every `compute` starts without a failure: the degree check
        // returns normally, and only the system below can throw.
        state.fault = None;
        state.computed = true;
        let count = state.points;
        let Some(degree) = spline_degree(c, input).filter(|d| (3..=count).contains(d)) else {
            // `spline.setUndefined()`
            state.defined = false;
            state.history.update(count, None);
            return None;
        };
        // The reference resizes its array before it builds the system, so
        // the new size is remembered even when the build throws.
        state.points = points;
        drop(states);
        let solved = self.spline_solve(c, input);
        let mut states = self.spline_points.lock().expect("spline states");
        let state = states.get_mut(&owner)?;
        let change = match solved {
            Ok(Some(_)) => Solved::Replaced,
            Ok(None) => Solved::Undefined,
            Err(_) => Solved::Kept,
        };
        state.history.update(count, Some((degree, change)));
        match solved {
            Ok(Some(spline)) => {
                // `setFun`: the one retained solution is replaced
                state.expression = Some(spline);
                state.defined = true;
            }
            // A solve without result leaves the curve undefined; its
            // earlier functions stay retained for the intersections.
            Ok(None) => state.defined = false,
            // The throw: the defined flag and the functions stay as the
            // previous `compute` left them, whether defined or not.
            Err(fault) => {
                state.fault = Some(fault);
                let mut copies = self.copies.lock().expect("copies");
                if copies.0 > 0 {
                    copies.1.get_or_insert(fault);
                }
            }
        }
        (state.defined && state.expression.is_some()).then_some(Value::Curve {
            start: 0.0,
            end: 1.0,
        })
    }

    /// The functions the spline object `id` holds now: those of its last
    /// `compute`. They are not the solve of the current list when that
    /// `compute` threw or when an update ended before it. The object holds
    /// them, not its inputs: another spline of the same list has its own.
    pub(super) fn spline_of(
        &self,
        c: &Construction,
        id: Id,
        input: SplineInput,
    ) -> Option<Arc<Spline>> {
        {
            let states = self.spline_points.lock().expect("spline states");
            if let Some(state) = states.get(&id.index()) {
                if state.input == input && state.computed {
                    return state.defined.then(|| state.expression.clone()).flatten();
                }
            }
        }
        self.spline(c, input)
    }

    /// The exception the reference threw in the last `compute` of the
    /// spline object `id` (see [`SplineFault`]); `None` for an object that
    /// computed normally, defined or not. The states of a locus's
    /// construction copy are apart: sampling neither sets nor clears this.
    pub(crate) fn spline_fault(&self, id: Id, input: SplineInput) -> Option<SplineFault> {
        let states = self.spline_points.lock().expect("spline states");
        let state = states.get(&id.index())?;
        // a state left by an earlier definition says nothing about this one
        (state.input == input).then_some(state.fault).flatten()
    }

    /// Whether the last update of the spline object `id` gives another result
    /// without the update before it: a journal has to keep both.
    pub(crate) fn spline_is_ordered(&self, id: Id) -> bool {
        let states = self.spline_points.lock().expect("spline states");
        states
            .get(&id.index())
            .is_some_and(|state| state.history.ordered)
    }

    fn has_splines(&self) -> bool {
        !self.spline_points.lock().expect("spline states").is_empty()
    }

    /// The spline objects that another `compute` changes with the inputs
    /// they have (see [`SplineState::is_unsettled`]).
    pub(crate) fn unsettled_splines(&self, c: &Construction) -> Vec<usize> {
        let states = self.spline_points.lock().expect("spline states");
        states
            .iter()
            .filter(|&(&owner, state)| state.is_unsettled(c) && state.is_of(c, owner))
            .map(|(&owner, _)| owner)
            .collect()
    }

    /// Drops the state of every spline object that differs from the one a
    /// new `AlgoSpline` of its list starts with, and names those objects.
    pub(crate) fn reset_splines(&self, c: &Construction) -> Vec<usize> {
        let mut reset = Vec::new();
        self.spline_points
            .lock()
            .expect("spline states")
            .retain(|&owner, state| {
                let points = c.elements(state.input.points).map_or(0, |list| list.len());
                let kept =
                    !state.is_of(c, owner) || state.points == points && !state.is_unsettled(c);
                if !kept {
                    reset.push(owner);
                }
                kept
            });
        reset
    }

    pub(super) fn retained_spline(&self, id: Id, input: SplineInput) -> Option<Arc<Spline>> {
        let states = self.spline_points.lock().expect("spline states");
        let state = states.get(&id.index())?;
        (state.input == input)
            .then_some(state.expression.as_ref()?)
            .cloned()
    }

    pub(super) fn spline(&self, c: &Construction, input: SplineInput) -> Option<Arc<Spline>> {
        self.spline_solve(c, input).ok().flatten()
    }

    fn spline_solve(&self, c: &Construction, input: SplineInput) -> SplineSolve {
        if let Some(spline) = self.splines.lock().expect("spline cache").get(&input) {
            return spline.clone();
        }
        let spline = Spline::solve(c, input).map(|spline| spline.map(Arc::new));
        self.splines
            .lock()
            .expect("spline cache")
            .insert(input, spline.clone());
        spline
    }
}

impl Construction {
    /// The failure of the last update of the spline `id`, when the
    /// reference's `AlgoSpline.compute` throws for the same inputs: after a
    /// change of its list, the point count the spline remembered can admit
    /// a degree that the system of the current list has no room for.
    ///
    /// The spline is as its previous `compute` left it then, defined with its
    /// earlier functions or undefined. `None` for every other object and for
    /// a spline whose last `compute` returned normally.
    pub fn spline_fault(&self, id: Id) -> Option<SplineFault> {
        match self.def(id) {
            Def::Analysis(AnalysisDef::Spline(input)) => self.analysis.spline_fault(id, input),
            _ => None,
        }
    }

    /// The exception that the last update of the free object `root` ended
    /// with in the reference. To be asked right after an edit of `root`
    /// (`set_number`, `move_point`), which computed every spline below it
    /// up to the one that threw.
    ///
    /// The edit itself returns `Ok`: as in the reference, the object has its
    /// new value before the spline throws, and the callers journal the edit
    /// like one that succeeded.
    pub fn update_fault(&self, root: Id) -> Option<SplineFault> {
        self.interrupted[&self.update_ended_at(&[root])?.0]
    }

    /// Puts `next` in place of the exception that ended an update since it
    /// was last asked for, whatever object was edited, and returns that one.
    pub fn replace_update_exception(&mut self, next: Option<SplineFault>) -> Option<SplineFault> {
        std::mem::replace(&mut self.update_exception, next)
    }

    /// Whether the construction has computed a spline.
    pub fn has_splines(&self) -> bool {
        self.analysis.has_splines()
    }

    /// The object whose exception ended the last update of `roots`: a
    /// spline, or a locus whose samples met one. The objects that depend on
    /// `roots` and come after it in the construction were not updated (see
    /// [`Self::is_evaluated_before`]).
    pub fn update_ended_at(&self, roots: &[Id]) -> Option<Id> {
        self.unsettled_below(roots)
            .into_iter()
            .filter(|id| matches!(self.interrupted.get(&id.0), Some(Some(_))))
            .min_by_key(|&id| self.evaluation_rank(id))
    }

    /// Whether an update computes `id` before `other`.
    pub fn is_evaluated_before(&self, id: Id, other: Id) -> bool {
        self.evaluation_rank(id) < self.evaluation_rank(other)
    }
}

/// The degree of a spline: `(int) degree.getDouble()`, 3 by default.
pub(super) fn spline_degree(c: &Construction, input: SplineInput) -> Option<usize> {
    match input.degree {
        Some(id) => {
            let degree = c.number(Id(id as usize))?;
            // Java's narrowing: NaN is 0, out of range saturates
            Some(if degree.is_nan() {
                0
            } else {
                degree.max(0.0) as usize
            })
        }
        None => Some(3),
    }
}

impl AnalysisDef {
    pub(crate) fn outputs(c: &Construction, function: Id, mode: Mode) -> Vec<Def> {
        let removes_outputs = match mode {
            Mode::Polynomial if c.kind(function) != Kind::Function => false,
            Mode::Roots(_) | Mode::Extremum(Some(_)) => true,
            Mode::Polynomial | Mode::Extremum(None) => {
                let work = crate::expr::IntersectionWork::new();
                !work.analysis_is_restricted(c, function)
                    && work
                        .analysis_polynomials(c, function, usize::from(mode != Mode::Polynomial))
                        .is_none()
            }
            _ => false,
        };
        let input = RootInput {
            function,
            mode,
            removes_outputs,
        };
        (0..input.result_count(c).max(1))
            .filter_map(|slot| input.slot(slot))
            .collect()
    }

    /// The slot of an output that its command removes while it has no root
    /// for it (`AlgoRoots.initPoints`, `AlgoExtremumMulti.initPoints`).
    pub fn removable_slot(self) -> Option<usize> {
        match self {
            Self::Root { input, slot } if input.removes_outputs => Some(slot as usize),
            _ => None,
        }
    }

    /// The slot of an output of `Roots(f, a, b)`, the interval form of
    /// `AlgoRoots`; `None` for every other root command. Its `initPoints`
    /// never detaches the point of the first slot.
    pub(crate) fn interval_root_slot(self) -> Option<usize> {
        match self {
            Self::Root {
                input:
                    RootInput {
                        mode: Mode::Roots(Some(_)),
                        ..
                    },
                slot,
            } => Some(slot as usize),
            _ => None,
        }
    }

    /// The number of outputs the command of a root has now.
    pub fn output_count(self, c: &Construction) -> usize {
        match self {
            Self::Root { input, .. } => input.result_count(c).max(1),
            _ => 1,
        }
    }

    /// Whether the command looks for its roots in the interval of the view.
    pub fn searches_view(self) -> bool {
        matches!(
            self,
            Self::Root {
                input: RootInput {
                    mode: Mode::Roots(None) | Mode::Polynomial | Mode::Extremum(None),
                    ..
                },
                ..
            }
        )
    }

    pub(crate) fn uses_view(self) -> bool {
        matches!(
            self,
            Self::Root {
                input: RootInput {
                    mode: Mode::Roots(_) | Mode::Polynomial | Mode::Extremum(_),
                    ..
                },
                ..
            }
        )
    }
}

impl Group for AnalysisDef {
    fn kind(&self) -> Kind {
        match self {
            Self::Root { .. } => Kind::Point,
            Self::Curvature { output, .. } => output.kind(),
            Self::Spline(_) | Self::ParametricDerivative(_) => Kind::Curve,
        }
    }

    fn parents(&self) -> Parents {
        match *self {
            Self::Root {
                input: RootInput { function, mode, .. },
                ..
            } => match mode {
                Mode::Seed(seed) => Parents::of(&[function, Id(seed as usize)]),
                Mode::SingleInterval(a, b)
                | Mode::Roots(Some((a, b)))
                | Mode::Extremum(Some((a, b))) => {
                    Parents::of(&[function, Id(a as usize), Id(b as usize)])
                }
                _ => Parents::of(&[function]),
            },
            Self::Curvature { point, source, .. } => Parents::of(&[point, source]),
            Self::ParametricDerivative(source) => Parents::of(&[source]),
            Self::Spline(SplineInput {
                points,
                degree,
                weight,
            }) => match (degree, weight) {
                (Some(d), Some(w)) => Parents::of(&[points, Id(d as usize), Id(w as usize)]),
                (Some(d), None) => Parents::of(&[points, Id(d as usize)]),
                (None, Some(w)) => Parents::of(&[points, Id(w as usize)]),
                (None, None) => Parents::of(&[points]),
            },
        }
    }

    fn check(&self, c: &Construction) -> Result<(), Error> {
        match *self {
            Self::Root { input, .. } => {
                if input.mode == Mode::Polynomial {
                    c.expect(
                        input.function,
                        &[Kind::Function, Kind::Line, Kind::Segment, Kind::Ray],
                    )?;
                } else {
                    c.expect(input.function, &[Kind::Function])?;
                }
                for &id in self.parents().as_slice().iter().skip(1) {
                    c.expect(id, NUMBER)?;
                }
                Ok(())
            }
            Self::Curvature { point, source, .. } => {
                c.expect(point, POINT)?;
                c.expect(
                    source,
                    &[
                        Kind::Function,
                        Kind::Curve,
                        Kind::Conic,
                        Kind::Circle,
                        Kind::Arc,
                        Kind::Sector,
                    ],
                )
            }
            Self::ParametricDerivative(source) => c.expect(source, &[Kind::Curve]),
            Self::Spline(SplineInput {
                points,
                degree,
                weight,
            }) => {
                c.expect(points, &[Kind::List])?;
                if let Some(degree) = degree {
                    c.expect(Id(degree as usize), NUMBER)?;
                }
                if let Some(weight) = weight {
                    c.expect(Id(weight as usize), &[Kind::Function, Kind::FunctionNVar])?;
                }
                Ok(())
            }
        }
    }

    fn compute(&self, c: &Construction) -> Option<Value> {
        match *self {
            Self::Root { input, slot } => c.analysis.roots(c, input, |points| {
                let &(x, y) = points.get(slot as usize)?;
                (x.is_finite() && y.is_finite()).then_some(Value::Point { x, y })
            }),
            Self::Curvature {
                point,
                source,
                output,
            } => curvature::compute(c, point, source, output),
            Self::ParametricDerivative(source) => {
                let value @ Value::Curve { .. } = c.value(source) else {
                    return None;
                };
                Some(value)
            }
            // without an object, the check reads the current list
            Self::Spline(input) => {
                let points = c.elements(input.points)?.len();
                if !spline_degree(c, input).is_some_and(|d| (3..=points).contains(&d)) {
                    return None;
                }
                c.analysis.spline(c, input).map(|_| Value::Curve {
                    start: 0.0,
                    end: 1.0,
                })
            }
        }
    }

    fn parse(_c: &Construction, _func: &str, _args: &[&str]) -> Option<Result<Self, String>> {
        None
    }
}
