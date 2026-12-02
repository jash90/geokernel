//! The bars of the window and the settings beside them against what the
//! reference reads of the same files (`make_window.py`).

use geo_app_core::options::Opt;
use geo_app_core::preferences::Store;
use geo_app_core::properties::Input;
use geo_app_core::workbench::Workbench;
use geo_import::bars::{Bars, InputPlace};
use serde_json::{json, Value};
use std::path::PathBuf;

fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/layout")
}

fn cases(start: &str) -> Vec<(String, String, Value)> {
    let mut cases: Vec<_> = std::fs::read_dir(directory())
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let name = name.strip_suffix(".xml")?.to_owned();
            name.starts_with(start).then(|| {
                let path = |end: &str| directory().join(format!("{name}{end}"));
                let text = std::fs::read_to_string(path(".xml")).unwrap();
                let read = std::fs::read_to_string(path(".xml.snapshot")).unwrap();
                (name, text, serde_json::from_str(&read).unwrap())
            })
        })
        .collect();
    cases.sort_by(|a, b| a.0.cmp(&b.0));
    cases
}

fn bars(bars: Bars) -> Value {
    let place = match bars.input_place {
        InputPlace::Algebra => "algebraView",
        InputPlace::Top => "top",
        InputPlace::Bottom => "bottom",
    };
    json!({
        "toolbar": bars.toolbar,
        "toolbarPosition": bars.toolbar_position,
        "toolbarHelp": bars.toolbar_help,
        "input": bars.input,
        "inputCommands": bars.commands,
        "inputPosition": place,
        "dockBar": bars.sidebar,
        "dockBarEast": bars.sidebar_east,
    })
}

