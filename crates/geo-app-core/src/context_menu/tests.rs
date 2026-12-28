use super::*;
use crate::workbench::Workbench;

fn app(script: &str) -> App {
    App::new(Workbench::from_script(script).unwrap(), None)
}

fn id(app: &App, label: &str) -> Id {
    app.wb.construction().id(label).unwrap()
}

#[test]
fn a_secondary_click_on_an_object_selects_it_and_lists_its_rows() {
    let mut app = app("A = (1, 2)\nB = (3, 4)\ns = Segment(A, B)");
    let s = id(&app, "s");
    app.open_context_menu_at(Some(s), (10.0, 20.0));
    assert_eq!(app.selected_labels(), ["s"]);
    assert_eq!(app.context_menu_title(), "Odcinek s");
    let items: Vec<MenuItem> = app.context_menu_items().iter().map(|(i, _)| *i).collect();
    assert!(items.contains(&MenuItem::ShowObject));
    assert!(items.contains(&MenuItem::ShowLabel));
    assert_eq!(
        &items[items.len() - 3..],
        [MenuItem::Rename, MenuItem::Delete, MenuItem::Properties]
    );
    let shown = app.context_menu_items()[0].1;
    assert_eq!(shown, Some(true));
    app.run_context_item(MenuItem::ShowObject);
    assert!(app.context_menu.is_none());
    assert_eq!(app.wb.property_value(s, Field::Visible), "false");
}

fn show_object_row(app: &mut App, labels: &[&str]) -> Option<bool> {
    let ids: Vec<_> = labels.iter().map(|name| id(app, name)).collect();
    app.select_objects(&ids);
    app.open_context_menu_by_key((1.0, 2.0), None);
    app.context_menu_items()
        .into_iter()
        .find(|(item, _)| *item == MenuItem::ShowObject)
        .and_then(|(_, on)| on)
}

#[test]
fn the_menu_can_hide_a_locked_box_plot_while_the_dialog_cannot() {
    let mut app = app("box = BoxPlot(1,1,{1,2,3,4,5})");
    let chart = id(&app, "box");
    assert!(!Field::Visible.supports(app.wb.construction(), chart));
    assert!(app
        .wb
        .edit_property(&["box".into()], Field::Visible, "false", None)
        .is_err());
    let before = app.wb.undo_depth().0;
    for shown in [true, false] {
        assert_eq!(show_object_row(&mut app, &["box"]), Some(shown));
        app.run_context_item(MenuItem::ShowObject);
        assert_eq!(app.wb.is_euclidian_visible(id(&app, "box")), !shown);
    }
    assert_eq!(app.wb.undo_depth().0, before + 2);
    assert!(app.wb.undo());
    assert_eq!(show_object_row(&mut app, &["box"]), Some(false));
    assert!(app.wb.redo());
    assert!(app.wb.is_euclidian_visible(id(&app, "box")));
    assert!(!Field::Visible.supports(app.wb.construction(), id(&app, "box")));
}

#[test]
fn the_first_object_sets_all_show_flags_without_removing_a_condition() {
    let mut app = app("A = (0,0)\nB = (1,1)\nn = 2\nb = n>1\nbox = BoxPlot(1,1,{1,2,3})");
    app.wb
        .run_input_line("SetConditionToShowObject(B,b)")
        .unwrap();
    app.wb.toggle_visible(id(&app, "A"));
    let flags = |app: &App| ["A", "B", "box"].map(|name| app.wb.show_flag(id(app, name)));
    assert_eq!(flags(&app), [false, true, true]);
    let before = app.wb.undo_depth().0;
    assert_eq!(show_object_row(&mut app, &["B", "box"]), None);
    app.run_context_item(MenuItem::ShowObject);
    assert_eq!(flags(&app), [false, true, true]);
    assert_eq!(show_object_row(&mut app, &["box", "A", "B"]), Some(true));
    app.run_context_item(MenuItem::ShowObject);
    assert_eq!(flags(&app), [false, false, false]);
    assert!(app.wb.is_visible(id(&app, "B")));
    assert_eq!(app.wb.undo_depth().0, before + 1);
    assert!(app.wb.undo());
    assert_eq!(flags(&app), [false, true, true]);
    assert_eq!(show_object_row(&mut app, &["A", "box", "B"]), Some(false));
    app.run_context_item(MenuItem::ShowObject);
    assert_eq!(flags(&app), [true, true, true]);
    assert_eq!(app.wb.undo_depth().0, before + 1);
    assert_eq!(show_object_row(&mut app, &["B"]), None);
}

