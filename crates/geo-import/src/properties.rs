//! Element attributes without live fields. The reader and writer for these
//! tags are specified by ConsElementXMLHandler and the individual geos.

use crate::convert::StyleExpressions;
use crate::{xml, ImportError};
use geo_kernel::kernel::angle::AngleStyle;
use geo_kernel::kernel::appearance::{SavedTag, SavedTags};
use geo_kernel::kernel::image::RasterAsset;
use geo_kernel::{Construction, Def, Id, Kind};
use quick_xml::events::BytesStart;
use std::collections::{BTreeMap, BTreeSet};
use std::{fmt, sync::Arc};

mod chart_parts;

pub(crate) use chart_parts::missing_image_name;
pub use chart_parts::{SavedPart, SavedParts};

/// Additional presentation attached to a saved object. Storing its original
/// class prevents old properties from being applied after a change of kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Properties {
    class: String,
    tags: Vec<Tag>,
    /// The bars or slices the tags of a chart style.
    chart: Option<chart_parts::ChartTags>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Tag {
    pub(crate) name: &'static str,
    pub(crate) attributes: Vec<(&'static str, String)>,
    pub(crate) children: Vec<Tag>,
    extra: Option<Box<TagExtra>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum TagExtra {
    PointInputs(Vec<(String, Kind)>),
    IncrementLists(Vec<String>),
    ChartImage(ChartImage),
    /// The `value` of this `barImage` tag names a picture the archive of the
    /// file did not hold. Only the import sets it, so a name from any other
    /// place is not taken for one.
    MissingChartImage,
}

#[derive(Clone, PartialEq, Eq)]
struct ChartImage(Arc<RasterAsset>);

impl fmt::Debug for ChartImage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChartImage")
            .field("size", &self.0.size())
            .field("bytes", &self.0.bytes().len())
            .finish()
    }
}

impl Properties {
    pub(crate) fn new(class: &str) -> Self {
        Self {
            class: class.to_owned(),
            tags: Vec::new(),
            chart: None,
        }
    }

    pub(crate) fn push(&mut self, tag: Tag) {
        self.tags.push(tag);
    }

    pub(crate) fn push_chart_tag(&mut self, tag: Tag) {
        self.tags
            .last_mut()
            .expect("open chart tags")
            .children
            .push(tag);
    }

    pub(crate) fn len(&self) -> usize {
        self.tags.len()
    }

    pub(crate) fn finish(&mut self, value_position: &mut usize) {
        // Keep the writer's grouping without losing which angle styles
        // preceded the value in the source.
        if self.class == "angle" {
            *value_position = self.tags[..*value_position]
                .iter()
                .filter(|tag| tag.is_angle_style())
                .count();
        }
        self.tags.sort_by_key(|tag| {
            if self.class == "angle" && tag.is_angle_style() {
                0
            } else if tag.name == "eigenvectors" {
                1
            } else {
                2
            }
        });
    }

