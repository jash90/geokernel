use super::*;
use crate::properties::Field;
use crate::view::{Camera, ScaleLimits};
use crate::workbench::Workbench;
use std::collections::BTreeSet;

const SCRIPT: &str = "A = (1, 2)\nB = (3, 4)\ns = Segment(A, B)\nb = $checkBox(true, _)";

/// A random slider from 0 to 1000 (`GeoNumeric.isRandom`).
const RANDOM_SLIDER: &str = "<geogebra><construction>\
    <element type=\"numeric\" label=\"a\"><value val=\"3\" random=\"true\"/>\
    <slider min=\"0\" max=\"1000\" width=\"200\" x=\"40\" y=\"40\" horizontal=\"true\"/>\
    <animation step=\"1\"/></element></construction></geogebra>";

fn app() -> App {
    App::new(Workbench::from_script(SCRIPT).unwrap(), None)
}

fn select(app: &mut App, label: &str) {
    let id = app.wb.construction().id(label);
    app.select_only(id);
}

fn press(app: &mut App, chord: Chord) -> bool {
    app.press_shortcut(chord)
}

#[test]
fn a_chord_has_one_meaning() {
    let mut seen = BTreeSet::new();
    for row in SHORTCUTS {
        for (is_some, other) in [(true, Selection::None), (false, Selection::Some)] {
            if row.selection != other {
                assert!(seen.insert((row.chord, is_some)), "{:?}", row.chord);
            }
        }
    }
}

