//! The clipboard, the Edit menu and the keys of the window, with the events
//! the platform sends.

use super::*;
use egui::Key;

const SCRIPT: &str = "A = (1, 1)\nB = (3, 1)\ns = Segment(A, B)\nC = (-2, 2)";

fn select(h: &mut Harness<'_, App>, labels: &[&str]) {
    let app = h.state_mut();
    app.select_only(None);
    for label in labels {
        let id = app.wb.construction().id(label).unwrap();
        app.select_algebra_object(id, true);
    }
}

fn send(h: &mut Harness<'_, App>, event: Event) {
    h.input_mut().events.push(event);
    h.run();
}

fn press(h: &mut Harness<'_, App>, modifiers: Modifiers, key: Key) {
    for pressed in [true, false] {
        h.input_mut().events.push(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
        h.run();
    }
    h.run();
}

#[test]
fn the_clipboard_events_of_the_platform_copy_cut_and_paste() {
    let mut h = harness(SCRIPT);
    send(&mut h, Event::Paste("other text".into()));
    assert_eq!(labels(&h).len(), 4, "nothing was copied");
    select(&mut h, &["C", "s"]);
    send(&mut h, Event::Copy);
    assert_eq!(labels(&h).len(), 4);
    send(&mut h, Event::Paste("other text".into()));
    assert_eq!(
        labels(&h)[4..],
        ["A_{1}", "B_{1}", "s_{1}", "C_{1}"],
        "{:?}",
        labels(&h)
    );
    assert!(!h.state().has_selection());
    select(&mut h, &["s_{1}"]);
    send(&mut h, Event::Cut);
    assert_eq!(labels(&h)[4..], ["C_{1}"]);
    for _ in 0..2 {
        assert!(h.state_mut().undo());
    }
    assert_eq!(labels(&h).len(), 4);
    assert!(!h.state().wb.can_undo());
}

/// A platform whose clipboard is empty sends no paste event, so a copy
/// leaves a text there.
#[test]
fn a_copy_puts_the_definitions_on_the_clipboard_of_the_platform() {
    let mut h = harness(SCRIPT);
    select(&mut h, &["s"]);
    h.input_mut().events.push(Event::Copy);
    h.step();
    let copied = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        });
    assert_eq!(
        copied.as_deref(),
        Some("s = Segment(A, B)\nA = (1, 1)\nB = (3, 1)\n")
    );
}

#[test]
fn a_text_field_keeps_its_clipboard_and_its_keys() {
    let mut h = harness(SCRIPT);
    select(&mut h, &["s"]);
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.ctx.egui_wants_keyboard_input(), "Enter focuses the input");
    send(&mut h, Event::Paste("1+2".into()));
    assert_eq!(h.state().input, "1+2");
    send(&mut h, Event::Copy);
    send(&mut h, Event::Cut);
    press(&mut h, Modifiers::NONE, Key::Delete);
    press(&mut h, Modifiers::NONE, Key::Backspace);
    assert!(h.state().clipboard.is_none());
    assert_eq!(labels(&h).len(), 4);
}

#[test]
fn keys_select_hide_and_delete() {
    let mut h = harness(SCRIPT);
    press(&mut h, Modifiers::COMMAND, Key::A);
    assert_eq!(h.state().selected_ids().len(), 4);
    press(&mut h, Modifiers::COMMAND, Key::I);
    assert!(!h.state().has_selection());
    select(&mut h, &["s"]);
    press(&mut h, Modifiers::COMMAND, Key::J);
    assert_eq!(h.state().selected_ids().len(), 3);
    press(&mut h, Modifiers::COMMAND, Key::G);
    let hidden = |h: &Harness<'_, App>| {
        let w = &h.state().wb;
        w.object_ids().filter(|&id| !w.is_visible(id)).count()
    };
    assert_eq!(hidden(&h), 3);
    send(&mut h, Event::Text("/".into()));
    assert_eq!(hidden(&h), 0);
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(labels(&h), ["C"]);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(labels(&h).len(), 4);
    press(&mut h, Modifiers::COMMAND, Key::Y);
    assert_eq!(labels(&h), ["C"]);
    press(&mut h, Modifiers::COMMAND, Key::S);
    assert!(h.state().save_path.is_some());
}

#[test]
fn the_arrow_keys_move_the_view_when_nothing_is_selected() {
    let mut h = harness(SCRIPT);
    let start = h.state().camera.unwrap();
    press(&mut h, Modifiers::NONE, Key::ArrowRight);
    let moved = h.state().camera.unwrap();
    assert!(moved.cx < start.cx && moved.cy == start.cy);
    press(&mut h, Modifiers::SHIFT, Key::ArrowDown);
    let stretched = h.state().camera.unwrap();
    assert!((stretched.yscale - 45.0).abs() < 1e-9 && stretched.xscale == moved.xscale);
    select(&mut h, &["A"]);
    press(&mut h, Modifiers::NONE, Key::ArrowRight);
    assert_eq!(h.state().camera.unwrap(), stretched);
}

#[test]
fn tab_walks_the_objects_and_then_the_buttons() {
    let mut h = harness(SCRIPT);
    for label in ["A", "B", "s", "C"] {
        press(&mut h, Modifiers::NONE, Key::Tab);
        assert_eq!(h.state().selected_labels(), [label]);
        assert!(h.ctx.memory(|m| m.focused()).is_none());
    }
    press(&mut h, Modifiers::NONE, Key::Tab);
    assert!(!h.state().has_selection());
    assert!(h.ctx.memory(|m| m.focused()).is_some());
}

#[test]
fn the_spreadsheet_keeps_the_clipboard_while_it_was_pressed_last() {
    let mut h = harness(SCRIPT);
    select(&mut h, &["s"]);
    h.state_mut().show_spreadsheet = true;
    h.state_mut().spreadsheet_focus = true;
    send(&mut h, Event::Copy);
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert!(h.state().clipboard.is_none());
    assert_eq!(labels(&h).len(), 4);
    // A press in the graphics view leaves the cell.
    click(&mut h, world(2.0, 1.0));
    select(&mut h, &["s"]);
    send(&mut h, Event::Copy);
    assert!(h.state().clipboard.is_some());
}

#[test]
fn the_edit_menu_runs_its_rows() {
    let mut h = harness(SCRIPT);
    let open = |h: &mut Harness<'_, App>| {
        h.get_by_label("Menu").click();
        h.run();
        h.get_by_label_contains("Edycja").click();
        h.run();
    };
    open(&mut h);
    h.get_by_label_contains("Zaznacz wszystko").click();
    h.run();
    assert_eq!(h.state().selected_ids().len(), 4);
    open(&mut h);
    h.get_by_label_contains("Kopiuj").click();
    h.run();
    open(&mut h);
    h.get_by_label_contains("Wklej").click();
    h.run();
    assert_eq!(labels(&h).len(), 8);
}

/// Every selected object is highlighted, not only the one selected last.
#[test]
fn the_whole_selection_is_highlighted() {
    let mut h = harness(SCRIPT);
    let shapes = |h: &Harness<'_, App>| h.output().shapes.len();
    h.run();
    let none = shapes(&h);
    select(&mut h, &["C"]);
    h.run();
    let one = shapes(&h);
    select(&mut h, &["A", "B", "C"]);
    h.run();
    let three = shapes(&h);
    assert!(none < one && one < three, "{none} {one} {three}");
}
