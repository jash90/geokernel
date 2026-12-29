// The sections, tags and attributes follow GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/io/MyXMLHandler.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The options of a file outside its construction: the children of
//! `<euclidianView>`, `<kernel>`, `<gui>` and `<algebraView>`.
//!
//! Every tag the reference reader knows is kept with the attributes it
//! knows, also those the application does not act on, and is written back.

use crate::{xml, ImportError};
use quick_xml::events::BytesStart;

/// One option tag. The names come from the tables below, so a file cannot
/// add a tag or an attribute of its own to what is written back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub(crate) name: &'static str,
    pub(crate) attributes: Vec<(&'static str, String)>,
}

impl Tag {
    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn set(&mut self, key: &'static str, value: Option<String>) {
        let at = self.attributes.iter().position(|(name, _)| *name == key);
        match (at, value) {
            (Some(at), Some(value)) => self.attributes[at].1 = value,
            (Some(at), None) => {
                self.attributes.remove(at);
            }
            (None, Some(value)) => self.attributes.push((key, value)),
            (None, None) => {}
        }
    }

    pub(crate) fn read(
        name: &'static str,
        keys: &[&'static str],
        e: &BytesStart,
    ) -> Result<Self, ImportError> {
        let mut tag = Self {
            name,
            attributes: Vec::new(),
        };
        for a in e.attributes().with_checks(false) {
            let a = a.map_err(xml::bad)?;
            let Some(&key) = keys.iter().find(|key| a.key.as_ref() == **key) else {
                continue;
            };
            // The first of two equal attributes wins, as everywhere here.
            if tag.get(key).is_none() {
                tag.attributes.push((key, xml::value_of(&a)?));
            }
        }
        Ok(tag)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    /// `<euclidianView>` of the first graphics view.
    View,
    /// The block of the second graphics view, kept but not drawn.
    SecondView,
    Kernel,
    Gui,
    Algebra,
    Spreadsheet,
    /// `<keyboard>`, a section that is one tag.
    Keyboard,
    /// Old document-level layout tags.
    Legacy,
    /// The Suite spreadsheet layout wrapper.
    SuiteSpreadsheet,
}

impl Section {
    const COUNT: usize = 9;

    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "euclidianView" => Self::View,
            "kernel" => Self::Kernel,
            "gui" => Self::Gui,
            "algebraView" => Self::Algebra,
            "spreadsheetView" => Self::Spreadsheet,
            "spreadsheetLayoutSuite" => Self::SuiteSpreadsheet,
            _ => return None,
        })
    }

    fn tags(self) -> &'static [(&'static str, &'static [&'static str])] {
        match self {
            Self::View | Self::SecondView => VIEW,
            Self::Kernel => KERNEL,
            Self::Gui => GUI,
            Self::Algebra => ALGEBRA,
            Self::Spreadsheet => SPREADSHEET,
            Self::Keyboard => KEYBOARD,
            Self::Legacy => LEGACY,
            Self::SuiteSpreadsheet => SPREADSHEET,
        }
    }
}

const RGB: &[&str] = &["r", "g", "b", "alpha"];
const VAL: &[&str] = &["val"];

const VIEW: &[(&str, &[&str])] = &[
    ("size", &["width", "height"]),
    (
        "coordSystem",
        &[
            "xZero", "yZero", "scale", "yscale", "xMin", "xMax", "yMin", "yMax",
        ],
    ),
    (
        "evSettings",
        &[
            "axes",
            "grid",
            "gridIsBold",
            "pointCapturing",
            "rightAngleStyle",
            "allowShowMouseCoords",
            "allowToolTips",
            "deleteToolSize",
            "checkboxSize",
            "gridType",
            "lockedAxesRatio",
            "lineThicknessScaled",
            "pointStyle",
        ],
    ),
    ("eraserSize", VAL),
    ("penSize", VAL),
    ("penColor", RGB),
    ("highlighterSize", VAL),
    ("highlighterColor", RGB),
    ("rulerType", &["val", "bold"]),
    ("rulerColor", RGB),
    ("language", VAL),
    ("bgColor", RGB),
    ("axesColor", RGB),
    ("gridColor", RGB),
    ("lineStyle", &["axes", "grid", "ruler"]),
    ("labelStyle", &["axes", "serif"]),
    (
        "axis",
        &[
            "id",
            "show",
            "label",
            "unitLabel",
            "tickStyle",
            "showNumbers",
            "tickDistance",
            "tickExpression",
            "axisCross",
            "axisCrossEdge",
            "positiveAxis",
            "selectionAllowed",
        ],
    ),
    ("grid", &["distX", "distY", "distTheta"]),
];

