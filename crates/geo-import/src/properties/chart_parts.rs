//! The `<tags>` of a chart: the style of each bar or slice, as
//! `ConsElementXMLHandler.handleExtraTag` reads it and `ChartStyle.barXML`
//! writes it.

use super::{ChartImage, FileTags, Properties, Tag, TagExtra, TagRef};
use crate::xml;
use geo_kernel::algo::charts::Pie;
use geo_kernel::kernel::chart_parts::{is_inert_image_name, PartStyle, MAX_PART};
use geo_kernel::kernel::image::RasterAsset;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The style a file gives one bar or slice. A built-in picture keeps its
/// resource name in `style.image`. For archive images we hold the raster.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedPart {
    pub style: PartStyle,
    pub image: Option<Arc<RasterAsset>>,
}

/// A pie of more slices leaves out the colours of the palette, which a reader
/// gives a slice without one: a file has room for 200,000 items.
const MAX_NAMED_SLICES: u32 = 10_000;

/// The parts of a chart with a style of their own, by their number from 1.
pub type SavedParts = BTreeMap<u32, SavedPart>;

/// What the tags of a chart said when its file was read.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChartTags {
    /// The parts the chart had.
    count: usize,
    parts: SavedParts,
}

/// The colour of a slice without one of its own (`ChartStyle.getBarColor`).
fn palette_color(class: &str, part: u32) -> Option<[u8; 3]> {
    (class == "piechart").then(|| Pie::slice_color(part as usize - 1))
}

/// Whether a file can keep `name` for a picture its archive does not hold.
/// `ChartStyle.setBarImage` takes any text and `ChartStyle.barXML` writes it
/// back, whatever its ending or its length: here the text has to be inert
/// ([`is_inert_image_name`], with the length of the name of an archive entry
/// as its only limit) and must not be an entry whose name the writer cannot
/// choose. A built-in resource is no missing picture.
///
/// The kernel predicate is the whole rule, shared with a journal or
/// clipboard record (`Construction::set_appearance`): it refuses the entries
/// a saved archive holds under a fixed name
/// (`RESERVED_ARCHIVE_ENTRIES`), so no layer keeps a name another drops. The
/// path of a built-in resource is absolute and so never inert; the check
/// stays to say so here.
///
/// A name under `images/` or `geokernel-assets/` is kept like any other, as
/// the reference keeps it: the export reserves every kept name before it
/// chooses the path of a picture, so no entry of the archive it writes gets
/// such a name and the name stays one without a picture.
pub(crate) fn missing_image_name(name: &str) -> bool {
    is_inert_image_name(name) && crate::widget_icons::find(name).is_none()
}

fn read_parts<'a>(class: &str, tags: impl Iterator<Item = TagRef<'a>>) -> SavedParts {
    let mut parts = SavedParts::new();
    for tag in tags {
        let attr = |name| tag.attr(name);
        let Some(number) = attr("barNumber")
            .and_then(xml::java_int)
            .and_then(|number| u32::try_from(number).ok())
            .filter(|number| (1..=MAX_PART).contains(number))
        else {
            continue;
        };
        let part = parts.entry(number).or_default();
        if let TagRef::Loaded(tag) = tag {
            if let Some(TagExtra::ChartImage(image)) = tag.extra.as_deref() {
                part.image = Some(image.0.clone());
                part.style.missing_image = None;
                continue;
            }
            // `setBarImage` leaves a bar the last name alone: the name of a
            // missing picture takes the place of any picture before it.
            if let Some(name) = tag
                .missing_chart_image()
                .filter(|name| missing_image_name(name))
            {
                part.image = None;
                part.style.image = None;
                part.style.missing_image = Some(name.to_owned());
                continue;
            }
        }
        let (Some(key), Some(value)) = (attr("key"), attr("value")) else {
            continue;
        };
        // The setters of `ChartStyle` take -1 as not set.
        let int = || xml::java_int(value).filter(|&value| value != -1);
        let style = &mut part.style;
        match key {
            "barColor" => {
                style.color = color(value).filter(|&rgb| Some(rgb) != palette_color(class, number));
            }
            "barAlpha" => {
                let alpha = xml::java_float(value).filter(|alpha| alpha.is_finite());
                style.alpha = alpha.filter(|&alpha| alpha != -1.0).map(f64::from);
            }
            "barFillType" => style.fill = value.parse().ok().filter(|&fill| fill != 0),
            "barHatchDistance" => style.distance = int(),
            "barHatchAngle" => style.angle = int(),
            "barImage" if crate::widget_icons::find(value).is_some() => {
                style.image = Some(value.to_owned());
                style.missing_image = None;
            }
            "barSymbol" => style.symbol = Some(value.to_owned()),
            _ => {}
        }
    }
    parts.retain(|_, part| *part != SavedPart::default());
    parts
}

