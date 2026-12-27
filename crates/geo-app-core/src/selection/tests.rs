use super::*;
use crate::workbench::Workbench;

fn app(script: &str) -> App {
    App::new(Workbench::from_script(script).unwrap(), None)
}

fn id(app: &App, label: &str) -> Id {
    app.wb.construction().id(label).unwrap()
}

fn select(app: &mut App, labels: &[&str]) {
    let ids: Vec<Id> = labels.iter().map(|label| id(app, label)).collect();
    app.select_objects(&ids);
}

fn sorted(app: &App) -> Vec<String> {
    let mut labels = app.selected_labels();
    labels.sort();
    labels
}

const TRIANGLE: &str =
    "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\np = Polygon(A, B, C)\nM = Midpoint(A, B)\nn = 2";

fn set_layer(app: &mut App, label: &str, layer: u8) {
    app.wb
        .edit_property(
            &[label.to_owned()],
            crate::properties::Field::Layer,
            &layer.to_string(),
            None,
        )
        .unwrap();
}

#[test]
fn labels_are_ordered_by_their_trailing_number() {
    let mut labels = ["A10", "B", "A2", "A", "a", "A_{10}", "A_{2}", "1", "12"];
    labels.sort_by(|a, b| compare_labels(a, b));
    assert_eq!(
        labels,
        ["1", "12", "A", "A2", "A10", "A_{10}", "A_{2}", "B", "a"]
    );
}

#[test]
fn everything_and_the_rest_are_selected() {
    let mut app = app(TRIANGLE);
    app.select_all(None);
    assert_eq!(sorted(&app), ["A", "B", "C", "M", "a", "b", "c", "n", "p"]);
    select(&mut app, &["A", "p"]);
    app.invert_selection();
    assert_eq!(sorted(&app), ["B", "C", "M", "a", "b", "c", "n"]);
    app.select_all(None);
    app.invert_selection();
    assert!(app.selected_ids().is_empty());
}

#[test]
fn a_layer_is_selected_when_the_selection_is_in_one() {
    let mut app = app(TRIANGLE);
    set_layer(&mut app, "M", 3);
    set_layer(&mut app, "B", 3);
    assert_eq!(app.selected_layer(), SelectedLayer::NothingSelected);
    app.select_current_layer();
    assert!(app.selected_ids().is_empty());
    select(&mut app, &["M"]);
    assert_eq!(app.selected_layer(), SelectedLayer::Layer(3));
    app.select_current_layer();
    assert_eq!(sorted(&app), ["B", "M"]);
    select(&mut app, &["M", "A"]);
    assert_eq!(app.selected_layer(), SelectedLayer::Mixed);
    app.select_current_layer();
    assert_eq!(sorted(&app), ["A", "M"]);
}

#[test]
fn ancestors_and_descendants_join_the_selection() {
    let mut app = app(TRIANGLE);
    select(&mut app, &["M"]);
    app.select_ancestors();
    assert_eq!(sorted(&app), ["A", "B", "M"]);
    select(&mut app, &["A"]);
    app.select_descendants();
    let all = sorted(&app);
    for label in ["A", "M", "p", "b", "c"] {
        assert!(all.iter().any(|l| l == label), "{label} in {all:?}");
    }
    assert!(!all.iter().any(|l| l == "B" || l == "n"), "{all:?}");
}

#[test]
fn show_hide_takes_the_sides_of_a_polygon_along() {
    let mut app = app(TRIANGLE);
    let shown = |app: &App, label: &str| app.wb.is_visible(id(app, label));
    // The side is hidden first and then follows its polygon.
    select(&mut app, &["p", "a", "M"]);
    app.toggle_selection_visible();
    for label in ["p", "a", "b", "c", "M"] {
        assert!(!shown(&app, label), "{label}");
    }
    assert!(shown(&app, "A"));
    select(&mut app, &["p"]);
    app.toggle_selection_visible();
    for label in ["p", "a", "b", "c"] {
        assert!(shown(&app, label), "{label}");
    }
    assert!(app.undo());
    assert!(!shown(&app, "a"));
    assert!(app.undo());
    assert!(shown(&app, "a") && shown(&app, "M"));
    assert!(!app.wb.can_undo());
}

