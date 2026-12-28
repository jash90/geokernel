//! The construction protocol: the table, the steps, breakpoints and moving
//! rows, with undo and after opening the file again.

use crate::headless::{self, Headless, Profile, Widget, DT};
use crate::workbench::Workbench;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use geo_app_core::protocol::Column;
use geo_kernel::Id;

const SCRIPT: &str = "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\ns = Segment(A, B)\nM = Midpoint(A, C)\n";
const TITLE: &str = "Protokół konstrukcji";
const FIRST: &str = "Pierwszy krok";
const PREVIOUS: &str = "Poprzedni krok";
const NEXT: &str = "Następny krok";
const LAST: &str = "Ostatni krok";
const PLAY: &str = "Odtwórz kroki";
const PAUSE: &str = "Zatrzymaj odtwarzanie kroków";
const BAR: &str = "Nawigacja po krokach";

fn window(wb: Workbench) -> Headless {
    let mut h = Headless::new(wb, None, Profile::Desktop, (1600.0, 800.0), 1.0);
    frames(&mut h, 3);
    h
}

fn opened() -> Headless {
    let mut h = window(Workbench::from_script(SCRIPT).unwrap());
    menu(&mut h, TITLE);
    assert!(h.app.protocol_open());
    h
}

fn frames(h: &mut Headless, n: usize) {
    for _ in 0..n {
        h.frame(DT, Vec::new());
    }
}

fn find(h: &Headless, label: &str) -> Option<Widget> {
    let mut found = h.widgets().into_iter();
    found.find(|w| w.visible && w.label == label)
}

fn place(h: &Headless, label: &str) -> Pos2 {
    let widget = find(h, label).unwrap_or_else(|| panic!("no widget named {label:?}"));
    assert!(widget.enabled, "{label:?} is off");
    widget.rect.center()
}

fn button(h: &mut Headless, at: Pos2, pressed: bool) {
    let press = headless::press(at, PointerButton::Primary, pressed);
    h.frame(DT, vec![Event::PointerMoved(at), press]);
}

fn click_at(h: &mut Headless, at: Pos2) {
    button(h, at, true);
    button(h, at, false);
    frames(h, 2);
}

fn click(h: &mut Headless, label: &str) {
    let at = place(h, label);
    click_at(h, at);
}

fn double_click(h: &mut Headless, at: Pos2) {
    // Clicks before would make it a triple click.
    frames(h, 60);
    for pressed in [true, false, true, false] {
        button(h, at, pressed);
    }
    frames(h, 2);
}

fn menu(h: &mut Headless, entry: &str) {
    click(h, "Menu");
    click(h, entry);
    frames(h, 30);
}

fn key(h: &mut Headless, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.frame(DT, vec![headless::key(key, pressed, modifiers)]);
    }
    frames(h, 2);
}

fn id(h: &Headless, label: &str) -> Id {
    h.app.wb.construction().id(label).unwrap()
}

fn step(h: &Headless) -> i32 {
    h.app.wb.construction_step()
}

/// What the navigation bar says.
fn numbers(h: &Headless) -> (usize, usize) {
    let rows = &h.app.protocol.rows;
    (rows.current_number(&h.app.wb), rows.last_number())
}

fn order(h: &Headless) -> String {
    let c = h.app.wb.construction();
    let labels: Vec<&str> = c.protocol_elements().map(|id| c.label(id)).collect();
    labels.join(" ")
}

/// Saves the document and opens it in a new window.
fn reopened(h: &Headless) -> Headless {
    let bytes = h.app.wb.export_ggb(None).unwrap();
    let mut wb = Workbench::default();
    wb.load_bytes(&bytes, "saved.ggb").unwrap();
    window(wb)
}

#[test]
fn the_menu_opens_the_protocol_and_the_algebra_view_again() {
    let mut h = opened();
    for label in ["A", "B", "C", "s", "M", "Przenieś: M", FIRST] {
        assert!(find(&h, label).is_some(), "{label}");
    }
    menu(&mut h, "Widok algebry");
    assert!(!h.app.protocol_open());
    assert!(find(&h, FIRST).is_none());
    // The other views take the place of the protocol.
    menu(&mut h, TITLE);
    menu(&mut h, "Arkusz kalkulacyjny");
    assert!(h.app.show_spreadsheet && !h.app.protocol_open());
    menu(&mut h, TITLE);
    menu(&mut h, "Widok CAS");
    assert!(h.app.show_cas && !h.app.protocol_open());
}

