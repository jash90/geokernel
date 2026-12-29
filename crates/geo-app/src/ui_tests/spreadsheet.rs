use crate::headless::{self, Headless, Profile, Widget, DT};
use crate::workbench::Workbench;
use eframe::egui::{Event, Key, Modifiers, PointerButton, TouchPhase};
use geo_app_core::spreadsheet::Analysis;
use geo_kernel::spreadsheet::Address;

const ANALYZE: &str = "Analiza jednej zmiennej";
const EXTEND: &str = "Zaznacz zakres";
const CLOSE: &str = "Zamknij podsumowanie";

fn sheet(profile: Profile, size: (f32, f32)) -> Headless {
    let wb = Workbench::from_script("A1 = 1\nA2 = 3\nA3 = 5").unwrap();
    let mut window = Headless::new(wb, None, profile, size, 1.0);
    window.app.show_spreadsheet = true;
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
    window
}

fn widget(window: &Headless, label: &str) -> Widget {
    window
        .widgets()
        .into_iter()
        .find(|w| w.visible && w.enabled && w.label == label)
        .unwrap_or_else(|| panic!("no visible and enabled widget named {label:?}"))
}

fn activate(window: &mut Headless, label: &str) {
    let position = widget(window, label).rect.center();
    if window.profile() == Profile::Touch {
        for phase in [TouchPhase::Start, TouchPhase::End] {
            let events = window.touch(1, phase, position);
            window.frame(DT, events);
        }
    } else {
        window.frame(
            DT,
            vec![
                Event::PointerMoved(position),
                headless::press(position, PointerButton::Primary, true),
            ],
        );
        window.frame(
            DT,
            vec![headless::press(position, PointerButton::Primary, false)],
        );
    }
    window.frame(DT, Vec::new());
}

fn press_key(window: &mut Headless, key: Key) {
    for pressed in [true, false] {
        window.frame(DT, vec![headless::key(key, pressed, Modifiers::NONE)]);
    }
}

fn analysis(window: &Headless) -> &Analysis {
    window
        .app
        .spreadsheet_analysis
        .as_ref()
        .unwrap()
        .as_ref()
        .unwrap()
}

#[test]
fn a_hidden_formula_bar_edits_cells_in_place_and_survives_reopen() {
    let mut window = sheet(Profile::Desktop, (1000.0, 800.0));
    let no_editor = |window: &Headless| {
        !window
            .widgets()
            .iter()
            .any(|w| w.visible && w.label == "Wartość lub formuła")
    };
    assert!(no_editor(&window));
    activate(&mut window, "A1");
    let cell = widget(&window, "A1").rect;
    press_key(&mut window, Key::F2);
    let editor = widget(&window, "Wartość lub formuła").rect;
    assert!(editor.intersects(cell));
    window.frame(DT, vec![Event::Text("12".into())]);
    press_key(&mut window, Key::Enter);
    assert!(no_editor(&window));
    let address = Address::parse("A1").unwrap();
    assert_eq!(window.app.wb.spreadsheet_display(address), "12");

    let bytes = window.app.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "inline.ggb").unwrap();
    assert!(!reopened.spreadsheet_grid().layout.formula_bar);
    assert_eq!(reopened.spreadsheet_display(address), "12");
}

#[test]
fn the_saved_formula_bar_and_command_completion_are_shown_when_enabled() {
    let wb = Workbench::from_script("A1 = (0, 0)\nA2 = (2, 0)").unwrap();
    let mut window = Headless::new(wb, None, Profile::Desktop, (1000.0, 800.0), 1.0);
    for opt in [
        geo_app_core::options::Opt::SheetFormulaBar,
        geo_app_core::options::Opt::SheetAutocomplete,
    ] {
        window.app.wb.set_option(opt, "true").unwrap();
    }
    let bytes = window.app.wb.export_ggb(None).unwrap();
    let mut wb = Workbench::default();
    wb.load_bytes(&bytes, "bar.ggb").unwrap();
    assert!(wb.spreadsheet_grid().layout.autocomplete);
    assert!(wb.spreadsheet_grid().layout.formula_bar);
    let mut window = Headless::new(wb, None, Profile::Desktop, (1000.0, 800.0), 1.0);
    window.app.show_spreadsheet = true;
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
    activate(&mut window, "A3");
    assert!(
        widget(&window, "Wartość lub formuła").rect.bottom() < widget(&window, "A1").rect.top()
    );
    activate(&mut window, "Wartość lub formuła");
    window.frame(DT, vec![Event::Text("=Midp".into())]);
    window.frame(DT, Vec::new());
    assert_eq!(
        window.app.spreadsheet_editor.as_ref().unwrap().draft,
        "=Midp"
    );
    assert!(window
        .widgets()
        .iter()
        .any(|w| w.label == "Midpoint( <Point>, <Point> )"));
    press_key(&mut window, Key::Escape);
    assert!(!window
        .widgets()
        .iter()
        .any(|w| w.visible && w.label.starts_with("Midpoint(")));
    assert_eq!(
        window.app.spreadsheet_editor.as_ref().unwrap().draft,
        "=Midp"
    );
    window.frame(DT, vec![Event::Text("oint".into())]);
    window.frame(DT, Vec::new());
    activate(&mut window, "Midpoint( <Point>, <Point> )");
    assert_eq!(
        window.app.spreadsheet_editor.as_ref().unwrap().draft,
        "=Midpoint( <Point>, <Point> )"
    );
    window.frame(DT, vec![Event::Text("A1".into())]);
    press_key(&mut window, Key::Tab);
    window.frame(DT, vec![Event::Text("A2".into())]);
    press_key(&mut window, Key::Enter);
    let address = Address::parse("A3").unwrap();
    let c = window.app.wb.construction();
    assert_eq!(
        c.value(c.spreadsheet_cell(address).unwrap()),
        geo_kernel::Value::Point { x: 1.0, y: 0.0 }
    );

    activate(&mut window, "A4");
    window.frame(DT, vec![Event::Text("=1+Len+3".into())]);
    press_key(&mut window, Key::ArrowLeft);
    press_key(&mut window, Key::ArrowLeft);
    for _ in 0..2 {
        press_key(&mut window, Key::Tab);
    }
    press_key(&mut window, Key::Enter);
    assert_eq!(
        window.app.spreadsheet_editor.as_ref().unwrap().draft,
        "=1+Length( <List> )+3"
    );
    window.frame(DT, vec![Event::Text("{2,3}".into())]);
    press_key(&mut window, Key::Enter);
    assert_eq!(
        window
            .app
            .wb
            .spreadsheet_display(Address::parse("A4").unwrap()),
        "6"
    );

    window
        .app
        .wb
        .set_option(geo_app_core::options::Opt::SheetFormulaBar, "false")
        .unwrap();
    window.frame(DT, Vec::new());
    activate(&mut window, "A5");
    press_key(&mut window, Key::F2);
    window.frame(DT, vec![Event::Text("=Midp".into())]);
    window.frame(DT, Vec::new());
    activate(&mut window, "Midpoint( <Segment> )");
    assert_eq!(
        window.app.spreadsheet_editor.as_ref().unwrap().draft,
        "=Midpoint( <Segment> )"
    );
}