#[test]
fn the_shortcut_uses_current_visibility_and_places_controls_in_selection_order() {
    let mut app = app("A = (0,0)\nt = true\nu = false\nn = 2\nbox = BoxPlot(1,1,{1,2,3})");
    app.wb.toggle_visible(id(&app, "A"));
    select(&mut app, &["box", "A", "n", "t", "u"]);
    let flags = |app: &App| ["box", "A", "n", "t", "u"].map(|name| app.wb.show_flag(id(app, name)));
    let before = app.wb.undo_depth().0;
    app.toggle_selection_visible();
    assert_eq!(flags(&app), [false, true, true, true, true]);
    let c = app.wb.construction();
    assert_eq!(c.slider_interval(id(&app, "n")), Some((-5., 5.)));
    assert_eq!(c.checkbox_style(id(&app, "t")).position, Some([5, 5]));
    assert_eq!(c.checkbox_style(id(&app, "u")).position, Some([5, 35]));
    assert_eq!(app.wb.undo_depth().0, before + 1);
    app.toggle_selection_visible();
    assert_eq!(flags(&app), [true, false, false, false, false]);
    assert!(app.wb.undo() && app.wb.undo());
    assert_eq!(app.wb.construction().slider_interval(id(&app, "n")), None);
}

#[test]
fn show_hide_does_not_invert_the_flags_of_non_drawable_or_conditional_objects_twice() {
    let mut app = app("B = (1,1)\nC = (2,1)\nn = 2\nU = (0/0,0)\nL = {1,2,3}");
    for line in [
        "SetConditionToShowObject(B,n>1)",
        "SetConditionToShowObject(C,n<1)",
    ] {
        app.wb.run_input_line(line).unwrap();
    }
    select(&mut app, &["B", "C", "U", "L"]);
    for _ in 0..2 {
        app.toggle_selection_visible();
        let state = ["B", "C", "U", "L"].map(|name| {
            let x = id(&app, name);
            (app.wb.show_flag(x), app.wb.is_euclidian_visible(x))
        });
        assert_eq!(
            state,
            [(false, true), (true, false), (true, false), (true, false)]
        );
    }
}

#[test]
fn labels_are_toggled_in_one_step() {
    let mut app = app(TRIANGLE);
    let shown = |app: &App, label: &str| {
        app.wb
            .construction()
            .drawing_style(id(app, label))
            .show_label
    };
    let before = (shown(&app, "A"), shown(&app, "p"));
    select(&mut app, &["A", "p"]);
    app.toggle_selection_labels();
    assert_eq!((shown(&app, "A"), shown(&app, "p")), (!before.0, !before.1));
    assert!(app.undo());
    assert_eq!((shown(&app, "A"), shown(&app, "p")), before);
    assert!(!app.wb.can_undo());
}

#[test]
fn deleting_is_one_step_and_clears_the_selection() {
    let mut app = app(TRIANGLE);
    select(&mut app, &["p", "M", "n"]);
    assert!(app.delete_selection());
    assert!(app.selected_ids().is_empty());
    let labels: Vec<&str> = app
        .wb
        .object_ids()
        .map(|id| app.wb.construction().label(id))
        .collect();
    assert_eq!(labels, ["A", "B", "C"]);
    assert!(!app.delete_selection(), "nothing is selected");
    assert!(app.undo());
    assert_eq!(app.wb.object_ids().count(), 9);
    assert!(!app.wb.can_undo());
}

#[test]
fn copying_keeps_the_selection_and_pasting_clears_it() {
    let mut app = app(TRIANGLE);
    assert!(!app.copy_selection() && !app.can_paste() && !app.paste());
    app.select_tool(Tool::Segment);
    select(&mut app, &["M"]);
    assert!(app.copy_selection());
    assert_eq!(app.tool.tool(), Tool::Move);
    assert_eq!(app.selected_labels(), ["M"]);
    assert!(app
        .clipboard
        .as_ref()
        .unwrap()
        .labels()
        .contains(&"M".to_owned()));
    // An empty selection keeps the copy.
    app.select_only(None);
    assert!(!app.copy_selection() && app.can_paste());
    app.select_tool(Tool::Segment);
    assert!(app.paste());
    assert_eq!(app.tool.tool(), Tool::Move);
    assert!(app.selected_ids().is_empty());
    assert!(app.wb.construction().id("M_{1}").is_some());
    // Another document.
    app.wb = Workbench::from_script("A = (7, 7)").unwrap();
    assert!(app.paste());
    let labels: Vec<&str> = app
        .wb
        .object_ids()
        .map(|id| app.wb.construction().label(id))
        .collect();
    assert_eq!(labels, ["A", "A_{1}", "B", "M"]);
}