/// Every shortcut that has a feature here does something, and every other
/// one names what is missing and does nothing.
#[test]
fn every_shortcut_of_the_reference_works_or_says_why_not() {
    for row in SHORTCUTS {
        let action = match row.status {
            Does(action) => action,
            Selected => {
                assert_eq!(row.selection, Selection::Some);
                continue;
            }
            Missing(why) | Nothing(why) => {
                assert!(!why.is_empty());
                let mut app = app();
                if row.selection != Selection::None {
                    select(&mut app, "A");
                }
                assert!(!press(&mut app, row.chord), "{:?}", row.chord);
                assert!(!app.wb.can_undo());
                continue;
            }
        };
        let mut app = app();
        match action {
            Undo => {
                app.wb.run_line("C = (0, 0)").unwrap();
                assert!(press(&mut app, row.chord));
                assert!(app.wb.construction().id("C").is_none());
            }
            Redo => {
                app.wb.run_line("C = (0, 0)").unwrap();
                assert!(app.undo() && press(&mut app, row.chord));
                assert!(app.wb.construction().id("C").is_some());
            }
            Copy | Cut => {
                select(&mut app, "s");
                assert!(press(&mut app, row.chord));
                assert!(app.can_paste());
                let left = app.wb.construction().id("s").is_some();
                assert_eq!(left, action == Copy);
            }
            Paste => {
                assert!(!press(&mut app, row.chord), "nothing is copied");
                select(&mut app, "s");
                app.copy_selection();
                assert!(press(&mut app, row.chord));
                assert!(app.wb.construction().id("s_{1}").is_some());
            }
            Properties => {
                assert!(press(&mut app, row.chord));
                assert!(app.properties.is_some());
            }
            CopyView => {
                select(&mut app, "s");
                assert!(press(&mut app, row.chord));
                assert!(app.copy_view && app.selected_ids().is_empty());
            }
            SelectAll => {
                assert!(press(&mut app, row.chord));
                assert_eq!(app.selected_ids().len(), 4);
            }
            SelectCurrentLayer | SelectDescendants | SelectAncestors | InvertSelection => {
                assert!(!press(&mut app, row.chord), "nothing is selected");
                select(&mut app, "s");
                assert!(press(&mut app, row.chord));
                let expected = match action {
                    SelectCurrentLayer => 4,
                    SelectDescendants => 1,
                    _ => 3,
                };
                assert_eq!(app.selected_ids().len(), expected, "{action:?}");
            }
            ToggleVisible => {
                select(&mut app, "s");
                assert!(press(&mut app, row.chord));
                let id = app.wb.construction().id("s").unwrap();
                assert!(!app.wb.is_visible(id));
            }
            ToggleLabels => {
                select(&mut app, "s");
                let id = app.wb.construction().id("s").unwrap();
                let shown = |app: &App| app.wb.construction().drawing_style(id).show_label;
                let before = shown(&app);
                assert!(press(&mut app, row.chord));
                assert_ne!(shown(&app), before);
            }
            Action::Delete => {
                assert!(!press(&mut app, row.chord), "nothing is selected");
                select(&mut app, "s");
                assert!(press(&mut app, row.chord));
                assert!(app.wb.construction().id("s").is_none());
            }
            Leave => {
                app.select_tool(crate::tools::Tool::Segment);
                assert!(press(&mut app, row.chord));
                assert_eq!(app.tool.tool(), crate::tools::Tool::Move);
            }
            FocusInput => {
                assert!(press(&mut app, row.chord));
                assert!(app.focus_input);
            }
            NextAlgebraStyle => {
                for style in ["0", "1", "2", "3"] {
                    assert!(press(&mut app, row.chord));
                    assert_eq!(app.wb.option_value(Opt::AlgebraStyle), style);
                }
            }
            Recompute => {
                // a random slider takes a new value, with no step of its own
                let mut wb = Workbench::default();
                wb.load_bytes(RANDOM_SLIDER.as_bytes(), "random.ggb")
                    .unwrap();
                let mut app = App::new(wb, None);
                let value = |app: &App| {
                    let c = app.wb.construction();
                    c.value(c.id("a").unwrap())
                };
                let (before, depth) = (value(&app), app.wb.undo_depth());
                assert!((0..5).any(|_| press(&mut app, row.chord) && value(&app) != before));
                assert_eq!(app.wb.undo_depth(), depth);
            }
            DefaultSizes | LargerSizes | BlackWhite => {
                let a = app.wb.construction().id("A").unwrap();
                let s = app.wb.construction().id("s").unwrap();
                let value = |app: &App, id, field| app.wb.property_value(id, field);
                let (point, line) = (
                    value(&app, a, Field::PointSize),
                    value(&app, s, Field::Thickness),
                );
                let depth = app.wb.undo_depth().0;
                assert!(press(&mut app, row.chord));
                assert_eq!(app.wb.undo_depth().0, depth + 1, "one undo step");
                let bold = app.wb.option_value(crate::options::Opt::AxesBold);
                match action {
                    DefaultSizes => {
                        // 16 points to 12 crosses the border of 16: two less
                        assert_eq!(app.wb.font_size(), 12);
                        assert_eq!(bold, "false");
                        let shrunk = |old: &str| (old.parse::<i32>().unwrap() - 2).to_string();
                        assert_eq!(value(&app, a, Field::PointSize), shrunk(&point));
                        assert_eq!(value(&app, s, Field::Thickness), shrunk(&line));
                    }
                    LargerSizes => {
                        // 16 to 20 points crosses no border, 20 to 24 that of 22
                        assert_eq!(app.wb.font_size(), 20);
                        assert_eq!(bold, "true");
                        assert_eq!(value(&app, a, Field::PointSize), point);
                        assert!(press(&mut app, row.chord));
                        assert_eq!(app.wb.font_size(), 24);
                        let grown = |old: &str| (old.parse::<i32>().unwrap() + 2).to_string();
                        assert_eq!(value(&app, a, Field::PointSize), grown(&point));
                        assert_eq!(value(&app, s, Field::Thickness), grown(&line));
                    }
                    _ => {
                        assert_eq!(bold, "true");
                        assert_eq!(value(&app, s, Field::Color), "#000000");
                        app.wb.run_line("C = (5, 5)").unwrap();
                        let c = app.wb.construction().id("C").unwrap();
                        assert_eq!(value(&app, c, Field::Color), "#000000");
                    }
                }
            }
            Refresh => {
                let before = app.trace_erasures;
                assert!(press(&mut app, row.chord));
                assert_ne!(app.trace_erasures, before);
            }
            FocusNextPanel | FocusPreviousPanel => {
                // the algebra view and the graphics view: one press goes
                // to the other, a second one back
                assert_eq!(app.focused_panel(), crate::dock::GRAPHICS);
                assert!(press(&mut app, row.chord));
                assert_eq!(app.focused_panel(), crate::dock::ALGEBRA);
                assert!(app.focus_input);
                assert!(press(&mut app, row.chord));
                assert_eq!(app.focused_panel(), crate::dock::GRAPHICS);
                app.toggle_panel(crate::dock::GRAPHICS_2);
                assert!(press(&mut app, row.chord));
                let next = if action == FocusNextPanel {
                    crate::dock::ALGEBRA
                } else {
                    crate::dock::GRAPHICS_2
                };
                assert_eq!(app.focused_panel(), next);
            }
            OpenContextMenu => {
                assert!(press(&mut app, row.chord));
                assert!(app.context_menu_request);
            }
            SelectNext | SelectPrevious => {
                assert!(press(&mut app, row.chord));
                let label = if action == SelectNext { "A" } else { "b" };
                assert_eq!(app.selected_labels(), [label]);
            }
            InputDefinition => {
                select(&mut app, "s");
                assert!(press(&mut app, row.chord));
                assert_eq!(app.input, "s = Segment(A, B)");
                app.select_all(None);
                app.delete_selection();
                app.wb.run_line("C = (5, 6)").unwrap();
                app.wb.run_line("D = C + (1, 1)").unwrap();
                app.select_all(None);
                assert!(press(&mut app, row.chord));
                assert_eq!(app.input, "{(5, 6),C + (1, 1)}");
            }
            InputValue | InputLabel => {
                app.set_input_draft("2+".into());
                app.input_cursor = 2;
                select(&mut app, "A");
                assert!(press(&mut app, row.chord));
                let expected = if action == InputValue {
                    "2+ (1, 2) "
                } else {
                    "2+ A "
                };
                assert_eq!(app.input, expected);
                if action == InputValue {
                    // any object gives its value (`getValueForInputBar`)
                    app.set_input_draft(String::new());
                    app.input_cursor = 0;
                    app.wb.run_line("g = Line(A, B)").unwrap();
                    select(&mut app, "g");
                    assert!(press(&mut app, row.chord));
                    assert!(
                        app.input.contains('x') && app.input.contains('y'),
                        "{}",
                        app.input
                    );
                    app.set_input_draft(String::new());
                    app.input_cursor = 0;
                    select(&mut app, "s");
                    assert!(press(&mut app, row.chord));
                    assert!(app.input.trim().parse::<f64>().is_ok(), "{}", app.input);
                }
            }
            EditDefinition => {
                select(&mut app, "A");
                assert!(press(&mut app, row.chord));
                assert_eq!(app.input, "A = (1, 2)");
                // a dependent object opens the redefine dialog
                // (`AlgebraViewD.startEditItem`)
                select(&mut app, "s");
                assert!(press(&mut app, row.chord));
                assert_eq!(app.redefine.as_ref().unwrap().text, "Segment(A, B)");
                app.redefine = None;
                // a free number is edited in the input row
                app.wb.run_line("n = 7").unwrap();
                select(&mut app, "n");
                assert!(press(&mut app, row.chord));
                assert_eq!(app.input, "n = 7");
            }
            StandardView => {
                assert!(press(&mut app, row.chord));
                assert_eq!(app.view_request, Some(ViewRequest::Standard));
            }
            ZoomIn | ZoomOut => {
                assert!(press(&mut app, row.chord));
                assert_eq!(app.key_zoom.unwrap() > 1.0, action == ZoomIn);
            }
            TogglePanel(panel) => {
                let shown = app.shows_panel(panel);
                assert!(press(&mut app, row.chord));
                assert_eq!(app.shows_panel(panel), !shown);
                assert!(press(&mut app, row.chord));
                assert_eq!(app.shows_panel(panel), shown);
            }
            NewWindow | CloseAll => {
                assert!(press(&mut app, row.chord));
                let wanted = match action {
                    NewWindow => Request::NewWindow,
                    _ => Request::CloseAll,
                };
                assert_eq!(app.files.requests, [wanted]);
            }
            OpenFile | NextFile | CloseWindow => {
                let wanted = match action {
                    OpenFile => Next::AskForFiles,
                    NextFile => Next::NextInFolder,
                    _ => Next::Close,
                };
                assert!(press(&mut app, row.chord));
                assert_eq!(app.files.due.take(), Some(wanted.clone()));
                app.document_loaded(None);
                app.track_changes();
                app.wb.run_line("C = (0, 0)").unwrap();
                assert!(press(&mut app, row.chord));
                assert_eq!(app.files.question(), Some(&wanted), "unsaved changes");
                app.files.other_windows = 1;
                assert_eq!(press(&mut app, row.chord), action != NextFile);
                assert!(app.files.requests.is_empty());
            }
            // The window runs them (`ui_tests`).
            Save | CopyBase64 => {
                assert_eq!(super::action(row.chord, false), Some(action));
                assert!(!press(&mut app, row.chord));
            }
            ToggleSelectionAllowed => {
                let s = app.wb.construction().id("s").unwrap();
                assert!(press(&mut app, row.chord));
                assert!(!app.wb.selection_allowed(s));
                assert!(press(&mut app, row.chord));
                assert!(app.wb.selection_allowed(s));
                assert!(!app.wb.can_undo());
            }
            PanView | StretchView => {
                assert!(press(&mut app, row.chord));
                assert!(app.key_view.take().is_some());
                select(&mut app, "A");
                assert!(!press(&mut app, row.chord), "an object is selected");
            }
            Duplicate => unreachable!("no key"),
        }
    }
}