#[test]
fn the_visibility_row_needs_a_drawable_without_a_condition() {
    let mut app=app("n = 2\nb = n>1\nL = {1,2,3}\nN = {n,n}\nG = {(0,1),(1,2)}\nH = {}\nU = (0/0,0)\nt = true\ns = Slider(0,5)");
    for label in ["n", "b", "L", "U"] {
        assert_eq!(show_object_row(&mut app, &[label]), None, "{label}");
    }
    for label in ["N", "G", "H", "s", "t"] {
        let shown = app.wb.show_flag(id(&app, label));
        assert_eq!(show_object_row(&mut app, &[label]), Some(shown), "{label}");
    }
}

#[test]
fn the_menu_sets_every_side_with_its_polygon() {
    let mut app = app("A = (0,0)\nB = (1,0)\nC = (0,1)\np = Polygon(A,B,C)");
    app.wb.toggle_visible(id(&app, "a"));
    let flags = |app: &App| ["p", "a", "b", "c", "A"].map(|name| app.wb.show_flag(id(app, name)));
    assert_eq!(flags(&app), [true, false, true, true, true]);
    let before = app.wb.undo_depth().0;
    assert_eq!(show_object_row(&mut app, &["p", "a"]), Some(true));
    app.run_context_item(MenuItem::ShowObject);
    assert_eq!(flags(&app), [false, false, false, false, true]);
    assert_eq!(app.wb.undo_depth().0, before + 1);
    assert!(app.wb.undo());
    assert_eq!(flags(&app), [true, false, true, true, true]);
    assert_eq!(show_object_row(&mut app, &["a", "p"]), Some(false));
    app.run_context_item(MenuItem::ShowObject);
    assert_eq!(flags(&app), [true; 5]);
}

#[test]
fn showing_a_selection_places_checkboxes_last_to_first_and_creates_the_slider() {
    let mut app = app("A = (0,0)\nt = true\nu = false\nn = 2");
    app.wb.toggle_visible(id(&app, "A"));
    let widgets = |app: &App| {
        let c = app.wb.construction();
        (
            ["t", "u"].map(|name| c.checkbox_style(id(app, name)).position.unwrap_or_default()),
            c.slider_interval(id(app, "n")),
        )
    };
    assert_eq!(widgets(&app), ([[0, 0]; 2], None));
    assert_eq!(
        show_object_row(&mut app, &["A", "n", "t", "u"]),
        Some(false)
    );
    let before = app.wb.undo_depth().0;
    app.run_context_item(MenuItem::ShowObject);
    assert_eq!(app.wb.undo_depth().0, before + 1);
    let shown = ([[5, 35], [5, 5]], Some((-5., 5.)));
    assert_eq!(widgets(&app), shown);
    assert!(app.wb.undo());
    assert_eq!(widgets(&app), ([[0, 0]; 2], None));
    assert!(app.wb.redo());
    assert_eq!(widgets(&app), shown);
    assert_eq!(show_object_row(&mut app, &["A", "n", "t", "u"]), Some(true));
    app.run_context_item(MenuItem::ShowObject);
    for name in ["A", "n", "t", "u"] {
        assert!(!app.wb.show_flag(id(&app, name)));
    }
    assert_eq!(widgets(&app), shown);
}

#[test]
fn the_menu_of_several_objects_has_no_rename_and_deletes_them_all() {
    let mut app = app("A = (1, 2)\nB = (3, 4)\nC = (5, 6)");
    let (a, b) = (id(&app, "A"), id(&app, "B"));
    app.select_objects(&[a, b]);
    app.open_context_menu_by_key((0.0, 0.0), Some((5.0, 5.0)));
    assert_eq!(app.context_menu.as_ref().unwrap().at, (5.0, 5.0));
    assert_eq!(app.context_menu_title(), "Zaznaczenie");
    assert!(!app
        .context_menu_items()
        .iter()
        .any(|(item, _)| *item == MenuItem::Rename));
    app.run_context_item(MenuItem::Delete);
    let c = app.wb.construction();
    assert!(c.id("A").is_none() && c.id("B").is_none() && c.id("C").is_some());
}