    /// The reader assigns each bar's image name in file order, even when
    /// the final name has no matching asset. Skip shadowed tags before loading.
    ///
    /// `ConsElementXMLHandler.handleExtraTag` (pin 112919f) returns before
    /// `setBarImage` when `value` is the empty string, so such a tag assigns
    /// nothing and the last nonempty name of the bar stays. An empty tag is
    /// therefore kept here without claiming its bar; the import drops it later
    /// as before.
    pub(crate) fn retain_effective_chart_images(&mut self) {
        let mut bars = BTreeSet::new();
        for parent in self.tags.iter_mut().rev().filter(|tag| tag.name == "tags") {
            parent.children.reverse();
            parent.children.retain(|tag| {
                !tag.is_chart_image()
                    || tag.attr("value") == Some("")
                    || tag.chart_bar().is_none_or(|bar| bars.insert(bar))
            });
            parent.children.reverse();
        }
    }

    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&mut Tag) -> bool) {
        self.tags.retain_mut(|tag| {
            tag.children.retain_mut(&mut keep);
            keep(tag)
        });
    }

    /// Whether this saved presentation has an anchor lost in an edit.
    pub fn has_missing_start_point(&self, c: &Construction) -> bool {
        self.tags.iter().any(|tag| tag.missing_start_point(c))
    }

    /// Whether a start point or vertical increment uses a renamed input.
    pub fn names_point_reference(&self, names: impl Fn(&str) -> bool) -> bool {
        self.names_start_point(&names)
            || self
                .tags
                .iter()
                .any(|tag| tag.name == "incrementY" && tag.attr("val").is_some_and(&names))
    }

    /// Keep a step's source and its list kind checks in sync when a
    /// label changes or when the clipboard assigns fresh labels.
    pub fn rename_point_references(&mut self, new_name: impl Fn(&str) -> Option<String>) {
        self.rename_start_points(&new_name);
        for tag in self.tags.iter_mut().filter(|tag| tag.name == "incrementY") {
            for (key, value) in &mut tag.attributes {
                if *key == "val" {
                    if let Some(name) = new_name(value) {
                        *value = name;
                    }
                }
            }
            if let Some(TagExtra::IncrementLists(labels)) = tag.extra.as_deref_mut() {
                for label in labels {
                    if let Some(name) = new_name(label) {
                        *label = name;
                    }
                }
            }
        }
    }

    /// Whether the text of a saved start point names an object.
    pub fn names_start_point(&self, names: impl Fn(&str) -> bool) -> bool {
        self.tags.iter().any(|tag| {
            tag.name == "startPoint"
                && (tag
                    .attributes
                    .iter()
                    .any(|(key, value)| matches!(*key, "exp" | "label") && names(value))
                    || matches!(tag.extra.as_deref(), Some(TagExtra::PointInputs(inputs))
                    if inputs.iter().any(|(input, _)| names(input))))
        })
    }

    /// Makes a copy of an object refer to the copies of its anchors.
    pub fn rename_start_points(&mut self, new_name: impl Fn(&str) -> Option<String>) {
        for tag in self.tags.iter_mut().filter(|tag| tag.name == "startPoint") {
            for (key, value) in &mut tag.attributes {
                if let Some(name) = matches!(*key, "exp" | "label")
                    .then(|| new_name(value))
                    .flatten()
                {
                    *value = name;
                }
            }
            if let Some(TagExtra::PointInputs(inputs)) = tag.extra.as_deref_mut() {
                for (label, _) in inputs {
                    if let Some(name) = new_name(label) {
                        *label = name;
                    }
                }
            }
        }
    }

    /// Detach references to points removed from the edited document.
    pub fn detach_missing_start_points(&mut self, c: &Construction) {
        self.tags.retain(|tag| !tag.missing_start_point(c));
    }

    pub(crate) fn angle_style(&self, initial: AngleStyle) -> AngleStyle {
        self.tags.iter().fold(initial, Tag::apply_angle_style)
    }

    /// The coordinate style a saved point or vector of the class `class`
    /// prints in (`<coordStyle>`); `None` when the file has none the
    /// reference reader knows.
    pub(crate) fn coordinate_style(
        &self,
        class: &str,
    ) -> Option<geo_kernel::algo::point::CoordMode> {
        self.for_class(class)
            .iter()
            .filter(|tag| tag.name == "coordStyle")
            .rev()
            .find_map(|tag| {
                tag.attr("style")
                    .and_then(geo_kernel::algo::point::CoordMode::from_xml_name)
            })
    }

    /// Whether a saved object of the class `class` is in symbolic mode
    /// (`<symbolic val="true"/>`, `ConsElementXMLHandler.handleSymbolic`).
    pub(crate) fn symbolic(&self, class: &str) -> Option<bool> {
        self.for_class(class)
            .iter()
            .rev()
            .find(|tag| tag.name == "symbolic")
            .and_then(|tag| tag.attr("val")?.parse().ok())
    }

    /// The reference normalizes a free angle's raw value whenever a bounded
    /// style is active after reading the value. Switching back to unbounded
    /// leaves that normalization in place, without the reflex reflection.
    pub(crate) fn free_angle_raw(&self, raw: f64, value_position: usize) -> f64 {
        let (before, after) = self.tags.split_at(value_position);
        let style = before
            .iter()
            .fold(AngleStyle::default(), Tag::apply_angle_style);
        if style != AngleStyle::Unbounded
            || after
                .iter()
                .any(|tag| Tag::apply_angle_style(style, tag) != AngleStyle::Unbounded)
        {
            AngleStyle::Anticlockwise.value(raw)
        } else {
            raw
        }
    }

    pub(crate) fn tag(&self, name: &str) -> Option<&Tag> {
        self.tags.iter().find(|tag| tag.name == name)
    }

    /// The `selectedIndex` of a list.
    pub fn selected_index(&self) -> Option<i32> {
        self.tag("selectedIndex")?.attr("val")?.parse().ok()
    }

    /// `<selectedIndex>` of a list, which the index 0 leaves out.
    fn set_selected_index(&mut self, index: i32) {
        if index != 0 && self.selected_index() == Some(index) {
            return;
        }
        self.tags.retain(|tag| tag.name != "selectedIndex");
        if index != 0 {
            self.tags.push(Tag {
                name: "selectedIndex",
                attributes: vec![("val", index.to_string())],
                children: Vec::new(),
                extra: None,
            });
        }
    }

    pub(crate) fn for_class(&self, class: &str) -> &[Tag] {
        if self.class == class {
            &self.tags
        } else {
            &[]
        }
    }
}