#[test]
fn the_rows_of_the_edit_menu_are_enabled_as_in_the_reference() {
    let mut app = app();
    let enabled = |app: &App| -> Vec<Action> {
        EDIT_MENU
            .iter()
            .flatten()
            .map(|&(action, _)| action)
            .filter(|&action| app.action_enabled(action))
            .collect()
    };
    // `EditMenuD.updateItems` leaves Graphics View to Clipboard enabled
    assert_eq!(enabled(&app), [CopyView, Properties, SelectAll]);
    select(&mut app, "s");
    let selected = [
        Copy,
        CopyView,
        Properties,
        SelectAll,
        SelectCurrentLayer,
        SelectDescendants,
        SelectAncestors,
        InvertSelection,
        ToggleVisible,
        ToggleLabels,
        Action::Delete,
    ];
    assert_eq!(enabled(&app), selected);
    app.copy_selection();
    app.delete_selection();
    assert_eq!(
        enabled(&app),
        [Undo, Paste, CopyView, Properties, SelectAll]
    );
    let empty = App::new(Workbench::default(), None);
    assert_eq!(enabled(&empty), [CopyView]);
    // Every row's keys are a shortcut of the same action.
    for (action, chord) in EDIT_MENU.iter().flatten() {
        assert_eq!(super::action(*chord, true), Some(*action));
    }
}