#[test]
fn the_buttons_go_through_the_steps() {
    let mut h = opened();
    for (button, want) in [
        (FIRST, 0),
        (NEXT, 1),
        (NEXT, 2),
        (PREVIOUS, 1),
        (LAST, 4),
        (NEXT, 4),
        (FIRST, 0),
        (PREVIOUS, -1),
    ] {
        click(&mut h, button);
        assert_eq!(step(&h), want, "{button}");
        assert_eq!(numbers(&h), ((want + 1) as usize, 5), "{button}");
    }
    assert_eq!(h.app.wb.undo_depth(), (0, 0));
    menu(&mut h, "Widok algebry");
    assert_eq!(step(&h), 4, "closing shows the whole construction");
}

#[test]
fn an_object_after_the_step_is_neither_drawn_nor_picked() {
    let mut h = opened();
    let at = h.world_to_screen(0.0, 3.0).unwrap();
    let shapes = |h: &mut Headless| {
        frames(h, 3);
        h.frame_stats().shapes.shapes
    };
    let whole = shapes(&mut h);
    click(&mut h, FIRST);
    click(&mut h, NEXT);
    assert!(shapes(&mut h) < whole);
    click_at(&mut h, at);
    assert_eq!(h.app.wb.selected, Some(id(&h, "yAxis")));
    let hidden = shapes(&mut h);
    h.app.select_tool(crate::tools::Tool::ShowHide);
    h.app.hovered = None;
    let ghosts = shapes(&mut h);
    assert!(
        ghosts < whole,
        "{ghosts} of {whole}, {hidden} without the tool"
    );
    click_at(&mut h, at);
    click(&mut h, LAST);
    assert!(
        h.app.wb.is_visible(id(&h, "C")),
        "the tool did not reach it"
    );
    h.app.select_tool(crate::tools::Tool::Move);
    click_at(&mut h, at);
    assert_eq!(h.app.wb.selected, Some(id(&h, "C")));
    // Going back drops the selection of what is hidden.
    click(&mut h, FIRST);
    assert_eq!(h.app.wb.selected, None);
}

#[test]
fn the_algebra_list_ends_at_the_step() {
    let mut h = window(Workbench::from_script(SCRIPT).unwrap());
    menu(&mut h, BAR);
    let rows = |h: &Headless| {
        let named = h.widgets().into_iter().filter_map(|w| w.object);
        named.collect::<std::collections::BTreeSet<_>>().len()
    };
    assert_eq!(rows(&h), 5);
    click(&mut h, FIRST);
    assert_eq!(rows(&h), 1);
    click(&mut h, NEXT);
    assert_eq!(rows(&h), 2);
    // Taking the bar away shows everything.
    menu(&mut h, BAR);
    assert_eq!((rows(&h), step(&h)), (5, 4));
}

#[test]
fn the_keys_of_the_table_follow_the_reference() {
    let mut h = opened();
    let plain = Modifiers::NONE;
    for (pressed, want) in [
        (Key::Home, -1),
        (Key::ArrowDown, 0),
        (Key::ArrowLeft, 1),
        (Key::ArrowUp, 0),
        (Key::End, 4),
        (Key::ArrowRight, 3),
        (Key::PageUp, -1),
        (Key::PageDown, 4),
    ] {
        key(&mut h, pressed, plain);
        assert_eq!(step(&h), want, "{pressed:?}");
    }
    key(&mut h, Key::ArrowUp, plain);
    key(&mut h, Key::Delete, plain);
    assert_eq!(order(&h), "A B C M");
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(order(&h), "A B C s M");
    assert_eq!(step(&h), 4);
    // Every button is reached with Tab.
    let mut reached = Vec::new();
    for _ in 0..40 {
        key(&mut h, Key::Tab, plain);
        if let Some(focused) = h.ctx().memory(|m| m.focused()) {
            reached.push(focused);
        }
    }
    let reached: std::collections::HashSet<_> = reached.into_iter().collect();
    assert!(reached.len() > 12, "{}", reached.len());
}