#[test]
fn the_view_menu_switches_axes_grid_and_the_navigation_bar() {
    let mut app = app("A = (1, 2)");
    app.open_context_menu_by_key((0.0, 0.0), None);
    assert_eq!(app.context_menu.as_ref().unwrap().target, MenuTarget::View);
    let axes = app.decor.axes;
    app.run_context_item(MenuItem::Axes);
    assert_eq!(app.decor.axes, !axes);
    app.open_context_menu_at(None, (1.0, 1.0));
    let bar = app.navigation_bar();
    app.run_context_item(MenuItem::NavigationBar);
    assert_eq!(app.navigation_bar(), !bar);
    app.open_context_menu_at(None, (1.0, 1.0));
    app.run_context_item(MenuItem::ShowAllObjects);
    assert_eq!(app.view_request, Some(ViewRequest::Fit));
}

#[test]
fn rename_takes_a_free_name_and_refuses_a_taken_one() {
    let mut app = app("A = (1, 2)\nB = (3, 4)");
    let a = id(&app, "A");
    app.open_context_menu_at(Some(a), (0.0, 0.0));
    app.run_context_item(MenuItem::Rename);
    app.rename.as_mut().unwrap().text = "B".into();
    app.submit_rename();
    assert!(app.rename.as_ref().unwrap().error.is_some());
    app.rename.as_mut().unwrap().text = "P".into();
    app.submit_rename();
    assert!(app.rename.is_none());
    assert!(app.wb.construction().id("P").is_some());
}

type Step = fn(&mut App);

/// Plays steps on the point A and the object b: whether A is at (1, 1) and
/// not at the origin, whether b is locked, and whether Z is there.
fn check_lock(object: &str, steps: &[(Step, (bool, bool, bool))]) {
    let mut app = app(&format!("A = (0, 0)\n{object}"));
    for (n, (step, expected)) in steps.iter().enumerate() {
        step(&mut app);
        let c = app.wb.construction();
        let moved = match c.value(id(&app, "A")) {
            geo_kernel::Value::Point { x, .. } => x == 1.0,
            value => panic!("{value:?}"),
        };
        let b = id(&app, "b");
        let field = lock_field(c, b).unwrap();
        let locked = app.wb.property_value(b, field) == "true";
        let shown = (moved, locked, c.id("Z").is_some());
        assert_eq!(shown, *expected, "{object}: after step {}", n + 1);
    }
}

const DRAG: Step = |app| {
    let a = id(app, "A");
    app.wb.begin_drag(Some(a));
    app.wb.drag_point(a, 1.0, 1.0);
    app.wb.end_drag(Some(a), true);
};
const LOCK: Step = |app| {
    let object = id(app, "b");
    app.open_context_menu_at(Some(object), (0.0, 0.0));
    app.run_context_item(MenuItem::Fixed);
};
const TYPE: Step = |app| app.wb.run_line("Z = (-4, 3)").unwrap();
const UNDO: Step = |app| assert!(app.wb.undo());
const REDO: Step = |app| assert!(app.wb.redo());

/// The reference stores the lock of a text or a button alone, and undoes it
/// alone. The chains are recorded from it.
#[test]
fn the_lock_of_a_text_or_a_button_is_undone_by_itself() {
    for object in ["b = \"t\"", "b = Button(\"t\")"] {
        check_lock(
            object,
            &[
                (DRAG, (true, false, false)),
                (LOCK, (true, true, false)),
                (UNDO, (true, false, false)),
                (UNDO, (false, false, false)),
                (REDO, (true, false, false)),
                (REDO, (true, true, false)),
            ],
        );
        check_lock(
            object,
            &[
                (LOCK, (false, true, false)),
                (DRAG, (true, true, false)),
                (LOCK, (true, false, false)),
                (UNDO, (true, true, false)),
                (UNDO, (false, true, false)),
                (UNDO, (false, false, false)),
                (REDO, (false, true, false)),
                (REDO, (true, true, false)),
                (REDO, (true, false, false)),
            ],
        );
        check_lock(
            object,
            &[
                (LOCK, (false, true, false)),
                (TYPE, (false, true, true)),
                (UNDO, (false, false, false)),
                (UNDO, (false, false, false)),
                (REDO, (false, true, false)),
                (REDO, (false, true, true)),
            ],
        );
    }
}