#[test]
fn the_bars_of_a_perspective_are_those_the_reference_reads() {
    let mut compared = 0;
    for start in ["bars", "toolbar", "input", "dock", "settings"] {
        for (name, text, read) in cases(start) {
            let file = geo_import::import(text.as_bytes()).unwrap();
            let layout = file.layout.unwrap();
            let ours = bars(Bars::read(&layout, Bars::NONE));
            for (key, value) in ours.as_object().unwrap() {
                assert_eq!(value, &read["bars"][key], "{name}: {key}");
                assert_eq!(value, &read["reloaded"]["bars"][key], "{name}: {key}");
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 8 * 34);
}

/// The application after it took `text` as its preferences, and after it
/// saved them and took what it saved.
fn with_preferences(name: &str, text: &str) -> [Workbench; 2] {
    let directory = std::env::temp_dir().join(format!("geokernel-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("prefs.xml"), text).unwrap();
    let store = Store::new(&directory);
    let start = || {
        let mut wb = Workbench::default();
        wb.set_preferences(store.load());
        wb.take_preferred_options();
        wb
    };
    let first = start();
    store.save(&first.preferences()).unwrap();
    let second = start();
    std::fs::remove_dir_all(&directory).unwrap();
    [first, second]
}

#[test]
fn the_preferences_of_the_window_are_read_and_saved() {
    for (name, text, read) in cases("settings") {
        for wb in with_preferences(&name, &text) {
            let options = [Opt::IgnoreDocument, Opt::TitleBar, Opt::StyleBar];
            let keys = ["ignoreDocument", "showTitleBar", "allowStyleBar"];
            for (option, key) in options.into_iter().zip(keys) {
                let on = read[key].as_bool().unwrap();
                assert_eq!(read["reloaded"][key], read[key], "{name}: {key}");
                assert_eq!(option.is_on(wb.options_for(option)), on, "{name}: {key}");
            }
        }
    }
    for start in ["bars", "toolbar", "input", "dock"] {
        for (name, text, read) in cases(start) {
            // a tag that is not there is the program's
            if name.ends_with("-absent") && name.matches('-').count() == 1 {
                continue;
            }
            for wb in with_preferences(&name, &text) {
                // the list of commands is not read
                let shown = bars(Bars {
                    commands: read["bars"]["inputCommands"].as_bool().unwrap(),
                    ..wb.bars()
                });
                for (key, value) in shown.as_object().unwrap() {
                    assert_eq!(value, &read["bars"][key], "{name}: {key}");
                }
                assert!(wb.bars().commands);
            }
        }
    }
}

#[test]
fn the_font_and_the_tooltips_of_the_program_are_read_and_saved() {
    for (name, text, read) in cases("program") {
        for wb in with_preferences(&name, &text) {
            let choice = |option: Opt| -> String {
                let Input::Choice(choices) = option.input() else {
                    panic!("{option:?}");
                };
                choices[wb.option_value(option).parse::<usize>().unwrap()].into()
            };
            let size = read["menuFont"].as_i64().unwrap();
            let size = match size {
                -1 => "Domyślny".into(),
                size => size.to_string(),
            };
            assert_eq!(choice(Opt::GuiFontSize), size, "{name}");
            // the program takes the next time it offers
            let timeout = match read["tooltipTimeout"].as_i64().unwrap() {
                seconds if seconds <= 0 => "bez końca",
                4 | 5 => "5",
                _ => "60",
            };
            assert_eq!(choice(Opt::TooltipTimeout), timeout, "{name}");
            let language = |options: &geo_import::options::Options| {
                let section = geo_import::options::Section::Gui;
                options
                    .get(section, "tooltipSettings", None, "language")
                    .map(str::to_owned)
            };
            let expected = read["tooltipLanguage"].as_str().map(str::to_owned);
            assert_eq!(language(wb.program_options()), expected, "{name}");
        }
    }
}

#[test]
fn the_protocol_and_the_keyboard_of_the_preferences_are_read_and_saved() {
    for (name, text, read) in cases("protocol") {
        for wb in with_preferences(&name, &text) {
            let settings = wb.protocol_settings();
            let columns = settings
                .columns
                .unwrap_or(geo_import::protocol::DEFAULT_COLUMNS);
            assert_eq!(json!(columns), read["protocolColumns"], "{name}");
            let only = settings.options.unwrap_or_default().only_breakpoints;
            assert_eq!(json!(only), read["onlyBreakpoints"], "{name}");
            let bar = settings.navigation.clone().unwrap_or_default();
            for (at, shown) in read["navigation"].as_array().unwrap().iter().enumerate() {
                if shown[0] == json!(false) {
                    assert!(bar.views.is_empty(), "{name}");
                    continue;
                }
                assert_eq!(json!(bar.views[at]), shown[1], "{name}");
                assert_eq!(json!(bar.play_button), shown[2], "{name}");
                assert_eq!(json!(bar.play_delay), shown[3], "{name}");
                assert_eq!(json!(bar.protocol_button), shown[4], "{name}");
            }
        }
    }
    // KeyboardSettings and AppD.updateKeyboardSettings are of the desktop
    // program, so the values are what they make of the recorded attributes
    for (name, text, read) in cases("keyboard") {
        let expected = match &*name {
            "keyboard-changed" => ["600", "300", "0.4", "true", "9"],
            _ => ["400", "235", "0.7", "false", "0"],
        };
        assert!(read["keyboard"].is_object());
        for wb in with_preferences(&name, &text) {
            let options = [
                Opt::KeyboardWidth,
                Opt::KeyboardHeight,
                Opt::KeyboardOpacity,
                Opt::KeyboardShow,
                Opt::KeyboardLanguage,
            ];
            assert_eq!(options.map(|o| wb.option_value(o)), expected, "{name}");
        }
    }
}

#[test]
fn the_tooltips_of_the_views_are_read_and_saved() {
    let all = cases("tooltips");
    assert_eq!(all.len(), 5);
    for (name, text, read) in all {
        // the order of the dialog: on, automatic, off
        let expected = match read["viewTooltips"].as_i64().unwrap() {
            0 => "1",
            1 => "0",
            mode => &mode.to_string(),
        };
        for wb in with_preferences(&name, &text) {
            assert_eq!(wb.option_value(Opt::Tooltips), expected, "{name}");
        }
    }
}

#[test]
fn the_descriptions_of_the_cells_are_read_and_saved() {
    let all = cases("cells");
    assert_eq!(all.len(), 10);
    for (name, text, read) in all {
        let mut wb = Workbench::default();
        wb.load_bytes(text.as_bytes(), "a.xml").unwrap();
        let mut again = Workbench::default();
        again
            .load_bytes(&wb.export_ggb(None).unwrap(), "a.ggb")
            .unwrap();
        for wb in [wb, again] {
            let style = wb.option_value(Opt::SpreadsheetStyle);
            assert_eq!(style, read["cellStyle"].to_string(), "{name}");
        }
    }
}