const KERNEL: &[(&str, &[&str])] = &[
    ("continuous", VAL),
    ("usePathAndRegionParameters", VAL),
    ("decimals", VAL),
    ("significantfigures", VAL),
    ("angleUnit", VAL),
    ("algebraStyle", &["val", "spreadsheet"]),
    ("coordStyle", VAL),
    ("angleFromInvTrig", VAL),
    ("localization", &["digits", "labels"]),
    ("casSettings", &["timeout", "expRoots"]),
];

const GUI: &[(&str, &[&str])] = &[
    ("window", &["width", "height"]),
    (
        "show",
        &[
            "algebraView",
            "spreadsheetView",
            "auxiliaryObjects",
            "algebraInput",
            "cmdList",
        ],
    ),
    (
        "settings",
        &["ignoreDocument", "showTitleBar", "allowStyleBar"],
    ),
    ("labelingStyle", VAL),
    ("font", &["size"]),
    ("menuFont", &["size"]),
    ("tooltipSettings", &["language", "timeout"]),
    ("graphicsSettings", &["javaLatexFonts"]),
    (
        "splitDivider",
        &["horizontal", "loc", "loc2", "locVertical", "locVertical2"],
    ),
];

const ALGEBRA: &[(&str, &[&str])] = &[("mode", VAL), ("auxiliary", &["show"]), ("collapsed", VAL)];

const SPREADSHEET: &[(&str, &[&str])] = &[("layout", crate::spreadsheet::LAYOUT_ATTRIBUTES)];
const LEGACY: &[(&str, &[&str])] = &[
    ("tableview", &["min", "max", "step", "xValues", "xCaption"]),
    ("spreadsheetLayoutSuite", &[]),
];

const KEYBOARD: &[(&str, &[&str])] = &[(
    "keyboard",
    &["width", "height", "opacity", "language", "show"],
)];

/// The option tags of one section, in the order of the file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tags(Vec<Tag>);

impl Tags {
    pub fn iter(&self) -> impl Iterator<Item = &Tag> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The tag `name`; of the axes, the one with the number `id`.
    pub fn tag(&self, name: &str, id: Option<usize>) -> Option<&Tag> {
        self.0
            .iter()
            .find(|tag| tag.name == name && id.is_none_or(|id| tag.axis() == Some(id)))
    }
}

impl Tag {
    fn axis(&self) -> Option<usize> {
        self.get("id")?.trim().parse().ok().filter(|&id| id < 3)
    }
}

/// The options of a document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    sections: [Tags; Section::COUNT],
}

impl Options {
    /// `PathRegionHandling.parse` treats every value other than "false" as on.
    pub fn apply_path_parameters(&self, c: &mut geo_kernel::Construction) {
        let value = self.get(Section::Kernel, "usePathAndRegionParameters", None, "val");
        c.set_use_path_and_region_parameters(value != Some("false"));
    }

    pub fn section(&self, section: Section) -> &Tags {
        &self.sections[section as usize]
    }

    pub fn is_empty(&self) -> bool {
        self.sections.iter().all(Tags::is_empty)
    }

    /// The text of an attribute. `id` selects an axis.
    pub fn get(&self, section: Section, tag: &str, id: Option<usize>, key: &str) -> Option<&str> {
        self.section(section).tag(tag, id)?.get(key)
    }

