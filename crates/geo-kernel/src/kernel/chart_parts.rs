//! The styles of the single bars and slices of a chart
//! (`org.geogebra.common.kernel.algos.ChartStyle`).

use super::{Construction, Def, Id, Kind, Value};
use crate::algo::charts::ChartDef;
use crate::expr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The styles of the parts of a chart, by their number from 1.
pub type ChartParts = BTreeMap<u32, PartStyle>;

/// The highest part a style is kept for: a chart has a part for each
/// element of a list.
pub const MAX_PART: u32 = crate::expr::MAX_ELEMENTS as u32;

/// The style of one bar or slice. What is not set follows the object, and
/// the colour of a slice the palette.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(with = "exact", skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f64>,
    /// The index of `FillType`; the plain fill counts as not set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<u8>,
    /// The distance in pixels and the angle in degrees of a hatch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// The name of a raster asset, as in `FillStyle::image`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// What becomes of the parts of a chart whose label takes another definition
/// (`Construction.replace`).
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

/// An opacity as its shortest decimal text. The JSON reader of the kernel can
/// miss the last bit of a number, and a 32-bit opacity widened to 64 bits
/// needs all of them.
mod exact {
    use serde::{de::Error, Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(value: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
        match value {
            Some(value) => s.collect_str(value),
            None => s.serialize_none(),
        }
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
        let Some(text) = Option::<String>::deserialize(d)? else {
            return Ok(None);
        };
        let value = text.parse().ok().filter(|value: &f64| value.is_finite());
        value
            .map(Some)
            .ok_or_else(|| D::Error::custom("invalid opacity"))
    }
}

impl Construction {
    /// Whether the bars or slices of `id` have styles of their own.
    pub fn has_chart_parts(&self, id: Id) -> bool {
        matches!(self.def(id), Def::Chart(chart) if chart.has_bar_style())
    }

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

    /// The record `parts` as far as `id` can hold it.
    pub(super) fn checked_chart_parts(
        &self,
        id: Id,
        parts: Option<ChartParts>,
    ) -> Result<Option<ChartParts>, String> {
        let Some(mut parts) = parts else {
            return Ok(None);
        };
        if !self.has_chart_parts(id) {
            return Err("only a chart has parts to style".into());
        }
        parts.retain(|part, style| (1..=MAX_PART).contains(part) && *style != PartStyle::default());
        Ok(Some(parts))
    }