#[test]
fn special_cell_editors_choose_list_items_and_run_button_scripts() {
    use geo_kernel::kernel::control::{encode_text, CLICK, GGBSCRIPT};
    let fields = ["Run", GGBSCRIPT, CLICK, "SetValue(B1, B1 + 1)"]
        .map(encode_text)
        .join(", ");
    let script = format!("A1 = {{10, 20}}\nA2 = $button({fields})\nB1 = 0");
    let mut wb = Workbench::from_script(&script).unwrap();
    wb.set_option(geo_app_core::options::Opt::SheetSpecialEditor, "true")
        .unwrap();
    wb.set_scripts_allowed(true);
    let mut window = Headless::new(wb, None, Profile::Desktop, (1000.0, 800.0), 1.0);
    window.app.show_spreadsheet = true;
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
    activate(&mut window, "A1");
    activate(&mut window, "20");
    let index = |wb: &Workbench| wb.selected_index(wb.construction().id("A1").unwrap());
    assert_eq!(index(&window.app.wb), 1);
    activate(&mut window, "A2");
    let result = Address::parse("B1").unwrap();
    assert_eq!(window.app.wb.spreadsheet_display(result), "1");

    let bytes = window.app.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "special.ggb").unwrap();
    assert!(reopened.spreadsheet_grid().layout.special_editor);
    assert_eq!(index(&reopened), 1);
    assert_eq!(reopened.spreadsheet_display(result), "1");
}

#[test]
fn control_click_keeps_disjoint_spreadsheet_ranges_and_delete_uses_the_latest() {
    let mut window = sheet(Profile::Desktop, (1000.0, 800.0));
    activate(&mut window, "A1");
    let pos = widget(&window, "A3").rect.center();
    window.frame(
        DT,
        vec![
            Event::ModifiersChanged(Modifiers::COMMAND),
            Event::PointerMoved(pos),
        ],
    );
    for pressed in [true, false] {
        window.frame(
            DT,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::COMMAND,
            }],
        );
    }
    window.frame(DT, vec![Event::ModifiersChanged(Modifiers::NONE)]);
    let ranges = window
        .app
        .spreadsheet_editor
        .as_ref()
        .unwrap()
        .ranges()
        .map(|range| range.anchor.label())
        .collect::<Vec<_>>();
    assert_eq!(ranges, ["A3", "A1"]);
    press_key(&mut window, Key::Delete);
    let archive = window.app.wb.export_ggb(None).unwrap();
    let mut wb = Workbench::default();
    wb.load_bytes(&archive, "sheet.ggb").unwrap();
    assert_eq!(wb.spreadsheet_display(Address::parse("A1").unwrap()), "1");
    assert_eq!(wb.spreadsheet_display(Address::parse("A2").unwrap()), "3");
    assert_eq!(wb.spreadsheet_display(Address::parse("A3").unwrap()), "");

    activate(&mut window, "A2");
    assert_eq!(
        window
            .app
            .spreadsheet_editor
            .as_ref()
            .unwrap()
            .ranges()
            .count(),
        1
    );
}

#[test]
fn touch_extends_a_spreadsheet_range_once_and_analyzes_it() {
    let mut window = sheet(Profile::Touch, (450.0, 800.0));
    let a1 = Address::parse("A1").unwrap();
    let a2 = Address::parse("A2").unwrap();
    let a3 = Address::parse("A3").unwrap();

    activate(&mut window, "A1");
    window.frame(DT, vec![Event::Text("2".into())]);
    activate(&mut window, EXTEND);
    assert_eq!(widget(&window, EXTEND).checked, Some(true));
    activate(&mut window, "A3");
    assert_eq!(widget(&window, EXTEND).checked, Some(false));
    let editor = window.app.spreadsheet_editor.as_ref().unwrap();
    assert_eq!(editor.selected, a1);
    assert_eq!((editor.selection.anchor, editor.selection.end), (a1, a3));

    // The next ordinary tap selects a new anchor, even before analysis opens.
    activate(&mut window, "A2");
    let editor = window.app.spreadsheet_editor.as_ref().unwrap();
    assert_eq!((editor.selection.anchor, editor.selection.end), (a2, a2));
    activate(&mut window, EXTEND);
    press_key(&mut window, Key::Escape);
    activate(&mut window, "A1");
    let editor = window.app.spreadsheet_editor.as_ref().unwrap();
    assert_eq!((editor.selection.anchor, editor.selection.end), (a1, a1));

    activate(&mut window, EXTEND);
    activate(&mut window, "A3");
    activate(&mut window, ANALYZE);
    assert_eq!(analysis(&window).endpoints(), (a1, a3));
    let summary = analysis(&window).summary().unwrap();
    assert_eq!(summary.values, [2.0, 3.0, 5.0]);
    assert_eq!(summary.rows[0], 3.0);
}

#[test]
fn short_spreadsheet_keeps_cells_editable_with_analysis_open() {
    let mut window = sheet(Profile::Desktop, (1000.0, 218.0));
    let a2_height = widget(&window, "A2").rect.height();

    activate(&mut window, "A2");
    activate(&mut window, ANALYZE);
    assert_eq!(analysis(&window).summary().unwrap().values, [3.0]);
    assert_eq!(widget(&window, "A2").rect.height(), a2_height);

    activate(&mut window, "A2");
    window.frame(DT, vec![Event::Text("7".into())]);
    press_key(&mut window, Key::Enter);
    assert_eq!(
        window
            .app
            .wb
            .spreadsheet_display(Address::parse("A2").unwrap()),
        "7"
    );
    assert_eq!(analysis(&window).summary().unwrap().values, [7.0]);

    // The close action stays reachable even when the grid itself has no room.
    window.set_size((1000.0, 110.0));
    window.frame(DT, Vec::new());
    assert!(window.screen().contains_rect(widget(&window, CLOSE).rect));
    activate(&mut window, CLOSE);
    assert!(window.app.spreadsheet_analysis.as_ref().unwrap().is_none());
}

#[test]
fn paired_analysis_swaps_axes_and_tracks_sheet_edits_and_undo() {
    let mut window = sheet(Profile::Desktop, (1000.0, 800.0));
    for (cell, value) in [("B1", "10"), ("B2", "30"), ("B3", "50")] {
        window
            .app
            .wb
            .edit_spreadsheet_cell(Address::parse(cell).unwrap(), value)
            .unwrap();
    }
    window.frame(DT, Vec::new());
    activate(&mut window, "A1");
    activate(&mut window, EXTEND);
    activate(&mut window, "B3");
    activate(&mut window, "Analiza dwóch zmiennych");
    assert!(analysis(&window).is_paired());
    let rows = |window: &mut Headless| {
        let app = &mut window.app;
        app.spreadsheet_analysis
            .as_mut()
            .unwrap()
            .as_mut()
            .unwrap()
            .refresh_paired(app.wb.construction())
            .unwrap()
            .rows
    };
    assert_eq!(rows(&mut window)[..2], [3.0, 30.0]);
    activate(&mut window, "Zamień X i Y");
    assert_eq!(rows(&mut window)[..2], [30.0, 3.0]);

    activate(&mut window, "B2");
    window.frame(DT, vec![Event::Text("60".into())]);
    press_key(&mut window, Key::Enter);
    assert_eq!(rows(&mut window)[..2], [40.0, 3.0]);
    assert!(window.app.wb.undo());
    window.frame(DT, Vec::new());
    assert_eq!(rows(&mut window)[..2], [30.0, 3.0]);
    activate(&mut window, CLOSE);
    assert!(window.app.spreadsheet_analysis.as_ref().unwrap().is_none());
}