    /// Bounds of a view given by numeric objects or expressions, in command order.
    pub fn view_bounds(&self, section: Section) -> Option<[&str; 4]> {
        let tag = self.section(section).tag("coordSystem", None)?;
        Some([
            tag.get("xMin")?,
            tag.get("yMin")?,
            tag.get("xMax")?,
            tag.get("yMax")?,
        ])
    }

    /// Supplies view settings to `AxisStepX` and `AxisStepY`.
    pub fn apply_grid_spacing(&self, c: &mut geo_kernel::Construction) {
        let grid = ["distX", "distY"].map(|key| {
            self.get(Section::View, "grid", None, key)
                .and_then(|value| value.parse().ok())
        });
        let ticks = [0, 1].map(|axis| {
            self.get(Section::View, "axis", Some(axis), "tickDistance")
                .and_then(|value| value.parse().ok())
        });
        let pi = [0, 1]
            .map(|axis| self.get(Section::View, "axis", Some(axis), "unitLabel") == Some("π"));
        c.set_grid_spacing(grid, ticks, pi);
    }

    /// Sets or removes an attribute the format has. Anything else is left
    /// alone and answers `false`.
    pub fn set(
        &mut self,
        section: Section,
        tag: &str,
        id: Option<usize>,
        key: &str,
        value: Option<String>,
    ) -> bool {
        let Some((name, key)) = section
            .tags()
            .iter()
            .find(|(name, _)| *name == tag)
            .and_then(|(name, keys)| Some((*name, *keys.iter().find(|k| **k == key)?)))
        else {
            return false;
        };
        let tags = &mut self.sections[section as usize].0;
        let at = tags
            .iter()
            .position(|t| t.name == name && id.is_none_or(|id| t.axis() == Some(id)));
        let at = match at {
            Some(at) => at,
            None if value.is_none() => return true,
            None => {
                let mut tag = Tag {
                    name,
                    attributes: Vec::new(),
                };
                if let Some(id) = id {
                    tag.set("id", Some(id.to_string()));
                }
                tags.push(tag);
                tags.len() - 1
            }
        };
        tags[at].set(key, value);
        if tags[at].attributes.is_empty() {
            tags.remove(at);
        }
        true
    }

    /// Replaces the section `to` by the section `from` of `other`.
    pub fn copy_section(&mut self, other: &Options, from: Section, to: Section) {
        self.sections[to as usize] = other.sections[from as usize].clone();
    }

    /// Takes every option back to what a document without options has.
    pub fn clear(&mut self, section: Section) {
        self.sections[section as usize].0.clear();
    }

    /// Keeps `tag`; a later tag of the same name replaces an earlier one,
    /// so the number of tags is bounded by the tables.
    fn keep(&mut self, section: Section, tag: Tag) {
        // The reader ignores an axis it does not have.
        if tag.name == "axis" && tag.axis().is_none() {
            return;
        }
        let tags = &mut self.sections[section as usize].0;
        match tags
            .iter_mut()
            .find(|t| t.name == tag.name && t.axis() == tag.axis())
        {
            Some(kept) => *kept = tag,
            None => tags.push(tag),
        }
    }
}

/// The attributes the reference keeps in its preferences and writes to no
/// document, although its reader takes them from one.
const PROGRAM: &[(Section, &str, &[&str])] = &[
    (
        Section::View,
        "evSettings",
        &["allowShowMouseCoords", "allowToolTips", "deleteToolSize"],
    ),
    (Section::Kernel, "localization", &["digits", "labels"]),
    (Section::Gui, "menuFont", &["size"]),
    (Section::Gui, "tooltipSettings", &["language", "timeout"]),
    (
        Section::Gui,
        "settings",
        &["ignoreDocument", "showTitleBar", "allowStyleBar"],
    ),
    (
        Section::Keyboard,
        "keyboard",
        &["width", "height", "opacity", "language", "show"],
    ),
];

/// What belongs to one document and not to a new one.
const PLACE: &[(Section, &str, &[&str])] = &[
    (Section::View, "size", &["width", "height"]),
    (
        Section::View,
        "coordSystem",
        &[
            "xZero", "yZero", "scale", "yscale", "xMin", "xMax", "yMin", "yMax",
        ],
    ),
    (Section::Gui, "window", &["width", "height"]),
];