/// The row is there for the first object of these kinds only
/// (`ContextMenuGeoElementD.addForAllItems`), and locks what lies in the
/// plane with it: the place of a slider or a check box, else the object.
#[test]
fn only_objects_the_menu_can_lock_have_the_row() {
    let script = "A = (0, 0)\nB = (1, 1)\nf = Segment(A, B)\na = Slider(0, 5)\nn = 3\n\
                  b = true\nt = \"t\"\nk = Button(\"k\")";
    let mut app = app(script);
    app.wb.run_input_line("box = InputBox(n)").unwrap();
    let row = |app: &mut App, labels: &[&str]| {
        let ids: Vec<_> = labels.iter().map(|label| id(app, label)).collect();
        app.select_objects(&ids);
        app.open_context_menu_at(ids.first().copied(), (0.0, 0.0));
        let rows = app.context_menu_items();
        rows.into_iter()
            .find(|(item, _)| matches!(item, MenuItem::Fixed | MenuItem::CheckboxFixed))
    };
    for label in ["A", "f", "n"] {
        assert_eq!(row(&mut app, &[label]), None, "{label}");
    }
    for label in ["a", "b", "t", "k", "box"] {
        let item = if label == "b" {
            MenuItem::CheckboxFixed
        } else {
            MenuItem::Fixed
        };
        // GeoBoolean starts with its position locked. The other objects
        // in this construction start unlocked.
        let initial = label == "b";
        for locked in [initial, !initial] {
            assert_eq!(
                row(&mut app, &[label]),
                Some((item, Some(locked))),
                "{label}"
            );
            let before = app.wb.undo_depth().0;
            app.run_context_item(item);
            assert_eq!(app.wb.undo_depth().0, before + 1, "{label}");
        }
    }
    // `GeoNumeric.isSlider`: a hidden slider is none
    let hide = |app: &mut App, shown| {
        let slider = ["a".to_owned()];
        app.wb
            .edit_property(&slider, Field::Visible, shown, None)
            .unwrap();
    };
    hide(&mut app, "false");
    assert_eq!(row(&mut app, &["a"]), None);
    hide(&mut app, "true");
    assert!(row(&mut app, &["a"]).is_some());
    // the first object has the say; the objects of its kind follow
    assert_eq!(row(&mut app, &["A", "t"]), None);
    assert_eq!(
        row(&mut app, &["t", "A"]),
        Some((MenuItem::Fixed, Some(false)))
    );
    app.run_context_item(MenuItem::Fixed);
    for label in ["t", "A"] {
        let id = id(&app, label);
        assert_eq!(app.wb.property_value(id, Field::Fixed), "true", "{label}");
    }
}

/// The objects of the reference's cases of the lock row with several kinds
/// selected (GeoGebra 112919f): two check boxes, two sliders, two texts, a
/// point and a Boolean value with a definition.
const MIXED: &str = "p = true\nq = false\na = Slider(0, 10)\nb = Slider(0, 20)\n\
                     t = \"T\"\nu = \"U\"\nP = (2, 2)\nr = a > 3";

fn flag(app: &App, label: &str, field: Field) -> bool {
    app.wb.property_value(id(app, label), field) == "true"
}

/// The lock that the menu of a text or a slider gives `label`: the place of
/// a slider (`setSliderFixed`), else the object (`setFixed`).
fn locked(app: &App, label: &str) -> bool {
    let field = match label {
        "a" | "b" => Field::SliderFixed,
        _ => Field::Fixed,
    };
    flag(app, label, field)
}

fn locks(app: &App, labels: &[&str]) -> Vec<bool> {
    labels.iter().map(|label| locked(app, label)).collect()
}

/// Selects `labels` in this order, opens their menu and gives its lock row.
fn lock_row(app: &mut App, labels: &[&str]) -> Option<(MenuItem, Option<bool>)> {
    let ids: Vec<_> = labels.iter().map(|label| id(app, label)).collect();
    app.select_objects(&ids);
    assert_eq!(app.selected_labels(), labels, "the order of the selection");
    app.open_context_menu_by_key((0.0, 0.0), None);
    let rows = app.context_menu_items();
    rows.into_iter()
        .find(|(item, _)| matches!(item, MenuItem::Fixed | MenuItem::CheckboxFixed))
}