#[test]
fn multiple_sample_analysis_keeps_separate_rows_through_edits_and_undo() {
    let mut window = sheet(Profile::Desktop, (1000.0, 800.0));
    for (cell, value) in [
        ("B1", "10"),
        ("B3", "=A3 + 15"),
        ("C2", "=90°"),
        ("C3", "7"),
    ] {
        window
            .app
            .wb
            .edit_spreadsheet_cell(Address::parse(cell).unwrap(), value)
            .unwrap();
    }
    window.frame(DT, Vec::new());
    activate(&mut window, "A1");
    activate(&mut window, EXTEND);
    activate(&mut window, "C3");
    activate(&mut window, "Analiza wielu prób");
    assert!(analysis(&window).is_multiple());
    let shapes = &window.last_output().unwrap().shapes;
    for title in ["B1:B3", "C1:C3"] {
        assert!(shapes.iter().any(|shape| {
            matches!(&shape.shape, eframe::egui::Shape::Text(text) if text.galley.text() == title)
        }), "sample title {title} was not drawn");
    }
    let means = |window: &mut Headless| {
        let app = &mut window.app;
        app.spreadsheet_analysis
            .as_mut()
            .unwrap()
            .as_mut()
            .unwrap()
            .refresh_multiple(app.wb.construction())
            .unwrap()
            .iter()
            .map(|sample| sample.rows[1])
            .collect::<Vec<_>>()
    };
    let original = means(&mut window);
    assert_eq!(original[..2], [3.0, 15.0]);
    assert_eq!(original[2], 7.0);

    activate(&mut window, "A3");
    window.frame(DT, vec![Event::Text("11".into())]);
    press_key(&mut window, Key::Enter);
    assert_eq!(means(&mut window)[..2], [5.0, 18.0]);
    assert!(window.app.wb.undo());
    window.frame(DT, Vec::new());
    assert_eq!(means(&mut window)[..2], [3.0, 15.0]);
    assert!(window.app.wb.redo());
    window.frame(DT, Vec::new());
    assert_eq!(means(&mut window)[..2], [5.0, 18.0]);
    activate(&mut window, CLOSE);
    assert!(window.app.spreadsheet_analysis.as_ref().unwrap().is_none());
}

#[test]
fn sample_headings_stay_visible_and_follow_the_table_when_scrolling() {
    use eframe::egui::{self, Pos2, Shape, Vec2};

    let wb = Workbench::from_script("FillCells(A1:DX2, 1)").unwrap();
    let mut window = Headless::new(wb, None, Profile::Desktop, (1000.0, 700.0), 1.0);
    window.app.show_spreadsheet = true;
    window
        .app
        .select_spreadsheet_cell(Address::parse("A1").unwrap());
    window
        .app
        .extend_spreadsheet_selection(Address::parse("DX2").unwrap());
    window.app.launch_multiple_spreadsheet_analysis();
    for _ in 0..3 {
        window.frame(DT, Vec::new());
    }
    let painted = |window: &Headless, label| -> Option<Pos2> {
        window
            .last_output()
            .unwrap()
            .shapes
            .iter()
            .find_map(|clipped| {
                let Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                (text.galley.text() == label && clipped.clip_rect.contains(text.pos))
                    .then_some(text.pos)
            })
    };
    let heading = painted(&window, "Próba").unwrap();
    let first = painted(&window, "A1:A2").unwrap();
    let pointer = first + egui::vec2(30.0, 20.0);
    let scroll = |window: &mut Headless, delta: Vec2| {
        window.frame(
            DT,
            vec![
                Event::PointerMoved(pointer),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta,
                    modifiers: Modifiers::NONE,
                    phase: TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                },
            ],
        );
        for _ in 0..20 {
            window.frame(DT, Vec::new());
        }
    };
    scroll(&mut window, egui::vec2(-24.0, 0.0));
    let shifted_heading = painted(&window, "Próba").unwrap();
    let shifted_first = painted(&window, "A1:A2").unwrap();
    assert!(shifted_heading.x < heading.x - 10.0);
    assert!(((shifted_heading.x - heading.x) - (shifted_first.x - first.x)).abs() < 1.0);

    scroll(&mut window, egui::vec2(0.0, -180.0));
    assert_eq!(painted(&window, "Próba"), Some(shifted_heading));
    assert!(painted(&window, "A1:A2").is_none());
    assert!(painted(&window, "P1:P2").is_some());
}

#[test]
fn selected_spreadsheet_cells_keep_their_gridlines() {
    use eframe::egui::Shape;

    let mut window = sheet(Profile::Desktop, (1000.0, 500.0));
    activate(&mut window, EXTEND);
    activate(&mut window, "A3");
    let cell = widget(&window, "A2").rect;
    let shapes = &window.last_output().unwrap().shapes;
    let fill = shapes
        .iter()
        .rposition(|s| match &s.shape {
            Shape::Rect(rect) => {
                rect.fill == crate::theme::TOOLBAR_BG && rect.rect.contains(cell.center())
            }
            _ => false,
        })
        .expect("selection highlights A2");
    let line = shapes
        .iter()
        .position(|s| match &s.shape {
            Shape::LineSegment { points, stroke } => {
                stroke.color == crate::theme::SEPARATOR
                    && (points[0].y - (cell.bottom() - 0.5)).abs() < 0.1
                    && points[0].y == points[1].y
                    && points[0].x <= cell.center().x
                    && cell.center().x <= points[1].x
            }
            _ => false,
        })
        .expect("grid draws the line below A2");
    assert!(fill < line, "selection must be painted behind the gridline");
}

#[test]
fn opening_analysis_does_not_add_a_header_row_in_a_narrow_spreadsheet() {
    let mut window = sheet(Profile::Desktop, (300.0, 225.0));
    let before = widget(&window, "A1").rect;
    activate(&mut window, ANALYZE);
    assert_eq!(widget(&window, "A1").rect, before);
    widget(&window, CLOSE);
}

#[test]
fn an_open_analysis_can_be_replaced_without_closing_it_first() {
    let mut window = sheet(Profile::Desktop, (1000.0, 218.0));
    activate(&mut window, ANALYZE);
    assert_eq!(analysis(&window).summary().unwrap().values, [1.0]);
    activate(&mut window, "A2");
    activate(&mut window, ANALYZE);
    assert_eq!(analysis(&window).summary().unwrap().values, [3.0]);
    widget(&window, CLOSE);
}

#[test]
fn a_hidden_grid_keeps_the_selected_cell_reveal_until_resize() {
    let mut window = sheet(Profile::Desktop, (1000.0, 110.0));
    window
        .app
        .select_spreadsheet_cell(Address::parse("A100").unwrap());
    window.frame(DT, Vec::new());
    assert!(window.app.spreadsheet_editor.as_ref().unwrap().reveal);

    window.set_size((1000.0, 500.0));
    for _ in 0..3 {
        window.frame(DT, Vec::new());
    }
    widget(&window, "A100");
    assert!(!window.app.spreadsheet_editor.as_ref().unwrap().reveal);
}

const CREATE: &str = "Utwórz obiekt z komórek";
const FUNCTIONS: &str = "Funkcje zakresu";

fn at(label: &str) -> Address {
    Address::parse(label).unwrap()
}

fn table(cells: &[(&str, &str)]) -> Headless {
    let mut window = sheet(Profile::Desktop, (1200.0, 800.0));
    for &(cell, input) in cells {
        window
            .app
            .wb
            .edit_spreadsheet_cell(at(cell), input)
            .unwrap();
    }
    window.frame(DT, Vec::new());
    window
}

/// Drags over the cells from one to the other.
fn drag_cells(window: &mut Headless, from: &str, to: &str) {
    let from = widget(window, from).rect.center();
    let to = widget(window, to).rect.center();
    window.frame(
        DT,
        vec![
            Event::PointerMoved(from),
            headless::press(from, PointerButton::Primary, true),
        ],
    );
    let middle = from + (to - from) * 0.6;
    window.frame(DT, vec![Event::PointerMoved(middle)]);
    window.frame(DT, vec![Event::PointerMoved(to)]);
    window.frame(DT, vec![headless::press(to, PointerButton::Primary, false)]);
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
}