fn is_in(table: &[(Section, &str, &[&str])], section: Section, tag: &str, key: &str) -> bool {
    table
        .iter()
        .any(|(s, name, keys)| *s == section && *name == tag && keys.contains(&key))
}

/// Whether an attribute belongs to the program and to no document.
pub(crate) fn is_of_program(section: Section, tag: &str, key: &str) -> bool {
    let section = match section {
        Section::SecondView => Section::View,
        section => section,
    };
    is_in(PROGRAM, section, tag, key)
}

impl Options {
    /// Moves the options of the program out, and forgets what has its place
    /// in one document only.
    fn split(mut self) -> (Self, Self) {
        let mut program = Self::default();
        for &(section, tag, keys) in PROGRAM {
            for key in keys {
                let value = self.get(section, tag, None, key).map(str::to_owned);
                program.set(section, tag, None, key, value);
                self.set(section, tag, None, key, None);
            }
        }
        // The cameras live in Window::graphics. Bounds can refer to objects
        // in the construction and are only written to document files.
        for &(section, tag, keys) in PLACE {
            for key in keys {
                self.set(section, tag, None, key, None);
                if section == Section::View {
                    self.set(Section::SecondView, tag, None, key, None);
                }
            }
        }
        (program, self)
    }
}

impl Options {
    /// Gives a document what the reader takes for an attribute that is not
    /// there. It differs from what a new document has.
    pub(crate) fn complete(&mut self) {
        for id in 0..3 {
            if self.section(Section::View).tag("axis", Some(id)).is_none() {
                continue;
            }
            for (key, value) in [("tickStyle", "0"), ("showNumbers", "false")] {
                if self.get(Section::View, "axis", Some(id), key).is_none() {
                    self.set(Section::View, "axis", Some(id), key, Some(value.into()));
                }
            }
        }
        if self
            .get(Section::Kernel, "algebraStyle", None, "spreadsheet")
            .is_none()
        {
            let style = self.get(Section::Kernel, "algebraStyle", None, "val");
            let style = style.map(str::to_owned);
            self.set(Section::Kernel, "algebraStyle", None, "spreadsheet", style);
        }
        // a cell has no definition and value (`setAlgebraStyleSpreadsheet`)
        let style = self.get(Section::Kernel, "algebraStyle", None, "spreadsheet");
        if style.is_some_and(|style| !matches!(style, "0" | "1" | "2")) {
            let value = Some("0".to_owned());
            self.set(Section::Kernel, "algebraStyle", None, "spreadsheet", value);
        }
        // the reader takes both distances or none
        if ["distX", "distY"]
            .iter()
            .any(|key| self.get(Section::View, "grid", None, key).is_none())
        {
            for key in ["distX", "distY", "distTheta"] {
                self.set(Section::View, "grid", None, key, None);
            }
        }
        // one style for all views: that of the last one read
        let mut style = None;
        for section in [Section::View, Section::SecondView] {
            if let Some(tag) = self.section(section).tag("evSettings", None) {
                style = Some(tag.get("rightAngleStyle").unwrap_or("2").to_owned());
            }
        }
        if style.is_some() {
            self.set(Section::View, "evSettings", None, "rightAngleStyle", style);
        }
    }
}

/// The window in the preferences: the perspective, of which a new document
/// takes the bars, and how the construction protocol is shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub layout: Option<crate::layout::Layout>,
    pub protocol: crate::protocol::ProtocolSettings,
    /// The toolbar definitions of a new document.
    pub toolbars: crate::toolbar::Toolbars,
    /// Camera and decoration of each saved graphics view.
    pub graphics: [Option<crate::export::View>; 2],
}

const WINDOW_SIZE: [&str; 2] = ["width", "height"];