fn run_lock_row(app: &mut App, labels: &[&str]) -> MenuItem {
    let (item, _) = lock_row(app, labels).unwrap_or_else(|| panic!("no row for {labels:?}"));
    app.run_context_item(item);
    assert!(app.context_menu.is_none());
    item
}

/// A new `GeoBoolean` is locked in its place (`checkboxFixed = true`): the
/// cases start with every check box locked, by its own menu.
fn lock_check_boxes(app: &mut App) {
    for label in ["p", "q", "r"] {
        if !flag(app, label, Field::CheckboxFixed) {
            assert_eq!(run_lock_row(app, &[label]), MenuItem::CheckboxFixed);
        }
        assert!(flag(app, label, Field::CheckboxFixed), "{label}");
    }
}

fn has_z(app: &App) -> bool {
    app.wb.construction().id("Z").is_some()
}

/// `fixObjectCmd` with `fixGeo`: the row of a text locks every object that
/// is `isFixable` and the place of a slider that is shown, in one step that
/// stores no document (`UpdateStyleActionStore`). Its undo and its redo set
/// all of them, and the undo of the next step takes the lock back too.
#[test]
fn the_lock_row_of_a_text_locks_sliders_and_points_in_one_step_of_looks() {
    let cases: [&[&str]; 3] = [&["t", "a"], &["t", "b", "a"], &["t", "P", "a"]];
    for labels in cases {
        let mut app = app(MIXED);
        let all = ["t", "u", "a", "b", "P"];
        let free = locks(&app, &all);
        assert_eq!(free, [false; 5], "{labels:?}");
        let before = app.wb.undo_depth().0;
        assert_eq!(
            lock_row(&mut app, labels),
            Some((MenuItem::Fixed, Some(false))),
            "{labels:?}"
        );
        app.run_context_item(MenuItem::Fixed);
        assert_eq!(locks(&app, labels), vec![true; labels.len()], "{labels:?}");
        // a slider takes the lock of its place only, the others stay
        for slider in ["a", "b"] {
            assert!(!flag(&app, slider, Field::Fixed), "{labels:?}: {slider}");
        }
        for other in all.into_iter().filter(|label| !labels.contains(label)) {
            assert!(!locked(&app, other), "{labels:?}: {other}");
        }
        assert_eq!(app.wb.undo_depth().0, before + 1, "{labels:?}");
        assert!(app.wb.undo());
        assert_eq!(locks(&app, &all), free, "{labels:?}: undo");
        assert_eq!(app.wb.undo_depth().0, before, "{labels:?}");
        assert!(app.wb.redo());
        assert_eq!(
            locks(&app, labels),
            vec![true; labels.len()],
            "{labels:?}: redo"
        );
        TYPE(&mut app);
        assert!(has_z(&app));
        assert!(app.wb.undo());
        assert!(!has_z(&app));
        assert_eq!(locks(&app, &all), free, "{labels:?}: the undo of Z");
    }
}

/// `fixObjectNumericCmd`: the row of a slider locks the place of every
/// slider and every other object, in one step that stores the document
/// (`storeUndoInfo`), so the undo of the next step keeps the locks.
#[test]
fn the_lock_row_of_a_slider_locks_texts_and_points_in_one_document_step() {
    let cases: [&[&str]; 3] = [&["a", "t"], &["a", "b", "t"], &["a", "P", "t"]];
    for labels in cases {
        let mut app = app(MIXED);
        let all = ["t", "u", "a", "b", "P"];
        let free = locks(&app, &all);
        let before = app.wb.undo_depth().0;
        assert_eq!(
            lock_row(&mut app, labels),
            Some((MenuItem::Fixed, Some(false))),
            "{labels:?}"
        );
        app.run_context_item(MenuItem::Fixed);
        let set = vec![true; labels.len()];
        assert_eq!(locks(&app, labels), set, "{labels:?}");
        for other in all.into_iter().filter(|label| !labels.contains(label)) {
            assert!(!locked(&app, other), "{labels:?}: {other}");
        }
        assert_eq!(app.wb.undo_depth().0, before + 1, "{labels:?}");
        assert!(app.wb.undo());
        assert_eq!(locks(&app, &all), free, "{labels:?}: undo");
        assert!(app.wb.redo());
        assert_eq!(locks(&app, labels), set, "{labels:?}: redo");
        TYPE(&mut app);
        assert!(app.wb.undo());
        assert!(!has_z(&app));
        assert_eq!(locks(&app, labels), set, "{labels:?}: the undo of Z");
        assert!(app.wb.undo());
        assert_eq!(locks(&app, &all), free, "{labels:?}: the undo of the lock");
    }
}