#[test]
fn a_double_click_goes_to_the_row_and_to_the_start() {
    let mut h = opened();
    let row = place(&h, "B");
    double_click(&mut h, row);
    assert_eq!(step(&h), 1);
    assert_eq!(numbers(&h), (2, 5));
    let header = place(&h, "Nagłówek protokołu");
    double_click(&mut h, header);
    assert_eq!(step(&h), -1);
    let row = place(&h, "C");
    double_click(&mut h, row);
    assert_eq!(step(&h), 2, "a row past the step can be chosen");
}

#[test]
fn the_tool_column_is_controlled_by_the_saved_column_setting() {
    let mut h = opened();
    let column = Column::ToolIcon;
    let shown = |wb: &Workbench| wb.protocol_columns()[column as usize];
    let was = shown(&h.app.wb);
    click(&mut h, "Kolumny");
    click(&mut h, column.caption());
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(shown(&h.app.wb), !was);
    assert_eq!(shown(&reopened(&h).app.wb), !was);

    let directory =
        std::env::temp_dir().join(format!("geokernel-protocol-tools-{}", std::process::id()));
    let store = geo_app_core::preferences::Store::new(&directory);
    store.save(&h.app.wb.preferences()).unwrap();
    let mut fresh = Workbench::default();
    fresh.set_preferences(store.load());
    fresh.take_preferred_options();
    assert_eq!(shown(&fresh), !was);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn breakpoints_are_toggled_undone_filtered_and_saved() {
    let mut h = opened();
    let column = Column::Breakpoint;
    click(&mut h, "Kolumny");
    click(&mut h, column.caption());
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(h.app.wb.protocol_columns()[column as usize]);
    for label in ["B", "s"] {
        let wide = format!("Punkt zatrzymania: {label}");
        if find(&h, &wide).is_none() {
            // The column may lie beyond the edge of the panel.
            let at = place(&h, "M");
            h.frame(
                DT,
                vec![
                    Event::PointerMoved(at),
                    Event::MouseWheel {
                        unit: eframe::egui::MouseWheelUnit::Point,
                        delta: eframe::egui::vec2(-2000.0, 0.0),
                        phase: eframe::egui::TouchPhase::Move,
                        modifiers: Modifiers::NONE,
                        source: eframe::egui::MouseWheelSource::Wheel,
                    },
                ],
            );
            frames(&mut h, 30);
        }
        click(&mut h, &wide);
        assert!(h.app.wb.is_breakpoint(id(&h, label)));
    }
    // A breakpoint stores no undo step, as in the reference.
    assert_eq!(h.app.wb.undo_depth(), (0, 0));
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert!(h.app.wb.is_breakpoint(id(&h, "s")));

    click(&mut h, "Opcje");
    click(&mut h, "Tylko punkty zatrzymania");
    key(&mut h, Key::Escape, Modifiers::NONE);
    let check = |h: &mut Headless| {
        assert!(find(h, "A").is_none() && find(h, "s").is_some());
        click(h, FIRST);
        assert_eq!(step(h), 1);
        assert_eq!(numbers(h), (1, 2));
        click(h, NEXT);
        assert_eq!(step(h), 3);
    };
    check(&mut h);
    check(&mut reopened(&h));
}

#[test]
fn protocol_columns_can_be_resized_and_reordered_in_the_window() {
    let mut h = opened();
    let number = |h: &Headless| find(h, "Przenieś: A").unwrap().rect;
    let drag = |h: &mut Headless, from: Pos2, distance: f32| {
        button(h, from, true);
        for k in 1..=4 {
            let at = Pos2::new(from.x + distance * k as f32 / 4.0, from.y);
            h.frame(DT, vec![Event::PointerMoved(at)]);
        }
        button(h, Pos2::new(from.x + distance, from.y), false);
        frames(h, 2);
    };

    let original = number(&h);
    let y = place(&h, "Nagłówek protokołu").y;
    drag(&mut h, Pos2::new(original.right(), y), 30.0);
    let resized = number(&h);
    assert!(
        resized.width() > original.width(),
        "{original:?} to {resized:?}"
    );
    drag(&mut h, Pos2::new(resized.center().x, y), 120.0);
    let reordered = number(&h);
    assert!(reordered.left() > resized.left());
    assert_eq!(reordered.width(), resized.width());

    let reopened = number(&reopened(&h));
    assert_eq!(reopened, original);
}

#[test]
fn a_row_is_dragged_within_its_range_undone_and_saved() {
    let mut h = opened();
    let drag = |h: &mut Headless, from: &str, to: &str| {
        let start = place(h, from);
        let end = place(h, to);
        button(h, start, true);
        for k in 1..=4 {
            let at = start + (Pos2::new(start.x, end.y) - start) * (k as f32 / 4.0);
            h.frame(DT, vec![Event::PointerMoved(at)]);
        }
        button(h, Pos2::new(start.x, end.y), false);
        frames(h, 2);
    };
    drag(&mut h, "Przenieś: M", "B");
    assert_eq!(order(&h), "A B C s M", "M reads C");
    assert_eq!(h.app.wb.undo_depth(), (0, 0));
    drag(&mut h, "s", "C");
    assert_eq!(order(&h), "A B s C M");
    assert_eq!(step(&h), 4);
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(order(&h), "A B C s M");
    key(&mut h, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(order(&h), "A B s C M");
    let again = reopened(&h);
    assert_eq!(order(&again), "A B s C M");
    assert!(again.app.protocol_open(), "the file shows the protocol");
    // The keyboard moves the selected row.
    click(&mut h, "s");
    key(&mut h, Key::ArrowDown, Modifiers::ALT);
    assert_eq!(order(&h), "A B C s M");
    key(&mut h, Key::ArrowUp, Modifiers::ALT);
    key(&mut h, Key::ArrowUp, Modifiers::ALT);
    assert_eq!(order(&h), "A B s C M", "s reads B");
}

#[test]
fn the_steps_are_played_at_the_delay_and_stop_at_the_end() {
    let mut h = opened();
    h.app.set_play_delay(0.5);
    click(&mut h, PLAY);
    assert_eq!(step(&h), 0, "the last step plays from the start");
    assert!(find(&h, NEXT).is_some_and(|w| !w.enabled));
    let mut seen = vec![step(&h)];
    let mut times = vec![h.time()];
    for _ in 0..200 {
        let repaint = h.frame(DT, Vec::new());
        if step(&h) != *seen.last().unwrap() {
            seen.push(step(&h));
            times.push(h.time());
        } else if h.app.protocol.playing.is_some() {
            assert_ne!(repaint, headless::Repaint::None);
        }
    }
    assert_eq!(seen, [0, 1, 2, 3, 4]);
    for pair in times.windows(2).skip(1) {
        assert!((pair[1] - pair[0] - 0.5).abs() < 2.0 * DT, "{times:?}");
    }
    assert!(h.app.protocol.playing.is_none());
    assert!(find(&h, NEXT).is_some_and(|w| w.enabled));

    click(&mut h, PLAY);
    frames(&mut h, 40);
    assert_eq!(step(&h), 1);
    click(&mut h, PAUSE);
    frames(&mut h, 100);
    assert_eq!(step(&h), 1, "paused");
    // It goes on from here, and ends when the protocol is closed.
    click(&mut h, PLAY);
    frames(&mut h, 40);
    assert_eq!(step(&h), 2);
    h.app.show_protocol(false);
    frames(&mut h, 100);
    assert_eq!(step(&h), 4);
    assert!(h.app.protocol.playing.is_none());
}

#[test]
fn the_bar_under_the_drawing_is_saved_with_its_step() {
    let mut h = window(Workbench::from_script(SCRIPT).unwrap());
    let before = h.graphics();
    menu(&mut h, BAR);
    assert!(h.app.navigation_bar());
    assert!(h.graphics().height() < before.height());
    click(&mut h, FIRST);
    click(&mut h, NEXT);
    h.app.set_play_delay(0.75);
    let mut again = reopened(&h);
    assert!(again.app.navigation_bar() && !again.app.protocol_open());
    assert_eq!(step(&again), 1);
    assert_eq!(again.app.play_delay(), 0.75);
    assert_eq!(numbers(&again), (2, 5));
    click(&mut again, "Pokaż protokół konstrukcji");
    assert!(again.app.protocol_open());
    again.app.show_protocol(false);
    assert_eq!(step(&again), 1, "the bar stays");
}

#[test]
fn a_file_dropped_on_the_window_opens_with_its_protocol() {
    let mut saved = opened();
    saved.app.show_navigation_bar(true);
    click(&mut saved, FIRST);
    let directory = std::env::temp_dir();
    let path = directory.join(format!("geokernel-protocol-{}.ggb", std::process::id()));
    std::fs::write(&path, saved.app.wb.export_ggb(None).unwrap()).unwrap();
    let mut h = window(Workbench::from_script("Z = (1, 1)\n").unwrap());
    h.app.show_protocol(true);
    h.app.set_play_delay(0.25);
    frames(&mut h, 3);
    click(&mut h, PLAY);
    h.drop_files(DT, vec![path.clone()]);
    frames(&mut h, 60);
    let _ = std::fs::remove_file(path);
    assert!(h.app.protocol_open() && h.app.navigation_bar());
    assert!(h.app.protocol.playing.is_none());
    assert_eq!((step(&h), numbers(&h)), (0, (1, 5)));
    assert!(find(&h, "M").is_some());
    // A file without settings closes it.
    let mut h = opened();
    let path = directory.join(format!("geokernel-protocol-{}.geo", std::process::id()));
    std::fs::write(&path, "Z = (1, 1)\n").unwrap();
    h.drop_files(DT, vec![path.clone()]);
    frames(&mut h, 3);
    let _ = std::fs::remove_file(path);
    assert!(!h.app.protocol_open());
    assert_eq!(order(&h), "Z");
}

#[test]
fn a_caption_is_edited_in_its_cell() {
    let mut h = opened();
    // Leave only the columns that fit next to each other.
    for column in [Column::Description, Column::Value] {
        h.app.wb.show_protocol_column(column as usize, false);
    }
    frames(&mut h, 3);
    let row = find(&h, "B").unwrap().rect;
    // Number and name come before the caption.
    let cell = Pos2::new(row.left() + 40.0 + 110.0 + 40.0, row.center().y);
    double_click(&mut h, cell);
    assert_eq!(step(&h), 4, "no step");
    h.frame(DT, vec![Event::Text("koniec".into())]);
    key(&mut h, Key::Enter, Modifiers::NONE);
    let caption = |h: &Headless| geo_app_core::protocol::caption(&h.app.wb, id(h, "B"));
    assert_eq!(caption(&h), "koniec");
    assert_eq!(caption(&reopened(&h)), "koniec");
    double_click(&mut h, cell);
    h.frame(DT, vec![Event::Text("x".into())]);
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(caption(&h), "koniec", "Escape leaves it");
    assert!(h.app.undo());
    assert_eq!(caption(&h), "");
}

#[test]
fn a_tool_in_use_ends_with_a_change_of_the_step() {
    let mut h = opened();
    h.app.select_tool(crate::tools::Tool::Line);
    let at = h.world_to_screen(2.0, 2.0).unwrap();
    click_at(&mut h, at);
    assert_eq!(order(&h), "A B C s M D");
    click(&mut h, FIRST);
    assert_eq!((order(&h).as_str(), step(&h)), ("A B C s M", 0));
    assert_eq!(h.app.wb.undo_depth(), (0, 0));
    // What is made at a step belongs there.
    h.app.select_tool(crate::tools::Tool::Point);
    click_at(&mut h, at);
    assert_eq!((order(&h).as_str(), step(&h)), ("A D B C s M", 1));
    click(&mut h, LAST);
    assert_eq!(order(&h), "A D B C s M");
}

#[test]
fn the_buttons_of_the_bar_mark_the_document() {
    // `OptionsEuclidianD.showConsProtNavigationPlayAction` and
    // `showConsProtNavigationOpenProtAction` call `setUnsaved`.
    let mut h = opened();
    let bar = |h: &Headless| {
        let bar = h.app.wb.protocol_settings().navigation.clone();
        let bar = bar.unwrap_or_default();
        (bar.play_button, bar.protocol_button)
    };
    let (play, protocol) = bar(&h);
    let file = std::path::Path::new("never-written.ggb");
    for caption in [
        "Przycisk odtwarzania",
        "Przycisk protokołu na pasku pod rysunkiem",
    ] {
        h.app.document_saved(file);
        frames(&mut h, 2);
        assert!(h.app.is_saved(), "before {caption:?}");
        click(&mut h, "Opcje");
        click(&mut h, caption);
        frames(&mut h, 2);
        assert!(!h.app.is_saved(), "{caption:?}");
        key(&mut h, Key::Escape, Modifiers::NONE);
    }
    assert_eq!(bar(&h), (!play, !protocol));
}
