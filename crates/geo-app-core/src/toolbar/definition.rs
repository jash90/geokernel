// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/toolbar/ToolBar.java
//   source/shared/common/src/main/java/org/geogebra/common/main/App.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/layout/panels/SpreadsheetDockPanel.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/layout/panels/CasDockPanel.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/layout/panels/ProbabilityCalculatorDockPanel.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/layout/panels/DataAnalysisViewDockPanel.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The text of a toolbar definition: the numbers of modes, `|` between menus
//! and `,` between the parts of a menu.

use geo_import::toolbar::digit;

/// Stands between the parts of a menu.
pub const SEPARATOR: i32 = -1;
/// The mode of the first custom tool; the others follow in their order.
pub const FIRST_CUSTOM: i32 = 100_001;
/// More modes are not read.
pub const MAX_MODES: usize = 4096;

/// The definition of the window (`getAllToolsNoMacros`).
pub const GENERAL: &str = "0 39 73 62 | 1 501 67 , 5 19 , 72 75 76 | 2 15 45 , 18 65 , 7 37 \
    | 4 3 8 9 , 13 44 , 58 , 47 | 16 51 64 , 70 | 10 34 53 11 , 24  20 22 , 21 23 | 55 56 57 , 12 \
    | 36 46 , 38 49  50 , 71  14  68 | 30 29 54 32 31 33 | 25 17 26 60 52 61 | 40 41 42 , 27 28 35 , 6";
/// `SpreadsheetDockPanel.getDefaultToolbar`.
pub const SPREADSHEET: &str = "0 || 2020 , 2021 , 2022 , 66 || 2001 , 2003 , 2002 , 2004 , 2005 \
    || 2040 , 2041 , 2042 , 2044 , 2043";
/// `CasDockPanel.getDefaultToolbar`.
pub const CAS: &str =
    "1001 | 1002 | 1003  || 1005 | 1004 || 1006 | 1007 | 1010 || 1008 1009 || 66 68 || 6";

/// Panel IDs for toolbars editable even without an open panel.
pub const PROBABILITY_PANEL: i32 = 64;
pub const ANALYSIS_PANEL: i32 = 70;

/// The definition a panel starts with; `None` for a panel without a toolbar
/// of its own.
pub fn default_of(panel: i32) -> Option<&'static str> {
    match panel {
        crate::dock::SPREADSHEET => Some(SPREADSHEET),
        crate::dock::CAS => Some(CAS),
        PROBABILITY_PANEL => Some("0"),
        ANALYSIS_PANEL => Some("0 || 2020 || 2021 || 2022"),
        _ => None,
    }
}

/// The menus of a definition, without the empty ones; `None` when a number
/// is too large for the reference (`parseToolbarString`).
pub fn menus(definition: &str) -> Option<Vec<Vec<i32>>> {
    let mut menus = Vec::new();
    let mut menu = Vec::new();
    let mut mode: Option<i32> = None;
    let mut count = 0;
    for c in definition.chars().chain([' ', '|']) {
        if let Some(value) = c.to_digit(10) {
            let value = i32::try_from(value).ok()?;
            mode = Some(mode.unwrap_or(0).checked_mul(10)?.checked_add(value)?);
            continue;
        }
        // two modes that are gone
        if let Some(mode) = mode.take().filter(|mode| ![59, 1011].contains(mode)) {
            menu.push(mode);
            count += 1;
        }
        match c {
            ',' => {
                menu.push(SEPARATOR);
                count += 1;
            }
            '|' if !menu.is_empty() => menus.push(std::mem::take(&mut menu)),
            _ => {}
        }
        if count > MAX_MODES {
            return None;
        }
    }
    Some(menus)
}

/// The modes of a definition, after a separator (`generateToolsVector`).
pub fn modes(definition: &str) -> Vec<i32> {
    let Some(menus) = menus(definition) else {
        return Vec::new();
    };
    let modes = menus.into_iter().flatten().filter(|&m| m != SEPARATOR);
    std::iter::once(SEPARATOR).chain(modes).collect()
}

/// `String.trim`.
fn trim(text: &str) -> &str {
    text.trim_matches(|c| c <= ' ')
}

/// Adds a mode to the last menu of custom tools, or a menu with it.
pub fn add_mode(definition: &str, mode: i32) -> String {
    if let Some((before, after)) = definition.rsplit_once('|').filter(|(b, _)| !b.is_empty()) {
        let after = trim(after);
        let bytes = after.as_bytes();
        if bytes.len() >= 6 && bytes[..6].iter().all(u8::is_ascii_digit) {
            return format!("{} | {mode} {after}", trim(before));
        }
    }
    format!("{definition} | {mode}")
}

/// Removes the digits of a mode, wherever they are
/// (`removeFromToolbarDefinition`).
pub fn remove_mode(definition: &str, mode: i32) -> String {
    definition.replace(&mode.to_string(), "")
}

/// A custom tool as the toolbar sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Custom {
    pub mode: i32,
    pub shown: bool,
    pub view: Option<i32>,
}