/// `rgba(r,g,b,a)`: the reader keeps the three channels.
fn color(text: &str) -> Option<[u8; 3]> {
    let mut fields = text.strip_prefix("rgba(")?.strip_suffix(')')?.split(',');
    let mut channel = || fields.next()?.trim().parse().ok();
    Some([channel()?, channel()?, channel()?])
}

impl Properties {
    /// Keeps the parts the tags describe beside them, with the number of
    /// parts the chart has in the file. A chart the file calls `undefined`
    /// can have styles there for parts it no longer has once it is read, and
    /// `ChartStyle.barXML` does not save those again.
    pub(crate) fn read_chart_parts(&mut self, count: usize, undefined: bool) {
        self.chart = self.tag("tags").is_some().then(|| ChartTags {
            count,
            parts: read_parts(&self.class, self.tags.iter().flat_map(Tag::part_tags)),
        });
        if let Some(read) = self.chart.clone().filter(|_| undefined) {
            self.set_chart_parts(count, &read.parts);
        }
    }

    /// Replaces the tags by the ones `ChartStyle.barXML` writes for a chart
    /// with `count` parts.
    fn set_chart_parts(&mut self, count: usize, parts: &SavedParts) {
        let mut children = Vec::new();
        let last = u32::try_from(count).unwrap_or(u32::MAX).min(MAX_PART);
        let palette = palette_color(&self.class, 1).is_some() && last <= MAX_NAMED_SLICES;
        let numbers: Box<dyn Iterator<Item = u32>> = match last {
            0 => Box::new(std::iter::empty()),
            _ if palette => Box::new(1..=last),
            _ => Box::new(parts.range(1..=last).map(|(&number, _)| number)),
        };
        let plain = SavedPart::default();
        for number in numbers {
            let SavedPart { style, image } = parts.get(&number).unwrap_or(&plain);
            let mut tag = |key: &str, value: Option<String>, extra| {
                let mut attributes =
                    vec![("key", key.to_owned()), ("barNumber", number.to_string())];
                attributes.extend(value.map(|value| ("value", value)));
                children.push(Tag {
                    name: "tag",
                    attributes,
                    children: Vec::new(),
                    extra,
                });
            };
            let color = style.color.or_else(|| palette_color(&self.class, number));
            let color = color.map(|[r, g, b]| format!("rgba({r},{g},{b},1.0)"));
            for (key, value) in [
                ("barColor", color),
                ("barAlpha", style.alpha.map(|alpha| alpha.to_string())),
                ("barHatchDistance", style.distance.map(|n| n.to_string())),
                ("barHatchAngle", style.angle.map(|n| n.to_string())),
                ("barFillType", style.fill.map(|n| n.to_string())),
            ] {
                if value.is_some() {
                    tag(key, value, None);
                }
            }
            if let Some(image) = image {
                let image = TagExtra::ChartImage(ChartImage(image.clone()));
                tag("barImage", None, Some(Box::new(image)));
            } else if let Some(name) = &style.image {
                tag("barImage", Some(name.clone()), None);
            } else if let Some(name) = style.missing_image.as_deref() {
                // `barXML` writes the name `getBarImage` has, whether a
                // picture came with it or not. A picture or a clear above
                // comes first, so no older name returns with them.
                if missing_image_name(name) {
                    let missing = Box::new(TagExtra::MissingChartImage);
                    tag("barImage", Some(name.to_owned()), Some(missing));
                }
            }
            if style.symbol.is_some() {
                tag("barSymbol", style.symbol.clone(), None);
            }
        }
        let at = self.tags.iter().position(|tag| tag.name == "tags");
        self.tags.retain(|tag| tag.name != "tags");
        let tags = Tag {
            name: "tags",
            attributes: Vec::new(),
            children,
            extra: None,
        };
        self.tags.insert(at.unwrap_or(self.tags.len()), tags);
        self.chart = Some(ChartTags {
            count,
            parts: parts.clone(),
        });
    }
}

