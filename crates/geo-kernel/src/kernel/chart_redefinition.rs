//! What becomes of the bars and slices of a chart whose label takes another
//! definition (`Construction.replace`).

use super::{Construction, Def, Id, Kind, Value};
use crate::algo::charts::ChartDef;
use crate::expr;
use std::mem::discriminant;

/// The change of a chart with parts that gets another definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redefined {
    /// The line of the chart writes this definition already.
    Same,
    /// The chart stays, and its inputs take other values
    /// (`AlgoElement.setFrom`). Also the change in doubt: the line is written,
    /// and nothing of the chart gets lost.
    Values,
    /// Another chart of this kind, with so many parts, takes its place.
    Chart(Kind, usize),
    /// An object without parts takes its place.
    Other,
}

impl Construction {
    /// What the definition that `id` was just refused makes of its parts.
    /// `None` when it is no chart with parts.
    pub fn redefined_parts(&self, id: Id) -> Option<Redefined> {
        let (chart, change) = self.redefined_chart?;
        (chart == id).then_some(change)
    }

    /// The same for the chart `old`, whose label was given to `new`.
    pub(super) fn redefined_parts_of(&self, old: Id, new: Id) -> Option<(Id, Redefined)> {
        let chart = |id: Id| match self.def(id) {
            Def::Chart(chart) if chart.has_bar_style() => Some(chart),
            _ => None,
        };
        let before = chart(old)?;
        let change = chart(new).map_or(Redefined::Other, |after| {
            if self.keeps_chart(before, after) {
                return Redefined::Values;
            }
            let parts = self.chart(new).map_or(0, |chart| chart.parts());
            Redefined::Chart(self.kind(new), parts)
        });
        Some((old, change))
    }

    /// Whether the chart `before` stays the object it is with the inputs of
    /// `after`. In doubt it does.
    fn keeps_chart(&self, before: ChartDef, after: ChartDef) -> bool {
        before.inputs_beside(after, self).is_some_and(|inputs| {
            inputs.iter().all(|&pair| self.settable_input(pair))
                || !inputs.iter().any(|&pair| self.other_input(pair))
        })
    }

