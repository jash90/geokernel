//! What becomes of the bars and slices of a chart whose label takes another
//! definition (`Construction.replace`).

use super::{Construction, Def, Id, Kind, Value};
use crate::algo::charts::ChartDef;
use crate::expr;
use std::collections::BTreeSet;

/// The change of a chart with parts that gets another definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redefined {
    /// The chart has this definition already.
    Same,
    /// The chart stays, and its inputs take other values
    /// (`AlgoElement.setFrom`).
    Values,
    /// Another chart of this kind, with so many parts, takes its place.
    Chart(Kind, usize),
    /// An object without parts takes its place.
    Other,
}

/// A definition a chart with parts was refused.
#[derive(Clone, Debug)]
pub(super) struct Refused {
    chart: Id,
    change: Redefined,
    /// The labelled objects it reads and the chart does not.
    added: Vec<Id>,
}

impl Construction {
    fn refused_definition(&self, id: Id) -> Option<&Refused> {
        self.redefined_chart.as_ref().filter(|new| new.chart == id)
    }

    /// What the definition that `id` was just refused makes of its parts.
    /// `None` when it is no chart with parts.
    pub fn redefined_parts(&self, id: Id) -> Option<Redefined> {
        Some(self.refused_definition(id)?.change)
    }

    /// The labelled objects that this definition reads and `id` does not.
    pub fn redefined_inputs(&self, id: Id) -> &[Id] {
        self.refused_definition(id).map_or(&[], |new| &new.added)
    }

    /// The same for the chart `old`, whose label was given to `new`.
    pub(super) fn redefined_parts_of(&self, old: Id, new: Id) -> Option<Refused> {
        let chart = |id: Id| match self.def(id) {
            Def::Chart(chart) if chart.has_bar_style() => Some(chart),
            _ => None,
        };
        let before = chart(old)?;
        let change = chart(new).map_or(Redefined::Other, |after| {
            let parts = || self.chart(new).map_or(0, |chart| chart.parts());
            self.kept_chart(before, (new, after))
                .unwrap_or_else(|| Redefined::Chart(self.kind(new), parts()))
        });
        let read = self.named_inputs(old);
        let added = self.named_inputs(new).into_iter();
        Some(Refused {
            chart: old,
            change,
            added: added.filter(|id| !read.contains(id)).collect(),
        })
    }

    /// The labelled objects that `id` reads, through its inputs without a
    /// label.
    fn named_inputs(&self, id: Id) -> BTreeSet<Id> {
        let mut pending: Vec<Id> = self.inputs(id).collect();
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if seen.insert(id) && self.is_inline(id) {
                pending.extend(self.reads(id));
            }
        }
        seen.retain(|&id| !self.is_inline(id));
        seen
    }

    /// `Same` or `Values` when a chart stays the object it is with the inputs
    /// of the chart `after`.
    fn kept_chart(&self, before: ChartDef, (new, after): (Id, ChartDef)) -> Option<Redefined> {
        let inputs = before.inputs_beside(after, self)?;
        if inputs.iter().all(|&pair| self.same_input(pair)) {
            return Some(if self.draws_inputs(new) {
                Redefined::Values
            } else {
                Redefined::Same
            });
        }
        (inputs.iter().all(|&pair| self.settable_input(pair))).then_some(Redefined::Values)
    }

    /// Whether an input of `id` without a label draws a random number, which
    /// the same definition draws again (`AlgoElement.updateUnlabeledRandomGeos`).
    pub fn draws_inputs(&self, id: Id) -> bool {
        let mut pending: Vec<Id> = self.inputs(id).collect();
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if self.is_inline(id) && seen.insert(id) {
                if self.has_own_random_draws(id) {
                    return true;
                }
                pending.extend(self.reads(id));
            }
        }
        false
    }

    /// Whether two inputs of charts have one definition.
    fn same_input(&self, pair: [Option<Id>; 2]) -> bool {
        match pair {
            [Some(old), Some(new)] => expr::inline::same_input(self, old, new),
            [None, None] => true,
            // The centre of a pie that names none.
            [Some(center), None] | [None, Some(center)] => {
                self.is_constant_input(center)
                    && matches!(self.value(center), Value::Point { x: 0.0, y: 0.0 })
            }
        }
    }

    /// Whether `AlgoElement.setFrom` can go from one input of a chart to the
    /// other: they are one object, or constants of one class.
    fn settable_input(&self, pair: [Option<Id>; 2]) -> bool {
        match pair {
            [Some(old), Some(new)] => {
                old == new
                    || self.kind(old) == self.kind(new)
                        && [old, new].iter().all(|&id| self.is_constant_input(id))
            }
            [None, None] => true,
            [Some(center), None] | [None, Some(center)] => self.is_constant_input(center),
        }
    }

    /// Whether `id` was written in the place of an argument.
    pub(crate) fn is_inline(&self, id: Id) -> bool {
        self.label(id).starts_with('\0')
    }

    fn is_constant_input(&self, id: Id) -> bool {
        self.is_inline(id)
            && match self.def(id) {
                Def::Expr(def) => expr::inline::is_constant(self, def),
                def => def.is_free(),
            }
    }
}