impl Tag {
    fn part_tags(&self) -> impl Iterator<Item = TagRef<'_>> {
        let children = self.children.iter().filter(|_| self.name == "tags");
        children.map(TagRef::Loaded)
    }
}

impl crate::export::ObjectStyle {
    /// Whether the tags of the file still say what a chart of the class
    /// `class` with `count` parts styled as `parts` would save.
    pub fn keeps_chart_parts(&self, class: &str, count: usize, parts: &SavedParts) -> bool {
        let properties = self.preserved.as_deref();
        properties.is_some_and(|properties| {
            let read = properties.chart.as_ref();
            properties.class == class
                && read.is_some_and(|read| read.count == count && read.parts == *parts)
        })
    }

    /// Writes the styles `parts` of a chart of the class `class` that has
    /// `count` parts, as the reference saves them: none beyond the last
    /// part, and a colour for each slice of a pie.
    pub fn set_chart_parts(&mut self, class: &str, count: usize, parts: &SavedParts) {
        let properties = self
            .preserved
            .get_or_insert_with(|| Box::new(Properties::new(class)));
        // tags of an earlier kind are never written
        if properties.class != class {
            **properties = Properties::new(class);
        }
        properties.set_chart_parts(count, parts);
    }
}

impl Properties {
    /// The names these tags keep for pictures their file lacked, as the
    /// export writes them back. It reserves them before it names a picture.
    pub(crate) fn missing_chart_images(&self) -> impl Iterator<Item = &str> {
        let tags = self.tags.iter();
        tags.flat_map(|tag| std::iter::once(tag).chain(&tag.children))
            .filter_map(Tag::missing_chart_image)
            .filter(|name| missing_image_name(name))
    }

    /// Whether these are the tags of a chart with parts.
    pub fn has_chart_parts(&self) -> bool {
        self.chart.is_some()
    }

    /// Drops the tags of the parts of a chart that is another object now.
    pub fn drop_chart_parts(&mut self) {
        self.tags.retain(|tag| tag.name != "tags");
        self.chart = None;
    }
}

