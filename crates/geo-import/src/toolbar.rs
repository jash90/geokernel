// The definitions and the tag of files up to 3.2 follow GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/io/MyXMLHandler.java
//   source/shared/common/src/main/java/org/geogebra/common/io/layout/Perspective.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The toolbar definitions of a file: that of the window and those of the
//! panels with a toolbar of their own. They are kept as they are written.

use crate::layout::{Layout, Panel};

/// A longer definition is not kept.
pub const MAX_DEFINITION: usize = 1 << 14;
/// The most panels with a definition.
pub const MAX_PANELS: usize = 32;

/// The toolbar definitions of a document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Toolbars {
    general: Option<String>,
    panels: Vec<(i32, String)>,
}

/// A definition to keep. Null is written as a word.
fn kept(definition: &str) -> Option<&str> {
    (definition != "null" && definition.len() <= MAX_DEFINITION).then_some(definition)
}

impl Toolbars {
    /// The definitions of a perspective.
    pub fn of(layout: &Layout) -> Self {
        let mut toolbars = Self::default();
        toolbars.set_general(layout.bar("toolbar", "items"));
        for panel in &layout.panels {
            toolbars.set_panel(panel.id, panel.toolbar.as_deref());
        }
        toolbars
    }

    pub fn is_empty(&self) -> bool {
        self.general.is_none() && self.panels.is_empty()
    }

    /// The definition of the window; `None` is the default one.
    pub fn general(&self) -> Option<&str> {
        self.general.as_deref()
    }

    /// The definition of a panel; `None` is the default one.
    pub fn panel(&self, id: i32) -> Option<&str> {
        self.panels
            .iter()
            .find(|(panel, _)| *panel == id)
            .map(|(_, definition)| definition.as_str())
    }

    pub fn panels(&self) -> impl Iterator<Item = (i32, &str)> {
        self.panels
            .iter()
            .map(|(id, definition)| (*id, definition.as_str()))
    }

    pub fn set_general(&mut self, definition: Option<&str>) {
        self.general = definition.and_then(kept).map(str::to_owned);
    }

    pub fn set_panel(&mut self, id: i32, definition: Option<&str>) {
        self.panels.retain(|(panel, _)| *panel != id);
        if let Some(definition) = definition.and_then(kept) {
            if self.panels.len() < MAX_PANELS {
                self.panels.push((id, definition.to_owned()));
            }
        }
    }

    /// Takes the definitions of a perspective that is applied: those of the
    /// window and of the panels it lists (`DockManagerD.applyPerspective`).
    pub fn apply(&mut self, asked: &Layout) {
        let definitions = Self::of(asked);
        self.general = definitions.general;
        for panel in &asked.panels {
            let definition = definitions.panels.iter().find(|(id, _)| *id == panel.id);
            self.set_panel(panel.id, definition.map(|(_, text)| text.as_str()));
        }
    }

    /// Writes the definitions into the perspective to save.
    pub fn stamp(&self, layout: &mut Layout) {
        match &self.general {
            Some(definition) => layout.set_bar("toolbar", "items", definition),
            None => layout.unset_bar("toolbar", "items"),
        }
        for panel in &mut layout.panels {
            panel.toolbar = self.panel(panel.id).map(str::to_owned);
        }
        for (id, definition) in &self.panels {
            if layout.panel(*id).is_none() {
                let mut panel = Panel::new(*id, false, &[1], 300);
                panel.toolbar = Some(definition.clone());
                layout.panels.push(panel);
            }
        }
    }
}

/// The definition of `<toolbar str>`: the numbers of the tools, those of
/// custom tools counted from 1000. The character after a number is lost.
/// `None` when a number is too large for the reader.
pub(crate) fn from_version_3(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(mut c) = chars.next() {
        if digit(c).is_none() {
            out.push(c);
            continue;
        }
        let mut mode: i32 = 0;
        while let Some(value) = digit(c) {
            mode = mode.checked_mul(10)?.checked_add(value)?;
            match chars.next() {
                Some(next) => c = next,
                None => break,
            }
        }
        if mode > 999 {
            mode = mode.wrapping_add(99_000);
        }
        out.push_str(&mode.to_string());
        out.push(' ');
    }
    Some(out)
}

/// `Character.isDigit` and `Character.digit` for what a file holds.
pub fn digit(c: char) -> Option<i32> {
    /// The zeros of the decimal digits of the first plane.
    const ZEROS: [u32; 37] = [
        0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
        0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
        0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
        0xFF10,
    ];
    let code = c as u32;
    let zero = ZEROS
        .iter()
        .find(|&&zero| (zero..zero + 10).contains(&code))?;
    i32::try_from(code - zero).ok()
}