/// A check box after a slider or a text takes `setFixed`, the lock of the
/// object and not of its place, when it is `isFixable`; a Boolean value
/// with a definition is not (`GeoBoolean.isFixable`) and stays as it is.
#[test]
fn a_check_box_after_a_slider_or_a_text_takes_the_lock_of_the_object() {
    let places = |app: &App| ["p", "q", "r"].map(|label| flag(app, label, Field::CheckboxFixed));
    // the leader, the check box after it, and whether that one is fixable
    for (first, second, fixable) in [
        ("a", "p", true),
        ("t", "p", true),
        ("a", "r", false),
        ("t", "r", false),
    ] {
        let mut app = app(MIXED);
        let case = format!("{first}, {second}");
        let placed = places(&app);
        let before = app.wb.undo_depth().0;
        assert_eq!(
            run_lock_row(&mut app, &[first, second]),
            MenuItem::Fixed,
            "{case}"
        );
        assert!(locked(&app, first), "{case}");
        assert_eq!(flag(&app, second, Field::Fixed), fixable, "{case}");
        // neither the place of a check box nor another one changes
        assert_eq!(places(&app), placed, "{case}");
        for other in ["p", "q", "r"].into_iter().filter(|&label| label != second) {
            assert!(!flag(&app, other, Field::Fixed), "{case}: {other}");
        }
        assert_eq!(app.wb.undo_depth().0, before + 1, "{case}");
        assert!(app.wb.undo());
        assert!(!locked(&app, first), "{case}: undo");
        assert!(!flag(&app, second, Field::Fixed), "{case}: undo");
        assert!(app.wb.redo());
        assert!(locked(&app, first), "{case}: redo");
        assert_eq!(flag(&app, second, Field::Fixed), fixable, "{case}: redo");
        assert_eq!(places(&app), placed, "{case}: redo");
    }
}

/// `addForAllItems` asks only `isGeoBoolean`: a Boolean value with a
/// definition has the row and `fixCheckboxCmd` changes its
/// `checkboxFixed`, though the properties window has no such field for it
/// (`FixCheckboxModel.isValidAt`).
#[test]
fn a_boolean_value_with_a_definition_has_the_lock_row_of_a_check_box() {
    let mut app = app(MIXED);
    let r = id(&app, "r");
    assert!(!Field::CheckboxFixed.supports(app.wb.construction(), r));
    assert!(!Field::Fixed.supports(app.wb.construction(), r));
    assert!(app
        .wb
        .edit_property(&["r".into()], Field::CheckboxFixed, "true", None)
        .is_err());
    for label in ["p", "q", "r"] {
        let on = flag(&app, label, Field::CheckboxFixed);
        assert_eq!(
            lock_row(&mut app, &[label]),
            Some((MenuItem::CheckboxFixed, Some(on))),
            "{label}"
        );
    }
    lock_check_boxes(&mut app);
    for label in ["p", "q", "r"] {
        let before = app.wb.undo_depth().0;
        assert_eq!(
            lock_row(&mut app, &[label]),
            Some((MenuItem::CheckboxFixed, Some(true))),
            "{label}"
        );
        app.run_context_item(MenuItem::CheckboxFixed);
        assert!(!flag(&app, label, Field::CheckboxFixed), "{label}");
        assert!(!flag(&app, label, Field::Fixed), "{label}");
        assert_eq!(app.wb.undo_depth().0, before + 1, "{label}");
        // the document of the step before has the check box locked
        assert!(app.wb.undo());
        assert!(flag(&app, label, Field::CheckboxFixed), "{label}: undo");
    }
    // several change each by itself, in one step
    lock_check_boxes(&mut app);
    run_lock_row(&mut app, &["q"]);
    let places = |app: &App| ["p", "q", "r"].map(|label| flag(app, label, Field::CheckboxFixed));
    assert_eq!(places(&app), [true, false, true]);
    let before = app.wb.undo_depth().0;
    assert_eq!(
        run_lock_row(&mut app, &["p", "q", "r"]),
        MenuItem::CheckboxFixed
    );
    assert_eq!(places(&app), [false, true, false]);
    assert_eq!(app.wb.undo_depth().0, before + 1);
    assert!(app.wb.undo());
    assert!(flag(&app, "p", Field::CheckboxFixed) && flag(&app, "r", Field::CheckboxFixed));
}