impl<'a> FileTags<'a> {
    /// The styles of the bars or slices of a chart; `None` without tags.
    pub fn chart_parts(self) -> Option<Cow<'a, SavedParts>> {
        if let Some(properties) = self.loaded {
            let read = properties.chart.as_ref()?;
            return (properties.class == self.class).then_some(Cow::Borrowed(&read.parts));
        }
        let kept = self.kept.filter(|kept| kept.class == self.class)?;
        let mut tags = kept.tags.iter().filter(|tag| tag.name == "tags").peekable();
        tags.peek()?;
        let children = tags.flat_map(|tag| &tag.children).map(TagRef::Kept);
        Some(Cow::Owned(read_parts(self.class, children)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo_kernel::kernel::appearance::{Appearance, SavedTag, SavedTags};

    /// The parts of the chart tags `tags`, given as key, bar and value.
    fn parts(class: &str, tags: &[(&str, &str, &str)]) -> SavedParts {
        let tag = |&(key, bar, value): &(&str, &str, &str)| SavedTag {
            name: "tag".to_owned(),
            attributes: [["key", key], ["barNumber", bar], ["value", value]]
                .map(|pair| pair.map(str::to_owned))
                .to_vec(),
            children: Vec::new(),
        };
        let appearance = Appearance {
            saved_tags: Some(SavedTags {
                class: class.to_owned(),
                tags: vec![SavedTag {
                    name: "tags".to_owned(),
                    attributes: Vec::new(),
                    children: tags.iter().map(tag).collect(),
                }],
            }),
            ..Appearance::default()
        };
        let tags = FileTags::new(class, None, &appearance);
        tags.chart_parts().unwrap().into_owned()
    }

    #[test]
    fn the_last_tag_of_a_part_counts_and_minus_one_unsets_it() {
        let read = parts(
            "numeric",
            &[
                ("barAlpha", "1", "0.3"),
                ("barHatchAngle", "1", "45"),
                ("barHatchDistance", "1", "10"),
                ("barAlpha", "1", "0.7"),
                ("barHatchAngle", "1", "-1"),
                ("barFillType", "1", "0"),
                ("barAlpha", "2", "0.5"),
                ("barAlpha", "2", "-1.0"),
                ("barSymbol", "3", "$"),
            ],
        );
        let style = PartStyle {
            alpha: Some(f64::from(0.7_f32)),
            distance: Some(10),
            ..Default::default()
        };
        let symbol = PartStyle {
            symbol: Some("$".to_owned()),
            ..Default::default()
        };
        let part = |style| SavedPart { style, image: None };
        assert_eq!(read, [(1, part(style)), (3, part(symbol))].into());
    }

    #[test]
    fn a_slice_in_its_palette_color_has_no_style_of_its_own() {
        let tags = [
            ("barColor", "1", "rgba(101,87,210,1.0)"),
            ("barColor", "2", "rgba(101,87,210,1.0)"),
        ];
        let slices = parts("piechart", &tags);
        assert_eq!(slices.keys().copied().collect::<Vec<_>>(), [2]);
        assert_eq!(slices[&2].style.color, Some([101, 87, 210]));
        assert_eq!(parts("numeric", &tags).len(), 2);
    }

    #[test]
    fn a_pie_names_the_color_of_every_slice_while_a_file_has_room() {
        let style = PartStyle {
            alpha: Some(0.5),
            ..Default::default()
        };
        let parts = SavedParts::from([(2, SavedPart { style, image: None })]);
        let tags = |class: &str, count| {
            let mut style = crate::export::ObjectStyle::default();
            style.set_chart_parts(class, count, &parts);
            assert!(style.keeps_chart_parts(class, count, &parts));
            let properties = style.preserved.unwrap();
            properties.tag("tags").unwrap().children.len()
        };
        assert_eq!(tags("piechart", 0), 0);
        assert_eq!(tags("piechart", 3), 4);
        assert_eq!(tags("piechart", 10_000), 10_001);
        // The slice with an opacity still names its colour.
        assert_eq!(tags("piechart", 10_001), 2);
        assert_eq!(tags("numeric", 1), 0);
        assert_eq!(tags("numeric", 3), 1);
    }

    /// The `barImage` tags `set_chart_parts` writes for `parts`, as the bar,
    /// the value and whether it names a missing picture; with what a reader
    /// of those tags keeps.
    fn picture_tags(parts: &SavedParts) -> (Vec<(String, Option<String>, bool)>, SavedParts) {
        let mut style = crate::export::ObjectStyle::default();
        style.set_chart_parts("numeric", 3, parts);
        let properties = style.preserved.unwrap();
        let tags = properties.tags.iter().flat_map(|tag| &tag.children);
        let written = tags
            .filter(|tag| tag.is_chart_image())
            .map(|tag| {
                (
                    tag.attr("barNumber").unwrap().to_owned(),
                    tag.attr("value").map(str::to_owned),
                    tag.missing_chart_image().is_some(),
                )
            })
            .collect();
        let tags = properties.tags.iter().flat_map(Tag::part_tags);
        (written, read_parts("numeric", tags))
    }

    fn missing(name: &str) -> PartStyle {
        PartStyle {
            missing_image: Some(name.to_owned()),
            ..Default::default()
        }
    }

    /// `ChartStyle.barXML` writes the name `setBarImage` read, also without a
    /// picture of that name.
    #[test]
    fn the_name_of_a_missing_picture_is_written_back_as_it_was_read() {
        let part = |style| SavedPart { style, image: None };
        let parts = SavedParts::from([(2, part(missing("missing.png")))]);
        let (written, read) = picture_tags(&parts);
        let tag = ("2".to_owned(), Some("missing.png".to_owned()), true);
        assert_eq!(written, [tag]);
        assert_eq!(read, parts);
        assert_eq!(read[&2].image, None);

        for name in [
            "",
            "../missing.png",
            "/missing.png",
            "/org/geogebra/common/icons/missing.png",
            "http://host/missing.png",
            "dir\\missing.png",
            "C:missing.png",
            "missing.",
            "%6dissing.png",
            " missing",
            ".missing",
            "images/../image1.png",
            "geokernel-assets//missing.png",
            "geogebra_thumbnail.png",
            "GeoGebra_Thumbnail.PNG",
            // The entries a saved file has under names of its own.
            "geogebra.xml",
            "GeoGebra.XML",
            "geogebra_javascript.js",
            "geogebra_macro.xml",
            "Geogebra_Macro.xml",
            "geogebra_defaults2d.xml",
            "geogebra_defaults3d.xml",
            "geokernel_spreadsheet.xml",
        ] {
            assert!(!missing_image_name(name), "{name}");
            let parts = SavedParts::from([(2, part(missing(name)))]);
            let (written, read) = picture_tags(&parts);
            assert!(written.is_empty() && read.is_empty(), "{name}");
        }
    }

    /// The names the reference at pin 112919f was seen to write back as it
    /// read them, none with a picture (`ChartStyle.setBarImage` keeps the
    /// text and `ChartStyle.barXML` writes it): among them one without an
    /// extension, a WEBP one and one of more than 255 bytes. A name with an
    /// ending no picture has, or of a reserved entry in a directory, is text
    /// like these.
    #[test]
    fn every_name_the_reference_writes_back_is_written_back() {
        let part = |style| SavedPart { style, image: None };
        let long = format!("test/{}.png", "a".repeat(260));
        assert!(long.len() > 255);
        let reference = [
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
            long.as_str(),
            "other.bmp",
            "BAR.png",
        ];
        assert_eq!(reference.len(), 14);
        let others = [
            "missing",
            "missing.txt",
            "dir/geogebra.xml",
            "geogebra.xml.bak",
        ];
        for name in reference.into_iter().chain(others) {
            assert!(missing_image_name(name), "{name}");
            let parts = SavedParts::from([(2, part(missing(name)))]);
            let (written, read) = picture_tags(&parts);
            let tag = ("2".to_owned(), Some(name.to_owned()), true);
            assert_eq!(written, [tag], "{name}");
            assert_eq!(read, parts, "{name}");
            // Text alone: no picture and no resource comes with the name.
            assert_eq!(read[&2].image, None, "{name}");
            assert_eq!(read[&2].style.image, None, "{name}");
        }
    }

    /// `ChartStyle.setBarImage` keeps a name whatever its directory or
    /// format and `barXML` writes it back, so a name in a directory of the
    /// writer or of a TIFF or WBMP texture is written as it was read.
    #[test]
    fn a_missing_name_in_a_writer_directory_or_of_a_legacy_format_is_written_back() {
        let part = |style| SavedPart { style, image: None };
        let longest = format!("images/{}.tiff", "a".repeat(243));
        assert_eq!(longest.len(), 255);
        // No limit of 255 bytes stands: the one of the name of an archive
        // entry does, whose length a ZIP directory gives in 16 bits.
        let over = format!("a{longest}");
        let limit = format!("images/{}.tiff", "a".repeat(usize::from(u16::MAX) - 12));
        assert_eq!(limit.len(), usize::from(u16::MAX));
        for name in [
            over.as_str(),
            limit.as_str(),
            "images/image1.png",
            "Images/image1.png",
            "images/geokernel-0123456789abcdef.png",
            "geokernel-assets/1/missing.png",
            "GeoKernel-Assets/2/dir/tile.JPG",
            "missing.tif",
            "dir/missing.TIFF",
            "images/missing.wbmp",
            longest.as_str(),
        ] {
            assert!(missing_image_name(name), "{name}");
            let parts = SavedParts::from([(2, part(missing(name)))]);
            let (written, read) = picture_tags(&parts);
            let tag = ("2".to_owned(), Some(name.to_owned()), true);
            assert_eq!(written, [tag], "{name}");
            assert_eq!(read, parts, "{name}");
            assert_eq!(read[&2].image, None, "{name}");
            assert_eq!(read[&2].style.image, None, "{name}");
        }
        // No entry can have a longer name, so none is kept for one.
        let long = format!("a{limit}");
        assert!(!missing_image_name(&long));
        let parts = SavedParts::from([(2, part(missing(&long)))]);
        let (written, read) = picture_tags(&parts);
        assert!(written.is_empty() && read.is_empty());
    }

    #[test]
    fn fixed_archive_entries_are_never_missing_picture_names() {
        for entry in [
            crate::archive::XML_FILE,
            crate::archive::JAVASCRIPT_FILE,
            crate::archive::THUMBNAIL_FILE,
            crate::defaults::FILE,
            "geogebra_defaults3d.xml",
            crate::tools::FILE,
            crate::spreadsheet::METADATA_FILE,
        ] {
            for name in [entry, &entry.to_ascii_uppercase()] {
                assert!(!is_inert_image_name(name), "{name}");
                assert!(!missing_image_name(name), "{name}");
                let parts = SavedParts::from([(
                    2,
                    SavedPart {
                        style: missing(name),
                        image: None,
                    },
                )]);
                let (written, read) = picture_tags(&parts);
                assert!(written.is_empty() && read.is_empty(), "{name}");
            }
            assert!(missing_image_name(&format!("dir/{entry}")));
            assert!(missing_image_name(&format!("{entry}.bak")));
        }
        for icon in &crate::widget_icons::ICONS {
            assert!(!is_inert_image_name(icon.path), "{}", icon.path);
        }
    }

    /// The export reserves the names `missing_chart_images` lists: each name
    /// a part still has, and none a picture or a clear replaced.
    #[test]
    fn the_names_to_reserve_are_the_ones_written() {
        let bytes = geo_kernel::kernel::image::encode_png(1, 1, &[7; 3]).unwrap();
        let picture = Arc::new(RasterAsset::decode(bytes).unwrap());
        let part = |style, image| SavedPart { style, image };
        let parts = SavedParts::from([
            (1, part(missing("images/image1.png"), None)),
            (2, part(missing("images/image2.png"), Some(picture))),
            (3, part(missing("geokernel-assets/1/scan.tiff"), None)),
        ]);
        let mut style = crate::export::ObjectStyle::default();
        style.set_chart_parts("numeric", 3, &parts);
        let properties = style.preserved.unwrap();
        let names: Vec<&str> = properties.missing_chart_images().collect();
        assert_eq!(names, ["images/image1.png", "geokernel-assets/1/scan.tiff"]);
    }

    /// `FillingModel` sets one name for a bar (`setBarImage`), so a clear or
    /// a picture set after a missing name leaves nothing of it in the file.
    #[test]
    fn a_clear_or_a_picture_leaves_no_missing_name_behind() {
        let bytes = geo_kernel::kernel::image::encode_png(1, 1, &[7; 3]).unwrap();
        let picture = Arc::new(RasterAsset::decode(bytes).unwrap());
        let named = |image: &str| PartStyle {
            image: Some(image.to_owned()),
            ..missing("missing.png")
        };
        let cleared = SavedPart {
            style: named(""),
            image: None,
        };
        let (written, _) = picture_tags(&SavedParts::from([(2, cleared)]));
        assert_eq!(written, [("2".to_owned(), Some(String::new()), false)]);

        let replaced = SavedPart {
            style: missing("missing.png"),
            image: Some(picture.clone()),
        };
        let (written, read) = picture_tags(&SavedParts::from([(2, replaced)]));
        assert_eq!(written, [("2".to_owned(), None, false)]);
        assert_eq!(read[&2].image, Some(picture));
        assert_eq!(read[&2].style.missing_image, None);
    }

    /// Only the import, which looked for the entry, says a picture is missing:
    /// the tags an older snapshot kept name no picture, as before.
    #[test]
    fn a_name_the_import_did_not_mark_is_no_missing_picture() {
        let tags = [("barImage", "2", "missing.png"), ("barAlpha", "2", "0.5")];
        let read = parts("numeric", &tags);
        assert_eq!(read[&2].style.missing_image, None);
        assert_eq!(read[&2].style.image, None);
    }

    #[test]
    fn an_opacity_is_read_as_a_java_float() {
        for (text, value) in [
            ("0.3", Some(0.3)),
            (" 0.3f ", Some(0.3)),
            ("0x1.0p-1", Some(0.5)),
            ("-0x1.8P1", Some(-3.0)),
            // Through a double it would round to the even neighbour.
            ("1.0000000596046447753906250000001", Some(1.000_000_1)),
            ("0x1.0000010000001p0", Some(1.000_000_1)),
            ("0x1.000001p0", Some(1.0)),
            ("0x0p0", Some(0.0)),
            ("1e40", Some(f32::INFINITY)),
            ("0x1p128", Some(f32::INFINITY)),
            ("0x1p-400", Some(0.0)),
            ("0x1", None),
            ("0xgp1", None),
            ("half", None),
        ] {
            assert_eq!(xml::java_float(text), value, "{text}");
        }
    }
}