#[cfg(test)]
mod input_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Inputs as in the cases 13 to 23 of the topic `chart-parts`.
    #[test]
    fn a_refused_definition_says_what_becomes_of_the_parts() {
        let script = "k = 2\nL = {2, 3, 4}\nM = {2, 3, 4}\nA = (0, 0)\nB = (3, 0)\n\
            f(x) = x^2\ng(x) = x^2\nh(x) = x + 2";
        let list = "{2, 3, 4}";
        let bars = |xs: &str, ys: &str| format!("BarChart({xs}, {ys})");
        let plain = bars(list, list);
        let integral = |bounds: &str| bars(&format!("{{Integral(f, {bounds}), 3, 4}}"), list);
        let wide = |width: &str| format!("BarChart({list}, {list}, {width})");
        let joined = |join: &str| format!("StepGraph({list}, {list}, {join})");
        let centred = |center: &str| format!("PieChart({{1, 2}}, {center})");
        let other = |first: &str, last| {
            let ys = format!("{{2, 3, {last}}}");
            bars(&format!("{{{first}, 3, 4}}"), &ys)
        };
        let chart = |kind, parts| Some(Redefined::Chart(kind, parts));
        let number = |parts| chart(Kind::Number, parts);
        let pie = |parts| chart(Kind::PieChart, parts);
        let (same, values) = (Some(Redefined::Same), Some(Redefined::Values));
        let mut wrong = Vec::new();
        for (old, new, change) in [
            (&*plain, &*plain, same),
            (&plain, "BarChart[{2,3,4},{2,3,4}]", same),
            (&plain, &bars(list, "{2, 3, 9}"), values),
            (&plain, &bars("{1 + 1, sqrt(9), 4}", list), values),
            (&plain, &bars("{2, 3}", "{2, 3}"), values),
            (&plain, &format!("BarChart({list}, {list}, 1)"), number(3)),
            (&plain, &format!("BarChart({list}, {list}, -1)"), number(0)),
            (&plain, &format!("StickGraph({list}, {list})"), number(3)),
            (&plain, &bars("L", list), number(3)),
            (&bars("L", list), &bars("L", list), same),
            (&bars("L", list), &bars("L", "{2, 3, 9}"), values),
            (&bars("L", list), &bars("M", list), number(3)),
            (&bars("{k, 3, 4}", list), &bars("{k, 3, 4}", list), same),
            (
                &bars("{k, 3, 4}", list),
                &bars("{k, 3, 4}", "{2, 3, 9}"),
                number(3),
            ),
            (&plain, "PieChart({1, 2})", chart(Kind::PieChart, 2)),
            ("PieChart({1, 2})", "PieChart({1, 2})", same),
            ("PieChart({1, 2})", "PieChart({1, 2}, (0, 0))", same),
            ("PieChart({1, 2}, (1, 1))", "PieChart({1, 2})", values),
            (
                "PieChart({1, 2})",
                "PieChart({1, 2}, (1, 1), 2)",
                chart(Kind::PieChart, 2),
            ),
            (
                &bars("{random(), 3, 4}", list),
                &bars("{random(), 3, 4}", list),
                values,
            ),
            (
                &bars("{Length({1, 2}), Distance(A, B), 4}", list),
                &bars("{Length({1, 2}), Distance(A, B), 4}", list),
                same,
            ),
            (
                &bars("Sort({4, 3, 2})", list),
                &bars("Sort({4, 3, 2})", list),
                same,
            ),
            (&plain, &bars("{DivisorsSum(3), 3, 4}", list), number(3)),
            // Inputs that read objects without a label.
            (&integral("0, 1"), &integral("0,1"), same),
            (&integral("0, 1"), &integral("0, 2"), number(3)),
            (&integral("0, 1"), &integral("0, k"), number(3)),
            (&integral("0, k"), &integral("0, k"), same),
            (&integral("0, 1 / 2"), &integral("0, 0.5"), number(3)),
            (
                &integral("0, 1"),
                &bars("{Integral(g, 0, 1), 3, 4}", list),
                number(3),
            ),
            (
                &integral("0, 1"),
                &bars("{NIntegral(f, 0, 1), 3, 4}", list),
                number(3),
            ),
            (&integral("0, random()"), &integral("0, random()"), values),
            (
                &bars("{2 Integral(f, 0, 1) + 1, 3, 4}", list),
                &bars("{2 * Integral(f, 0, 1) + 1, 3, 4}", list),
                same,
            ),
            (
                &bars("{2 Integral(f, 0, 1) + 1, 3, 4}", list),
                &bars("{3 Integral(f, 0, 1) + 1, 3, 4}", list),
                number(3),
            ),
            (
                &bars("{2 IntegralBetween(h, g, 0, 1), 3, 4}", list),
                &bars("{2 * IntegralBetween(h, g, 0, 1), 3, 4}", list),
                same,
            ),
            (
                &bars("{2 IntegralBetween(h, g, 0, 1), 3, 4}", list),
                &bars("{2 IntegralBetween(g, h, 0, 1), 3, 4}", list),
                number(3),
            ),
            (&integral("0, 1, true"), &integral("0, 1, (true)"), same),
            (&integral("0, 1, true"), &integral("0, 1, false"), number(0)),
            (&integral("0, 1, true"), &integral("0, 1"), number(3)),
            // A command that is an object or a part of an expression.
            (
                &bars("{2 Distance(A, B), 3, 4}", list),
                &bars("{2 * Distance(A, B), 3, 4}", list),
                same,
            ),
            (&wide("$arg(Distance(A, B))"), &wide("Distance(A, B)"), same),
            (&wide("Distance(A, B)"), &wide("$arg(Distance(A, B))"), same),
            (
                &wide("$arg(Distance(A, B))"),
                &wide("Distance(B, A)"),
                number(3),
            ),
            (
                &wide("$arg(Distance(A, B) + 1)"),
                &wide("Distance(A, B) + 1"),
                same,
            ),
            (
                &wide("$arg(Integral(f, 0, 1))"),
                &wide("$arg(Integral(f, 0, 1))"),
                same,
            ),
            (
                &centred("$arg(Midpoint(A, B))"),
                &centred("Midpoint(A, B)"),
                same,
            ),
            (
                &centred("Midpoint(A, B)"),
                &centred("$arg(Midpoint(A, B))"),
                same,
            ),
            (
                &centred("Midpoint(A, B)"),
                &centred("Midpoint(B, A)"),
                pie(2),
            ),
            // The output of a command is no constant.
            (
                &other("CommonDenominator(1 / 2, 1 / 3)", 4),
                &other("CommonDenominator(1 / 2, 1 / 3)", 9),
                number(3),
            ),
            (
                &other("FromBase(\"11\", 2)", 4),
                &other("FromBase(\"11\", 2)", 9),
                number(3),
            ),
            (
                &other("Length((3, 4))", 4),
                &other("Length((3, 4))", 9),
                number(3),
            ),
            (
                &other("If(Defined(2), 2, 5)", 4),
                &other("If(Defined(2), 2, 5)", 9),
                number(3),
            ),
            (
                &other("Sum(2, x, 1, 3)", 4),
                &other("Sum(2, x, 1, 3)", 9),
                number(3),
            ),
            (&other("nCr(4, 2)", 4), &other("nCr(4, 2)", 9), values),
            (&other("{5, 6}(1)", 4), &other("{5, 6}(1)", 9), values),
            (
                &bars("KeepIf(a > 1, a, {1, 2, 3, 4})", list),
                &bars("KeepIf(a > 1, a, {1, 2, 3, 4})", "{2, 3, 9}"),
                number(3),
            ),
            // The same value written in another way.
            (&centred("(1, 2)"), &centred("(1, 1 + 1)"), values),
            (&wide("1"), &wide("0.5 + 0.5"), values),
            (&wide("0.5"), &wide("1 / 2"), values),
            (&wide("60°"), &wide("30° + 30°"), values),
            (&wide("60°"), &wide("pi / 3"), number(3)),
            (&joined("true"), &joined("true"), same),
            (&joined("true"), &joined("1 < 2"), values),
            (&plain, "2 + 3", Some(Redefined::Other)),
            (&plain, "Histogram({0, 1}, {3})", Some(Redefined::Other)),
            ("Histogram({0, 1}, {3})", &plain, None),
            ("2 + 3", &plain, None),
        ] {
            let mut c = crate::script::load(&format!("{script}\nchart = {old}")).unwrap();
            let id = c.id("chart").unwrap();
            assert!(crate::script::exec(&mut c, &format!("chart = {new}")).is_err());
            let found = c.redefined_parts(id);
            if found != change {
                wrong.push(format!("{old} -> {new}: {found:?} instead of {change:?}"));
            }
            // The next definition forgets it.
            let k = c.id("k").unwrap();
            crate::script::exec(&mut c, "k = 3").unwrap();
            assert_eq!((c.redefined_parts(id), c.redefined_parts(k)), (None, None));
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