/// Reads the options of the program, those of a new document and its window
/// from the preferences file (`XML_USER_PREFERENCES`).
pub fn read_preferences(text: &str) -> Result<(Options, Options, Window), ImportError> {
    let document = xml::parse(text)?;
    let size = WINDOW_SIZE.map(|key| {
        document
            .options
            .get(Section::Gui, "window", None, key)
            .map(str::to_owned)
    });
    let (mut program, options) = document.options.split();
    // the size of the window belongs to the program (`handleWindowSize`)
    for (key, value) in WINDOW_SIZE.into_iter().zip(size) {
        program.set(Section::Gui, "window", None, key, value);
    }
    let mut protocol = document.protocol;
    // of the bar a new document takes no step
    if let Some(bar) = &mut protocol.navigation {
        (bar.step, bar.through_step) = (None, Vec::new());
    }
    protocol.visible = None;
    let layout = document
        .layout
        .filter(|layout| !layout.panels.is_empty() || !layout.bars.is_empty());
    Ok((
        program,
        options,
        Window {
            layout,
            protocol,
            toolbars: document.toolbars,
            graphics: [document.view, document.second_view],
        },
    ))
}

/// The preferences file.
pub fn preferences_xml(
    program: &Options,
    document: &Options,
    window: &Window,
) -> Result<String, crate::export::ExportError> {
    let mut all = document.clone().split().1;
    for &(section, tag, keys) in PROGRAM {
        for key in keys {
            let value = program.get(section, tag, None, key).map(str::to_owned);
            all.set(section, tag, None, key, value);
        }
    }
    for key in WINDOW_SIZE {
        let value = program
            .get(Section::Gui, "window", None, key)
            .map(str::to_owned);
        all.set(Section::Gui, "window", None, key, value);
    }
    let right_angle = all
        .get(Section::View, "evSettings", None, "rightAngleStyle")
        .unwrap_or("1")
        .to_owned();
    for (section, view) in [Section::View, Section::SecondView]
        .into_iter()
        .zip(window.graphics)
    {
        let Some(view) = view else { continue };
        let [width, height] = view.size;
        let [x, y] = view.origin;
        let [sx, sy] = view.scale;
        for (tag, id, key, value) in [
            ("size", None, "width", width.to_string()),
            ("size", None, "height", height.to_string()),
            ("coordSystem", None, "xZero", x.to_string()),
            ("coordSystem", None, "yZero", y.to_string()),
            ("coordSystem", None, "scale", sx.to_string()),
            ("coordSystem", None, "yscale", sy.to_string()),
            (
                "evSettings",
                None,
                "axes",
                view.axes.into_iter().any(|on| on).to_string(),
            ),
            ("evSettings", None, "grid", view.grid.to_string()),
            ("evSettings", None, "rightAngleStyle", right_angle.clone()),
            ("axis", Some(0), "show", view.axes[0].to_string()),
            ("axis", Some(1), "show", view.axes[1].to_string()),
        ] {
            all.set(section, tag, id, key, Some(value));
        }
        for id in [Some(0), Some(1)] {
            for (key, default) in [("showNumbers", "true"), ("tickStyle", "1")] {
                if all.get(section, "axis", id, key).is_none() {
                    all.set(section, "axis", id, key, Some(default.into()));
                }
            }
        }
    }
    crate::export::options::options_xml(&all, window)
}

/// Collects the options while the document is read.
#[derive(Default)]
pub(crate) struct Collector {
    section: Option<Section>,
}

