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
    /// What the file holds for the chart of a record, whose parts can refer
    /// to it for the names of missing pictures (`PartStyle::file_image`). A
    /// borrow of what the reader of the file parsed: a frame neither scans
    /// the record for references nor copies a name.
    file: Option<&'a SavedParts>,
}

/// The parts the file `saved` holds for a chart of the class `class`.
fn file_parts<'a>(saved: Option<&'a ObjectStyle>, class: &'a str) -> Option<&'a SavedParts> {
    match geo_import::FileTags::saved(class, Some(saved?)).chart_parts()? {
        Cow::Borrowed(parts) => Some(parts),
        // Only the tags a snapshot kept are parsed anew, and `saved` has none.
        Cow::Owned(_) => None,
    }
}

/// The name `file` keeps for the picture its archive lacked of the part
/// `number` (`ChartStyle.getBarImage` without a picture).
fn file_name(file: &SavedParts, number: u32) -> Option<&str> {
    let part = file.get(&number)?;
    let named = part.image.is_none() && part.style.image.is_none();
    part.style.missing_image.as_deref().filter(|_| named)
}

/// The name the part `number` of a record keeps for a missing picture: its
/// own, or the one of `file` that it refers to. `ChartStyle` has one name
/// for a bar, so a picture or a clear in `style` leaves neither.
fn recorded_name<'s>(
    file: Option<&'s SavedParts>,
    number: u32,
    style: &'s PartStyle,
) -> Option<&'s str> {
    if style.image.is_some() {
        return None;
    }
    match style.missing_image.as_deref() {
        None if style.file_image => file_name(file?, number),
        name => name,
    }
}

/// Makes every part of `parts` refer to the name the file `saved` holds for
/// its missing picture instead of repeating it, where both are the same name.
/// `ChartStyle` keeps such a name whatever its length, the record of a
/// journal has 32 KiB for all styles of an object: the reference leaves the
/// name in the file's metadata, which a save reads. Whether any part refers
/// to the file now.
pub(crate) fn refer_to_file(
    saved: Option<&ObjectStyle>,
    class: &str,
    parts: &mut ChartParts,
) -> bool {
    let Some(file) = file_parts(saved, class) else {
        return false;
    };
    let mut referred = false;
    for (&number, style) in parts.iter_mut() {
        let held = file_name(file, number);
        if held.is_some() && style.image.is_none() && style.missing_image.as_deref() == held {
            style.missing_image = None;
            style.file_image = true;
            referred = true;
        }
    }
    referred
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
        let mut file = None;
        let source = if !c.has_chart_parts(id) {
            Source::None
        } else if let Some(record) = &c.appearance(id).parts {
            // In constant time, whatever the number of parts.
            file = file_parts(saved, element_class(c.kind(id)));
            Source::Record(record)
        } else {
            let tags = crate::properties::file_tags(c, saved, id);
            tags.chart_parts().map_or(Source::None, Source::File)
        };
        Self { c, source, file }
    }

    /// The name the bar or slice `part` keeps for a picture its file lacked,
    /// as `ChartStyle.barXML` writes it back: the one of the record, or the
    /// one of the file the record refers to. It is text and shows nothing.
    pub fn missing_image(&self, part: usize) -> Option<&str> {
        let number = u32::try_from(part).ok()?;
        match &self.source {
            Source::None => None,
            Source::Record(parts) => recorded_name(self.file, number, parts.get(&number)?),
            Source::File(parts) => file_name(parts, number),
        }
    }

    /// The names the parts up to `last` keep for pictures their files
    /// lacked: those `ChartStyle.barXML` writes back for a chart with `last`
    /// parts, as [`write_tags`] has them written. The stored styles are
    /// walked once and no name is copied.
    pub(crate) fn missing_images(&self, last: usize) -> impl Iterator<Item = &str> + '_ {
        let last = u32::try_from(last).unwrap_or(u32::MAX);
        let (record, file) = match &self.source {
            Source::None => (None, None),
            Source::Record(parts) => (Some(&**parts), None),
            Source::File(parts) => (None, Some(&**parts)),
        };
        let written = move |number: u32| (1..=last).contains(&number);
        let recorded = record
            .into_iter()
            .flatten()
            .filter_map(move |(&number, style)| {
                recorded_name(self.file, number, style).filter(|_| written(number))
            });
        let filed = file
            .into_iter()
            .flatten()
            .filter_map(move |(&number, _)| file_name(file?, number).filter(|_| written(number)));
        recorded.chain(filed)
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
                let part = |(&number, style): (&u32, &PartStyle)| {
                    let mut style = style.clone();
                    // A file has the name itself: the one the reference
                    // stands for, or none without the file.
                    if style.file_image && style.missing_image.is_none() {
                        let name = recorded_name(self.file, number, &style);
                        style.missing_image = name.map(str::to_owned);
                    }
                    style.file_image = false;
                    // A reference to nothing is no style of the part.
                    if style == PartStyle::default() {
                        return None;
                    }
                    let image = match style.image.as_deref() {
                        None | Some("") => None,
                        Some(name) if geo_import::widget_icons::find(name).is_some() => None,
                        Some(name) => {
                            let asset = self.c.image_asset(name).cloned();
                            style.image = None;
                            asset
                        }
                    };
                    Some((number, SavedPart { style, image }))
                };
                Cow::Owned(parts.iter().filter_map(part).collect())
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
/// A reference to the name of a file stands for nothing here.
pub(crate) fn saved_parts(c: &Construction, parts: &ChartParts) -> SavedParts {
    let source = Source::Record(parts);
    let file = None;
    Parts { c, source, file }.with_pictures().into_owned()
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
    let Some(file) = file_parts(saved, class) else {
        return false;
    };
    // A part that refers to the file for its name says what the file says.
    let source = Source::Record(parts);
    let file = Some(file);
    let record = Parts { c, source, file }.with_pictures();
    file == Some(&*record)
}