impl crate::export::ObjectStyle {
    /// A recognized listType is held by the construction. Keeping it
    /// among the style tags would reintroduce a stale type after an edit.
    pub(crate) fn remove_live_list_type(&mut self) {
        if let Some(properties) = self.preserved.as_deref_mut() {
            properties.tags.retain(|tag| tag.name != "listType");
            if properties.tags.is_empty() && properties.chart.is_none() {
                self.preserved = None;
            }
        }
    }

    /// The selected element of a list, as `<selectedIndex>` keeps it.
    pub fn set_selected_index(&mut self, index: i32) {
        self.preserved
            .get_or_insert_with(|| Box::new(Properties::new("list")))
            .set_selected_index(index);
    }

    /// The `<font>` of a button, input box or list read for `class`
    /// (`ConsElementXMLHandler.handleTextFont`).
    pub fn widget_font(&self, class: &str) -> Option<WidgetFont> {
        FileTags::saved(class, Some(self)).widget_font()
    }

    /// `<textAlign val=>` of an input box: `left`, `center` or `right`.
    pub fn text_align(&self) -> Option<&str> {
        FileTags::saved("textfield", Some(self)).text_align()
    }

    /// The fixed size of a button: `<dimensions>` fixes it, and sets the
    /// size when both sides exceed 10; a later `<fixedSize>` decides.
    pub fn button_size(&self) -> Option<[f64; 2]> {
        FileTags::saved("button", Some(self)).button_size()
    }

    /// The attribute `key` of the element tag `name` that the file saved
    /// for an object of the class `class`, among the tags without a live
    /// field (the last one wins, as in the reader).
    pub fn preserved_attribute<'a>(
        &'a self,
        class: &'a str,
        name: &str,
        key: &str,
    ) -> Option<&'a str> {
        FileTags::saved(class, Some(self)).attr(name, key)
    }

    /// The saved tags a journal keeps as they are: all but the ones of a
    /// chart, which `Appearance::parts` holds.
    pub fn saved_tags(&self) -> Option<SavedTags> {
        let properties = self.preserved.as_deref()?;
        fn plain(tag: &Tag) -> Option<SavedTag> {
            (tag.name != "tags").then(|| SavedTag {
                name: tag.name.to_owned(),
                attributes: tag
                    .attributes
                    .iter()
                    .map(|(key, value)| [(*key).to_owned(), value.clone()])
                    .collect(),
                children: tag.children.iter().filter_map(plain).collect(),
            })
        }
        let tags: Vec<_> = properties.tags.iter().filter_map(plain).collect();
        (!tags.is_empty()).then(|| SavedTags {
            class: properties.class.clone(),
            tags,
        })
    }

    /// Gives an object without saved tags the ones a journal kept. The
    /// reader of the file decides again what each tag may hold.
    pub fn restore_saved_tags(&mut self, saved: &SavedTags) {
        if self.preserved.is_some() {
            return;
        }
        fn tag(class: &str, saved: &SavedTag) -> Option<Tag> {
            let mut start = BytesStart::new(saved.name.as_str());
            for [key, value] in &saved.attributes {
                start.push_attribute((key.as_str(), value.as_str()));
            }
            let mut parsed = read(class, &saved.name, &start).ok()??;
            parsed.children = saved
                .children
                .iter()
                .filter_map(|child| tag(class, child))
                .collect();
            Some(parsed)
        }
        let mut properties = Properties::new(&saved.class);
        properties.tags = saved
            .tags
            .iter()
            .filter_map(|saved_tag| tag(&saved.class, saved_tag))
            .collect();
        if !properties.tags.is_empty() {
            self.preserved = Some(Box::new(properties));
        }
    }

    /// Replaces the element tag `name` of an object of the class `class`
    /// with `attributes`, in the order the reader lists them; no attributes
    /// remove the tag. Only the plain flags and sizes of the properties
    /// window can be set; for any other tag, or one the class does not
    /// keep, nothing changes and the result is false.
    pub fn set_preserved_tag(
        &mut self,
        class: &str,
        name: &str,
        attributes: &[(String, String)],
    ) -> bool {
        let Some((name, keys)) = edited_tag(class, name, attributes) else {
            return false;
        };
        let properties = self
            .preserved
            .get_or_insert_with(|| Box::new(Properties::new(class)));
        // tags of an earlier kind are never written
        if properties.class != class {
            **properties = Properties::new(class);
        }
        if class == "list" && name == "angleStyle" {
            // An explicit choice supersedes both legacy interval flags.
            properties.tags.retain(|tag| !tag.is_angle_style());
        } else {
            properties.tags.retain(|tag| tag.name != name);
        }
        if !attributes.is_empty() {
            let attributes = keys
                .iter()
                .filter_map(|&key| {
                    let (_, value) = attributes.iter().find(|(k, _)| k == key)?;
                    Some((key, value.clone()))
                })
                .collect();
            properties.tags.push(Tag {
                name,
                attributes,
                children: Vec::new(),
                extra: None,
            });
        }
        true
    }
}