impl Collector {
    /// A tag outside the construction with `ancestors` open tags around it.
    pub(crate) fn visit(
        &mut self,
        options: &mut Options,
        ancestors: usize,
        e: &BytesStart,
    ) -> Result<(), ImportError> {
        let name = e.name();
        let name: &str = name.as_ref();
        if ancestors == 1 {
            self.section = Section::of(name);
            if let Some((tag, keys)) = LEGACY.iter().find(|(tag, _)| *tag == name) {
                options.keep(Section::Legacy, Tag::read(tag, keys, e)?);
            }
            if let [(tag, keys)] = KEYBOARD {
                if name == *tag {
                    options.keep(Section::Keyboard, Tag::read(tag, keys, e)?);
                }
            }
            return Ok(());
        }
        let Some(section) = self.section.filter(|_| ancestors == 2) else {
            return Ok(());
        };
        if matches!(section, Section::View | Section::SecondView) {
            match name {
                "viewNumber" => {
                    let number = Tag::read("viewNumber", &["viewNo"], e)?;
                    self.section = Some(match number.get("viewNo") {
                        Some("2") => Section::SecondView,
                        _ => Section::View,
                    });
                    return Ok(());
                }
                // the view of a plane of the 3D view
                "viewId" => {
                    self.section = None;
                    return Ok(());
                }
                _ => {}
            }
        }
        if let Some((name, keys)) = section.tags().iter().find(|(tag, _)| *tag == name) {
            options.keep(section, Tag::read(name, keys, e)?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Options {
        xml::parse(text).unwrap().options
    }

    #[test]
    fn the_tags_of_every_section_are_kept() {
        let options = read(
            r#"<geogebra><gui><font size="18"/><labelingStyle val="2"/>
            <perspectives><perspective id="tmp"><toolbar show="true"/></perspective></perspectives></gui>
            <euclidianView><viewNumber viewNo="1"/><evSettings axes="true" gridType="2" made="up"/>
            <axis id="0" label="x" axisCross="1.5"/><axis id="1" tickDistance="2"/></euclidianView>
            <euclidianView><viewNumber viewNo="2"/><evSettings gridType="1"/></euclidianView>
            <algebraView><mode val="0"/></algebraView>
            <kernel><coordStyle val="1"/><unknown val="1"/></kernel>
            <construction><element type="point" label="A"><show object="true" label="true"/></element>
            </construction></geogebra>"#,
        );
        let get = |section, tag, id, key| options.get(section, tag, id, key);
        assert_eq!(get(Section::Gui, "labelingStyle", None, "val"), Some("2"));
        assert_eq!(get(Section::Gui, "show", None, "algebraView"), None);
        assert_eq!(
            get(Section::View, "evSettings", None, "gridType"),
            Some("2")
        );
        assert_eq!(get(Section::View, "evSettings", None, "made"), None);
        assert_eq!(get(Section::View, "axis", Some(0), "label"), Some("x"));
        assert_eq!(
            get(Section::View, "axis", Some(1), "tickDistance"),
            Some("2")
        );
        assert_eq!(
            get(Section::SecondView, "evSettings", None, "gridType"),
            Some("1")
        );
        assert_eq!(get(Section::Algebra, "mode", None, "val"), Some("0"));
        assert_eq!(options.section(Section::Kernel).iter().count(), 1);
    }

    #[test]
    fn repeated_tags_take_one_place() {
        let mut text = String::from("<geogebra><euclidianView>");
        for i in 0..5000 {
            text.push_str(&format!(
                "<axis id=\"{i}\" label=\"{i}\"/><evSettings grid=\"{i}\"/>"
            ));
        }
        text.push_str("</euclidianView><construction/></geogebra>");
        let options = read(&text);
        assert_eq!(options.section(Section::View).iter().count(), 4);
        assert_eq!(
            options.get(Section::View, "evSettings", None, "grid"),
            Some("4999")
        );
    }

    #[test]
    fn only_attributes_of_the_format_can_be_set() {
        let mut options = Options::default();
        assert!(options.set(
            Section::View,
            "axis",
            Some(1),
            "unitLabel",
            Some("cm".into())
        ));
        assert!(!options.set(Section::View, "axis", Some(1), "onclick", Some("cm".into())));
        assert!(!options.set(Section::Kernel, "script", None, "val", Some("1".into())));
        assert_eq!(
            options.get(Section::View, "axis", Some(1), "unitLabel"),
            Some("cm")
        );
        assert!(options.set(Section::Kernel, "coordStyle", None, "val", Some("1".into())));
        assert!(options.set(Section::Kernel, "coordStyle", None, "val", None));
        assert!(options.section(Section::Kernel).is_empty());
    }
}
