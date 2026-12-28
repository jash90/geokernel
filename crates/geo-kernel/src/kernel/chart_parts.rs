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
    /// The name a file gave the picture of this part while its archive held
    /// no such entry. `ChartStyle.setBarImage` keeps any name it reads and
    /// `ChartStyle.barXML` writes it back, so the reference saves the name of
    /// a picture it could not load. The name is inert here: it is never
    /// resolved against an asset, a resource, a file or a URL, shows nothing,
    /// and is not among `Appearance::image_names`. A picture or an explicit
    /// clear in `image` replaces it ([`is_inert_image_name`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_image: Option<String>,
    /// The name of the missing picture of this part is the one the file of
    /// the document holds for the part of this number, too long to repeat in
    /// the record of a journal. `ChartStyle` has one name for a bar, of any
    /// length, and `FillingModel` leaves it alone while a colour or an
    /// opacity is set, so the reference stands for exactly that name until a
    /// picture, a clear or a name of its own in this part replaces it.
    /// Without the file (a restored snapshot, whose lines have no room for
    /// the name either) it stands for nothing.
    #[serde(skip_serializing_if = "is_false")]
    pub file_image: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A ZIP entry name has a 16-bit byte length.
pub const MAX_MISSING_IMAGE_NAME: usize = u16::MAX as usize;

/// Fixed paths that a save may populate even if no image was imported.
/// The import tests check the names against the actual archive entries.
const RESERVED_ARCHIVE_ENTRIES: [&str; 7] = [
    "geogebra.xml",
    "geogebra_javascript.js",
    "geogebra_thumbnail.png",
    "geogebra_defaults2d.xml",
    "geogebra_defaults3d.xml",
    "geogebra_macro.xml",
    "geokernel_spreadsheet.xml",
];