/// The tags the properties window may set for an object of the class
/// `class`, with the attributes the reader takes, in its order.
pub(crate) fn editable(class: &str, name: &str) -> Option<(&'static str, &'static [&'static str])> {
    let editable = matches!(
        name,
        "comboBox"
            | "slopeTriangleSize"
            | "showOnAxis"
            | "symbolic"
            | "simplifyCoefficients"
            | "textAlign"
            | "contentSerif"
            | "font"
            | "fixedSize"
            | "dimensions"
            | "incrementY"
            | "startPoint"
    );
    known(class, name).filter(|_| editable || (class == "list" && name == "angleStyle"))
}

fn edited_tag(
    class: &str,
    name: &str,
    attributes: &[(String, String)],
) -> Option<(&'static str, &'static [&'static str])> {
    if name == "tempUserInput" && attributes.is_empty() {
        return known(class, name);
    }
    editable(class, name)
}

/// The element tags without a live field of one object, as the window,
/// the canvas and the writer see them. The file's tags come from its saved
/// style (`loaded`), else from those a snapshot kept (`kept`); an edit of
/// the properties window (`edits`) replaces a tag of the same name, and
/// none of its attributes removes it. Edited tags follow the others, as
/// `set_preserved_tag` writes them.
#[derive(Clone, Copy)]
pub struct FileTags<'a> {
    class: &'a str,
    edits: &'a BTreeMap<String, Vec<(String, String)>>,
    loaded: Option<&'a Properties>,
    kept: Option<&'a SavedTags>,
}

static NO_EDITS: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();

#[derive(Clone, Copy)]
enum TagRef<'a> {
    Loaded(&'a Tag),
    Kept(&'a SavedTag),
    Edited(&'a str, &'a [(String, String)]),
}

impl<'a> TagRef<'a> {
    fn apply_angle_style(previous: AngleStyle, tag: Self) -> AngleStyle {
        match tag.name() {
            "angleStyle" => tag
                .attr("val")
                .and_then(xml::java_int)
                .map_or(previous, AngleStyle::from_xml),
            "allowReflexAngle" => {
                if tag.attr("val") == Some("true") {
                    AngleStyle::Anticlockwise
                } else {
                    AngleStyle::NotReflex
                }
            }
            "forceReflexAngle" if tag.attr("val") == Some("true") => AngleStyle::Reflex,
            "forceReflexAngle" if previous == AngleStyle::Reflex => AngleStyle::Anticlockwise,
            _ => previous,
        }
    }

    fn name(self) -> &'a str {
        match self {
            Self::Loaded(tag) => tag.name,
            Self::Kept(tag) => &tag.name,
            Self::Edited(name, _) => name,
        }
    }

    fn attr(self, key: &str) -> Option<&'a str> {
        match self {
            Self::Loaded(tag) => tag.attr(key),
            Self::Kept(tag) => tag
                .attributes
                .iter()
                .find_map(|[k, value]| (k == key).then_some(value.as_str())),
            Self::Edited(_, attributes) => attributes
                .iter()
                .find_map(|(k, value)| (k == key).then_some(value.as_str())),
        }
    }
}

impl<'a> FileTags<'a> {
    /// The tags of an object of the class `class`: its saved style
    /// `style`, and the kept tags and edits of `appearance`.
    pub fn new(
        class: &'a str,
        style: Option<&'a crate::export::ObjectStyle>,
        appearance: &'a geo_kernel::kernel::appearance::Appearance,
    ) -> Self {
        Self {
            class,
            edits: &appearance.file_tags,
            loaded: style.and_then(|style| style.preserved.as_deref()),
            kept: appearance.saved_tags.as_ref(),
        }
    }

    /// The tags a file saved, without edits.
    pub fn saved(class: &'a str, style: Option<&'a crate::export::ObjectStyle>) -> Self {
        Self {
            class,
            edits: &NO_EDITS,
            loaded: style.and_then(|style| style.preserved.as_deref()),
            kept: None,
        }
    }

