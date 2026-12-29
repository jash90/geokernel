//! A conic pair and its labelled, indexed or nearest output.

use super::{
    circle_points,
    conics::{
        equal_quadratic_parts, on_part_with_precision, part_incident, Intersection, Parts,
        SavedSlots,
    },
    general_conic_points, on_circle_by_construction, on_general_conic_by_construction, other_point,
    touching_point, Conic, Pt,
};
use crate::algo::{
    arc::ArcData,
    conic_nd::{ConicData, ConicType},
    Group, Parents, CONIC_OBJECTS, POINT,
};
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
use crate::tol::STANDARD_PRECISION;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PairDef {
    pub(crate) first: Id,
    pub(crate) second: Id,
    pub(crate) output: Output,
    saved: Option<SavedPair>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SavedPair {
    slots: SavedSlots,
    special: bool,
    nearest: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Output {
    Slot(usize),
    Index(usize),
    Number(Id),
    Nearest(Id),
}

pub(super) fn index(n: f64) -> usize {
    (n as i32).wrapping_sub(1).max(0) as usize
}

impl PairDef {
    pub(crate) fn has_saved_slots(self) -> bool {
        self.saved.is_some()
    }

    /// Use the selected conic pair solver for a literal two-circle index.
    pub(crate) fn indexed(first: Id, second: Id, which: u8) -> Self {
        Self {
            first,
            second,
            output: Output::Index(usize::from(which)),
            saved: None,
        }
    }

    pub(crate) fn with_state(self, state: &PairState) -> Self {
        self.with_pair_order(state, state)
    }

    pub(crate) fn with_pair_order(self, state: &PairState, output: &PairState) -> Self {
        Self {
            saved: Some(SavedPair {
                slots: state.intersection.saved_slots(),
                special: state.special,
                nearest: output.nearest as u8,
            }),
            ..self
        }
    }

    pub(crate) fn with_saved_slots_from(self, source: Self) -> Self {
        Self {
            saved: source.saved,
            ..self
        }
    }

    pub(crate) fn with_slot(self, slot: usize) -> Self {
        Self {
            output: Output::Slot(slot),
            ..self
        }
    }

    pub(crate) fn matches(self, other: Self) -> bool {
        (self.first, self.second) == (other.first, other.second)
            || (self.first, self.second) == (other.second, other.first)
    }

    pub(crate) fn oriented(self, c: &Construction) -> Self {
        // The first output set the operand order of this shared solver.
        // A selector can move in dependency order without changing that order.
        for id in c.construction_children(self.first) {
            let (first, second) = match c.def(id) {
                Def::IntersectConics(d) => (d.first, d.second),
                Def::IntersectCircles { c1, c2, .. } => (c1, c2),
                _ => continue,
            };
            if (first, second) == (self.first, self.second)
                || (first, second) == (self.second, self.first)
            {
                return Self {
                    first,
                    second,
                    ..self
                };
            }
        }
        self
    }

    pub(crate) fn previous(self, c: &Construction) -> Option<Id> {
        c.construction_children(self.first)
            .rev()
            .find(|&id| matches!(c.def(id), Def::IntersectConics(d) if self.matches(d)))
    }

    /// The point of each conic that is on the other one by construction. Only
    /// the first of a conic counts, also where it is not on a part
    /// (`AlgoIntersectConics.getPointFrom1on2` ends its search there).
    pub(crate) fn common_points(self, c: &Construction) -> [Option<Id>; 2] {
        let shared = |a, b| {
            let points = if c.kind(a) == Kind::Circle {
                let [p, q, r] = circle_points(c, a);
                [p, q, r, None, None]
            } else {
                general_conic_points(c, a)
            };
            points.into_iter().flatten().find(|&p| {
                if c.kind(b) == Kind::Circle {
                    on_circle_by_construction(c, p, b)
                } else {
                    on_general_conic_by_construction(c, p, b)
                }
            })
        };
        [
            shared(self.first, self.second),
            shared(self.second, self.first),
        ]
    }

    pub(crate) fn create(
        self,
        c: &Construction,
        previous: Option<&PairState>,
        continuous: bool,
    ) -> PairState {
        let continuous = continuous && self.plain_circles(c);
        let fixed_circles = self.plain_circles(c) && !continuous;
        if let Some(saved) = self.saved {
            let mut state = PairState {
                special: saved.special,
                nearest: usize::from(saved.nearest),
                common: self.common_points(c),
                ..PairState::default()
            };
            state.intersection.restore_slots(saved.slots);
            if fixed_circles {
                state.intersection.fixed_order();
            }
            state.refresh(self, c, continuous);
            return state;
        }
        let mut state = previous.cloned().unwrap_or_default();
        state.nearest = 0;
        if fixed_circles {
            state.intersection.fixed_order();
        }
        state.refresh(self, c, continuous);
        if previous.is_none() {
            state.common = self.common_points(c);
            state.special = state.circle_intersections(c).is_some();
        }
        if let Output::Slot(slot) = self.output {
            state.intersection.label(slot);
        } else if !fixed_circles {
            state.intersection.reset_permutation();
            state.recompute(continuous);
        }
        state
    }

    fn plain_circles(self, c: &Construction) -> bool {
        c.kind(self.first) == Kind::Circle && c.kind(self.second) == Kind::Circle
    }

    pub(crate) fn multi(c: &Construction, func: &str, args: &[&str]) -> Option<Self> {
        let ("Intersect", [first, second]) = (func, args) else {
            return None;
        };
        let pair = Self::pair(c, first, second, Output::Slot(0))?;
        // A circle with itself has at most its first incident point. Keep
        // the original definition and its creation-time incidence flag.
        (pair.first != pair.second || !pair.plain_circles(c)).then_some(pair)
    }

    fn pair(c: &Construction, first: &str, second: &str, output: Output) -> Option<Self> {
        let (first, second) = (c.id(first)?, c.id(second)?);
        (CONIC_OBJECTS.contains(&c.kind(first)) && CONIC_OBJECTS.contains(&c.kind(second)))
            .then_some(Self {
                first,
                second,
                output,
                saved: None,
            })
    }
}

impl Group for PairDef {
    fn kind(&self) -> Kind {
        Kind::Point
    }

    fn parents(&self) -> Parents {
        match self.output {
            Output::Number(id) | Output::Nearest(id) => Parents::of(&[self.first, self.second, id]),
            Output::Slot(_) | Output::Index(_) => Parents::of(&[self.first, self.second]),
        }
    }

    fn check(&self, c: &Construction) -> Result<(), Error> {
        c.expect(self.first, CONIC_OBJECTS)?;
        c.expect(self.second, CONIC_OBJECTS)?;
        match self.output {
            Output::Number(id) => c.expect(id, &[Kind::Number]),
            Output::Nearest(id) => c.expect(id, POINT),
            Output::Slot(slot) if slot >= 4 => Err(Error::BadIndex(slot as u8)),
            _ => Ok(()),
        }
    }

    fn compute(&self, c: &Construction) -> Option<Value> {
        c.preview_conic_intersection(*self)
    }

    fn parse(c: &Construction, func: &str, args: &[&str]) -> Option<Result<Self, String>> {
        let ("Intersect", [first, second, selector]) = (func, args) else {
            return None;
        };
        let mut pair = Self::pair(c, first, second, Output::Index(0))?;
        if pair.plain_circles(c) && matches!(*selector, "1" | "2") && pair.previous(c).is_none() {
            // Keep the original indexed circle definition used by callers.
            return None;
        }
        pair.output = match c.id(selector).map(|id| (id, c.kind(id))) {
            Some((id, Kind::Point)) => Output::Nearest(id),
            Some((id, kind)) if kind.is_number() => Output::Number(id),
            _ => match crate::expr::plain_number(selector) {
                Some(n) => Output::Index(index(n)),
                None => {
                    return Some(Err(format!(
                        "expected an intersection index or point, got `{selector}`"
                    )))
                }
            },
        };
        Some(Ok(pair))
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Operand {
    Full(ConicData),
    /// An arc or a sector with its flag for outlying intersections.
    Limited(ArcData, bool),
}

impl Operand {
    pub(super) fn get(c: &Construction, id: Id) -> Option<Self> {
        if let Some(part) = c.arc(id) {
            part.defined
                .then_some(Self::Limited(part, c.allow_outlying_intersections(id)))
        } else {
            c.conic(id).filter(|d| d.defined).map(Self::Full)
        }
    }

    pub(super) fn conic(&self) -> &ConicData {
        match self {
            Self::Full(data) => data,
            Self::Limited(part, _) => &part.conic,
        }
    }

    pub(super) fn part(&self) -> Option<&ArcData> {
        match self {
            Self::Full(_) => None,
            Self::Limited(part, _) => Some(part),
        }
    }

    /// `isIntersectionPointIncident`: a full conic and a part that allows
    /// outlying intersections take every point of their conic, a part
    /// otherwise only the points of the part.
    pub(super) fn contains(&self, point: (f64, f64)) -> bool {
        match self {
            Self::Full(_) => true,
            Self::Limited(part, outlying) => part_incident(part, *outlying, point),
        }
    }

    /// `isOnPath`, for a part whether or not it allows outlying
    /// intersections.
    fn on_path(&self, point: (f64, f64), precision: f64) -> bool {
        match self {
            Self::Full(conic) => conic.on_full_conic(point, precision),
            Self::Limited(part, _) => on_part_with_precision(part, point, precision),
        }
    }

    pub(super) fn same(a: Option<Self>, b: Option<Self>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(Self::Full(a)), Some(Self::Full(b))) => a.same(&b),
            (Some(Self::Limited(a, outlying)), Some(Self::Limited(b, other))) => {
                a.same(&b) && outlying == other
            }
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PairState {
    operands: [Option<Operand>; 2],
    intersection: Intersection,
    nearest: usize,
    common: [Option<Id>; 2],
    special: bool,
}

impl PairState {
    pub(crate) fn swap_circle_slots(&mut self) {
        self.intersection.swap_circle_slots();
    }

    /// The output `def` gets its label (`AlgoIntersect.avoidDoubleTangentPoint`
    /// spares a labelled second point).
    pub(crate) fn label_output(&mut self, def: PairDef) {
        if def.output == Output::Slot(1) {
            self.intersection.keep_labelled_duplicate();
        }
    }

    pub(crate) fn refresh_definition(&mut self, def: PairDef, c: &Construction) {
        self.common = def.common_points(c);
        self.special = self.circle_intersections(c).is_some();
    }

    pub(crate) fn refresh(&mut self, def: PairDef, c: &Construction, continuous: bool) {
        let operands = [Operand::get(c, def.first), Operand::get(c, def.second)];
        if !Operand::same(operands[0], self.operands[0])
            || !Operand::same(operands[1], self.operands[1])
        {
            self.operands = operands;
            self.recompute(continuous && def.plain_circles(c));
        }
    }

    /// One more update with the same operands. It fixes the slots.
    pub(crate) fn settle(&mut self) {
        self.recompute(false);
    }

    fn recompute(&mut self, continuous: bool) {
        if let [Some(a), Some(b)] = &self.operands {
            self.intersection.update(
                a.conic(),
                b.conic(),
                Parts::new(a.part(), b.part()),
                continuous,
                |point| a.contains(point) && b.contains(point),
            );
        } else {
            self.intersection.undefined();
        }
    }

    pub(crate) fn for_output(&self, old: &Self) -> Self {
        let mut output = self.clone();
        output.nearest = old.nearest;
        output
    }

    pub(crate) fn value(&mut self, def: PairDef, c: &Construction) -> Option<Value> {
        let points = if self.special {
            self.circle_intersections(c)
                .unwrap_or_else(|| self.intersection.current())
        } else {
            self.intersection.current()
        };
        let slot = match def.output {
            Output::Slot(slot) | Output::Index(slot) => slot,
            Output::Number(id) => index(c.number(id).unwrap_or(f64::NAN)),
            Output::Nearest(id) => {
                if let Some(seed) = c.point(id) {
                    self.nearest = closest(points, seed);
                }
                self.nearest
            }
        };
        let (x, y) = (*points.get(slot)?)?;
        Some(Value::Point { x, y })
    }

    fn circle_intersections(&self, c: &Construction) -> Option<[Pt; 4]> {
        let [Some(first), Some(second)] = &self.operands else {
            return None;
        };
        let (a, b) = (first.conic(), second.conic());
        if a.ty != ConicType::Circle || b.ty != ConicType::Circle {
            return None;
        }
        let common = self.common.into_iter().flatten().find_map(|id| {
            let p = c.point(id)?;
            (first.on_path(p, STANDARD_PRECISION) && second.on_path(p, STANDARD_PRECISION))
                .then_some(p)
        });
        let common = Some(common?);
        let circle = |d: &ConicData| Conic::new(d.midpoint[0], d.midpoint[1], d.half_axes[0]);
        let parts = Parts::new(first.part(), second.part());
        let found = touching_point(&circle(a), &circle(b)).unwrap_or_else(|| {
            let mut points = [None; 4];
            let [p, q, ..] = equal_quadratic_parts(a, b, parts, &mut points, STANDARD_PRECISION);
            [p, q]
        });
        let other = other_point(&found, common);
        let on_both = |p: Pt| p.filter(|&p| first.contains(p) && second.contains(p));
        Some([on_both(common), on_both(other), None, None])
    }
}

pub(super) fn closest<const N: usize>(points: [Pt; N], (x, y): (f64, f64)) -> usize {
    let mut best = 0;
    let mut distance = f64::INFINITY;
    for (i, (u, v)) in points
        .into_iter()
        .enumerate()
        .filter_map(|(i, p)| Some((i, p?)))
    {
        let d = (u - x) * (u - x) + (v - y) * (v - y);
        if distance - d > STANDARD_PRECISION {
            distance = d;
            best = i;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use crate::kernel::{Construction, Value};
    use crate::script;

    /// `AlgoIntersectConics.handleSpecialCase` takes a part of a circle as
    /// the circle: the point it starts at, on the other circle, is the first
    /// intersection, whatever its rounded parameter on the part.
    #[test]
    fn an_arc_and_a_circle_share_the_point_the_arc_starts_at() {
        let c = script::load(concat!(
            "B = (1, 3)\nC = (4, -2)\nk = Circle(B, C)\nD = (-2, -3)\n",
            "s = CircularSector(D, C, B)\nP = Intersect(k, s, 1)\n",
            "Q = Intersect(k, s, 2)\nR = Intersect(s, k, 1)\n",
        ))
        .unwrap();
        let shared = Value::Point { x: 4.0, y: -2.0 };
        assert_eq!(c.value(c.id("P").unwrap()), shared);
        assert_eq!(c.value(c.id("Q").unwrap()), Value::Undefined);
        assert_eq!(c.value(c.id("R").unwrap()), shared);
    }

    /// `getPointFrom1on2` looks no further than the first shared point, and
    /// the other intersection is rounded to a decimal fraction as near to the
    /// part (`testPoints`: `GeoConicPart.distance`); all recorded.
    #[test]
    fn two_parts_of_circles_meet_where_both_end() {
        for (points, first, second, wanted) in [
            (
                "A = (2, 0)\nB = (-5, -3)\nC = (5, 3)",
                "Semicircle(B, A)",
                "CircumcircularArc(C, A, B)",
                [(-5.0, -3.0), (2.0, 0.0)],
            ),
            (
                "A = (0, -2)\nB = (-1, 1)\nC = (-2, 2)",
                "Semicircle(A, B)",
                "CircumcircularSector(A, C, B)",
                [(0.0, -2.0), (-1.0, 1.0)],
            ),
            (
                "A = (-4, 3)\nB = (4, 1)\nC = (2, 3)\nD = (2, 2)",
                "CircumcircularArc(A, B, C)",
                "CircumcircularSector(D, A, B)",
                [(-4.0, 3.0), (4.0, 1.0)],
            ),
            (
                "A = (-4, 3)\nB = (4, 1)\nC = (1, 3)\nD = (2, 2)",
                "CircumcircularArc(A, B, C)",
                "CircumcircularSector(D, A, B)",
                [(4.0, 1.0), (f64::NAN, f64::NAN)],
            ),
        ] {
            let source = format!(
                "{points}\nc = {first}\nd = {second}\nP = Intersect(c, d, 1)\nQ = Intersect(c, d, 2)"
            );
            let c = script::load(&source).unwrap();
            for (label, (x, y)) in ["P", "Q"].into_iter().zip(wanted) {
                let found = c.point(c.id(label).unwrap());
                let right = match found {
                    Some((u, v)) => (u - x).hypot(v - y) < 1e-9,
                    None => x.is_nan(),
                };
                assert!(right, "{label} of {first} and {second}: {found:?}");
            }
        }
    }

    #[test]
    fn continuous_slots_keep_their_branches_after_tangency() {
        let mut c = script::load(concat!(
            "A = (0, 0)\nB = (6, 0)\nr = 5\n",
            "k = Circle(A, r)\nh = Circle(B, r)\nP = Intersect(k, h)",
        ))
        .unwrap();
        let b = c.id("B").unwrap();
        let p = c.id("P_{1}").unwrap();
        let q = c.id("P_{2}").unwrap();
        let above = |value| matches!(value, Value::Point { y, .. } if y > 0.0);
        assert!(above(c.value(p)));
        assert!(!above(c.value(q)));
        c.set_conic_intersections_continuous(true);
        c.move_point(b, 10.0, 0.0).unwrap();
        assert_eq!(c.value(p), c.value(q));
        c.move_point(b, 11.0, 0.0).unwrap();
        assert_eq!(c.value(p), Value::Undefined);
        c.move_point(b, -6.0, 0.0).unwrap();
        assert!(above(c.value(p)));
        assert!(matches!(c.value(q), Value::Point { y, .. } if y < 0.0));
    }

    #[test]
    fn rolled_back_pair_leaves_no_state_attached_to_the_reused_ids() {
        let mut c =
            script::load("k = Conic({1, 4, -16, 0, 0, 0})\nh = Conic({4, 1, -12, 0, 0, 0})")
                .unwrap();
        let before = c.checkpoint();
        let p = script::exec(&mut c, "P = Intersect(k, h, 1)")
            .unwrap()
            .unwrap();
        c.rollback(before).unwrap();
        let q = script::exec(&mut c, "Q = Intersect(h, k, 3)")
            .unwrap()
            .unwrap();
        assert_eq!(p, q);
        let fresh = script::load(concat!(
            "k = Conic({1, 4, -16, 0, 0, 0})\nh = Conic({4, 1, -12, 0, 0, 0})\n",
            "Q = Intersect(h, k, 3)",
        ))
        .unwrap();
        assert_eq!(c.value(q), fresh.value(fresh.id("Q").unwrap()));
    }

    #[test]
    fn rebuilt_index_keeps_the_candidate_order_of_its_full_pair() {
        let mut c = script::load(concat!(
            "A = (0, -1)\nB = (1, -1)\nd = Line(A, B)\nF = (0, 1)\n",
            "G = (-3, 0)\nH = (3, 0)\nQ = (2, 1)\nk = Parabola(F, d)\n",
            "h = Hyperbola(G, H, Q)\nR = Intersect(k, h)\nn = 2\n",
            "S = Intersect(k, h, n)",
        ))
        .unwrap();
        let mut rebuilt = Construction::new();
        for id in c.ids() {
            rebuilt.add(c.label(id), c.def(id)).unwrap();
        }
        for source in [&mut c, &mut rebuilt] {
            let value = |c: &Construction, label| c.value(c.id(label).unwrap());
            assert_eq!(value(source, "S"), value(source, "R_{2}"));
            source.set_number(source.id("n").unwrap(), 3.0).unwrap();
            assert_eq!(value(source, "S"), value(source, "R_{3}"));
            source
                .move_point(source.id("F").unwrap(), -1.371405, 4.129732)
                .unwrap();
            assert_eq!(value(source, "S"), value(source, "R_{3}"));
        }
        for label in ["R_{1}", "R_{2}", "R_{3}", "R_{4}", "S"] {
            assert_eq!(
                c.value(c.id(label).unwrap()),
                rebuilt.value(rebuilt.id(label).unwrap())
            );
        }
    }
}
