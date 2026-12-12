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
