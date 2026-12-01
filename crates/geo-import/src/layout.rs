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
