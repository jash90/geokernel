//! The styles of the single bars and slices of a chart, read from where the
//! document keeps them: the record of the journal (`Appearance::parts`), else
//! the tags of the file it was opened from, else the tags an older snapshot
//! kept. The file's tags are parsed once, when it is read, so a frame only
//! looks parts up.

use geo_import::export::{element_class, ObjectStyle};
use geo_import::{SavedPart, SavedParts};
use geo_kernel::algo::charts::{ChartData, ChartMark, Pie};
use geo_kernel::kernel::chart_parts::{ChartParts, PartStyle};
use geo_kernel::kernel::image::RasterAsset;
use geo_kernel::{Construction, Id, Kind};
use std::borrow::Cow;
use std::sync::Arc;

/// Used only during edits. The empty string is reserved for a deliberate
/// clear. A picture that could not be journaled must still block the edit.
pub(crate) const UNRECORDED_IMAGE: &str = "\0";

/// World coordinates in the path order used by DrawBoxPlot.update.
/// Painting and picking share the orientation and the repeated corners.
pub struct BoxPlotPaths<'a> {
    pub around: [(f64, f64); 7],
    pub lines: [[(f64, f64); 2]; 4],
    pub outliers: &'a [ChartMark],
}

pub fn box_plot_paths(chart: &ChartData) -> Option<BoxPlotPaths<'_>> {
    let [outliers @ .., ChartMark::Box {
        x: [q1, q3],
        y: [bottom, top],
    }, ChartMark::Segment([min, (_, middle)]), ChartMark::Segment(whisker), ChartMark::Segment(first), ChartMark::Segment([low, high]), ChartMark::Segment([last_low, last_high])] =
        chart.marks.as_slice()
    else {
        return None;
    };
    let around = [
        *min,
        (*q1, *middle),
        (*q1, *top),
        (*q3, *top),
        (*q3, *bottom),
        (*q1, *bottom),
        (*q1, *middle),
    ];
    let lines = [*first, *whisker, [*last_high, *last_low], [*high, *low]];
    Some(BoxPlotPaths {
        around,
        lines,
        outliers,
    })
}

pub struct Parts<'a> {
    c: &'a Construction,
    source: Source<'a>,
}

enum Source<'a> {
    None,
    Record(&'a ChartParts),
    File(Cow<'a, SavedParts>),
}

/// The style of one part. What it does not set follows the object, but the
/// colour of a slice follows `Pie::slice_color`.
#[derive(Clone, Copy, Debug)]
pub struct Part<'a> {
    pub style: &'a PartStyle,
    /// The picture; `style.image` can hold its name in the journal.
    pub image: Option<&'a Arc<RasterAsset>>,
}

impl<'a> Parts<'a> {
    /// The parts of `id`; `saved` is what its file saved for it.
    pub fn of(c: &'a Construction, saved: Option<&'a ObjectStyle>, id: Id) -> Self {
        let source = if !c.has_chart_parts(id) {
            Source::None
        } else if let Some(record) = &c.appearance(id).parts {
            Source::Record(record)
        } else {
            let tags = crate::properties::file_tags(c, saved, id);
            tags.chart_parts().map_or(Source::None, Source::File)
        };
        Self { c, source }
    }

    /// No part has a style of its own.
    pub fn is_empty(&self) -> bool {
        match &self.source {
            Source::None => true,
            Source::Record(parts) => parts.is_empty(),
            Source::File(parts) => parts.is_empty(),
        }
    }