fn choose(window: &mut Headless, menu: &str, entry: &str) {
    activate(window, menu);
    window.frame(DT, Vec::new());
    activate(window, entry);
    window.frame(DT, Vec::new());
}

/// Drags a header edge by `delta`, starting at `edge`.
fn drag_header_edge(window: &mut Headless, edge: eframe::egui::Pos2, delta: eframe::egui::Vec2) {
    window.frame(DT, vec![Event::PointerMoved(edge)]);
    window.frame(
        DT,
        vec![headless::press(edge, PointerButton::Primary, true)],
    );
    for part in [0.25, 0.5, 1.0] {
        window.frame(DT, vec![Event::PointerMoved(edge + delta * part)]);
    }
    window.frame(
        DT,
        vec![headless::press(edge + delta, PointerButton::Primary, false)],
    );
    window.frame(DT, Vec::new());
}

#[test]
fn dragging_a_header_edge_resizes_a_column_and_a_row() {
    let mut window = sheet(Profile::Desktop, (1000.0, 800.0));
    let a1 = widget(&window, "A1").rect;
    let handle = widget(&window, "Szerokość kolumny A").rect;
    assert_eq!(handle.center().x, a1.right());
    assert_eq!(window.app.wb.spreadsheet_grid().columns.edge(1), 74.0);
    assert_eq!(window.app.wb.spreadsheet_grid().rows.edge(1), 24.0);
    drag_header_edge(
        &mut window,
        eframe::egui::pos2(a1.right(), a1.top() - 8.0),
        eframe::egui::vec2(30.0, 0.0),
    );
    assert_eq!(window.app.wb.spreadsheet_grid().columns.edge(1), 104.0);
    drag_header_edge(
        &mut window,
        eframe::egui::pos2(a1.left() - 8.0, a1.bottom()),
        eframe::egui::vec2(0.0, 10.0),
    );
    assert_eq!(window.app.wb.spreadsheet_grid().rows.edge(1), 34.0);
    let bytes = window.app.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "resized.ggb").unwrap();
    assert_eq!(reopened.spreadsheet_grid().columns.edge(1), 104.0);
    assert_eq!(reopened.spreadsheet_grid().rows.edge(1), 34.0);
    // The other cells keep the preferred size.
    assert_eq!(reopened.spreadsheet_grid().columns.edge(2), 104.0 + 74.0);
}

#[test]
fn a_saved_scroll_position_opens_the_grid_there_and_is_saved_back() {
    let xml = r#"<geogebra format="5.0"><spreadsheetView>
        <dimensions rows="100" columns="26"/>
        <selection hScroll="120" vScroll="240" column="4" row="6"/>
        </spreadsheetView><construction/></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "scrolled.ggb").unwrap();
    let mut window = Headless::new(wb, None, Profile::Desktop, (1000.0, 800.0), 1.0);
    window.app.show_spreadsheet = true;
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
    assert_eq!(
        window.app.spreadsheet_scroll,
        geo_app_core::geom::Point::new(120.0, 240.0)
    );
    // The selected cell is read too (zero-based column 4, row 6 is E7).
    assert_eq!(
        window.app.spreadsheet_editor.as_ref().unwrap().selected,
        Address::parse("E7").unwrap()
    );
    let bytes = crate::app::file_bytes(&window.app).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "again.ggb").unwrap();
    assert_eq!(reopened.spreadsheet_view().unwrap().scroll(), [120, 240]);
}

#[test]
fn the_style_bar_formats_the_selected_cells_and_saves_them() {
    use geo_app_core::spreadsheet::{CellAlign, CellBorders, CellFormat};

    let mut window = sheet(Profile::Desktop, (1000.0, 800.0));
    let panel = geo_app_core::dock::SPREADSHEET;
    assert!(!window.app.wb.panel_style_bar(panel));
    window.app.wb.set_panel_style_bar(panel, true);
    window.frame(DT, Vec::new());
    drag_cells(&mut window, "A1", "A2");
    activate(&mut window, "B");
    activate(&mut window, "I");
    activate(&mut window, "⟵");
    activate(&mut window, "Obramowanie");
    activate(&mut window, "Wszystkie");
    let wanted = CellFormat {
        align: Some(CellAlign::Left),
        borders: Some(CellBorders {
            left: true,
            top: true,
            right: true,
            bottom: true,
        }),
        font: Some((true, true)),
        ..Default::default()
    };
    for cell in ["A1", "A2"] {
        assert_eq!(
            window.app.wb.spreadsheet_cell_format(at(cell)),
            wanted,
            "{cell}"
        );
    }
    let bytes = window.app.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "styled.ggb").unwrap();
    for cell in ["A1", "A2"] {
        assert_eq!(
            reopened
                .spreadsheet_grid()
                .formats
                .as_ref()
                .unwrap()
                .get(at(cell)),
            wanted,
            "{cell}"
        );
    }
    // A second click takes the format away again.
    activate(&mut window, "B");
    assert_eq!(
        window.app.wb.spreadsheet_cell_format(at("A1")).font,
        Some((false, true))
    );
}

#[test]
fn a_saved_view_size_sizes_the_spreadsheet_panel() {
    let xml = r#"<geogebra format="5.0"><spreadsheetView>
        <size width="420" height="300"/>
        </spreadsheetView><construction/></geogebra>"#;
    let load = || {
        let mut wb = Workbench::default();
        wb.load_bytes(xml.as_bytes(), "sized.ggb").unwrap();
        wb
    };
    let mut window = Headless::new(load(), None, Profile::Desktop, (1000.0, 800.0), 1.0);
    window.app.show_spreadsheet = true;
    window.frame(DT, Vec::new());
    assert_eq!(window.app.regions.algebra.width(), 420.0);
    // A narrow window puts the sheet under the drawing, where the height counts.
    let mut narrow = Headless::new(load(), None, Profile::Touch, (500.0, 800.0), 1.0);
    narrow.app.show_spreadsheet = true;
    narrow.frame(DT, Vec::new());
    assert!(narrow.app.regions.portrait);
    assert_eq!(narrow.app.regions.algebra.height(), 300.0);
    // The size is kept as the file had it: the reference never measures it back.
    let bytes = crate::app::file_bytes(&window.app).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "again.ggb").unwrap();
    assert_eq!(
        reopened.spreadsheet_view().unwrap().size(),
        [Some(420), Some(300)]
    );
}

#[test]
fn the_grid_spans_the_saved_dimensions_and_grows_with_the_cells() {
    let xml = r#"<geogebra format="5.0"><spreadsheetView>
        <dimensions rows="36" columns="18"/>
        </spreadsheetView><construction/></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "sized.ggb").unwrap();
    assert_eq!(wb.spreadsheet_grid().rows.count(), 36);
    assert_eq!(wb.spreadsheet_grid().columns.count(), 18);
    // A cell beyond the saved dimensions still shows, as the table grows.
    wb.edit_spreadsheet_cell(Address::parse("A100").unwrap(), "7")
        .unwrap();
    assert_eq!(wb.spreadsheet_grid().rows.count(), 100);
    assert_eq!(wb.spreadsheet_grid().columns.count(), 18);
}

