//! The styles of the single bars and slices of a chart
//! (`org.geogebra.common.kernel.algos.ChartStyle`).

use super::{Construction, Def, Id, Kind};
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
    /// Resource path or asset name, as in `FillStyle::image`. An explicit
    /// empty name clears the picture while keeping the image fill.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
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
    /// an undefined bar, stick or step graph had in this session. `renamed`
    /// is the label an object had and the one it has now; an empty one, when
    /// its label went to another object.
    pub fn carry_chart_parts_from(&mut self, old: &Construction, renamed: Option<(&str, &str)>) {
        for (&old_id, data) in &old.charts {
            if old.value(old_id).is_defined() || old.kind(old_id) == Kind::PieChart {
                continue;
            }
            let label = match renamed {
                Some((from, to)) if from == old.label(old_id) => to,
                _ => old.label(old_id),
            };
            let Some(id) = self.id(label) else { continue };
            if self.kind(id) == old.kind(old_id) {
                self.keep_chart_parts(id, data.parts());
            }
        }
    }

    /// Gives the bar, stick or step graph `id` the `count` rows it went
    /// through before other values made it undefined.
    pub fn keep_chart_parts(&mut self, id: Id, count: usize) {
        let counts = self.has_chart_parts(id) && self.kind(id) != Kind::PieChart;
        if counts && !self.value(id).is_defined() {
            let chart = self.charts.get_mut(&id).expect("chart record");
            chart.keep_parts(count);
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
