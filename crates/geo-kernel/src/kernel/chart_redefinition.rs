//! What becomes of the bars and slices of a chart whose label takes another
//! definition (`Construction.replace`).

use super::{Construction, Def, Id, Kind, Value};
use crate::algo::charts::ChartDef;
use crate::expr;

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
            let parts = || self.chart(new).map_or(0, |chart| chart.parts());
            self.kept_chart(before, after)
                .unwrap_or_else(|| Redefined::Chart(self.kind(new), parts()))
        });
        Some((old, change))
    }

    /// `Same` or `Values` when a chart stays the object it is with the inputs
    /// of `after`.
    fn kept_chart(&self, before: ChartDef, after: ChartDef) -> Option<Redefined> {
        let inputs = before.inputs_beside(after, self)?;
        if inputs.iter().all(|&pair| self.same_input(pair)) {
            // A random number is drawn again.
            let drawn = |&id: &Id| {
                self.is_inline(id)
                    && matches!(self.def(id), Def::Expr(def) if expr::has_random(self, def))
            };
            let drawn = inputs.iter().flatten().flatten().any(drawn);
            return Some(if drawn {
                Redefined::Values
            } else {
                Redefined::Same
            });
        }
        (inputs.iter().all(|&pair| self.settable_input(pair))).then_some(Redefined::Values)
    }

    /// Whether two inputs of charts have one definition.
    fn same_input(&self, pair: [Option<Id>; 2]) -> bool {
        match pair {
            [Some(old), Some(new)] => {
                old == new
                    || self.is_inline(old)
                        && self.is_inline(new)
                        && expr::same_definition(self, self.def(old), self.def(new))
            }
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
    fn is_inline(&self, id: Id) -> bool {
        self.label(id).starts_with('\0')
    }

    fn is_constant_input(&self, id: Id) -> bool {
        self.is_inline(id)
            && match self.def(id) {
                Def::Expr(def) => expr::is_constant(self, def),
                def => def.is_free(),
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inputs as in the cases 13 to 19 of the topic `chart-parts`.
    #[test]
    fn a_refused_definition_says_what_becomes_of_the_parts() {
        let script = "k = 2\nL = {2, 3, 4}\nM = {2, 3, 4}\nA = (0, 0)\nB = (3, 0)";
        let list = "{2, 3, 4}";
        let bars = |xs: &str, ys: &str| format!("BarChart({xs}, {ys})");
        let plain = bars(list, list);
        let chart = |kind, parts| Some(Redefined::Chart(kind, parts));
        let number = |parts| chart(Kind::Number, parts);
        let (same, values) = (Some(Redefined::Same), Some(Redefined::Values));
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
            (&plain, "2 + 3", Some(Redefined::Other)),
            (&plain, "Histogram({0, 1}, {3})", Some(Redefined::Other)),
            ("Histogram({0, 1}, {3})", &plain, None),
            ("2 + 3", &plain, None),
        ] {
            let mut c = crate::script::load(&format!("{script}\nchart = {old}")).unwrap();
            let id = c.id("chart").unwrap();
            assert!(crate::script::exec(&mut c, &format!("chart = {new}")).is_err());
            assert_eq!(c.redefined_parts(id), change, "{old} -> {new}");
            // The next definition forgets it.
            let k = c.id("k").unwrap();
            crate::script::exec(&mut c, "k = 3").unwrap();
            assert_eq!((c.redefined_parts(id), c.redefined_parts(k)), (None, None));
        }
    }
}
