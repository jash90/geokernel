//! The construction protocol settings of a file: `<consProtColumns>`,
//! `<consProtocol>` and `<consProtNavigationBar>` inside `<gui>`.

use crate::xml::{bad, java_double, java_int, value_of, Item};
use crate::ImportError;
use quick_xml::events::BytesStart;
use std::collections::HashSet;

/// Columns of the protocol table, in saved order.
pub const COLUMNS: usize = 8;
/// The number, name, value and caption (`ConstructionTableData.columns`).
pub const DEFAULT_COLUMNS: [bool; COLUMNS] = [true, true, false, true, false, true, true, false];
pub const DEFAULT_PLAY_DELAY: f64 = 2.0;
/// `App.VIEW_CONSTRUCTION_PROTOCOL`.
pub(crate) const VIEW_ID: &str = "32";
const MAX_VIEWS: usize = 16;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProtocolSettings {
    /// Whether the file opens the protocol view.
    pub visible: Option<bool>,
    pub columns: Option<[bool; COLUMNS]>,
    pub options: Option<ProtocolOptions>,
    pub navigation: Option<NavigationBar>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtocolOptions {
    pub use_colors: bool,
    pub add_icons: bool,
    pub only_breakpoints: bool,
}

impl Default for ProtocolOptions {
    fn default() -> Self {
        Self {
            use_colors: true,
            add_icons: false,
            only_breakpoints: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NavigationBar {
    /// The views that show the bar (1 is the graphics view).
    pub views: Vec<i32>,
    pub play_button: bool,
    /// Seconds between two steps while playing.
    pub play_delay: f64,
    pub protocol_button: bool,
    /// The construction step the file opens at.
    pub step: Option<i32>,
    /// The labels of the construction elements through `step`, filled in
    /// by the importer: an element it left out shifts the positions.
    pub through_step: Vec<String>,
}

impl Default for NavigationBar {
    fn default() -> Self {
        Self {
            views: Vec::new(),
            play_button: true,
            play_delay: DEFAULT_PLAY_DELAY,
            protocol_button: true,
            step: None,
            through_step: Vec::new(),
        }
    }
}

impl ProtocolSettings {
    /// Reads a tag inside `<gui>`. As in the reference reader, a tag with a
    /// part it cannot read changes nothing.
    pub(crate) fn read(&mut self, name: &str, e: &BytesStart) -> Result<(), ImportError> {
        match name {
            "consProtColumns" => {
                if let Some(columns) = read_columns(e)? {
                    self.columns = Some(columns);
                }
            }
            "consProtocol" => {
                let mut options = ProtocolOptions::default();
                for (key, value) in attributes(e)? {
                    let on = value == "true";
                    match key.as_str() {
                        "useColors" => options.use_colors = on,
                        "addIcons" => options.add_icons = on,
                        "showOnlyBreakpoints" => options.only_breakpoints = on,
                        _ => {}
                    }
                }
                self.options = Some(options);
            }
            "consProtNavigationBar" => {
                if let Some(bar) = read_navigation(e)? {
                    self.navigation = Some(bar);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn attributes(e: &BytesStart) -> Result<Vec<(String, String)>, ImportError> {
    e.attributes()
        .with_checks(false)
        .map(|a| {
            let a = a.map_err(bad)?;
            let value = value_of(&a)?;
            Ok((a.key.as_ref().to_string(), value))
        })
        .collect()
}

fn read_columns(e: &BytesStart) -> Result<Option<[bool; COLUMNS]>, ImportError> {
    let attributes = attributes(e)?;
    let mut columns = DEFAULT_COLUMNS;
    for (key, value) in &attributes {
        let index = key
            .get(3..)
            .and_then(java_int)
            .and_then(|i| usize::try_from(i).ok());
        // The reference makes one place for each attribute.
        let Some(index) = index.filter(|&i| i < attributes.len()) else {
            return Ok(None);
        };
        if let Some(column) = columns.get_mut(index) {
            *column = value.eq_ignore_ascii_case("true");
        }
    }
    Ok(Some(columns))
}

fn read_navigation(e: &BytesStart) -> Result<Option<NavigationBar>, ImportError> {
    let attributes = attributes(e)?;
    let get = |name: &str| {
        attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    let Some(delay) = get("playDelay").and_then(java_double) else {
        return Ok(None);
    };
    let mut bar = NavigationBar {
        play_button: get("playButton") == Some("true"),
        play_delay: if delay.is_finite() {
            delay
        } else {
            DEFAULT_PLAY_DELAY
        },
        protocol_button: get("protButton") == Some("true"),
        step: get("consStep").and_then(java_int),
        ..NavigationBar::default()
    };
    match (get("show"), get("id")) {
        (Some(show), _) => bar.views.extend((show == "true").then_some(1)),
        (None, Some(ids)) => {
            for id in ids.split(' ').take(MAX_VIEWS) {
                let Some(id) = java_int(id) else {
                    // The views before the unreadable one already show it.
                    bar.step = None;
                    break;
                };
                if !bar.views.contains(&id) {
                    bar.views.push(id);
                }
            }
        }
        (None, None) => return Ok(None),
    }
    Ok(Some(bar))
}

/// The labels of the construction elements at positions up to `step`: a
/// command, an expression, or an object that no earlier one made.
pub(crate) fn through_step(items: &[Item], step: i32) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut labels = Vec::new();
    let mut index = -1i64;
    for item in items {
        let made: Vec<&str> = match item {
            Item::Expression { label, .. } => vec![label],
            Item::Command { outputs, .. } => outputs.iter().map(String::as_str).collect(),
            Item::Element(element) => {
                if seen.contains(element.label.as_str()) {
                    continue;
                }
                vec![&element.label]
            }
        };
        index += 1;
        if index > i64::from(step) {
            break;
        }
        let first = made.iter().find(|label| !label.is_empty());
        labels.extend(first.map(|label| (*label).to_owned()));
        seen.extend(made);
    }
    labels
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONSTRUCTION: &str = r#"<construction>
        <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
        <element type="point" label="B"><coords x="4" y="0" z="1"/></element>
        <command name="Segment"><input a0="A" a1="B"/><output a0="f"/></command>
        <element type="segment" label="f"><coords x="0" y="4" z="0"/></element>
        </construction>"#;

    fn read(gui: &str) -> ProtocolSettings {
        let xml = format!("<geogebra format=\"5.0\"><gui>{gui}</gui>{CONSTRUCTION}</geogebra>");
        crate::import(xml.as_bytes()).unwrap().protocol
    }

    fn written(settings: &ProtocolSettings) -> String {
        crate::export::protocol_tags(settings)
    }

    #[test]
    fn the_tags_of_the_reference_are_read_and_written_back() {
        let gui = "<consProtColumns col0=\"true\" col1=\"true\" col2=\"true\" col3=\"false\" \
                   col4=\"true\" col5=\"false\" col6=\"true\" col7=\"true\"/>\n\
                   <consProtocol useColors=\"true\" addIcons=\"false\" \
                   showOnlyBreakpoints=\"true\"/>\n\
                   <consProtNavigationBar id=\"1 32\" playButton=\"false\" playDelay=\"2.5\" \
                   protButton=\"true\" consStep=\"1\"/>\n";
        let settings = read(gui);
        let bar = settings.navigation.as_ref().unwrap();
        assert_eq!(bar.views, [1, 32]);
        assert_eq!((bar.play_delay, bar.step), (2.5, Some(1)));
        assert_eq!(bar.through_step, ["A", "B"]);
        assert!(settings.options.unwrap().only_breakpoints);
        assert_eq!(written(&settings), gui);
    }

    #[test]
    fn unreadable_tags_change_nothing() {
        for gui in [
            "<consProtColumns col9=\"true\"/>",
            "<consProtColumns colour=\"true\"/>",
            "<consProtNavigationBar id=\"1\" playButton=\"true\"/>",
            "<consProtNavigationBar playDelay=\"2\" playButton=\"true\"/>",
            "<other/>",
        ] {
            assert_eq!(read(gui), ProtocolSettings::default(), "{gui}");
        }
        let bar = read("<consProtNavigationBar id=\"1 x\" playDelay=\"NaN\" consStep=\"0\"/>")
            .navigation
            .unwrap();
        assert_eq!((bar.views, bar.play_delay, bar.step), (vec![1], 2.0, None));
    }

    #[test]
    fn an_old_bar_belongs_to_the_graphics_view() {
        let old = |show: &str| {
            read(&format!(
                "<consProtNavigationBar show=\"{show}\" playButton=\"true\" playDelay=\"3\" \
                 protButton=\"true\" consStep=\"9\"/>"
            ))
        };
        let shown = old("true").navigation.unwrap();
        assert_eq!(shown.views, [1]);
        assert_eq!(shown.through_step, ["A", "B", "f"]);
        // A bar that no view shows is not saved again.
        assert_eq!(written(&old("false")), "");
    }

    #[test]
    fn columns_missing_from_the_tag_keep_their_default() {
        let columns = read("<consProtColumns col0=\"true\" col1=\"false\"/>").columns;
        let mut expected = DEFAULT_COLUMNS;
        expected[1] = false;
        assert_eq!(columns, Some(expected));
    }

    #[test]
    fn the_view_of_the_last_perspective_counts() {
        let settings = read(
            "<perspectives><perspective id=\"tmp\"><views>\
             <view id=\"32\" visible=\"true\"/></views></perspective></perspectives>",
        );
        assert_eq!(settings.visible, Some(true));
    }
}