    fn tags(self) -> impl Iterator<Item = TagRef<'a>> {
        let Self {
            class,
            edits,
            loaded,
            kept,
        } = self;
        let loaded_tags = loaded
            .into_iter()
            .flat_map(move |properties| properties.for_class(class))
            .map(TagRef::Loaded);
        // the writer restores the kept tags only without saved ones
        let kept_tags = kept
            .filter(|kept| loaded.is_none() && kept.class == class)
            .into_iter()
            .flat_map(|kept| &kept.tags)
            .map(TagRef::Kept);
        let edited = move |name: &str| {
            edits
                .get(name)
                .is_some_and(|attributes| edited_tag(class, name, attributes).is_some())
        };
        let edited_tags = edits
            .iter()
            .filter(move |(name, attributes)| !attributes.is_empty() && edited(name))
            .map(|(name, attributes)| TagRef::Edited(name, attributes));
        loaded_tags
            .chain(kept_tags)
            .filter(move |tag| !edited(tag.name()))
            .chain(edited_tags)
    }

    fn last(self, name: &str) -> Option<TagRef<'a>> {
        self.tags().filter(|tag| tag.name() == name).last()
    }

    /// The attribute `key` of the tag `name` (the last one wins, as in the
    /// reader).
    pub fn attr(self, name: &str, key: &str) -> Option<&'a str> {
        self.last(name)?.attr(key)
    }

    /// GeoList starts anticlockwise and reads the old reflex flags in
    /// order with angleStyle. A dialog edit follows all the saved flags.
    pub fn list_angle_style(self) -> AngleStyle {
        self.tags()
            .fold(AngleStyle::Anticlockwise, TagRef::apply_angle_style)
    }

    /// The `<font>` of a button, input box or list
    /// (`ConsElementXMLHandler.handleTextFont`).
    pub fn widget_font(self) -> Option<WidgetFont> {
        let tag = self.last("font")?;
        let multiplier = match tag.attr("sizeM") {
            Some(size) => xml::java_double(size)?,
            None => {
                let size = f64::from(xml::java_int(tag.attr("size")?)?);
                (APP_FONT_SIZE + size).max(MIN_TEXT_SIZE) / APP_FONT_SIZE
            }
        };
        Some(WidgetFont {
            multiplier,
            serif: tag.attr("serif") == Some("true"),
            style: tag.attr("style").and_then(xml::java_int).unwrap_or(0),
        })
    }

    /// `<textAlign val=>` of an input box: `left`, `center` or `right`.
    pub fn text_align(self) -> Option<&'a str> {
        (self.class == "textfield")
            .then(|| self.attr("textAlign", "val"))
            .flatten()
    }

    /// Whether a button has a fixed size, and the size `<dimensions>` sets
    /// when both sides exceed 10 (`handleDimensions`); a later
    /// `<fixedSize>` decides.
    pub fn button_fixed_size(self) -> (bool, Option<[f64; 2]>) {
        let (mut fixed, mut size) = (false, None);
        if self.class != "button" {
            return (fixed, size);
        }
        for tag in self.tags() {
            match tag.name() {
                "dimensions" => {
                    let side = |key| tag.attr(key).and_then(xml::java_double);
                    if let (Some(width), Some(height)) = (side("width"), side("height")) {
                        fixed = true;
                        if width > 10.0 && height > 10.0 {
                            size = Some([width, height]);
                        }
                    }
                }
                "fixedSize" => fixed = tag.attr("val") == Some("true"),
                _ => {}
            }
        }
        (fixed, size)
    }

    /// The size of a button with a fixed size.
    pub fn button_size(self) -> Option<[f64; 2]> {
        let (fixed, size) = self.button_fixed_size();
        size.filter(|_| fixed)
    }
}