    /// The style of the bar or slice `part`, counted from 1.
    pub fn get(&self, part: usize) -> Option<Part<'_>> {
        let number = u32::try_from(part).ok()?;
        match &self.source {
            Source::None => None,
            Source::Record(parts) => parts.get(&number).map(|style| Part {
                style,
                image: self.picture(style),
            }),
            Source::File(parts) => parts.get(&number).map(|part| Part {
                style: &part.style,
                image: part.image.as_ref().or_else(|| self.picture(&part.style)),
            }),
        }
    }

    fn picture(&self, style: &PartStyle) -> Option<&'a Arc<RasterAsset>> {
        let name = style.image.as_deref().filter(|name| !name.is_empty())?;
        geo_import::widget_icons::raster(name).or_else(|| self.c.image_asset(name))
    }

    /// The parts as the journal keeps them. A picture that only the file holds
    /// has no usable name for an edit.
    pub(crate) fn record(&self) -> ChartParts {
        let name = |image: &Arc<RasterAsset>| {
            let name = self.c.image_asset_name_for_bytes(image.bytes());
            name.unwrap_or(UNRECORDED_IMAGE).to_owned()
        };
        match &self.source {
            Source::None => ChartParts::new(),
            Source::Record(parts) => (*parts).clone(),
            Source::File(parts) => {
                let style = |part: &SavedPart| PartStyle {
                    image: part
                        .image
                        .as_ref()
                        .map(name)
                        .or_else(|| part.style.image.clone()),
                    ..part.style.clone()
                };
                let parts = parts.iter().map(|(&number, part)| (number, style(part)));
                parts.collect()
            }
        }
    }

    /// The parts with their pictures, as a file holds them.
    fn with_pictures(self) -> Cow<'a, SavedParts> {
        match &self.source {
            Source::None => Cow::Owned(SavedParts::new()),
            Source::Record(parts) => {
                let part = |style: &PartStyle| {
                    let mut style = style.clone();
                    let image = match style.image.as_deref() {
                        None | Some("") => None,
                        Some(name) if geo_import::widget_icons::find(name).is_some() => None,
                        Some(name) => {
                            let asset = self.c.image_asset(name).cloned();
                            style.image = None;
                            asset
                        }
                    };
                    SavedPart { style, image }
                };
                let parts = parts.iter().map(|(&number, style)| (number, part(style)));
                Cow::Owned(parts.collect())
            }
            Source::File(parts) => parts.clone(),
        }
    }
}

/// Writes the parts of the chart `id` into `style`, the one of its saved
/// file, as the reference would save them now: `ChartStyle.barXML` ends with
/// the last part the chart has. While the tags of `saved` still say the
/// same, they stay as they were written.
pub(crate) fn write_tags<'s>(
    c: &Construction,
    saved: Option<&ObjectStyle>,
    id: Id,
    style: impl FnOnce() -> &'s mut ObjectStyle,
) {
    let Some(chart) = c.chart(id).filter(|_| c.has_chart_parts(id)) else {
        return;
    };
    let class = element_class(c.kind(id));
    let parts = Parts::of(c, saved, id);
    if matches!(parts.source, Source::None) {
        return;
    }
    let parts = parts.with_pictures();
    let kept = saved.is_some_and(|saved| saved.keeps_chart_parts(class, chart.parts(), &parts));
    if !kept {
        style().set_chart_parts(class, chart.parts(), &parts);
    }
}

/// The record another chart gets with the label of the chart `id`:
/// `Construction.replace` copies the visual style of the old object, and
/// `GeoElement.setColorVisualStyle` of its parts the colours alone, those of
/// the palette too. `class` is the one of the other chart: a pie has the
/// palette without a record. `None` when `id` has no parts to copy.
pub(crate) fn replacement(
    c: &Construction,
    saved: Option<&ObjectStyle>,
    id: Id,
    class: &str,
) -> Option<ChartParts> {
    let chart = c.chart(id).filter(|_| c.has_chart_parts(id))?;
    let parts = Parts::of(c, saved, id);
    if chart.pie.is_none() && matches!(parts.source, Source::None) {
        return None;
    }
    let to_pie = class == element_class(Kind::PieChart);
    let color = |part: usize| {
        let own = parts.get(part).and_then(|part| part.style.color);
        let slice = Pie::slice_color(part - 1);
        let palette = || chart.pie.as_ref().map(|_| slice);
        let color = own.or_else(palette)?;
        if to_pie && color == slice {
            return None;
        }
        let style = PartStyle {
            color: Some(color),
            ..PartStyle::default()
        };
        Some((u32::try_from(part).ok()?, style))
    };
    Some((1..=chart.parts()).filter_map(color).collect())
}

/// The parts of the record `parts` with their pictures, as a file holds them.
pub(crate) fn saved_parts(c: &Construction, parts: &ChartParts) -> SavedParts {
    let source = Source::Record(parts);
    Parts { c, source }.with_pictures().into_owned()
}

/// Whether the file holds the styles of the record `parts` for a chart of the
/// class `class`, so that a journal without room for them loses none in this
/// session. `saved` is what the file says about the object.
pub(crate) fn in_file(
    c: &Construction,
    saved: Option<&ObjectStyle>,
    class: &str,
    parts: &ChartParts,
) -> bool {
    let tags = saved.map(|saved| geo_import::FileTags::saved(class, Some(saved)));
    tags.and_then(|tags| tags.chart_parts())
        .is_some_and(|file| *file == saved_parts(c, parts))
}