#[test]
fn cutting_and_duplicating() {
    let mut app = app(TRIANGLE);
    select(&mut app, &["M"]);
    assert!(app.duplicate_selection());
    assert!(app.wb.construction().id("M_{1}").is_some());
    // `pasteFromXML` stores no checkpoint: nothing to undo yet, and the
    // next step is undone with the paste
    assert!(!app.undo());
    app.wb.run_line("D = (5, 5)").unwrap();
    assert!(app.undo());
    for label in ["M_{1}", "D"] {
        assert!(app.wb.construction().id(label).is_none(), "{label}");
    }
    select(&mut app, &["M"]);
    assert!(app.cut_selection());
    // The inputs go with the cut object, and what they carry.
    let labels: Vec<&str> = app
        .wb
        .object_ids()
        .map(|id| app.wb.construction().label(id))
        .collect();
    assert_eq!(labels, ["C", "n"]);
    assert!(app.paste());
    for label in ["A", "B", "M"] {
        assert!(app.wb.construction().id(label).is_some(), "{label}");
    }
}

#[test]
fn tab_walks_the_objects_in_the_order_of_the_algebra_view() {
    let mut app = app("B = (1, 1)\nA = (0, 0)\nk = Circle(A, B)");
    let mut seen = Vec::new();
    for _ in 0..4 {
        app.select_next(false);
        seen.push(app.selected_labels().join(","));
    }
    assert_eq!(seen, ["B", "A", "k", ""]);
    let mut seen = Vec::new();
    for _ in 0..4 {
        app.select_next(true);
        seen.push(app.selected_labels().join(","));
    }
    assert_eq!(seen, ["k", "A", "B", ""]);
    // Without the Algebra view: the visible objects by label.
    app.show_spreadsheet = true;
    let mut seen = Vec::new();
    for _ in 0..3 {
        app.select_next(false);
        seen.push(app.selected_labels().join(","));
    }
    assert_eq!(seen, ["A", "B", "k"]);
    // A hidden object continues from its own place.
    app.wb.toggle_visible(id(&app, "B"));
    select(&mut app, &["B"]);
    app.select_next(false);
    assert_eq!(app.selected_labels(), ["k"]);
    select(&mut app, &["B"]);
    app.select_next(true);
    assert_eq!(app.selected_labels(), ["A"]);
    // The list `tabOrder` orders them.
    app.wb.run_line("tabOrder = {k, A}").unwrap();
    app.select_only(None);
    app.select_next(false);
    assert_eq!(app.selected_labels(), ["k"]);
}

#[test]
fn a_copy_takes_the_objects_in_the_order_of_the_construction() {
    // In label order `A_{10}` comes before `A_{2}`.
    let mut app = app("A_{2} = (0, 0)\nA_{10} = (1, 0)");
    // The one selected last is `A_{2}`.
    select(&mut app, &["A_{10}", "A_{2}"]);
    let ordered: Vec<&str> = app
        .selected_ids_in_order()
        .into_iter()
        .map(|id| app.wb.construction().label(id))
        .collect();
    assert_eq!(ordered, ["A_{2}", "A_{10}"]);
    assert!(app.copy_selection());
    let labels = app.clipboard.as_ref().unwrap().labels().to_vec();
    assert_eq!(labels, ["A_{2}", "A_{10}"]);
}

#[test]
fn the_selection_keeps_the_order_of_selecting() {
    // `SelectionManager.selectedGeos` is a list: F3 lists the definitions
    // and F5 takes the first object in the order they were selected.
    let mut app = app("A = (1, 2)\nB = (3, 4)\nC = (5, 6)");
    let (a, b, c) = (id(&app, "A"), id(&app, "B"), id(&app, "C"));
    app.select_algebra_object(c, false);
    app.select_algebra_object(a, true);
    app.select_algebra_object(b, true);
    assert_eq!(app.selected_labels(), ["C", "A", "B"]);
    assert!(app.press_shortcut(crate::shortcuts::Chord::plain(crate::shortcuts::Key::F(3))));
    assert_eq!(app.input, "{(5, 6),(1, 2),(3, 4)}");
    app.set_input_draft(String::new());
    app.input_cursor = 0;
    assert!(app.press_shortcut(crate::shortcuts::Chord::plain(crate::shortcuts::Key::F(5))));
    assert_eq!(app.input, " C ");
    // deselecting keeps the order of the others
    app.select_algebra_object(a, true);
    assert_eq!(app.selected_labels(), ["C", "B"]);
}