/// The default definition with the custom tools it shows (`getAllTools`).
pub fn all_tools(customs: &[Custom]) -> String {
    let mut all = GENERAL.to_owned();
    let mut shown = customs.iter().filter(|custom| custom.shown).peekable();
    if shown.peek().is_some() {
        all.push_str(" || ");
    }
    for custom in shown {
        all.push_str(&format!("{} ", custom.mode));
    }
    all
}

/// `Integer.parseInt`.
fn integer(text: &str) -> Option<i32> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    if digits.is_empty() {
        return None;
    }
    let mut value = 0i64;
    for c in digits.chars() {
        value = value * 10 + i64::from(digit(c)?);
        if value > 1 << 32 {
            return None;
        }
    }
    i32::try_from(if negative { -value } else { value }).ok()
}

/// Adds the custom tools of the view `active` that the definition misses
/// (`refreshCustomToolsInToolBar`).
pub fn refresh(definition: &str, customs: &[Custom], active: i32) -> String {
    let mut missing = String::new();
    for custom in customs.iter().filter(|custom| custom.shown) {
        let mode = custom.mode.to_string();
        if custom.view.unwrap_or(1) == active && !definition.contains(&mode) {
            missing.push(' ');
            missing.push_str(&mode);
        }
    }
    let definition = trim(definition);
    let last = definition.split(' ').next_back().unwrap_or_default();
    let joins = match integer(last) {
        Some(mode) => mode >= FIRST_CUSTOM,
        None => last.contains('|'),
    };
    if joins {
        format!("{definition}{missing}")
    } else if missing.is_empty() {
        definition.to_owned()
    } else {
        format!("{definition} ||{missing}")
    }
}

/// Whether the definition is one of those the reference's toolbars have had
/// (`isDefaultToolbar`).
pub fn is_default(definition: &str) -> bool {
    let text = definition.replace(',', "").replace("59", "");
    let mut plain = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("||") {
        plain.push_str(&rest[..at]);
        plain.push_str(" | ");
        rest = rest[at..].trim_start_matches('|');
    }
    plain.push_str(rest);
    let mut single = String::with_capacity(plain.len());
    for c in plain.chars() {
        if c != ' ' || !single.ends_with(' ') {
            single.push(c);
        }
    }
    let mut menus: Vec<&str> = single.split(" | ").take(MAX_MODES).collect();
    while menus.last().is_some_and(|menu| menu.is_empty()) {
        menus.pop();
    }
    [BEFORE_5_0_280, SINCE_5_0_280, SPACE].iter().any(|known| {
        known.len() == menus.len() && known.iter().zip(&menus).all(|(k, menu)| k.contains(menu))
    })
}

const BEFORE_5_0_280: &[&[&str]] = &[
    &["0", "0 39"],
    &["1 501 67 5 19 72", "1 501 67 5 19 72 75 76"],
    &["2 15 45 18 65 7 37"],
    &["4 3 8 9 13 44 58 47"],
    &["16 51 64 70"],
    &["10 34 53 11 24 20 22 21 23"],
    &["55 56 57 12"],
    &["36 46 38 49 50 71"],
    &["30 29 54 32 31 33"],
    &[
        "17 26 62 73 14 68",
        "17 26 62 14 66 68",
        "17 26 62 73 14 66 68",
    ],
    &["25 52 60 61"],
    &["40 41 42 27 28 35 6"],
];

const SINCE_5_0_280: &[&[&str]] = &[
    &[
        "0 39 73 62 110",
        "0 39 73 62",
        "0 73 62",
        "0 77 73 62",
        "0 39 77 73 62",
        "0 77 73 74 62",
    ],
    &["1 501 67 5 19 72 75 76"],
    &["2 15 45 18 65 7 37"],
    &["4 3 8 9 13 44 58 47"],
    &["16 51 64 70"],
    &["10 34 53 11 24 20 22 21 23"],
    &["55 56 57 12"],
    &["36 46 38 49 50 71 14 68"],
    &["30 29 54 32 31 33"],
    &["25 17 26 60 52 61", "25 17 60 52 61", "25 60 52 61"],
    &["40 41 42 27 28 35 6"],
];

const SPACE: &[&[&str]] = &[
    &["0"],
    &["1 501 5 19 67"],
    &["2 15 45 18 7 37"],
    &["514 3 9 13 44 47"],
    &["16", "16 51"],
    &[
        "551 550 11 20 22 21 23 55 56 57 12",
        "551 550 11 22 23 55 56 57 12",
    ],
    &["69"],
    &["510 511 512 513"],
    &[
        "533 531 534 532 522 523 537 536 535",
        "533 531 534 532 522 523 537 536 535 538",
        "533 531 534 532 538 522 523 537 536 535",
    ],
    &["521 520"],
    &["36 38 49 560"],
    &["571 30 29 570 31 33"],
    &["17"],
    &["540 40 41 42 27 28 35 6 502"],
];