impl Tag {
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find_map(|(key, value)| (*key == name).then_some(value.as_str()))
    }

    pub(crate) fn is_angle_style(&self) -> bool {
        matches!(
            self.name,
            "angleStyle" | "allowReflexAngle" | "forceReflexAngle"
        )
    }

    fn apply_angle_style(previous: AngleStyle, tag: &Self) -> AngleStyle {
        TagRef::apply_angle_style(previous, TagRef::Loaded(tag))
    }

    pub(crate) fn validate_import(
        &mut self,
        c: &Construction,
        id: Id,
        expressions: &mut StyleExpressions,
    ) -> bool {
        match self.name {
            "incrementY" => {
                let Some((_, val)) = self.attributes.iter_mut().find(|(key, _)| *key == "val")
                else {
                    return false;
                };
                let Ok((saved, lists)) = expressions.point_increment(c, val) else {
                    return false;
                };
                *val = saved;
                if !lists.is_empty() {
                    let labels = lists.into_iter().map(|id| c.label(id).to_owned()).collect();
                    self.extra = Some(Box::new(TagExtra::IncrementLists(labels)));
                }
                true
            }
            "startPoint"
                if self.start_point_label().is_some()
                    && matches!(c.kind(id), Kind::Vector | Kind::List) =>
            {
                let source = self.start_point_label().expect("checked above");
                if c.id(source)
                    .is_some_and(|point| c.kind(point) == Kind::Point)
                {
                    return true;
                }
                let Ok((source, inputs)) = expressions.point(c, source) else {
                    return false;
                };
                self.attributes
                    .retain(|(key, _)| !matches!(*key, "exp" | "label"));
                self.attributes.push(("exp", source));
                let inputs = inputs
                    .into_iter()
                    .map(|id| (c.label(id).to_owned(), c.kind(id)))
                    .collect();
                self.extra = Some(Box::new(TagExtra::PointInputs(inputs)));
                true
            }
            "tag" if self.chart_image_name().is_some() => {
                is_chart(c, id) && self.chart_bar().is_some()
            }
            _ => self.can_write(c, id, expressions),
        }
    }

    pub(crate) fn is_chart_image(&self) -> bool {
        self.name == "tag" && self.attr("key") == Some("barImage")
    }

    pub(crate) fn chart_image_name(&self) -> Option<&str> {
        self.is_chart_image()
            .then(|| self.attr("value").filter(|value| !value.is_empty()))
            .flatten()
    }

    pub(crate) fn set_chart_image(&mut self, asset: Arc<RasterAsset>) {
        self.attributes.retain(|(key, _)| *key != "value");
        self.extra = Some(Box::new(TagExtra::ChartImage(ChartImage(asset))));
    }

    /// Marks the name of this tag as the one of a picture its file lacks.
    pub(crate) fn set_missing_chart_image(&mut self) {
        self.extra = Some(Box::new(TagExtra::MissingChartImage));
    }

    /// The name of the picture the file of this tag lacks. It is text for
    /// `ChartStyle.barXML` to write back, and nothing to load.
    pub(crate) fn missing_chart_image(&self) -> Option<&str> {
        matches!(self.extra.as_deref(), Some(TagExtra::MissingChartImage))
            .then(|| self.chart_image_name())
            .flatten()
    }

    pub(crate) fn chart_image(&self) -> Option<&RasterAsset> {
        match self.extra.as_deref() {
            Some(TagExtra::ChartImage(image)) => Some(&image.0),
            _ => None,
        }
    }

    pub(crate) fn start_point_label(&self) -> Option<&str> {
        self.attr("exp").or_else(|| self.attr("label"))
    }

    fn missing_start_point(&self, c: &Construction) -> bool {
        if self.name != "startPoint" {
            return false;
        }
        if let Some(TagExtra::PointInputs(inputs)) = self.extra.as_deref() {
            return inputs
                .iter()
                .any(|(label, kind)| c.id(label).is_none_or(|input| c.kind(input) != *kind));
        }
        self.start_point_label()
            .is_some_and(|label| c.id(label).is_none_or(|id| c.kind(id) != Kind::Point))
    }

    pub(crate) fn can_write(
        &self,
        c: &Construction,
        id: Id,
        expressions: &mut StyleExpressions,
    ) -> bool {
        match self.name {
            "incrementY" => {
                let Some(val) = self.attr("val") else {
                    return false;
                };
                let Ok((_, lists)) = expressions.read_point_increment(c, val, false) else {
                    return false;
                };
                if let Some(TagExtra::IncrementLists(labels)) = self.extra.as_deref() {
                    // The saved list operands must still resolve as lists.
                    // Length can also parse as point magnitude.
                    lists
                        .into_iter()
                        .map(|id| c.label(id))
                        .eq(labels.iter().map(String::as_str))
                } else {
                    true
                }
            }
            "startPoint" => {
                if let Some(source) = self.start_point_label() {
                    // Dialog edits and restored snapshots do not have the
                    // input metadata recorded by validate_import.
                    if self.extra.is_none()
                        && matches!(c.kind(id), Kind::Vector | Kind::List)
                        && c.id(source).is_none()
                    {
                        return expressions.point(c, source).is_ok();
                    }
                    !self.missing_start_point(c)
                } else {
                    ["x", "y", "z"].into_iter().all(|key| {
                        self.attr(key)
                            .is_some_and(|value| value.parse::<f64>().is_ok())
                    })
                }
            }
            "spreadsheetTrace" => [
                ("traceColumn1", geo_kernel::spreadsheet::MAX_COLUMNS),
                ("traceColumn2", geo_kernel::spreadsheet::MAX_COLUMNS),
                ("traceRow1", geo_kernel::spreadsheet::MAX_ROWS),
                ("traceRow2", geo_kernel::spreadsheet::MAX_ROWS),
                ("tracingRow", geo_kernel::spreadsheet::MAX_ROWS),
                ("numRows", geo_kernel::spreadsheet::MAX_ROWS),
                ("headerOffset", geo_kernel::spreadsheet::MAX_ROWS),
            ]
            .into_iter()
            .all(|(key, limit)| {
                self.attr(key)
                    .and_then(xml::java_int)
                    .is_some_and(|n| (-1..=i32::from(limit)).contains(&n))
            }),
            "tags" => is_chart(c, id),
            "tag" => is_chart(c, id) && self.valid_chart_tag(),
            "angleStyle" => self.attr("val").and_then(xml::java_int).is_some(),
            _ => true,
        }
    }
    /// Whether `ConsElementXMLHandler.handleExtraTag` throws on this chart
    /// tag, which makes the reference reader give up the file: a known key
    /// whose numbers `Integer.parseInt` or `Float.parseFloat` cannot read, a
    /// fill type past `FillType.values()`, or no key at all.
    pub(crate) fn chart_tag_stops_reader(&self) -> bool {
        let empty = |key| self.attr(key) == Some("");
        if empty("key") || empty("value") || empty("barNumber") {
            return false;
        }
        let int = |text: Option<&str>| text.and_then(xml::java_int);
        let value = self.attr("value");
        let value_ok = match self.attr("key") {
            None => return true,
            Some("barAlpha") => {
                value.is_some_and(|v| xml::java_double(v).is_some() || xml::finite_java_float(v))
            }
            Some("barHatchDistance" | "barHatchAngle") => int(value).is_some(),
            Some("barFillType") => int(value).is_some_and(|n| (0..FILL_TYPES).contains(&n)),
            Some("barImage" | "barSymbol") => true,
            Some("barColor") => value.is_some_and(|v| {
                let fields: Vec<&str> = v.split(',').collect();
                fields.len() >= 3
                    && fields[0].get(5..).and_then(xml::java_int).is_some()
                    && int(Some(fields[1])).is_some()
                    && int(Some(fields[2])).is_some()
            }),
            Some(_) => return false,
        };
        !value_ok || int(self.attr("barNumber")).is_none()
    }

    fn valid_chart_tag(&self) -> bool {
        if self.chart_bar().is_none() {
            return false;
        }
        if self.is_chart_image() {
            return self.chart_image().is_some()
                || self.missing_chart_image().is_some_and(missing_image_name)
                || self.attr("value").is_some_and(|name| {
                    name.is_empty() || crate::widget_icons::find(name).is_some()
                });
        }
        let Some(value) = self.attr("value").filter(|value| !value.is_empty()) else {
            return false;
        };
        match self.attr("key") {
            Some("barAlpha") => xml::finite_java_float(value),
            Some("barHatchDistance" | "barHatchAngle") => xml::java_int(value).is_some(),
            Some("barFillType") => xml::java_int(value)
                .is_some_and(|n| (0..=i32::from(crate::export::Fill::IMAGE_PATTERN)).contains(&n)),
            Some("barSymbol") => true,
            Some("barColor") => value
                .strip_prefix("rgba(")
                .and_then(|rgba| rgba.strip_suffix(')'))
                .is_some_and(|rgba| {
                    let mut fields = rgba.split(',');
                    (0..3).all(|_| {
                        fields
                            .next()
                            .and_then(xml::java_int)
                            .is_some_and(|n| u8::try_from(n).is_ok())
                    }) && fields
                        .next()
                        .is_some_and(|n| xml::java_double(n).is_some_and(f64::is_finite))
                        && fields.next().is_none()
                }),
            _ => false,
        }
    }

    fn chart_bar(&self) -> Option<i32> {
        self.attr("barNumber").and_then(xml::java_int)
    }
}

