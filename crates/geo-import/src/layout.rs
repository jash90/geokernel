// The tags and attributes follow GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/io/MyXMLHandler.java
//   source/shared/common/src/main/java/org/geogebra/common/io/layout/DockPanelData.java
//   source/shared/common/src/main/java/org/geogebra/common/io/layout/DockSplitPaneData.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The perspective of a file: which panels it shows and how they share the
//! window. Panels that the application does not have are kept.

use crate::options::Tag;
use crate::xml::{self, java_int};
use crate::ImportError;
use quick_xml::events::BytesStart;

/// The most panes or panels that are read.
const MAX: usize = 32;
/// The deepest place of a panel that is read.
const MAX_DEPTH: usize = 16;

/// A split: where it is in the tree of splits, the place of its divider as a
/// part of the window, and whether it divides the height.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    /// The way from the root: `false` is the left or upper half.
    pub location: Vec<bool>,
    pub divider: f64,
    pub vertical: bool,
}

/// A panel (`DockPanelData`).
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub id: i32,
    pub visible: bool,
    pub in_frame: bool,
    pub style_bar: bool,
    /// The way from the root: 0 top, 1 right, 2 bottom, 3 left.
    pub location: Vec<u8>,
    /// The width or height in pixels.
    pub size: i32,
    pub window: [i32; 4],
    pub toolbar: Option<String>,
    pub tab: Option<String>,
    pub plane: Option<String>,
}

impl Panel {
    pub fn new(id: i32, visible: bool, location: &[u8], size: i32) -> Self {
        Self {
            id,
            visible,
            in_frame: false,
            style_bar: false,
            location: location.to_vec(),
            size,
            window: [100, 100, 600, 400],
            toolbar: None,
            tab: None,
            plane: None,
        }
    }
}

/// The perspective of a text (`parsePerspectiveXML`).
pub fn read_perspective(text: &str) -> Result<Option<Layout>, ImportError> {
    let xml = format!(
        "<geogebra format=\"5.0\"><gui><perspectives>{text}</perspectives></gui>\
         <construction/></geogebra>"
    );
    let layout = xml::parse(&xml)?.layout;
    Ok(layout.filter(|layout| !layout.panels.is_empty()))
}

/// A perspective.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub panes: Vec<Pane>,
    pub panels: Vec<Panel>,
    /// `<toolbar>`, `<input>` and `<dockBar>`, as they are.
    pub bars: Vec<Tag>,
}

const BARS: &[(&str, &[&str])] = &[
    ("toolbar", &["show", "items", "position", "help"]),
    ("input", &["show", "cmd", "top"]),
    ("dockBar", &["show", "east"]),
];

impl Layout {
    pub fn panel(&self, id: i32) -> Option<&Panel> {
        self.panels.iter().find(|panel| panel.id == id)
    }

    pub fn is_visible(&self, id: i32) -> bool {
        self.panel(id).is_some_and(|panel| panel.visible)
    }

    pub fn bar(&self, name: &str, key: &str) -> Option<&str> {
        self.bars.iter().find(|bar| bar.name() == name)?.get(key)
    }

    /// Sets an attribute of a bar; a bar that is not there begins with
    /// what its reader needs.
    pub fn set_bar(&mut self, name: &str, key: &str, value: &str) {
        let Some((name, keys)) = BARS.iter().find(|(known, _)| *known == name) else {
            return;
        };
        let Some(key) = keys.iter().find(|known| **known == key) else {
            return;
        };
        if !self.bars.iter().any(|bar| bar.name == *name) {
            let mut bar = Tag {
                name,
                attributes: Vec::new(),
            };
            let needed = crate::bars::PROGRAM.iter().find(|(known, _)| known == name);
            for (key, value) in needed.map_or(&[][..], |(_, needed)| *needed) {
                bar.set(key, Some((*value).into()));
            }
            self.bars.push(bar);
        }
        if let Some(bar) = self.bars.iter_mut().find(|bar| bar.name == *name) {
            bar.set(key, Some(value.into()));
        }
    }

    /// Removes an attribute of a bar.
    pub fn unset_bar(&mut self, name: &str, key: &'static str) {
        if let Some(bar) = self.bars.iter_mut().find(|bar| bar.name == name) {
            bar.set(key, None);
        }
    }