#[test]
fn a_typed_comma_moves_to_the_next_argument_placeholder() {
    let wb = Workbench::from_script("A1 = (0, 0)\nA2 = (2, 0)").unwrap();
    let mut window = Headless::new(wb, None, Profile::Desktop, (1000.0, 800.0), 1.0);
    for opt in [
        geo_app_core::options::Opt::SheetFormulaBar,
        geo_app_core::options::Opt::SheetAutocomplete,
    ] {
        window.app.wb.set_option(opt, "true").unwrap();
    }
    window.app.show_spreadsheet = true;
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
    activate(&mut window, "A3");
    activate(&mut window, "Wartość lub formuła");
    window.frame(DT, vec![Event::Text("=Midpoint".into())]);
    window.frame(DT, Vec::new());
    activate(&mut window, "Midpoint( <Point>, <Point> )");
    window.frame(DT, vec![Event::Text("A1".into())]);
    // The comma before the saved one jumps into the second placeholder
    // instead of being typed (moveToNextArgument).
    window.frame(DT, vec![Event::Text(",".into())]);
    assert_eq!(
        window.app.spreadsheet_editor.as_ref().unwrap().draft,
        "=Midpoint(A1, <Point> )"
    );
    window.frame(DT, vec![Event::Text("A2".into())]);
    press_key(&mut window, Key::Enter);
    let address = Address::parse("A3").unwrap();
    let c = window.app.wb.construction();
    assert_eq!(
        c.value(c.spreadsheet_cell(address).unwrap()),
        geo_kernel::Value::Point { x: 1.0, y: 0.0 }
    );
}

fn shown(window: &Headless, cell: &str) -> String {
    window.app.wb.spreadsheet_display(at(cell))
}

#[test]
fn create_modes_use_disjoint_ranges_and_save_their_cell_references() {
    for (from, to, entry, definition) in [
        ("A2", "A4", "Lista", "{A2, A3, A1}"),
        ("C2", "C4", "Lista punktów", "{A, B}"),
    ] {
        let mut window = table(&[("C2", "7"), ("C3", "9"), ("C4", "11")]);
        drag_cells(&mut window, "A1", "A3");
        window.frame(DT, vec![Event::ModifiersChanged(Modifiers::COMMAND)]);
        drag_cells(&mut window, from, to);
        window.frame(DT, vec![Event::ModifiersChanged(Modifiers::NONE)]);
        choose(&mut window, CREATE, entry);
        activate(&mut window, "OK");
        assert_eq!(window.app.wb.definition("l1"), Some(definition));

        let bytes = window.app.wb.export_ggb(None).unwrap();
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "ranges.ggb").unwrap();
        let c = reopened.construction();
        let list = c.id("l1").unwrap();
        if entry == "Lista punktów" {
            for (name, x, y) in [("A", 3.0, 7.0), ("B", 5.0, 9.0)] {
                let id = c.id(name).unwrap();
                assert_eq!(c.value(id), geo_kernel::Value::Point { x, y });
            }
            assert_eq!(c.value(list), geo_kernel::Value::List { len: 2 });
        } else {
            assert_eq!(c.value(list), geo_kernel::Value::List { len: 3 });
            assert_eq!(reopened.definition("l1"), Some(definition));
        }
    }
}

#[test]
fn a_drag_over_cells_selects_them_and_every_create_mode_is_one_undo_step() {
    for (entry, label, definition) in [
        ("Lista", "l1", "{A1, B1, A2, B2, A3, B3}"),
        ("Lista punktów", "l1", "{A, B, C}"),
        ("Macierz", "m1", "{{A1, B1}, {A2, B2}, {A3, B3}}"),
        (
            "Tabela",
            "text1",
            "TableText({{A1, B1}, {A2, B2}, {A3, B3}}, \"|_ll\")",
        ),
        ("Łamana", "f", "PolyLine({A, B, C})"),
    ] {
        let mut window = table(&[("B1", "4"), ("B2", "7"), ("B3", "-5")]);
        drag_cells(&mut window, "A1", "B3");
        let selection = window.app.spreadsheet_selection().unwrap();
        assert_eq!(selection.bounds(), (at("A1"), at("B3")));
        let depth = window.app.wb.undo_depth().0;
        let objects = window.app.wb.construction().len();
        choose(&mut window, CREATE, entry);
        assert_eq!(window.app.wb.undo_depth().0, depth, "{entry}");
        activate(&mut window, "OK");
        assert_eq!(window.app.wb.definition(label), Some(definition), "{entry}");
        assert_eq!(window.app.wb.undo_depth().0, depth + 1, "{entry}");
        let bytes = window.app.wb.export_ggb(None).unwrap();
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "reopened").unwrap();
        assert!(reopened.construction().id(label).is_some(), "{entry}");
        assert!(window.app.wb.undo());
        assert_eq!(window.app.wb.construction().len(), objects, "{entry}");
        assert!(window.app.wb.redo());
        assert_eq!(window.app.wb.definition(label), Some(definition), "{entry}");
    }
}

#[test]
fn the_create_dialog_offers_its_options_and_refuses_a_taken_name() {
    let mut window = table(&[("B1", "4"), ("B2", "7"), ("B3", "-5")]);
    drag_cells(&mut window, "A1", "B3");
    choose(&mut window, CREATE, "Macierz");
    activate(&mut window, "Transponuj");
    let editor = window.app.spreadsheet_editor.as_mut().unwrap();
    editor.create.as_mut().unwrap().name = "A1".into();
    activate(&mut window, "OK");
    let editor = window.app.spreadsheet_editor.as_mut().unwrap();
    let dialog = editor.create.as_mut().unwrap();
    assert!(dialog.error.is_some());
    dialog.name = "data".into();
    activate(&mut window, "OK");
    assert_eq!(
        window.app.wb.definition("data"),
        Some("{{A1, A2, A3}, {B1, B2, B3}}")
    );
    // Cancelling leaves nothing behind.
    let depth = window.app.wb.undo_depth().0;
    drag_cells(&mut window, "A1", "B2");
    choose(&mut window, CREATE, "Lista punktów");
    activate(&mut window, "Anuluj");
    assert_eq!(window.app.wb.undo_depth().0, depth);
    assert!(window
        .app
        .spreadsheet_editor
        .as_ref()
        .unwrap()
        .create
        .is_none());
}

#[test]
fn a_function_mode_writes_beside_the_selection_and_undoes_in_one_step() {
    for (entry, expected) in [
        ("Suma", ["9", "6"]),
        ("Średnia", ["3", "2"]),
        ("Liczba elementów", ["3", "3"]),
        ("Maksimum", ["5", "7"]),
        ("Minimum", ["1", "-5"]),
    ] {
        let mut window = table(&[("B1", "4"), ("B2", "7"), ("B3", "-5")]);
        drag_cells(&mut window, "A1", "B3");
        let depth = window.app.wb.undo_depth().0;
        choose(&mut window, FUNCTIONS, entry);
        assert_eq!([shown(&window, "A4"), shown(&window, "B4")], expected);
        let selection = window.app.spreadsheet_selection().unwrap();
        assert_eq!(selection.bounds(), (at("A4"), at("B4")));
        assert_eq!(window.app.wb.undo_depth().0, depth + 1, "{entry}");
        let bytes = window.app.wb.export_ggb(None).unwrap();
        let mut reopened = Workbench::default();
        reopened.load_bytes(&bytes, "reopened").unwrap();
        assert_eq!(reopened.spreadsheet_display(at("A4")), expected[0]);
        assert!(window.app.wb.undo());
        assert_eq!(shown(&window, "A4"), "");
        assert!(window.app.wb.redo());
        assert_eq!(shown(&window, "B4"), expected[1]);
    }
}