/// `fixCheckboxCmd` goes from the last object to the first and casts each
/// to `GeoBoolean`: at an object of another kind it throws, before
/// `storeUndoInfo`. So only the check boxes after the last such object
/// change, in no undo step, and nothing fails here.
#[test]
fn the_lock_row_of_a_check_box_stops_at_an_object_of_another_kind() {
    let places = |app: &App| ["p", "q", "r"].map(|label| flag(app, label, Field::CheckboxFixed));
    let others = |app: &App| locks(app, &["a", "b", "t", "u", "P", "p", "q", "r"]);
    let cases: [(&[&str], [bool; 3]); 6] = [
        (&["p", "a"], [true, true, true]),
        (&["p", "q", "a"], [true, true, true]),
        (&["p", "a", "q"], [true, false, true]),
        (&["p", "t", "r"], [true, true, false]),
        (&["r", "P", "p", "q"], [false, false, true]),
        (&["p", "a", "t", "q", "r"], [true, false, false]),
    ];
    for (labels, expected) in cases {
        let mut app = app(MIXED);
        lock_check_boxes(&mut app);
        let free = others(&app);
        let before = app.wb.undo_depth();
        assert_eq!(
            lock_row(&mut app, labels),
            Some((MenuItem::CheckboxFixed, Some(true))),
            "{labels:?}"
        );
        app.run_context_item(MenuItem::CheckboxFixed);
        assert_eq!(places(&app), expected, "{labels:?}");
        // no slider, text or point takes a lock, and no step is stored
        assert_eq!(others(&app), free, "{labels:?}");
        assert_eq!(app.wb.undo_depth(), before, "{labels:?}");
        // the undo of the next step loads the document before the change
        TYPE(&mut app);
        assert_eq!(app.wb.undo_depth().0, before.0 + 1, "{labels:?}");
        assert!(app.wb.undo());
        assert!(!has_z(&app), "{labels:?}");
        assert_eq!(places(&app), [true; 3], "{labels:?}: the undo of Z");
        assert_eq!(others(&app), free, "{labels:?}: the undo of Z");
    }
}

/// Sets the show flag of `label` (`setEuclidianVisible`).
fn set_shown(app: &mut App, label: &str, shown: bool) {
    let object = id(app, label);
    if app.wb.show_flag(object) != shown {
        app.wb.toggle_visible(object);
    }
    assert_eq!(app.wb.show_flag(id(app, label)), shown, "{label}");
}

/// Whether `GeoElement.isFixable` holds for `label`, as `Workbench::lock`
/// asks it.
fn fixable(app: &App, label: &str) -> bool {
    let object = id(app, label);
    Field::Fixed.supports(app.wb.construction(), object) && app.wb.offers_to(Field::Fixed, object)
}

