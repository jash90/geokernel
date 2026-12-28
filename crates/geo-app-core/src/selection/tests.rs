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
fn cut_recalls_the_previous_selection_only_on_immediate_undo() {
    let mut app = app("k=2\nm=4\nw=Slider(k,m,k/10)\nd=2w");
    select(&mut app, &["w", "k"]);
    assert!(app.cut_selection());
    assert!(app.selected_labels().is_empty());
    assert!(app.undo());
    assert_eq!(app.selected_labels(), ["w", "k"]);
    assert_eq!(app.wb.selected, Some(id(&app, "k")));
    assert!(app.redo());
    assert!(app.selected_labels().is_empty());
    assert!(app.undo());
    assert!(app.selected_labels().is_empty());
    select(&mut app, &["w"]);
    assert!(app.cut_selection());
    app.wb.run_line("w=7").unwrap();
    assert!(app.selected_labels().is_empty());
    assert!(app.undo());
    assert!(app.undo());
    assert!(app.selected_labels().is_empty());
}

#[test]
fn cut_skips_a_locked_angle_on_copy_and_still_deletes_it() {
    let mut app = app("k=2\nw=Slider(k*10°,40°,1°)\nd=2w");
    select(&mut app, &["k"]);
    assert!(app.copy_selection());
    select(&mut app, &[]);
    assert!(!app.copy_selection());
    assert!(app.can_paste());
    select(&mut app, &["w"]);
    assert!(app.cut_selection());
    assert!(!app.can_paste());
    assert!(app.wb.construction().id("k").is_some());
    assert!(app.wb.construction().id("w").is_none());
    assert!(app.wb.construction().id("d").is_none());
    assert!(app.undo());
    assert_eq!(app.selected_labels(), ["w"]);
    assert!(app.wb.construction().id("d").is_some());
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

fn assert_point(app: &App, label: &str, expected: (f64, f64)) {
    let c = app.wb.construction();
    let (x, y) = c.point(id(app, label)).unwrap();
    assert!(
        (x - expected.0).abs() <= 1e-9 && (y - expected.1).abs() <= 1e-9,
        "{label} = ({x}, {y}), expected {expected:?}"
    );
}

fn object_labels(app: &App) -> Vec<String> {
    let c = app.wb.construction();
    let labels = app.wb.object_ids().map(|id| c.label(id).to_owned());
    labels.collect()
}

/// CopyPasteD (Desktop 112919f): `copyToXML` writes the objects in
/// construction order, `handleLabels` names them in selection order.
#[test]
fn a_paste_reserves_the_names_in_the_order_of_the_selection() {
    const SOURCE: &str = "A_{2} = (0, 0)\nA_{10} = (1, 0)";
    // The selection, then the new labels of `A_{2}` and `A_{10}`.
    for (selection, origin, unit) in [
        (["A_{10}", "A_{2}"], "A_{3}", "A_{1}"),
        (["A_{2}", "A_{10}"], "A_{1}", "A_{3}"),
    ] {
        let mut app = app(SOURCE);
        select(&mut app, &selection);
        assert!(app.copy_selection());
        // The copy itself stays in construction order.
        let copied = app.clipboard.clone().unwrap();
        assert_eq!(copied.labels(), ["A_{2}", "A_{10}"], "{selection:?}");
        // Another document that has both names: the same pattern, and the
        // returned labels follow `labels()`.
        let mut other = Workbench::from_script("A_{2} = (5, 5)\nA_{10} = (6, 6)").unwrap();
        let mut clipboard = copied.clone();
        let pasted = other.paste_objects(&mut clipboard).unwrap();
        assert_eq!(pasted, [origin, unit], "{selection:?}");
        let c = other.construction();
        let point = |label: &str| c.point(c.id(label).unwrap()).unwrap();
        let (first, second) = (point(origin), point(unit));
        assert!(first.0.abs() <= 1e-9 && first.1.abs() <= 1e-9, "{first:?}");
        assert!(
            (second.0 - 1.).abs() <= 1e-9 && second.1.abs() <= 1e-9,
            "{second:?}"
        );
        // The same document.
        assert!(app.paste());
        assert_eq!(
            object_labels(&app),
            ["A_{2}", "A_{10}", origin, unit],
            "{selection:?}"
        );
        assert_point(&app, origin, (0., 0.));
        assert_point(&app, unit, (1., 0.));
        assert_point(&app, "A_{2}", (0., 0.));
        assert_point(&app, "A_{10}", (1., 0.));
    }
}

/// CopyPasteD (Desktop 112919f): the slider selected first takes the first
/// free index, although the number it reads was constructed before it.
#[test]
fn a_slider_selected_before_its_input_is_named_first() {
    let mut app = app("k_{1} = 2\nk = Slider(k_{1}, 10)\nd = 2k");
    select(&mut app, &["k", "k_{1}"]);
    assert!(app.copy_selection());
    let copied = app.clipboard.as_ref().unwrap().labels().to_vec();
    assert_eq!(copied[..2], ["k_{1}", "k"]);
    app.wb = Workbench::from_script("k = 7").unwrap();
    assert!(app.paste());
    let mut labels = object_labels(&app);
    labels.sort();
    assert_eq!(labels, ["d", "k", "k_{1}", "k_{2}"]);
    let number = |app: &App, label: &str| app.wb.construction().numeric_value(label).unwrap();
    assert!((number(&app, "k") - 7.).abs() <= 1e-9);
    assert!((number(&app, "k_{2}") - 2.).abs() <= 1e-9);
    let c = app.wb.construction();
    let slider = id(&app, "k_{1}");
    assert_eq!(c.slider_bound_sources(slider)[0].as_deref(), Some("k_{2}"));
    assert!((number(&app, "d") - 2. * number(&app, "k_{1}")).abs() <= 1e-9);
    app.wb.run_line("SetValue(k_{1}, 5)").unwrap();
    assert!((number(&app, "k_{1}") - 5.).abs() <= 1e-9);
    assert!((number(&app, "d") - 10.).abs() <= 1e-9);
    assert!((number(&app, "k") - 7.).abs() <= 1e-9);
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