#[test]
fn one_selected_cell_waits_for_the_range_of_its_function() {
    let mut window = table(&[]);
    activate(&mut window, "C5");
    choose(&mut window, FUNCTIONS, "Suma");
    let depth = window.app.wb.undo_depth().0;
    drag_cells(&mut window, "A1", "A3");
    assert_eq!(shown(&window, "C5"), "9");
    assert_eq!(window.app.wb.undo_depth().0, depth + 1);
    assert_eq!(
        window.app.spreadsheet_editor.as_ref().unwrap().selected,
        at("C5")
    );
    assert!(window.app.wb.undo());
    assert_eq!(shown(&window, "C5"), "");
    // Escape forgets the waiting cell.
    choose(&mut window, FUNCTIONS, "Suma");
    press_key(&mut window, Key::Escape);
    drag_cells(&mut window, "A1", "A3");
    assert_eq!(shown(&window, "C5"), "");
}

#[test]
fn the_trace_dialog_starts_bounds_pauses_and_removes_a_trace() {
    let wb = Workbench::from_script("n = Slider(0, 100, 1)\nA = (1, 2)").unwrap();
    let mut window = Headless::new(wb, None, Profile::Desktop, (900.0, 800.0), 1.0);
    window.app.show_spreadsheet = true;
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
    activate(&mut window, "Śledzenie w arkuszu");
    window.frame(DT, Vec::new());
    activate(&mut window, "+ n");
    assert!(window.app.wb.trace("n").is_some());
    assert_eq!(shown(&window, "A1"), "n");
    activate(&mut window, "Limit wierszy");
    assert!(window.app.wb.trace("n").unwrap().row_limit);
    activate(&mut window, "Liczba wierszy");
    window.frame(DT, vec![headless::key(Key::A, true, Modifiers::COMMAND)]);
    window.frame(DT, vec![Event::Text("2".into())]);
    press_key(&mut window, Key::Enter);
    window.frame(DT, Vec::new());
    assert_eq!(window.app.wb.trace("n").unwrap().rows, 2);

    let move_to = |window: &mut Headless, values: &[f64]| {
        window.app.wb.begin_gesture();
        for value in values {
            let n = window.app.wb.construction().id("n").unwrap();
            window.app.wb.set_number(n, *value);
        }
        window.app.wb.end_gesture();
        window.frame(DT, Vec::new());
        window.frame(DT, Vec::new());
    };
    move_to(&mut window, &[1.0, 2.0, 3.0]);
    assert_eq!(
        ["A2", "A3", "A4"].map(|cell| shown(&window, cell)),
        ["2", "3", ""]
    );
    activate(&mut window, "Wstrzymaj wszystkie");
    assert!(window.app.wb.trace("n").unwrap().pause);
    move_to(&mut window, &[7.0]);
    assert_eq!(shown(&window, "A3"), "3");
    // The end of a pause writes the value it left.
    activate(&mut window, "Wstrzymaj wszystkie");

    let mut copy = Workbench::default();
    copy.load_bytes(&window.app.wb.export_ggb(None).unwrap(), "traced.ggb")
        .unwrap();
    assert_eq!(copy.trace("n").unwrap().rows, 2);
    assert_eq!(copy.spreadsheet_display(at("A3")), "7");

    activate(&mut window, "Wyczyść ślad");
    assert_eq!(shown(&window, "A3"), "");
    assert!(window.app.wb.undo());
    assert_eq!(shown(&window, "A3"), "7");
    window.frame(DT, Vec::new());
    activate(&mut window, "Usuń śledzenie");
    assert!(window.app.wb.trace("n").is_none());
    activate(&mut window, "Zamknij");
    assert!(window
        .app
        .spreadsheet_editor
        .as_ref()
        .unwrap()
        .trace
        .is_none());
}

fn press_with(window: &mut Headless, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        window.frame(DT, vec![headless::key(key, pressed, modifiers)]);
    }
    window.frame(DT, Vec::new());
}

fn send(window: &mut Headless, event: Event) {
    window.frame(DT, vec![event]);
    window.frame(DT, Vec::new());
}

fn copied(window: &Headless) -> String {
    let editor = window.app.spreadsheet_editor.as_ref().unwrap();
    editor.clip.as_ref().unwrap().text.clone()
}

fn selected_block(window: &Headless) -> (Address, Address) {
    window.app.spreadsheet_selection().unwrap().bounds()
}

fn right_click(window: &mut Headless, label: &str) {
    let position = widget(window, label).rect.center();
    for pressed in [true, false] {
        window.frame(
            DT,
            vec![
                Event::PointerMoved(position),
                headless::press(position, PointerButton::Secondary, pressed),
            ],
        );
    }
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
}

/// Undoes to the cells before, redoes, and reopens the saved document.
fn undo_and_reopen(window: &mut Headless, cells: &[(&str, &str)], before: &[(&str, &str)]) {
    for &(cell, value) in cells {
        assert_eq!(shown(window, cell), value, "{cell}");
    }
    assert!(window.app.undo());
    for &(cell, value) in before {
        assert_eq!(shown(window, cell), value, "{cell} after the undo");
    }
    assert!(window.app.redo());
    let bytes = window.app.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "reopened").unwrap();
    for &(cell, value) in cells {
        assert_eq!(shown(window, cell), value, "{cell} after the redo");
        assert_eq!(
            reopened.spreadsheet_display(at(cell)),
            value,
            "{cell} reopened"
        );
    }
}

#[test]
fn the_clipboard_copies_formulas_and_cuts_values() {
    let mut window = table(&[("B1", "=A1*2"), ("C1", "=$A$1+A1")]);
    drag_cells(&mut window, "B1", "C1");
    send(&mut window, Event::Copy);
    assert_eq!(copied(&window), "2\t2");
    activate(&mut window, "B2");
    let depth = window.app.wb.undo_depth().0;
    send(&mut window, Event::Paste("2\t2".into()));
    assert_eq!(window.app.wb.undo_depth().0, depth + 1);
    undo_and_reopen(&mut window, &[("B2", "6"), ("C2", "4")], &[("B2", "")]);
    activate(&mut window, "B1");
    send(&mut window, Event::Cut);
    assert_eq!(shown(&window, "B1"), "");
    activate(&mut window, "D5");
    let text = copied(&window);
    send(&mut window, Event::Paste(text));
    undo_and_reopen(&mut window, &[("D5", "2"), ("B1", "")], &[("D5", "")]);
}

#[test]
fn text_from_another_program_is_pasted_as_a_table() {
    let mut window = table(&[]);
    activate(&mut window, "B2");
    let depth = window.app.wb.undo_depth().0;
    send(&mut window, Event::Paste("1,5\tabc\n=B2+1\t(1,2)\n".into()));
    assert_eq!(window.app.wb.undo_depth().0, depth + 1);
    undo_and_reopen(
        &mut window,
        &[("B2", "1.5"), ("C2", "abc"), ("B3", "2.5"), ("C3", "(1,2)")],
        &[("B2", ""), ("C3", "")],
    );
}

#[test]
fn a_paste_past_the_limit_is_refused_with_a_message() {
    let mut window = table(&[]);
    activate(&mut window, "B2");
    let depth = window.app.wb.undo_depth().0;
    let rows = geo_app_core::spreadsheet::MAX_BLOCK_CELLS + 1;
    send(&mut window, Event::Paste("1\n".repeat(rows)));
    let editor = window.app.spreadsheet_editor.as_ref().unwrap();
    assert!(editor.error.as_ref().unwrap().contains("za duży"));
    assert_eq!(window.app.wb.undo_depth().0, depth);
    assert_eq!(shown(&window, "B2"), "");
}