/// `fixObjectNumericCmd` calls `setFixed` for every object that is no
/// number, and `GeoElement.setFixed(false)` asks no `isFixable`: a check box
/// that took the lock of the object while hidden loses it by the row of a
/// slider that frees, though it is shown and not `isFixable` now. The lock
/// of its place (`checkboxFixed`) is another flag and stays throughout
/// (GeoGebra 112919f, `ContextMenuGeoElement`).
#[test]
fn the_lock_row_of_a_slider_frees_a_shown_check_box_it_locked_while_hidden() {
    let cases: [&[&str]; 2] = [&["a", "p"], &["a", "p", "q"]];
    for labels in cases {
        let mut app = app(MIXED);
        let boxes = &labels[1..];
        let places =
            |app: &App| ["p", "q", "r"].map(|label| flag(app, label, Field::CheckboxFixed));
        // every place is locked at the start and reads locked throughout
        lock_check_boxes(&mut app);
        let placed = places(&app);
        assert_eq!(placed, [true; 3], "{labels:?}");
        for &label in boxes {
            set_shown(&mut app, label, false);
            assert!(fixable(&app, label), "{labels:?}: {label}");
        }
        assert_eq!(
            lock_row(&mut app, labels),
            Some((MenuItem::Fixed, Some(false))),
            "{labels:?}"
        );
        app.run_context_item(MenuItem::Fixed);
        assert!(locked(&app, "a"), "{labels:?}");
        for &label in boxes {
            assert!(flag(&app, label, Field::Fixed), "{labels:?}: {label}");
        }
        assert_eq!(places(&app), placed, "{labels:?}: lock");

        // shown, the check boxes keep the lock but are not fixable any more
        for &label in boxes {
            set_shown(&mut app, label, true);
            assert!(!fixable(&app, label), "{labels:?}: {label}");
            assert!(flag(&app, label, Field::Fixed), "{labels:?}: {label} shown");
        }
        assert!(locked(&app, "a"), "{labels:?}: shown");
        let before = app.wb.undo_depth().0;
        assert_eq!(
            lock_row(&mut app, labels),
            Some((MenuItem::Fixed, Some(true))),
            "{labels:?}"
        );
        app.run_context_item(MenuItem::Fixed);
        assert!(!locked(&app, "a"), "{labels:?}: unlock");
        for &label in boxes {
            assert!(
                !flag(&app, label, Field::Fixed),
                "{labels:?}: {label} freed"
            );
        }
        // no check box outside the selection changes, nor any place
        for other in ["p", "q", "r"]
            .into_iter()
            .filter(|label| !boxes.contains(label))
        {
            assert!(!flag(&app, other, Field::Fixed), "{labels:?}: {other}");
        }
        assert_eq!(places(&app), placed, "{labels:?}: unlock");
        // one step that stores the document (`storeUndoInfo`)
        assert_eq!(app.wb.undo_depth().0, before + 1, "{labels:?}");
        assert!(app.wb.undo());
        assert!(locked(&app, "a"), "{labels:?}: undo");
        for &label in boxes {
            assert!(flag(&app, label, Field::Fixed), "{labels:?}: {label} undo");
        }
        assert!(app.wb.redo());
        assert!(!locked(&app, "a"), "{labels:?}: redo");
        for &label in boxes {
            assert!(!flag(&app, label, Field::Fixed), "{labels:?}: {label} redo");
        }
        assert_eq!(places(&app), placed, "{labels:?}: redo");

        // locking again gives a shown check box no lock: `setFixed(true)`
        // asks `isFixable`
        assert_eq!(run_lock_row(&mut app, labels), MenuItem::Fixed);
        assert!(locked(&app, "a"), "{labels:?}: again");
        for &label in boxes {
            assert!(
                !flag(&app, label, Field::Fixed),
                "{labels:?}: {label} again"
            );
        }
        assert_eq!(places(&app), placed, "{labels:?}: again");
    }
}

/// `fixObjectCmd` with `fixGeo` asks `isFixable` before `setFixed`, also to
/// free: after the row of a text frees, a check box that is shown now keeps
/// the lock of the object it took while hidden.
#[test]
fn the_lock_row_of_a_text_leaves_the_lock_of_a_shown_check_box() {
    let mut app = app(MIXED);
    let labels = ["t", "p"];
    let placed = flag(&app, "p", Field::CheckboxFixed);
    set_shown(&mut app, "p", false);
    assert_eq!(run_lock_row(&mut app, &labels), MenuItem::Fixed);
    assert!(locked(&app, "t") && flag(&app, "p", Field::Fixed));
    set_shown(&mut app, "p", true);
    assert!(!fixable(&app, "p"));
    assert_eq!(
        lock_row(&mut app, &labels),
        Some((MenuItem::Fixed, Some(true)))
    );
    app.run_context_item(MenuItem::Fixed);
    assert!(!locked(&app, "t"));
    assert!(flag(&app, "p", Field::Fixed));
    assert_eq!(flag(&app, "p", Field::CheckboxFixed), placed);
}

/// A Boolean value with a definition is never `isFixable`: the row of a
/// slider gives it no lock of the object, and freeing changes nothing of it.
#[test]
fn the_lock_row_of_a_slider_never_locks_a_boolean_value_with_a_definition() {
    let mut app = app(MIXED);
    let labels = ["a", "r"];
    let placed = flag(&app, "r", Field::CheckboxFixed);
    for on in [true, false] {
        assert_eq!(run_lock_row(&mut app, &labels), MenuItem::Fixed);
        assert_eq!(locked(&app, "a"), on);
        assert!(!flag(&app, "r", Field::Fixed), "{on}");
        assert_eq!(flag(&app, "r", Field::CheckboxFixed), placed, "{on}");
    }
}