#[test]
fn keys_move_and_stretch_the_view() {
    let apply = |chord: Chord| {
        let mut cam = Camera::uniform(1.0, 2.0, 50.0);
        let view = KeyView::of(chord).unwrap();
        view.apply(&mut cam, (810.0, 620.0), ScaleLimits::REFERENCE);
        cam
    };
    let origin = |cam: &Camera| cam.transform(810.0, 620.0).world_to_screen(0.0, 0.0);
    let start = origin(&Camera::uniform(1.0, 2.0, 50.0));
    let key = Chord::plain;
    for (chord, dx, dy) in [
        (key(Up), 0.0, -6.0),
        (key(Down), 0.0, 6.0),
        (key(Left), -8.0, 0.0),
        (key(Right), 8.0, 0.0),
        (key(Right).alt(), 81.0, 0.0),
        (key(PageUp), 0.0, 620.0),
        (key(PageDown), 0.0, -620.0),
        (key(PageUp).shift(), 0.0, 62.0),
        (key(Insert), 620.0, 0.0),
        (key(Home), -620.0, 0.0),
    ] {
        let at = origin(&apply(chord));
        assert!(
            (at.0 - start.0 - dx).abs() < 1e-9,
            "{chord:?} {at:?} {start:?}"
        );
        assert!(
            (at.1 - start.1 - dy).abs() < 1e-9,
            "{chord:?} {at:?} {start:?}"
        );
    }
    for (chord, x, y) in [
        (key(Up).shift(), 50.0, 50.0 / 0.9),
        (key(Down).shift(), 50.0, 45.0),
        (key(Left).shift(), 45.0, 50.0),
        (key(Right).shift(), 50.0 / 0.9, 50.0),
    ] {
        let cam = apply(chord);
        assert!((cam.xscale - x).abs() < 1e-9 && (cam.yscale - y).abs() < 1e-9);
        let at = origin(&cam);
        assert!((at.0 - start.0).abs() < 1e-9 && (at.1 - start.1).abs() < 1e-9);
    }
}

#[test]
fn chords_are_written_for_the_platform() {
    assert_eq!(Chord::ctrl('J').shift().text(false), "Ctrl+Shift+J");
    assert_eq!(Chord::ctrl('J').shift().text(true), "Cmd+Shift+J");
    assert_eq!(Chord::plain(Key::Delete).text(false), "Del");
    assert_eq!(Chord::plain(F(3)).text(false), "F3");
}

/// Ctrl+Shift+D (`GlobalKeyDispatcher`): the widgets, the free numbers and
/// the unfixed points stay selectable; the sliders are fixed meanwhile.
#[test]
fn selection_allowed_for_every_object_spares_the_widgets_and_free_points() {
    let mut app = app();
    for line in ["a = Slider(0, 5)", "C = (5, 5)", "t = Text(\"x\")"] {
        app.wb.run_line(line).unwrap();
    }
    app.wb
        .edit_property(&["C".to_owned()], Field::Fixed, "true", None)
        .unwrap();
    let depth = app.wb.undo_depth();
    let allowed = |app: &App, label: &str| {
        let id = app.wb.construction().id(label).unwrap();
        app.wb.selection_allowed(id)
    };
    let slider_fixed = |app: &App| {
        let id = app.wb.construction().id("a").unwrap();
        app.wb.property_value(id, Field::SliderFixed)
    };
    assert!(press(&mut app, Chord::ctrl('D').shift()));
    for (label, stays) in [
        ("A", true),
        ("b", true),
        ("a", true),
        ("s", false),
        ("C", false),
        ("t", false),
    ] {
        assert_eq!(allowed(&app, label), stays, "{label}");
    }
    assert_eq!(slider_fixed(&app), "true");
    assert!(press(&mut app, Chord::ctrl('D').shift()));
    for label in ["s", "C", "t"] {
        assert!(allowed(&app, label), "{label}");
    }
    assert_eq!(slider_fixed(&app), "false");
    assert_eq!(app.wb.undo_depth(), depth, "no undo point");
}