fn is_chart(c: &Construction, id: Id) -> bool {
    matches!(c.def(id), Def::Chart(chart) if chart.has_bar_style())
}

/// The font size of the reference application, to which a legacy widget
/// font adds its size.
const APP_FONT_SIZE: f64 = 16.0;

/// The number of values of `FillType`.
const FILL_TYPES: i32 = 10;
/// `ConsElementXMLHandler.MIN_TEXT_SIZE`.
const MIN_TEXT_SIZE: f64 = 4.0;

/// The font of a widget: a multiple of the application's font size, the
/// serif flag and the style (1 bold, 2 italic, 3 both).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidgetFont {
    pub multiplier: f64,
    pub serif: bool,
    pub style: i32,
}

/// Attributes are decoded and escaped by the same code as modeled fields.
/// Do not pass unchecked XML fragments to the writer. In particular, some
/// element tags load external content or hand expressions to the reference
/// application and need their own import and export rules.
pub(crate) fn read(
    class: &str,
    name: &str,
    event: &BytesStart,
) -> Result<Option<Tag>, ImportError> {
    let Some((name, keys)) = known(class, name) else {
        return Ok(None);
    };
    let mut attributes = Vec::new();
    for attr in event.attributes().with_checks(false) {
        let attr = attr.map_err(xml::bad)?;
        if let Some(&key) = keys.iter().find(|key| **key == attr.key.as_ref()) {
            if !attributes.iter().any(|(seen, _)| *seen == key) {
                attributes.push((key, xml::value_of(&attr)?));
            }
        }
    }
    Ok(Some(Tag {
        name,
        attributes,
        children: Vec::new(),
        extra: None,
    }))
}