    pub(crate) fn read_bar(&mut self, name: &str, e: &BytesStart) -> Result<(), ImportError> {
        if let Some((name, keys)) = BARS.iter().find(|(known, _)| *known == name) {
            let mut bar = Tag::read(name, keys, e)?;
            if *name == "toolbar" {
                if let Some(text) = xml::attr(e, "str")? {
                    let Some(items) = crate::toolbar::from_version_3(&text) else {
                        return Ok(());
                    };
                    bar.attributes = vec![("show", "true".into()), ("items", items)];
                }
            }
            self.bars.retain(|old| old.name != *name);
            self.bars.push(bar);
        }
        Ok(())
    }

    /// `handlePane`; a pane that the reference cannot read is left out.
    pub(crate) fn read_pane(&mut self, e: &BytesStart) -> Result<(), ImportError> {
        let location = xml::attr(e, "location")?.and_then(|text| {
            let way: Vec<_> = match text.as_str() {
                "" => Vec::new(),
                way => way.split(',').map(|step| step != "0").collect(),
            };
            (way.len() <= MAX_DEPTH).then_some(way)
        });
        let divider = xml::attr(e, "divider")?.and_then(|n| n.parse::<f64>().ok());
        let orientation = xml::attr(e, "orientation")?.and_then(|n| java_int(&n));
        if let (Some(location), Some(divider), Some(orientation)) = (location, divider, orientation)
        {
            if self.panes.len() < MAX && divider.is_finite() {
                self.panes.push(Pane {
                    location,
                    divider,
                    vertical: orientation == 0,
                });
            }
        }
        Ok(())
    }

    /// `handleView`; a view that the reference cannot read is left out.
    pub(crate) fn read_panel(&mut self, e: &BytesStart) -> Result<(), ImportError> {
        let value = |key| xml::attr(e, key);
        let flag = |key, default: bool| -> Result<bool, ImportError> {
            Ok(match value(key)?.as_deref() {
                Some("true") => true,
                Some("false") => false,
                _ => default,
            })
        };
        let number = |key| -> Result<Option<i32>, ImportError> {
            Ok(value(key)?.and_then(|n| java_int(&n)))
        };
        let window = value("window")?.and_then(|text| {
            let parts: Vec<_> = text.split(',').map(java_int).collect();
            match parts[..] {
                [Some(x), Some(y), Some(w), Some(h), ..] => Some([x, y, w, h]),
                _ => None,
            }
        });
        let location = value("location")?.and_then(|text| {
            let way: Vec<u8> = text
                .split(',')
                .map(|step| match step {
                    "0" => 0,
                    "1" | "" => 1,
                    "2" => 2,
                    _ => 3,
                })
                .collect();
            (way.len() <= MAX_DEPTH).then_some(way)
        });
        let (Some(id), Some(size), Some(window), Some(location)) =
            (number("id")?, number("size")?, window, location)
        else {
            return Ok(());
        };
        if self.panels.len() < MAX {
            self.panels.push(Panel {
                id,
                visible: flag("visible", true)?,
                in_frame: flag("inframe", false)?,
                style_bar: flag("stylebar", true)?,
                location,
                size,
                window,
                toolbar: value("toolbar")?,
                tab: value("tab")?,
                plane: value("plane")?,
            });
        }
        Ok(())
    }
}

