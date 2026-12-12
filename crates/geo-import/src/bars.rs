// What an attribute that is missing or odd stands for follows GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/io/MyXMLHandler.java
//   source/shared/common/src/main/java/org/geogebra/common/io/layout/Perspective.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/layout/LayoutD.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The bars of the window in a perspective: the toolbar, the input bar and
//! the sidebar. The content of the toolbar is not read here.

use crate::layout::Layout;
use crate::options::Tag;
use crate::xml::java_int;

/// A side of the window, as `SwingConstants` counts them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    Top,
    Right,
    Bottom,
    Left,
}

impl Edge {
    pub const ALL: [Self; 4] = [Self::Top, Self::Right, Self::Bottom, Self::Left];

    /// `SwingConstants`.
    pub fn code(self) -> i32 {
        match self {
            Self::Top => 1,
            Self::Right => 3,
            Self::Bottom => 5,
            Self::Left => 7,
        }
    }

    /// The side of a number of a file; the top for one that is no side.
    pub fn of(code: i32) -> Self {
        Self::ALL
            .into_iter()
            .find(|edge| edge.code() == code)
            .unwrap_or_default()
    }
}

/// Where the input bar is (`InputPosition`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputPlace {
    #[default]
    Algebra,
    Top,
    Bottom,
}

impl InputPlace {
    pub const ALL: [Self; 3] = [Self::Algebra, Self::Top, Self::Bottom];

    /// The attribute `top`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Algebra => "algebra",
            Self::Top => "true",
            Self::Bottom => "false",
        }
    }

    fn of(code: Option<&str>) -> Self {
        match code {
            Some("true") => Self::Top,
            Some("false") => Self::Bottom,
            _ => Self::Algebra,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bars {
    pub toolbar: bool,
    /// The number of the side, see `Edge::of`.
    pub toolbar_position: i32,
    pub toolbar_help: bool,
    pub input: bool,
    /// The list of commands beside the input bar. The reference reads it and
    /// does not use it.
    pub commands: bool,
    pub input_place: InputPlace,
    pub sidebar: bool,
    pub sidebar_east: bool,
}

/// The tags of the bars the window has without a file: no help beside the
/// toolbar, and the sidebar on the east (`Perspective` sets
/// `setShowDockBar(true)` and `setDockBarEast(true)`).
pub const PROGRAM: &[(&str, &[(&str, &str)])] = &[
    (
        "toolbar",
        &[("show", "true"), ("position", "1"), ("help", "false")],
    ),
    (
        "input",
        &[("show", "true"), ("cmd", "true"), ("top", "algebra")],
    ),
    ("dockBar", &[("show", "true"), ("east", "true")]),
];

impl Default for Bars {
    /// As `PROGRAM` has them.
    fn default() -> Self {
        Self {
            toolbar: true,
            input: true,
            commands: true,
            sidebar: true,
            sidebar_east: true,
            ..Self::NONE
        }
    }
}

impl Bars {
    /// What a perspective without a tag has in the reference.
    pub const NONE: Self = Self {
        toolbar: false,
        toolbar_position: 1,
        toolbar_help: false,
        input: false,
        commands: false,
        input_place: InputPlace::Algebra,
        sidebar: false,
        sidebar_east: false,
    };

    /// The bars of a perspective. What a tag that is not there says is as in
    /// `missing`; a tag that lacks an attribute is read up to it.
    pub fn read(layout: &Layout, missing: Self) -> Self {
        let mut bars = missing;
        let tag = |name| layout.bars.iter().find(|bar| bar.name() == name);
        let on = |tag: &Tag, key| tag.get(key).map(|value| value != "false");
        if let Some(tag) = tag("toolbar") {
            bars.toolbar = tag.get("show").is_none_or(|show| show == "true");
            (bars.toolbar_position, bars.toolbar_help) = match tag.get("position") {
                None => (1, true),
                Some(position) => match java_int(position) {
                    None => (1, false),
                    Some(position) => (position, on(tag, "help").unwrap_or(false)),
                },
            };
        }
        if let Some(tag) = tag("input") {
            (bars.input, bars.commands) = (false, false);
            bars.input_place = InputPlace::Algebra;
            if let Some(show) = on(tag, "show") {
                bars.input = show;
                if let Some(commands) = on(tag, "cmd") {
                    bars.commands = commands;
                    bars.input_place = InputPlace::of(tag.get("top"));
                }
            }
        }
        if let Some(tag) = tag("dockBar") {
            (bars.sidebar, bars.sidebar_east) = (false, false);
            if let Some(show) = on(tag, "show") {
                bars.sidebar = show;
                bars.sidebar_east = on(tag, "east").unwrap_or(false);
            }
        }
        bars
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tags_of_the_program_are_its_bars() {
        let mut layout = Layout::default();
        for (name, attributes) in PROGRAM {
            for (key, value) in *attributes {
                layout.set_bar(name, key, value);
            }
        }
        assert_eq!(Bars::read(&layout, Bars::NONE), Bars::default());
        assert_eq!(
            Bars::read(&Layout::default(), Bars::default()),
            Bars::default()
        );
    }

    #[test]
    fn a_number_that_is_no_side_is_the_top() {
        assert_eq!(Edge::ALL.map(|edge| Edge::of(edge.code())), Edge::ALL);
        assert_eq!(Edge::of(9), Edge::Top);
        assert_eq!(Edge::of(i32::MIN), Edge::Top);
    }
}