/// `ChartStyle.barXML` preserves the name independently of its suffix.
/// Keep a relative archive name as text only. It never initiates a load.
///
/// Validate file, clipboard and journal records alike so that an absent
/// image cannot become a real archive entry on save.
pub fn is_inert_image_name(name: &str) -> bool {
    let plain = |ch: char| {
        !ch.is_control()
            && !matches!(
                ch,
                ':' | '\\' | '?' | '#' | '%' | '*' | '"' | '<' | '>' | '|'
            )
    };
    !name.is_empty()
        && name.len() <= MAX_MISSING_IMAGE_NAME
        && !name.ends_with('.')
        && !RESERVED_ARCHIVE_ENTRIES
            .iter()
            .any(|entry| name.eq_ignore_ascii_case(entry))
        && name.chars().all(plain)
        && name
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && part.trim() == part)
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
        for style in parts.values_mut() {
            // `ChartStyle` has one name for a bar: a picture or a clear set
            // later (`FillingModel` calls `setBarImage`) leaves no older
            // missing name behind. A journal is read like a file, so a name
            // that is not inert is not kept either.
            let replaced = style.image.is_some();
            style
                .missing_image
                .take_if(|name| replaced || !is_inert_image_name(name));
            // The reference to the name of the file is that one name too.
            style.file_image &= !replaced && style.missing_image.is_none();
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
            (3, vec![one, two, three, None, None, None])
        );
        assert_eq!(parts(&c, "step"), (3, vec![one, two]));
        assert_eq!(parts(&c, "join"), (3, vec![one, one, two, two]));
        let rows = [one, one, two, two, None, None, None, None, None];
        assert_eq!(parts(&c, "both"), (3, rows.to_vec()));
        assert_eq!(parts(&c, "right"), (3, vec![one, two, None, None]));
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
    fn only_a_plain_relative_picture_name_is_inert() {
        for name in ["missing.png", "dir/sub/tile.JPG", "a b.gif", "ż.svg"] {
            assert!(is_inert_image_name(name), "{name}");
        }
        // `ChartStyle.barXML` writes a name back whatever its ending.
        for name in ["missing", "missing.txt", "dir/sub/missing", "a.b/c"] {
            assert!(is_inert_image_name(name), "{name}");
        }
        let long = format!("{}.png", "a".repeat(MAX_MISSING_IMAGE_NAME));
        for name in [
            "",
            "missing.",
            "dir/missing.",
            ".png",
            "dir/.png",
            "/missing.png",
            "//host/missing.png",
            "../missing.png",
            "dir/../missing.png",
            "./missing.png",
            "dir//missing.png",
            "dir/",
            "dir\\missing.png",
            "C:missing.png",
            "http://host/missing.png",
            "file:///missing.png",
            "data:image/png;base64,AAAA.png",
            "%2e%2e/missing.png",
            "missing.png?x.png",
            "missing.png#x.png",
            " missing.png",
            "dir /missing.png",
            "missing\n.png",
            "missing\0.png",
            long.as_str(),
        ] {
            assert!(!is_inert_image_name(name), "{name:?}");
        }
    }

    /// `ChartStyle.setBarImage` takes a name whatever its directory or
    /// format, and `barXML` writes it back: the directories a writer uses
    /// for its own entries and the TIFF and WBMP textures are kept too.
    #[test]
    fn a_name_in_a_writer_directory_or_of_a_legacy_format_is_inert() {
        for name in [
            "images/image1.png",
            "Images/Image1.PNG",
            "images/geokernel-0123456789abcdef.jpg",
            "geokernel-assets/1/missing.png",
            "geokernel-assets/12/dir/tile.svg",
            "scan.tif",
            "scan.TIF",
            "dir/scan.tiff",
            "images/scan.Tiff",
            "icon.wbmp",
            "geokernel-assets/2/icon.WBMP",
            // No list of formats stands between a name and the file.
            "scan.tifff",
            "scan.wbm",
            "tiff",
        ] {
            assert!(is_inert_image_name(name), "{name}");
        }
        // The limit counts the whole name, in bytes, and is the one of the
        // name of an archive entry.
        assert_eq!(MAX_MISSING_IMAGE_NAME, 65_535);
        let longest = format!("{}.tif", "a".repeat(MAX_MISSING_IMAGE_NAME - 4));
        assert_eq!(longest.len(), MAX_MISSING_IMAGE_NAME);
        assert!(is_inert_image_name(&longest));
        assert!(!is_inert_image_name(&format!("a{longest}")));
        let wide = format!("{}.wbmp", "ż".repeat((MAX_MISSING_IMAGE_NAME - 5) / 2));
        assert_eq!(wide.len(), MAX_MISSING_IMAGE_NAME);
        assert!(is_inert_image_name(&wide));
        assert!(!is_inert_image_name(&format!("ż{wide}")));
        // A directory or a format gives no pass to what is not inert.
        for name in [
            "images/../image1.png",
            "images//image1.png",
            "images/.tiff",
            "geokernel-assets/1/",
            "geokernel-assets\\1\\missing.png",
            "/images/image1.png",
            "http://host/images/scan.tiff",
            "scan.tiff?x.tiff",
            "scan.tiff.",
            ".wbmp",
        ] {
            assert!(!is_inert_image_name(name), "{name:?}");
        }
    }

    /// The names the reference at pin 112919f was seen to write back as it
    /// read them (`ChartStyle.barXML`), none with a picture: among them one
    /// without an extension, a WEBP one and one of more than 255 bytes.
    fn reference_names() -> Vec<String> {
        let long = format!("test/{}.png", "a".repeat(260));
        assert!(long.len() > 255);
        let mut names: Vec<String> = [
            "missing.png",
            "images/image1.jpg",
            "images/image2.jpg",
            "images/missing.png",
            "geokernel-assets/1/ghost.tiff",
            "missing.wbmp",
            "missing.tif",
            "missing.TIFF",
            "missing.webp",
            "brak",
            "abc/łatwy obraz 2.png",
            "other.bmp",
            "BAR.png",
        ]
        .map(str::to_owned)
        .into();
        names.push(long);
        names
    }

    #[test]
    fn every_name_the_reference_writes_back_survives_a_snapshot_as_text() {
        let names = reference_names();
        assert_eq!(names.len(), 14);
        let parts: ChartParts = (1_u32..)
            .zip(&names)
            .map(|(part, name)| {
                assert!(is_inert_image_name(name), "{name}");
                let style = PartStyle {
                    missing_image: Some(name.clone()),
                    ..Default::default()
                };
                (part, style)
            })
            .collect();
        let style = Appearance {
            parts: Some(parts.clone()),
            ..Default::default()
        };
        // Text alone: no name is one of a picture to load or to keep.
        assert_eq!(style.image_names().count(), 0);
        let mut c = load("bars = BarChart({2, 3, 4, 5}, {2, 3, 4, 5})");
        let read = replayed(&mut c, "bars", &style).parts.unwrap();
        assert_eq!(read, parts);
        for name in &names {
            assert!(!c.has_image_asset(name), "{name}");
        }
    }

    /// A journal or clipboard record is read like a file: a reserved name is
    /// dropped when the record is taken, not silently on a later save, and
    /// the same name in a directory stays text.
    #[test]
    fn a_record_drops_a_reserved_name_as_the_import_does() {
        let missing = |name: &str| PartStyle {
            missing_image: Some(name.to_owned()),
            alpha: Some(0.5),
            ..Default::default()
        };
        let style = Appearance {
            parts: Some(
                [
                    (1, missing("geogebra.xml")),
                    (2, missing("GeoGebra_Thumbnail.PNG")),
                    (3, missing("dir/geogebra.xml")),
                    (4, missing("images/image1.jpg")),
                ]
                .into(),
            ),
            ..Default::default()
        };
        assert_eq!(style.image_names().count(), 0);
        let mut c = load("bars = BarChart({2, 3, 4, 5}, {2, 3, 4, 5})");
        let read = replayed(&mut c, "bars", &style).parts.unwrap();
        let name = |part: u32| read[&part].missing_image.as_deref();
        assert_eq!(name(1), None);
        assert_eq!(name(2), None);
        assert_eq!(name(3), Some("dir/geogebra.xml"));
        assert_eq!(name(4), Some("images/image1.jpg"));
        // The rest of the style of the part is kept.
        for part in 1..=4 {
            assert_eq!(read[&part].alpha, Some(0.5), "{part}");
        }
        // The direct setter takes the same names.
        let bars = c.id("bars").unwrap();
        c.set_appearance(bars, style).unwrap();
        assert_eq!(c.appearance(bars).parts.as_ref(), Some(&read));
    }

    /// The record of an object in a journal has room for 32 KiB of encoded
    /// style, and a name counts in it: the longest inert name is refused
    /// there as any style of that size is.
    #[test]
    fn a_missing_name_counts_in_the_room_of_a_journal_record() {
        let record = |length: usize| {
            let style = PartStyle {
                missing_image: Some("a".repeat(length)),
                ..Default::default()
            };
            let line = Property::Appearance {
                label: "bars".to_owned(),
                style: Box::new(Appearance {
                    parts: Some([(1, style)].into()),
                    ..Default::default()
                }),
            };
            crate::script::saved::parse(&line.to_string()).unwrap()
        };
        assert!(record(8_000).is_ok());
        let refused = record(MAX_MISSING_IMAGE_NAME).err();
        assert_eq!(refused.as_deref(), Some("object appearance is too large"));
    }

    /// Such a name stays text through a journal: it names no asset of the
    /// document, whatever directory it has.
    #[test]
    fn a_missing_name_in_a_writer_directory_survives_a_snapshot_as_text() {
        let names = [
            "images/image1.png",
            "geokernel-assets/1/tile.png",
            "scan.TIFF",
            "icon.wbmp",
        ];
        let parts: ChartParts = (1_u32..)
            .zip(names)
            .map(|(part, name)| {
                let style = PartStyle {
                    missing_image: Some(name.to_owned()),
                    ..Default::default()
                };
                (part, style)
            })
            .collect();
        let style = Appearance {
            parts: Some(parts.clone()),
            ..Default::default()
        };
        assert_eq!(style.image_names().count(), 0);
        let mut c = load("bars = BarChart({2, 3, 4, 5}, {2, 3, 4, 5})");
        let read = replayed(&mut c, "bars", &style).parts.unwrap();
        assert_eq!(read, parts);
        for name in names {
            assert!(!c.has_image_asset(name), "{name}");
        }
    }

    /// `ChartStyle.setBarImage` keeps the last name alone, and the name of a
    /// picture that is missing never names an asset of the document.
    #[test]
    fn a_missing_picture_name_is_kept_inert_until_a_picture_or_a_clear_replaces_it() {
        let missing = |name: &str, image: Option<&str>| PartStyle {
            missing_image: Some(name.to_owned()),
            image: image.map(str::to_owned),
            ..Default::default()
        };
        let mut c = load("bars = BarChart({2, 3, 4, 5}, {2, 3, 4, 5})");
        let picture = |shade: u8| {
            let bytes = crate::kernel::image::encode_png(1, 1, &[shade; 3]).unwrap();
            std::sync::Arc::new(crate::kernel::image::RasterAsset::decode(bytes).unwrap())
        };
        // A picture that happens to have the missing name is no picture of the bar.
        c.register_image_asset("missing.png".into(), picture(8))
            .unwrap();
        c.register_image_asset("used".into(), picture(9)).unwrap();
        let style = Appearance {
            parts: Some(
                [
                    (1, missing("missing.png", None)),
                    (2, missing("../missing.png", None)),
                    (3, missing("missing.png", Some(""))),
                    (4, missing("missing.png", Some("used"))),
                ]
                .into(),
            ),
            ..Default::default()
        };
        assert_eq!(style.image_names().collect::<Vec<_>>(), ["", "used"]);
        let read = replayed(&mut c, "bars", &style).parts.unwrap();
        assert_eq!(read[&1], missing("missing.png", None));
        assert!(!read.contains_key(&2));
        let image = |part: u32| (read[&part].image.as_deref(), &read[&part].missing_image);
        assert_eq!(image(3), (Some(""), &None));
        assert_eq!(image(4), (Some("used"), &None));
        c.prune_image_assets();
        assert!(!c.has_image_asset("missing.png"));
        assert!(c.has_image_asset("used"));
        let json = serde_json::to_string(&read[&1]).unwrap();
        assert_eq!(json, r#"{"missing_image":"missing.png"}"#);
    }

    /// A part can refer to the name its file holds (`ChartStyle.setBarImage`
    /// keeps one name for a bar, of any length): the reference is a few bytes
    /// in the record, survives a snapshot, names no asset and gives way to a
    /// picture, a clear or a name of the part's own.
    #[test]
    fn a_reference_to_the_name_of_the_file_is_short_and_one_name_like_any_other() {
        let referring = |image: Option<&str>, missing: Option<&str>| PartStyle {
            file_image: true,
            image: image.map(str::to_owned),
            missing_image: missing.map(str::to_owned),
            ..Default::default()
        };
        let json = serde_json::to_string(&referring(None, None)).unwrap();
        assert_eq!(json, r#"{"file_image":true}"#);
        let read: PartStyle = serde_json::from_str(&json).unwrap();
        assert_eq!(read, referring(None, None));
        // A record without a reference keeps its text.
        let plain = serde_json::to_string(&PartStyle::default()).unwrap();
        assert_eq!(plain, "{}");
        assert!(!serde_json::from_str::<PartStyle>("{}").unwrap().file_image);

        let mut c = load("bars = BarChart({2, 3, 4, 5}, {2, 3, 4, 5})");
        let style = Appearance {
            parts: Some(
                [
                    (1, referring(None, None)),
                    (2, referring(Some(""), None)),
                    (3, referring(None, Some("missing.png"))),
                    (4, referring(None, Some("../missing.png"))),
                ]
                .into(),
            ),
            ..Default::default()
        };
        assert_eq!(style.image_names().collect::<Vec<_>>(), [""]);
        let read = replayed(&mut c, "bars", &style).parts.unwrap();
        assert_eq!(read[&1], referring(None, None));
        assert_eq!(read[&2], referring(Some(""), None).without_reference());
        assert_eq!(
            read[&3],
            referring(None, Some("missing.png")).without_reference()
        );
        // A name that is not inert is dropped; the reference is no such name.
        assert_eq!(read[&4], referring(None, None));

        // 200 references have room where 200 names of 260 bytes have none.
        let record = |style: &PartStyle| {
            let parts: ChartParts = (1..=200).map(|part| (part, style.clone())).collect();
            let line = Property::Appearance {
                label: "bars".to_owned(),
                style: Box::new(Appearance {
                    parts: Some(parts),
                    ..Default::default()
                }),
            };
            crate::script::saved::parse(&line.to_string()).unwrap()
        };
        let named = PartStyle {
            missing_image: Some("a".repeat(260)),
            ..Default::default()
        };
        let refused = record(&named).err();
        assert_eq!(refused.as_deref(), Some("object appearance is too large"));
        assert!(record(&referring(None, None)).is_ok());
    }

    impl PartStyle {
        fn without_reference(self) -> Self {
            Self {
                file_image: false,
                ..self
            }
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