/// The element tags an object of the class `class` keeps without a live
/// field, with the attributes the reader takes.
fn known(class: &str, name: &str) -> Option<(&'static str, &'static [&'static str])> {
    let takes_angle_style = matches!(class, "angle" | "list");
    Some(match name {
        "angleStyle" if takes_angle_style => ("angleStyle", &["val"]),
        "allowReflexAngle" if takes_angle_style => ("allowReflexAngle", &["val"]),
        "forceReflexAngle" if takes_angle_style => ("forceReflexAngle", &["val"]),
        "coordStyle" => ("coordStyle", &["style"]),
        "eigenvectors" => (
            "eigenvectors",
            &["x0", "y0", "z0", "x1", "y1", "z1", "x2", "y2", "z2"],
        ),
        "startPoint" if matches!(class, "vector" | "button" | "list" | "textfield") => (
            "startPoint",
            &["x", "y", "z", "exp", "label", "number", "absolute"],
        ),
        "spreadsheetTrace" => (
            "spreadsheetTrace",
            &[
                "val",
                "traceColumn1",
                "traceColumn2",
                "traceRow1",
                "traceRow2",
                "tracingRow",
                "numRows",
                "headerOffset",
                "doColumnReset",
                "doRowLimit",
                "showLabel",
                "showTraceList",
                "doTraceGeoCopy",
                "pause",
            ],
        ),
        "font" if matches!(class, "button" | "textfield" | "list") => {
            ("font", &["serif", "sizeM", "size", "style"])
        }
        "textAlign" if class == "textfield" => ("textAlign", &["val"]),
        "tempUserInput" if class == "textfield" => ("tempUserInput", &["eval", "display"]),
        "contentSerif" if class == "textfield" => ("contentSerif", &["val"]),
        "fixedSize" if matches!(class, "button" | "textfield") => ("fixedSize", &["val"]),
        "dimensions" => ("dimensions", &["width", "height", "angle", "unscaled"]),
        "comboBox" => ("comboBox", &["val"]),
        "listType" => ("listType", &["val"]),
        "selectedIndex" => ("selectedIndex", &["val"]),
        "incrementY" => ("incrementY", &["val"]),
        "absoluteScreenLocation" if !matches!(class, "text" | "image") => {
            ("absoluteScreenLocation", &["x", "y"])
        }
        "isMask" => ("isMask", &["val"]),
        "fading" => ("fading", &["val"]),
        "parentLabel" => ("parentLabel", &["val"]),
        "tableview" => ("tableview", &["column", "points"]),
        "keepTypeOnTransform" => ("keepTypeOnTransform", &["val"]),
        "showOnAxis" => ("showOnAxis", &["val"]),
        "symbolic" => ("symbolic", &["val"]),
        "simplifyCoefficients" => ("simplifyCoefficients", &["val"]),
        "slopeTriangleSize" => ("slopeTriangleSize", &["val"]),
        "levelOfDetailQuality" => ("levelOfDetailQuality", &["val"]),
        "autocolor" => ("autocolor", &["val"]),
        "tags" if matches!(class, "piechart" | "numeric") => ("tags", &[]),
        "tag" if matches!(class, "piechart" | "numeric") => ("tag", &["key", "value", "barNumber"]),
        _ => return None,
    })
}
