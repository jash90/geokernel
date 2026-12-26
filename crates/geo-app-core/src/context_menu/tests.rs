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
        for locked in [false, true] {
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