#[test]
fn keys_move_extend_delete_and_edit_the_selection() {
    let mut window = table(&[("B1", "4"), ("B2", "7"), ("C3", "9")]);
    activate(&mut window, "A1");
    press_with(&mut window, Key::ArrowDown, Modifiers::COMMAND);
    assert_eq!(selected_block(&window), (at("A3"), at("A3")));
    press_with(&mut window, Key::ArrowUp, Modifiers::SHIFT);
    press_with(&mut window, Key::ArrowRight, Modifiers::SHIFT);
    assert_eq!(selected_block(&window), (at("A2"), at("B3")));
    press_key(&mut window, Key::Home);
    press_with(&mut window, Key::End, Modifiers::NONE);
    assert_eq!(selected_block(&window), (at("C3"), at("C3")));
    // Ctrl+A is general in the grid too: the global dispatcher selects
    // every object before the table sees the key (`handleCtrlKeys`, `A`).
    press_with(&mut window, Key::A, Modifiers::COMMAND);
    let objects = window.app.wb.object_ids().count();
    assert_eq!(window.app.selected_labels().len(), objects);
    activate(&mut window, "B1");
    press_with(&mut window, Key::ArrowDown, Modifiers::SHIFT);
    press_key(&mut window, Key::Delete);
    undo_and_reopen(
        &mut window,
        &[("A1", "1"), ("B1", ""), ("B2", "")],
        &[("B1", "4"), ("B2", "7")],
    );
    // F2 hands the keys to the text
    activate(&mut window, "C3");
    press_key(&mut window, Key::F2);
    press_key(&mut window, Key::Delete);
    press_with(&mut window, Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(selected_block(&window), (at("C3"), at("C3")));
    assert_eq!(shown(&window, "C3"), "9");
    press_key(&mut window, Key::Enter);
    // Tab keeps the row, and Enter goes back below its start
    activate(&mut window, "A5");
    for text in ["1", "2", "3"] {
        send(&mut window, Event::Text(text.into()));
        press_key(&mut window, if text == "3" { Key::Enter } else { Key::Tab });
    }
    for (cell, value) in [("A5", "1"), ("B5", "2"), ("C5", "3")] {
        assert_eq!(shown(&window, cell), value);
    }
    window.frame(DT, Vec::new());
    assert_eq!(selected_block(&window), (at("A6"), at("A6")));
    press_with(&mut window, Key::Z, Modifiers::COMMAND);
    assert_eq!(shown(&window, "C5"), "");
}

#[test]
fn the_fill_handle_continues_a_series_and_a_double_click_fills_down() {
    let mut window = table(&[("A1", "1"), ("A2", "3"), ("B1", "=A1^2")]);
    window.app.wb.edit_spreadsheet_cell(at("A3"), "").unwrap();
    drag_cells(&mut window, "A1", "A2");
    drag_cells(&mut window, "Wypełnij zakres", "A5");
    assert_eq!(selected_block(&window), (at("A1"), at("A5")));
    undo_and_reopen(
        &mut window,
        &[("A3", "5"), ("A4", "7"), ("A5", "9")],
        &[("A3", ""), ("A5", "")],
    );
    activate(&mut window, "B1");
    let handle = widget(&window, "Wypełnij zakres").rect.center();
    // not a third click
    window.frame(1.0, Vec::new());
    for pressed in [true, false, true, false] {
        window.frame(
            DT,
            vec![
                Event::PointerMoved(handle),
                headless::press(handle, PointerButton::Primary, pressed),
            ],
        );
    }
    window.frame(DT, Vec::new());
    undo_and_reopen(&mut window, &[("B2", "9"), ("B5", "81")], &[("B2", "")]);
}

#[test]
fn headers_select_and_their_menu_inserts_and_deletes() {
    let mut window = table(&[("B1", "=A1+1"), ("C1", "word")]);
    activate(&mut window, "Kolumna A");
    let selection = window.app.spreadsheet_selection().unwrap();
    assert!(selection.contains(at("A40")) && !selection.contains(at("B1")));
    right_click(&mut window, "Kolumna B");
    activate(&mut window, "Wstaw kolumnę z lewej");
    undo_and_reopen(
        &mut window,
        &[("B1", ""), ("C1", "2"), ("D1", "word")],
        &[("B1", "2"), ("C1", "word"), ("D1", "")],
    );
    right_click(&mut window, "Wiersz 1");
    activate(&mut window, "Usuń wiersz 1");
    undo_and_reopen(
        &mut window,
        &[("A1", "3"), ("C1", ""), ("A2", "5")],
        &[("A1", "1"), ("C1", "2")],
    );
    // the menu of the toolbar
    activate(&mut window, "Wiersz 1");
    choose(&mut window, "Edycja komórek", "Wstaw wiersz powyżej");
    assert_eq!(
        (shown(&window, "A1"), shown(&window, "A2")),
        ("".into(), "3".into())
    );
    activate(&mut window, "Zaznacz wszystko");
    press_key(&mut window, Key::Delete);
    assert_eq!(window.app.wb.construction().spreadsheet_cells().count(), 0);
}

/// Imports a file with the content through Import Data File.
fn drop_file(window: &mut Headless, name: &str, content: &[u8]) {
    let folder = std::env::temp_dir().join(format!("geokernel-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, content).unwrap();
    window.app.files.data_path = Some(path.to_string_lossy().into_owned());
    // a new area is drawn from its second frame
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
    activate(window, "Otwórz");
    window.frame(DT, Vec::new());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn import_data_file_is_in_the_menu_of_empty_cells() {
    let mut window = table(&[]);
    let has = |window: &Headless| {
        window
            .widgets()
            .iter()
            .any(|w| w.visible && w.label == "Importuj plik danych")
    };
    right_click(&mut window, "A1");
    assert!(!has(&window), "`enableDataImport` needs an empty selection");
    press_key(&mut window, Key::Escape);
    right_click(&mut window, "D5");
    assert!(has(&window));
    activate(&mut window, "Importuj plik danych");
    assert_eq!(window.app.files.data_path.as_deref(), Some(""));
    // a table dropped on the window is passed over (`FileDropTargetListener`)
    window.app.files.data_path = None;
    let folder = std::env::temp_dir().join(format!("geokernel-{}-dropped", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("t.csv");
    std::fs::write(&path, "7,8\n").unwrap();
    window.drop_files(DT, vec![path]);
    window.frame(DT, Vec::new());
    assert_eq!(shown(&window, "A1"), "1");
    assert_eq!(window.app.load_error, None);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_dropped_table_replaces_the_sheet_in_one_undo_step() {
    let mut window = table(&[("D9", "=A1")]);
    window.app.wb.run_line("P = (A1, 2)").unwrap();
    window.app.show_spreadsheet = false;
    let depth = window.app.wb.undo_depth().0;
    drop_file(
        &mut window,
        "marks.csv",
        "\u{feff}name,\"x, y\"\nZażółć,\"0,5\"\n".as_bytes(),
    );
    assert!(window.app.show_spreadsheet);
    assert_eq!(window.app.load_error, None);
    assert_eq!(window.app.wb.undo_depth().0, depth + 1);
    undo_and_reopen(
        &mut window,
        &[
            ("A1", "name"),
            ("B1", "x, y"),
            ("A2", "Zażółć"),
            ("B2", "0.5"),
            ("D9", ""),
        ],
        &[("A1", "1"), ("B1", ""), ("D9", "1")],
    );
}

#[test]
fn a_table_that_is_too_large_is_refused_with_a_message() {
    let mut window = table(&[]);
    let depth = window.app.wb.undo_depth().0;
    let cells = geo_app_core::spreadsheet::MAX_IMPORT_CELLS;
    for content in ["1\n".repeat(cells + 1), "x".repeat(2 << 20)] {
        drop_file(&mut window, "big.DAT", content.as_bytes());
        let error = window.app.load_error.clone().unwrap();
        assert!(
            error.starts_with("big.DAT: ") && error.contains("za duż"),
            "{error}"
        );
        assert_eq!(window.app.wb.undo_depth().0, depth);
        assert_eq!(shown(&window, "A2"), "3");
    }
    drop_file(&mut window, "empty.dat", b"");
    assert!(window.app.load_error.is_some());
}

/// A file with the spreadsheet settings, and the cells A1 = true, A2 = 4321 and
/// B1 = "text".
fn file_sheet(settings: &str) -> Headless {
    let xml = format!(
        r#"<geogebra format="5.0"><spreadsheetView>{settings}</spreadsheetView><construction>
        <element type="boolean" label="A1"><value val="true"/></element>
        <element type="numeric" label="A2"><value val="4321"/></element>
        <expression label="B1" exp="&quot;text&quot;"/><element type="text" label="B1"/>
        </construction></geogebra>"#
    );
    let mut window = sheet(Profile::Desktop, (1200.0, 800.0));
    window.app.wb.load_bytes(xml.as_bytes(), "Sheet").unwrap();
    window.app.show_spreadsheet = true;
    window.frame(DT, Vec::new());
    window.frame(DT, Vec::new());
    window
}

/// Where the text is drawn.
fn drawn(window: &Headless, text: &str) -> Vec<eframe::egui::Rect> {
    let shapes = &window.last_output().unwrap().shapes;
    shapes
        .iter()
        .filter_map(|s| match &s.shape {
            eframe::egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some(shape.galley.rect.translate(shape.pos.to_vec2()))
            }
            _ => None,
        })
        .collect()
}

const LAYOUT: &str = r#"<layout showGrid="true" showHScrollBar="true" showVScrollBar="true""#;

#[test]
fn the_saved_layout_hides_headers_and_shows_checkboxes() {
    let has = |window: &Headless, name: &str| window.widgets().iter().any(|w| w.label == name);
    let window = file_sheet("");
    assert!(has(&window, "Kolumna A") && has(&window, "Wiersz 1"));
    assert_eq!(drawn(&window, "true").len(), 1);
    let left = widget(&window, "A1").rect.left();
    let mut window = file_sheet(&format!(
        r#"{LAYOUT} showColumnHeader="false" showRowHeader="false" allowSpecialEditor="true"/>"#
    ));
    assert!(!has(&window, "Kolumna A") && !has(&window, "Wiersz 1"));
    assert!(widget(&window, "A1").rect.left() < left);
    assert_eq!(drawn(&window, "true").len(), 0);
    activate(&mut window, "A1");
    undo_and_reopen(&mut window, &[("A1", "false")], &[("A1", "true")]);
    let bytes = window.app.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "reopened").unwrap();
    assert_eq!(
        reopened.spreadsheet_grid().layout,
        window.app.wb.spreadsheet_grid().layout
    );
}

#[test]
fn saved_cell_formats_are_drawn_and_kept() {
    use eframe::egui::{Color32, Shape};
    let window =
        file_sheet(r#"<spreadsheetCellFormat formatMap="0,1,a,2,c,-16711936,f,1:1,-1,b,8"/>"#);
    let cell = widget(&window, "A2").rect;
    // aligned to the left, and bold
    let text = drawn(&window, "4321");
    assert_eq!(text.len(), 2);
    assert!(text.iter().all(|rect| rect.right() < cell.center().x));
    // a text is on the left without a format
    let text = drawn(&window, "text");
    assert!(text[0].left() < widget(&window, "B1").rect.center().x);
    let shapes = &window.last_output().unwrap().shapes;
    assert!(shapes.iter().any(|s| matches!(
        &s.shape,
        Shape::Rect(rect) if rect.fill == Color32::from_rgb(0, 255, 0)
            && rect.rect.contains(cell.center())
    )));
    let below = widget(&window, "B7").rect;
    assert!(shapes.iter().any(|s| matches!(
        &s.shape,
        Shape::LineSegment { points, stroke } if stroke.color == crate::theme::TEXT
            && (points[0].y - (below.bottom() - 0.5)).abs() < 0.1
            && (points[0].x - below.left()).abs() < 0.1
    )));
    let bytes = window.app.wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "reopened").unwrap();
    assert_eq!(
        reopened.spreadsheet_grid(),
        window.app.wb.spreadsheet_grid()
    );
}

#[test]
fn cells_beyond_the_construction_step_are_empty_in_the_editor() {
    let mut window = table(&[("A1", "3"), ("B1", "=A1+1")]);
    assert!(window.app.wb.set_construction_step(0));
    window.frame(DT, Vec::new());
    let text = |window: &Headless, cell: &str| window.app.wb.spreadsheet_cell_text(at(cell));
    assert_eq!(
        (text(&window, "A1"), text(&window, "B1")),
        ("3".into(), String::new())
    );
    for (cell, input) in [("B1", ""), ("A1", "3")] {
        window.app.select_spreadsheet_cell(at(cell));
        assert_eq!(window.app.spreadsheet_editor.as_ref().unwrap().draft, input);
    }
}

#[test]
fn the_grid_leaves_the_general_shortcuts_general() {
    // `GlobalKeyDispatcherD` sees the keys of the `JTable` first: F5 puts
    // the label of the selected object into the input bar, Ctrl+Z undoes.
    let mut window = table(&[("B1", "4")]);
    activate(&mut window, "B1");
    let b1 = window.app.wb.construction().id("B1");
    window.app.select_only(b1);
    press_key(&mut window, Key::F5);
    assert_eq!(window.app.input.trim(), "B1");
    let depth = window.app.wb.undo_depth().0;
    press_with(&mut window, Key::Z, Modifiers::COMMAND);
    assert_eq!(window.app.wb.undo_depth().0, depth - 1);
}

#[test]
fn a_cell_tooltip_is_the_long_description_of_its_object() {
    // `SpreadsheetMouseListenerD`: `getLongDescriptionHTML(true, true)`
    let mut window = table(&[("B1", "=A1 + A2")]);
    let at_cell = widget(&window, "B1").rect.center();
    window.frame(DT, vec![Event::PointerMoved(at_cell)]);
    for _ in 0..90 {
        window.frame(DT, Vec::new());
    }
    let out = window.last_output().unwrap();
    let texts: Vec<String> = out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            eframe::egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t.starts_with("Liczba B1")),
        "{texts:?}"
    );
}

#[test]
fn the_cell_menus_toggle_the_point_and_its_label_in_separate_undo_steps() {
    let mut window = table(&[("B1", "=(2, 3)")]);
    let flags = |window: &Headless| {
        let wb = &window.app.wb;
        let c = wb.construction();
        let id = c.id("B1").unwrap();
        (wb.is_drawn(id), c.drawing_style(id).show_label)
    };
    let (shown, labelled) = flags(&window);
    assert!(shown);
    activate(&mut window, "B1");
    choose(&mut window, "Edycja komórek", "Pokaż etykietę");
    assert_eq!(flags(&window), (true, !labelled));
    right_click(&mut window, "B1");
    activate(&mut window, "Pokaż obiekt");
    assert_eq!(flags(&window), (false, !labelled));
    assert!(window.app.undo());
    assert_eq!(flags(&window), (true, !labelled));
    assert!(window.app.undo());
    assert_eq!(flags(&window), (true, labelled));
}
