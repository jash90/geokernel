//! Writes the options outside the construction and the default styles.

use super::{failure, ExportError, Writer, Xml};
use crate::defaults::Defaults;
use crate::options::{is_of_program, Options, Section, Tag, Window};

/// The text of `geogebra_defaults2d.xml`.
pub(crate) fn defaults_xml(defaults: &Defaults) -> Result<String, ExportError> {
    let mut xml = Xml::default();
    xml.buffer.push_str(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<geogebra format=\"5.0\" app=\"classic\">\n",
    );
    xml.open("defaults", &[])?;
    for (style, tags) in defaults.elements() {
        xml.open(
            "element",
            &[
                ("type", style.class()),
                ("label", style.label()),
                ("default", &style.kind.to_string()),
            ],
        )?;
        for tag in tags {
            // ConstructionDefaults asks GeoBoolean for its ordinary style
            // XML. An unlocked default is live until the file is opened
            // over the factory styles, which lock a checkbox by default.
            if style.class() == "boolean"
                && tag.name() == "checkbox"
                && tag.get("fixed") != Some("true")
            {
                continue;
            }
            write(&mut xml, tag)?;
        }
        xml.close("element");
    }
    xml.close("defaults");
    xml.close("geogebra");
    if xml.buffer.len() as u64 > crate::defaults::MAX_BYTES {
        return Err(failure("default styles exceed the import size limit"));
    }
    Ok(xml.buffer)
}

pub(super) fn write(xml: &mut Xml, tag: &Tag) -> Result<(), ExportError> {
    let attributes: Vec<_> = tag
        .attributes
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    xml.tag(tag.name, &attributes)
}

/// The sections of the preferences file.
pub(crate) fn options_xml(options: &Options, window: &Window) -> Result<String, ExportError> {
    let mut xml = Xml::default();
    xml.buffer.push_str(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<geogebra format=\"5.0\" app=\"classic\">\n",
    );
    for (section, name) in [
        (Section::Gui, "gui"),
        (Section::View, "euclidianView"),
        (Section::Algebra, "algebraView"),
        (Section::Kernel, "kernel"),
    ] {
        xml.open(name, &[])?;
        if section == Section::Gui && window.layout.is_none() && !window.toolbars.is_empty() {
            super::layout::toolbars(&mut xml, &window.toolbars)?;
        }
        for tag in options.section(section).iter() {
            write(&mut xml, tag)?;
        }
        if section == Section::Gui {
            if let Some(layout) = &window.layout {
                let mut layout = layout.clone();
                window.toolbars.stamp(&mut layout);
                super::layout::write(&mut xml, &layout)?;
            }
            window.protocol.write(&mut xml)?;
        }
        xml.close(name);
        // the second view after the first (`App.getXML`)
        if section == Section::View && !options.section(Section::SecondView).is_empty() {
            xml.open("euclidianView", &[])?;
            xml.tag("viewNumber", &[("viewNo", "2")])?;
            for tag in options.section(Section::SecondView).iter() {
                write(&mut xml, tag)?;
            }
            xml.close("euclidianView");
        }
    }
    if !options.section(Section::Spreadsheet).is_empty() {
        xml.open("spreadsheetView", &[])?;
        for tag in options.section(Section::Spreadsheet).iter() {
            write(&mut xml, tag)?;
        }
        xml.close("spreadsheetView");
    }
    for tag in options.section(Section::Keyboard).iter() {
        write(&mut xml, tag)?;
    }
    xml.buffer.push_str("<construction/>\n");
    xml.close("geogebra");
    Ok(xml.buffer)
}

/// The attributes the reader needs to take the others of their tag.
const NEEDED: &[(&str, &[(&str, &str)])] = &[
    ("lineStyle", &[("axes", "1"), ("grid", "0")]),
    ("labelStyle", &[("axes", "0")]),
    ("algebraStyle", &[("val", "3"), ("spreadsheet", "0")]),
];

/// The attributes of an option that a document may have.
fn document_attributes(section: Section, tag: &Tag) -> Vec<(&str, &str)> {
    let mut attributes: Vec<_> = tag
        .attributes
        .iter()
        .filter(|(key, _)| !is_of_program(section, tag.name, key))
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    if let Some((_, needed)) = NEEDED.iter().find(|(name, _)| *name == tag.name) {
        let missing = needed.iter().filter(|(key, _)| tag.get(key).is_none());
        attributes.extend(missing);
    }
    attributes
}