    /// A replay that is no reload of the document knows nothing of the rows
    /// an undefined bar, stick or step graph had in this session, or a
    /// defined one that other values made undefined. `renamed` is the label
    /// an object had and the one it has now.
    pub fn carry_chart_parts_from(&mut self, old: &Construction, renamed: Option<(&str, &str)>) {
        for (&old_id, data) in &old.charts {
            let counted = match old.redefined_parts(old_id) {
                Some(Redefined::Chart(..) | Redefined::Other) => false,
                Some(Redefined::Same | Redefined::Values) => true,
                None => !old.value(old_id).is_defined(),
            };
            if !counted || old.kind(old_id) == Kind::PieChart {
                continue;
            }
            let label = match renamed {
                Some((from, to)) if from == old.label(old_id) => to,
                _ => old.label(old_id),
            };
            let Some(id) = self.id(label) else { continue };
            let same = self.has_chart_parts(id) && self.kind(id) == old.kind(old_id);
            if same && !self.value(id).is_defined() {
                let chart = self.charts.get_mut(&id).expect("chart record");
                chart.keep_parts(data.parts());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::algo::charts::ChartMark;
    use crate::kernel::appearance::{Appearance, FillStyle};
    use crate::script::saved::Property;

    fn load(script: &str) -> Construction {
        crate::script::load(script).unwrap()
    }

    /// The parts of the marks of `label`, in drawing order.
    fn parts(c: &Construction, label: &str) -> (usize, Vec<Option<usize>>) {
        let chart = c.chart(c.id(label).unwrap()).unwrap();
        let marks = 0..chart.marks.len();
        (
            chart.parts(),
            marks.map(|mark| chart.part_of(mark)).collect(),
        )
    }

    #[test]
    fn every_bar_and_slice_is_a_part() {
        let c = load(
            "bars = BarChart({2, 3, 4}, {2, 0, 4})\nthin = BarChart({2, 3}, {2, 1}, 0)\n\
             table = BarChart(0, 4, {1, 2, 3, 4})\nraw = BarChart({1, 1, 2, 5, 5, 5}, 1)\n\
             pie = PieChart({1, 2, 3, 4})",
        );
        let each = |count: usize| (count, (1..=count).map(Some).collect::<Vec<_>>());
        assert_eq!(parts(&c, "bars"), each(3));
        assert_eq!(parts(&c, "thin"), each(2));
        assert_eq!(parts(&c, "table"), each(4));
        assert_eq!(parts(&c, "raw"), each(3));
        assert_eq!(parts(&c, "pie"), (4, Vec::new()));
    }

    /// `DrawBarGraph` keeps one path for each row: the last row of a step
    /// graph has an empty one, and the points take no part's colour.
    #[test]
    fn the_segments_of_stick_and_step_graphs_belong_to_their_rows() {
        let c = load(
            "stick = StickGraph({1, 2, 3}, {2, 3, 1})\nstep = StepGraph({1, 2, 4}, {2, 3, 1})\n\
             join = StepGraph({1, 2, 4}, {2, 3, 1}, true)\n\
             both = StepGraph({1, 2, 4}, {2, 3, 1}, true, 2)\n\
             right = StepGraph({(1, 2), (2, 3), (4, 1)}, false, 1)",
        );
        let [one, two, three] = [Some(1), Some(2), Some(3)];
        assert_eq!(
            parts(&c, "stick"),
            (3, vec![one, None, two, None, three, None])
        );
        assert_eq!(parts(&c, "step"), (3, vec![one, two]));
        assert_eq!(parts(&c, "join"), (3, vec![one, one, two, two]));
        let rows = [one, one, None, two, two, None, None, None, None];
        assert_eq!(parts(&c, "both"), (3, rows.to_vec()));
        assert_eq!(parts(&c, "right"), (3, vec![one, None, two, None]));
    }

    #[test]
    fn charts_without_bars_or_slices_to_style_have_no_parts() {
        let c = load(
            "hist = Histogram({0, 1, 2}, {3, 4})\nbox = BoxPlot(0, 1, {1, 2, 3, 4})\n\
             dots = DotPlot({1, 2, 2})\nline = LineGraph({1, 2, 3}, {2, 3, 1})",
        );
        for label in ["hist", "box", "dots", "line"] {
            let (count, marks) = parts(&c, label);
            assert_eq!(count, 0, "{label}");
            assert!(marks.iter().all(Option::is_none), "{label}");
        }
        let hist = c.chart(c.id("hist").unwrap()).unwrap();
        assert!(matches!(hist.marks[0], ChartMark::Bar { .. }));
    }

    /// The counts `saved-chart-parts-008` to `-011` record.
    #[test]
    fn an_undefined_chart_keeps_the_rows_it_last_went_through() {
        let script = "k = 1\npie = PieChart({k, 2, 3})\nbars = BarChart({1, 2, 3}, {2, 3, 4}, k)\n\
                      stick = StickGraph(Sequence(i, i, 1, 3 - k), Sequence(i, i, 1, 2))\n\
                      nan = BarChart(Sequence(i, i, 1, 3 - k), \
                      Sequence(sqrt(k) * i, i, 1, 3 - k), 1)";
        let counts = |c: &Construction| {
            ["pie", "bars", "stick", "nan"].map(|label| {
                let id = c.id(label).unwrap();
                (c.value(id).is_defined(), c.chart(id).unwrap().parts())
            })
        };
        let mut c = load(script);
        assert_eq!(counts(&c), [(true, 3), (true, 3), (true, 2), (true, 2)]);
        c.set_number(c.id("k").unwrap(), -1.0).unwrap();
        assert_eq!(counts(&c), [(false, 0), (false, 3), (false, 4), (false, 4)]);

        // A chart that was never defined has not seen its rows.
        let mut opened = load(&script.replace("k = 1", "k = -1"));
        assert_eq!(
            counts(&opened),
            [(false, 0), (false, 0), (false, 4), (false, 4)]
        );
        opened.carry_chart_parts_from(&c, None);
        assert_eq!(counts(&opened), counts(&c));
        opened.set_number(opened.id("k").unwrap(), 1.0).unwrap();
        assert_eq!(
            counts(&opened),
            [(true, 3), (true, 3), (true, 2), (true, 2)]
        );
    }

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
            let mut c = load(&format!("{script}\nchart = {old}"));
            let id = c.id("chart").unwrap();
            assert!(crate::script::exec(&mut c, &format!("chart = {new}")).is_err());
            assert_eq!(c.redefined_parts(id), change, "{old} -> {new}");
            // The next definition forgets it.
            let k = c.id("k").unwrap();
            crate::script::exec(&mut c, "k = 3").unwrap();
            assert_eq!((c.redefined_parts(id), c.redefined_parts(k)), (None, None));
        }
    }

    /// The style of `label` after its snapshot line was written and read.
    fn replayed(c: &mut Construction, label: &str, style: &Appearance) -> Appearance {
        let line = Property::Appearance {
            label: label.to_owned(),
            style: Box::new(style.clone()),
        }
        .to_string();
        let read = crate::script::saved::parse(&line).unwrap().unwrap();
        read.apply(c).unwrap();
        c.appearance(c.id(label).unwrap()).clone()
    }

    #[test]
    fn an_opacity_of_a_part_survives_a_snapshot_to_the_last_bit() {
        let mut c = load("bars = BarChart({2, 3, 4}, {2, 3, 4})");
        for percent in 0..=100_u8 {
            // The Color tab keeps a float, the Style tab a double.
            for alpha in [
                f64::from(f32::from(percent) / 100.0),
                f64::from(percent) / 100.0,
            ] {
                let style = PartStyle {
                    alpha: Some(alpha),
                    ..Default::default()
                };
                let style = Appearance {
                    parts: Some([(2, style)].into()),
                    ..Default::default()
                };
                let read = replayed(&mut c, "bars", &style);
                let read = read.parts.unwrap()[&2].alpha.unwrap();
                assert_eq!(read.to_bits(), alpha.to_bits(), "{alpha}");
            }
        }
    }

    #[test]
    fn a_record_without_parts_keeps_its_text() {
        let json = serde_json::to_string(&Appearance::default()).unwrap();
        assert!(!json.contains("parts"), "{json}");
        let style = PartStyle {
            color: Some([1, 2, 3]),
            ..Default::default()
        };
        let json = serde_json::to_string(&ChartParts::from([(7, style)])).unwrap();
        assert_eq!(json, r#"{"7":{"color":[1,2,3]}}"#);
        for alpha in ["", "NaN", "inf", "half"] {
            let json = format!(r#"{{"alpha":"{alpha}"}}"#);
            assert!(serde_json::from_str::<PartStyle>(&json).is_err(), "{json}");
        }
    }

    #[test]
    fn only_a_chart_with_parts_holds_their_styles() {
        let mut c = load("bars = BarChart({2, 3}, {2, 3})\nhist = Histogram({0, 1}, {3})\na = 1");
        let red = PartStyle {
            color: Some([255, 0, 0]),
            ..Default::default()
        };
        let parts = ChartParts::from([
            (0, red.clone()),
            (1, PartStyle::default()),
            (2, red.clone()),
            (MAX_PART, red.clone()),
            (MAX_PART + 1, red.clone()),
            (u32::MAX, red.clone()),
        ]);
        let style = Appearance {
            parts: Some(parts),
            trace: Some(true),
            ..Default::default()
        };
        let bars = c.id("bars").unwrap();
        c.set_appearance(bars, style.clone()).unwrap();
        let kept = c.appearance(bars).parts.clone().unwrap();
        assert_eq!(kept, [(2, red.clone()), (MAX_PART, red)].into());
        // A journal entry of a chart that is another object now keeps the rest.
        for label in ["hist", "a"] {
            let id = c.id(label).unwrap();
            assert!(c.set_appearance(id, style.clone()).is_err());
            let entry = Property::Appearance {
                label: label.to_owned(),
                style: Box::new(style.clone()),
            };
            let (Some(Property::Appearance { style: kept, .. }), _) = entry.restore(&mut c) else {
                panic!("the entry of `{label}` is lost");
            };
            assert_eq!((kept.parts, kept.trace), (None, Some(true)));
            assert_eq!(c.appearance(id).parts, None);
        }
    }

    #[test]
    fn a_picture_that_only_a_part_shows_stays_in_the_document() {
        let picture = |shade: u8| {
            let bytes = crate::kernel::image::encode_png(1, 1, &[shade; 3]).unwrap();
            std::sync::Arc::new(crate::kernel::image::RasterAsset::decode(bytes).unwrap())
        };
        let mut c = load("bars = BarChart({2, 3}, {2, 3})");
        for (name, shade) in [("used", 1), ("filled", 2), ("free", 3)] {
            c.register_image_asset(name.into(), picture(shade)).unwrap();
        }
        let part = PartStyle {
            image: Some("used".to_owned()),
            ..Default::default()
        };
        let mut style = Appearance {
            parts: Some([(2, part)].into()),
            fill: Some(FillStyle {
                image: Some("filled".to_owned()),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(style.image_names().collect::<Vec<_>>(), ["filled", "used"]);
        let bars = c.id("bars").unwrap();
        c.set_appearance(bars, style.clone()).unwrap();
        c.prune_image_assets();
        let assets = |c: &Construction| {
            ["used", "filled", "free", "new"].map(|name| c.has_image_asset(name))
        };
        assert_eq!(assets(&c), [true, true, false, false]);

        c.register_image_asset("new".into(), picture(4)).unwrap();
        for name in style.image_names_mut() {
            *name = "new".to_owned();
        }
        c.set_appearance(bars, style).unwrap();
        c.prune_image_assets();
        assert_eq!(assets(&c), [false, false, false, true]);
    }
}