    /// Whether an input of `id` without a label draws a random number, which
    /// the same definition draws again (`AlgoElement.updateUnlabeledRandomGeos`).
    pub fn draws_inputs(&self, id: Id) -> bool {
        let mut pending: Vec<Id> = self.inputs(id).collect();
        let mut seen = std::collections::BTreeSet::new();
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

    /// Whether two inputs of charts certainly have other definitions.
    fn other_input(&self, pair: [Option<Id>; 2]) -> bool {
        match pair {
            [Some(old), Some(new)] => expr::inline::differ(self, old, new),
            [None, None] => false,
            // The centre of a pie that names none.
            [Some(center), None] | [None, Some(center)] => {
                !self.is_constant_input(center)
                    || !matches!(self.value(center), Value::Point { x: 0.0, y: 0.0 })
            }
        }
    }

    /// Whether the command of `old` stays with the inputs of `new`: both are the
    /// same command, and only constants change (`AlgoElement.setFrom`), or
    /// nothing does.
    pub fn sets_inputs(&self, old: Id, new: Id) -> bool {
        let same = match (self.def(old), self.def(new)) {
            (Def::Lines(old), Def::Lines(new)) => discriminant(&old) == discriminant(&new),
            (Def::ConicPart(old), Def::ConicPart(new)) => discriminant(&old) == discriminant(&new),
            _ => false,
        };
        let (old, new) = (self.reads(old), self.reads(new));
        let mut inputs = old.iter().zip(&new);
        let set = |(&old, &new): (&Id, &Id)| self.settable_input([Some(old), Some(new)]);
        let other = |(&old, &new): (&Id, &Id)| expr::inline::differ(self, old, new);
        same && (inputs.clone().all(set) || !inputs.any(other))
    }

    /// Whether `AlgoElement.setFrom` can go from one input of a command to the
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
                Def::Equation(_) => self.reads(id).is_empty(),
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
        let values = Some(Redefined::Values);
        let mut wrong = Vec::new();
        for (old, new, change) in [
            (&*plain, &*plain, values),
            (&plain, "BarChart[{2,3,4},{2,3,4}]", values),
            (&plain, &bars(list, "{2, 3, 9}"), values),
            (&plain, &bars("{1 + 1, sqrt(9), 4}", list), values),
            (&plain, &bars("{2, 3}", "{2, 3}"), values),
            (&plain, &format!("BarChart({list}, {list}, 1)"), number(3)),
            (&plain, &format!("BarChart({list}, {list}, -1)"), number(0)),
            (&plain, &format!("StickGraph({list}, {list})"), number(3)),
            (&plain, &bars("L", list), number(3)),
            (&bars("L", list), &bars("L", list), values),
            (&bars("L", list), &bars("L", "{2, 3, 9}"), values),
            (&bars("L", list), &bars("M", list), number(3)),
            (&bars("{k, 3, 4}", list), &bars("{k, 3, 4}", list), values),
            (
                &bars("{k, 3, 4}", list),
                &bars("{k, 3, 4}", "{2, 3, 9}"),
                number(3),
            ),
            (&plain, "PieChart({1, 2})", chart(Kind::PieChart, 2)),
            ("PieChart({1, 2})", "PieChart({1, 2})", values),
            ("PieChart({1, 2})", "PieChart({1, 2}, (0, 0))", values),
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
                values,
            ),
            (
                &bars("Sort({4, 3, 2})", list),
                &bars("Sort({4, 3, 2})", list),
                values,
            ),
            (&plain, &bars("{DivisorsSum(3), 3, 4}", list), number(3)),
            // Inputs that read objects without a label.
            (&integral("0, 1"), &integral("0,1"), values),
            (&integral("0, 1"), &integral("0, 2"), number(3)),
            (&integral("0, 1"), &integral("0, k"), number(3)),
            (&integral("0, k"), &integral("0, k"), values),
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
                values,
            ),
            (
                &bars("{2 Integral(f, 0, 1) + 1, 3, 4}", list),
                &bars("{3 Integral(f, 0, 1) + 1, 3, 4}", list),
                number(3),
            ),
            (
                &bars("{2 IntegralBetween(h, g, 0, 1), 3, 4}", list),
                &bars("{2 * IntegralBetween(h, g, 0, 1), 3, 4}", list),
                values,
            ),
            (
                &bars("{2 IntegralBetween(h, g, 0, 1), 3, 4}", list),
                &bars("{2 IntegralBetween(g, h, 0, 1), 3, 4}", list),
                number(3),
            ),
            (&integral("0, 1, true"), &integral("0, 1, (true)"), values),
            (&integral("0, 1, true"), &integral("0, 1, false"), number(0)),
            (&integral("0, 1, true"), &integral("0, 1"), number(3)),
            // A command that is an object or a part of an expression.
            (
                &bars("{2 Distance(A, B), 3, 4}", list),
                &bars("{2 * Distance(A, B), 3, 4}", list),
                values,
            ),
            (
                &wide("$arg(Distance(A, B))"),
                &wide("Distance(A, B)"),
                values,
            ),
            (
                &wide("Distance(A, B)"),
                &wide("$arg(Distance(A, B))"),
                values,
            ),
            (
                &wide("$arg(Distance(A, B))"),
                &wide("Distance(B, A)"),
                number(3),
            ),
            (
                &wide("$arg(Distance(A, B) + 1)"),
                &wide("Distance(A, B) + 1"),
                values,
            ),
            (
                &wide("$arg(Integral(f, 0, 1))"),
                &wide("$arg(Integral(f, 0, 1))"),
                values,
            ),
            (
                &centred("$arg(Midpoint(A, B))"),
                &centred("Midpoint(A, B)"),
                values,
            ),
            (
                &centred("Midpoint(A, B)"),
                &centred("$arg(Midpoint(A, B))"),
                values,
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
            (&joined("true"), &joined("true"), values),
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