impl Writer<'_> {
    pub(super) fn has_options(&self, section: Section) -> bool {
        !self.presentation.options.section(section).is_empty()
    }

    /// Writes the options of `section` as they are, but for the tags the
    /// caller writes from the live document.
    pub(super) fn kept_options(
        &mut self,
        section: Section,
        live: &[&str],
    ) -> Result<(), ExportError> {
        for tag in self.presentation.options.section(section).iter() {
            let attributes = document_attributes(section, tag);
            if !live.contains(&tag.name) && !attributes.is_empty() {
                self.xml.tag(tag.name, &attributes)?;
            }
        }
        // the third axis of a block that has one
        if live.contains(&"axis") {
            if let Some(tag) = self
                .presentation
                .options
                .section(section)
                .tag("axis", Some(2))
            {
                write(&mut self.xml, tag)?;
            }
        }
        Ok(())
    }

    /// Writes one tag: the attributes `base`, changed by the options but
    /// for those named in `live`, then the other options of the tag.
    pub(super) fn option(
        &mut self,
        section: Section,
        name: &str,
        id: Option<usize>,
        base: &[(&str, &str)],
        live: &[&str],
    ) -> Result<(), ExportError> {
        let kept = self.presentation.options.section(section).tag(name, id);
        let mut attributes: Vec<(&str, &str)> = base
            .iter()
            .map(|&(key, value)| {
                let kept = kept.filter(|_| !live.contains(&key));
                (key, kept.and_then(|tag| tag.get(key)).unwrap_or(value))
            })
            .collect();
        for (key, value) in kept.into_iter().flat_map(|tag| &tag.attributes) {
            if base.iter().all(|(name, _)| name != key)
                && !live.contains(key)
                && !is_of_program(section, name, key)
            {
                attributes.push((key, value));
            }
        }
        self.xml.tag(name, &attributes)
    }

    pub(super) fn view_coord_system(
        &mut self,
        section: Section,
        coordinates: [f64; 4],
    ) -> Result<(), ExportError> {
        let keys = ["xZero", "yZero", "scale", "yscale"];
        if self.presentation.options.view_bounds(section).is_some() {
            return self.option(section, "coordSystem", None, &[], &keys);
        }
        let values = coordinates.map(|number| number.to_string());
        let attrs = std::array::from_fn::<_, 4, _>(|i| (keys[i], values[i].as_str()));
        self.xml.tag("coordSystem", &attrs)
    }

    pub(super) fn second_view(&mut self) -> Result<(), ExportError> {
        let view = self.presentation.second_view;
        if !self.has_options(Section::SecondView) && view.is_none() {
            return Ok(());
        }
        self.xml.open("euclidianView", &[])?;
        self.xml.tag("viewNumber", &[("viewNo", "2")])?;
        let options = &self.presentation.options;
        let style = options.get(Section::View, "evSettings", None, "rightAngleStyle");
        let kept = options.section(Section::SecondView);
        if let Some(view) = view {
            let style = style.unwrap_or("1").to_owned();
            self.live_second_view(view, &style)?;
        } else if let Some(tag) = kept.tag("evSettings", None) {
            // the reader takes the style of the last view for all
            let mut tag = tag.clone();
            tag.set("rightAngleStyle", Some(style.unwrap_or("1").into()));
            let attributes = document_attributes(Section::SecondView, &tag);
            self.xml.tag(tag.name, &attributes)?;
        }
        let live: &[&str] = match view {
            Some(_) => &["size", "coordSystem", "evSettings", "axis"],
            None => &["evSettings"],
        };
        self.kept_options(Section::SecondView, live)?;
        self.xml.close("euclidianView");
        Ok(())
    }

    /// The tags of the second view that the live document decides.
    fn live_second_view(
        &mut self,
        view: crate::export::View,
        right_angle: &str,
    ) -> Result<(), ExportError> {
        let [width, height] = view.size;
        let [x, y] = view.origin;
        let [sx, sy] = view.scale;
        let numbers = [x, y, sx, sy];
        if width == 0
            || height == 0
            || !numbers.iter().all(|n| n.is_finite())
            || sx <= 0.0
            || sy <= 0.0
        {
            return Err(failure("invalid graphics view"));
        }
        let flag = |on| if on { "true" } else { "false" };
        let (width, height) = (width.to_string(), height.to_string());
        self.xml
            .tag("size", &[("width", &width), ("height", &height)])?;
        self.view_coord_system(Section::SecondView, numbers)?;
        self.option(
            Section::SecondView,
            "evSettings",
            None,
            &[
                ("axes", flag(view.axes[0] && view.axes[1])),
                ("grid", flag(view.grid)),
                ("gridIsBold", "false"),
                ("gridType", "3"),
                ("pointCapturing", "3"),
                // the reader takes the style of the last view for all
                ("rightAngleStyle", right_angle),
            ],
            &["axes", "grid", "rightAngleStyle"],
        )?;
        for (i, show) in view.axes.into_iter().enumerate() {
            self.option(
                Section::SecondView,
                "axis",
                Some(i),
                &[
                    ("id", &i.to_string()),
                    ("show", flag(show)),
                    ("label", ""),
                    ("unitLabel", ""),
                    ("tickStyle", "1"),
                    ("showNumbers", "true"),
                ],
                &["id", "show"],
            )?;
        }
        Ok(())
    }
}
