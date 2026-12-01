// The options and where a file keeps them follow GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/dialog/options/OptionsLayoutD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/main/AppD.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The bars around the panels of the window: the toolbar, the input bar and
//! the sidebar. They are options of the perspective of a document, and no
//! undo state holds them.

use crate::properties::Input::{self, Check, Choice};
pub use geo_import::bars::{Bars, Edge, InputPlace};
use geo_import::layout::Layout;

/// What the options dialog changes of the bars.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Bar {
    Input,
    InputPlace,
    Commands,
    Toolbar,
    ToolbarSide,
    ToolbarHelp,
    Sidebar,
    SidebarSide,
}

const SIDES: &[&str] = &["Na górze", "Po prawej", "Na dole", "Po lewej"];
const PLACES: &[&str] = &["W widoku algebry", "Na górze", "Na dole"];

impl Bar {
    pub const ALL: [Self; 8] = [
        Self::Input,
        Self::InputPlace,
        Self::Commands,
        Self::Toolbar,
        Self::ToolbarSide,
        Self::ToolbarHelp,
        Self::Sidebar,
        Self::SidebarSide,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Input => "Pokaż pole wprowadzania",
            Self::InputPlace => "Położenie pola wprowadzania",
            Self::Commands => "Lista poleceń",
            Self::Toolbar => "Pokaż pasek narzędzi",
            Self::ToolbarSide => "Położenie paska narzędzi",
            Self::ToolbarHelp => "Opis narzędzia",
            Self::Sidebar => "Pokaż pasek boczny",
            Self::SidebarSide => "Położenie paska bocznego",
        }
    }

    pub fn input(self) -> Input {
        match self {
            Self::InputPlace => Choice(PLACES),
            Self::ToolbarSide => Choice(SIDES),
            Self::SidebarSide => Choice(&["Po prawej", "Po lewej"]),
            _ => Check,
        }
    }

    /// The value as the dialog shows it.
    pub fn value(self, bars: &Bars) -> String {
        match self {
            Self::Input => bars.input.to_string(),
            Self::InputPlace => {
                let at = InputPlace::ALL
                    .iter()
                    .position(|&place| place == bars.input_place);
                at.unwrap_or(0).to_string()
            }
            Self::Commands => bars.commands.to_string(),
            Self::Toolbar => bars.toolbar.to_string(),
            Self::ToolbarSide => (Edge::of(bars.toolbar_position) as usize).to_string(),
            Self::ToolbarHelp => bars.toolbar_help.to_string(),
            Self::Sidebar => bars.sidebar.to_string(),
            Self::SidebarSide => usize::from(!bars.sidebar_east).to_string(),
        }
    }

    /// Changes the value to `raw` of the dialog; the answer is whether the
    /// option can have it.
    pub fn set(self, bars: &mut Bars, raw: &str) -> bool {
        let flag = raw.parse::<bool>().ok();
        let index = raw.parse::<usize>().ok();
        let put = |to: &mut bool| flag.map(|on| *to = on);
        match self {
            Self::Input => put(&mut bars.input),
            Self::Commands => put(&mut bars.commands),
            Self::Toolbar => put(&mut bars.toolbar),
            Self::ToolbarHelp => put(&mut bars.toolbar_help),
            Self::Sidebar => put(&mut bars.sidebar),
            Self::InputPlace => index
                .and_then(|i| InputPlace::ALL.get(i))
                .map(|&place| bars.input_place = place),
            Self::ToolbarSide => index
                .and_then(|i| Edge::ALL.get(i))
                .map(|edge| bars.toolbar_position = edge.code()),
            Self::SidebarSide => index.filter(|&i| i < 2).map(|i| bars.sidebar_east = i == 0),
        }
        .is_some()
    }

    /// The tag and the attributes of it that are written.
    fn tag(self) -> &'static str {
        match self {
            Self::Input | Self::InputPlace | Self::Commands => "input",
            Self::Toolbar | Self::ToolbarSide | Self::ToolbarHelp => "toolbar",
            Self::Sidebar | Self::SidebarSide => "dockBar",
        }
    }
}

/// Writes the tag `bar` belongs to, as the writer of the reference does.
pub(crate) fn store(layout: &mut Layout, bar: Bar, bars: &Bars) {
    let flag = |on: bool| on.to_string();
    let tag = bar.tag();
    let attributes = match tag {
        "input" => vec![
            ("show", flag(bars.input)),
            ("cmd", flag(bars.commands)),
            ("top", bars.input_place.code().to_owned()),
        ],
        "toolbar" => vec![
            ("show", flag(bars.toolbar)),
            ("position", bars.toolbar_position.to_string()),
            ("help", flag(bars.toolbar_help)),
        ],
        _ => vec![
            ("show", flag(bars.sidebar)),
            ("east", flag(bars.sidebar_east)),
        ],
    };
    for (key, value) in attributes {
        layout.set_bar(tag, key, &value);
    }
}

/// What the window keeps beside the document.
#[derive(Clone, Debug, Default)]
pub(crate) struct Session {
    /// The list of commands, if it was switched: no file switches it.
    pub commands: Option<bool>,
    /// The window a new document starts with.
    pub preferred: geo_import::options::Window,
}