/// Backward compatibility for files before split panes were saved as a
/// perspective (CompatibilityLayout.update).
pub(crate) fn legacy(
    options: &crate::options::Options,
    bars: &Layout,
    spreadsheet: Option<&crate::SpreadsheetView>,
) -> Option<Layout> {
    use crate::options::Section;
    let divider = options.section(Section::Gui).tag("splitDivider", None)?;
    let vertical = divider.get("horizontal") == Some("false");
    let (primary, secondary) = match divider.get("loc2") {
        Some(second) => (divider.get("loc"), Some(second)),
        None => (Some("0"), divider.get("loc")),
    };
    let (first, second) = if vertical {
        (
            divider.get("locVertical").or(primary),
            divider.get("locVertical2").or(secondary),
        )
    } else {
        (primary, secondary)
    };
    let first = first.and_then(java_int)?;
    let second = second.and_then(java_int)?;
    let shown = |view| options.get(Section::Gui, "show", None, view) == Some("true");
    let algebra = shown("algebraView");
    let sheet = shown("spreadsheetView");
    let (graphics, algebra_at, sheet_at): (&[u8], &[u8], &[u8]) = match (vertical, algebra, sheet) {
        (false, true, true) => (&[1, 3], &[3], &[1, 1]),
        (false, _, true) => (&[3], &[3, 3], &[1]),
        (false, _, false) => (&[1], &[3], &[1, 1]),
        (true, true, true) => (&[0], &[2, 0], &[2, 2]),
        (true, _, true) => (&[0], &[0, 0], &[2]),
        (true, _, false) => (&[2], &[0], &[2, 2]),
    };
    let dimension = |key| {
        options
            .get(Section::View, "size", None, key)
            .and_then(java_int)
    };
    let (width, height) = match (dimension("width"), dimension("height")) {
        (Some(w), Some(h)) if w > 100 && h > 100 => (w, h),
        _ => (600, 440),
    };
    let sheet_size = if sheet {
        spreadsheet
            .and_then(|sheet| sheet.preferred_size())
            .map_or(0, |[width, height]| if vertical { height } else { width })
    } else {
        200
    };
    let span = f64::from(if vertical { height } else { width })
        + if sheet {
            5.0 + f64::from(sheet_size)
        } else {
            0.0
        }
        + if algebra {
            5.0 + f64::from(second)
        } else {
            0.0
        };
    let root = if sheet && !algebra { first } else { second };
    let mut panes = vec![Pane {
        location: vec![],
        divider: f64::from(root) / span.max(1.0),
        vertical,
    }];
    if sheet && algebra {
        panes.push(Pane {
            location: vec![true],
            divider: f64::from(first) / (span - f64::from(second)).max(1.0),
            vertical,
        });
    }
    Some(Layout {
        panes,
        panels: vec![
            Panel::new(1, true, graphics, width),
            Panel::new(
                2,
                algebra,
                algebra_at,
                if algebra && second > 0 { second } else { 200 },
            ),
            Panel::new(4, sheet, sheet_at, sheet_size),
        ],
        bars: bars.bars.clone(),
    })
}

#[cfg(test)]
mod legacy_tests {
    use crate::options::Section;

    #[test]
    fn legacy_dividers_use_the_spreadsheet_size_on_the_split_axis() {
        for (split, vertical, size) in [
            (r#"loc="300" loc2="0""#, false, 400),
            (
                r#"horizontal="false" locVertical="300" locVertical2="0""#,
                true,
                565,
            ),
        ] {
            let doc = crate::xml::parse(&format!(
                r#"<geogebra format="3.2">
                <gui><show algebraView="false" spreadsheetView="true"/>
                <splitDivider {split}/></gui>
                <euclidianView><size width="600" height="435"/></euclidianView>
                <spreadsheetView><size width="400" height="565"/></spreadsheetView>
                <construction/>
                </geogebra>"#,
            ))
            .unwrap();
            let layout = doc.layout.unwrap();
            assert_eq!(layout.panes[0].divider, 300.0 / 1005.0);
            assert_eq!(layout.panes[0].vertical, vertical);
            let sheet = layout.panel(4).unwrap();
            assert!(sheet.visible);
            assert_eq!(sheet.size, size);
        }
    }

    #[test]
    fn old_split_divider_and_document_layout_tags_are_read() {
        let doc = crate::xml::parse(
            r#"<geogebra format="3.1">
            <gui><show algebraView="true" spreadsheetView="false"/>
            <splitDivider loc="200" horizontal="true"/></gui>
            <euclidianView><size width="600" height="440"/></euclidianView>
            <tableview min="-2" max="4" step="0.5"/>
            <spreadsheetLayoutSuite><layout showGrid="false"/></spreadsheetLayoutSuite>
            <construction/>
            </geogebra>"#,
        )
        .unwrap();
        let layout = doc.layout.unwrap();
        assert_eq!(layout.panes[0].divider, 200.0 / 805.0);
        assert!(layout.is_visible(2));
        assert!(!layout.is_visible(4));
        assert_eq!(
            doc.options.get(Section::Legacy, "tableview", None, "step"),
            Some("0.5")
        );
        assert_eq!(
            doc.options
                .get(Section::SuiteSpreadsheet, "layout", None, "showGrid"),
            Some("false")
        );
    }
}
