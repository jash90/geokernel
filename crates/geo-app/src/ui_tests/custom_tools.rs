use super::*;
use geo_app_core::tool_dialog::Dialog;

fn menu(h: &mut Harness<'_, App>, entry: &str) {
    h.get_by_label("Menu").click();
    h.run();
    h.get_by_label("Narzędzia").click();
    h.run();
    h.get_by_label(entry).click();
    h.run();
}

fn write(h: &mut Harness<'_, App>, label: &str, text: &str) {
    let role = egui::accesskit::Role::TextInput;
    h.get_by_role_and_label(role, label).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by_role_and_label(role, label).type_text(text);
    h.run();
}

#[test]
fn a_tool_is_made_shown_used_and_deleted() {
    let mut h = harness("A = (-4, 1)\nB = (-2, 1)\nM = Midpoint(A, B)\n");
    let id = h.state().wb.construction().id("M");
    h.state_mut().select_only(id);
    menu(&mut h, "Utwórz nowe narzędzie…");
    write(&mut h, "Nazwa narzędzia", "Half way");
    h.get_by_label("Utwórz").click();
    h.run();
    assert!(h.state().tool_dialog.is_none());
    let tool = h.state().wb.custom_tools()[0].clone();
    assert_eq!(
        (tool.name.as_str(), tool.command.as_str()),
        ("Half way", "Halfway")
    );
    assert_eq!(h.state().tool.tool(), Tool::Custom(tool.uid));

    h.state_mut().select_tool(Tool::Move);
    h.run();
    // the button of the toolbar selects the tool and opens the list
    h.get_by_label("Half way").click();
    h.run();
    assert_eq!(h.state().tool.tool(), Tool::Custom(tool.uid));
    assert_eq!(h.get_all_by_label("Half way").count(), 2);
    h.key_press(egui::Key::Escape);
    h.run();
    h.state_mut().select_tool(Tool::Custom(tool.uid));
    h.state_mut().wb.run_line("Halfway(A, M)").unwrap();

    menu(&mut h, "Zarządzaj narzędziami…");
    let row = format!("Half way: {}", tool.syntax());
    h.get_by_label(&row).click();
    h.run();
    h.get_by_label("Usuń").click();
    h.run();
    h.get_by_label("Nie usuwaj").click();
    h.run();
    assert_eq!(h.state().wb.custom_tools().len(), 1);
    h.get_by_label("Usuń").click();
    h.run();
    h.get_by_label("Usuń narzędzie").click();
    h.run();
    assert_eq!(h.state().wb.custom_tools().len(), 1);
    let Some(Dialog::Manage(manager)) = &h.state().tool_dialog else {
        panic!("the dialog is closed");
    };
    assert!(manager.error.as_ref().unwrap().contains("Half way"));
    h.get_by_label("Zamknij").click();
    h.run();
    assert!(h.state().tool_dialog.is_none());

    let made = h.state().wb.construction().id("C").unwrap();
    assert!(h.state_mut().delete_object(made));
    menu(&mut h, "Zarządzaj narzędziami…");
    h.get_by_label(&row).click();
    h.run();
    h.get_by_label("Usuń").click();
    h.run();
    h.get_by_label("Usuń narzędzie").click();
    h.run();
    assert!(h.state().wb.custom_tools().is_empty());
    assert_eq!(h.state().tool.tool(), Tool::Move);
}

#[test]
fn the_toolbar_is_changed_in_its_dialog() {
    let mut h = harness("A = (0, 0)\n");
    menu(&mut h, "Dostosuj pasek narzędzi…");
    let groups = h.state().toolbar.groups.len();
    // the first group is selected
    h.get_by_label("Usuń >").click();
    h.run();
    assert_eq!(h.state().toolbar.groups.len(), groups);
    h.get_by_label("Zastosuj").click();
    h.run();
    assert_eq!(h.state().toolbar.groups.len(), groups - 1);
    assert!(h.state().wb.toolbars().general().is_some());
    // the tool is in the list again
    h.get_by_label("Przesuń").click();
    h.run();
    h.get_by_label("< Wstaw").click();
    h.run();
    h.get_by_label("Grupa 2").click();
    h.run();
    assert!(h.query_by_label("Separator").is_some());
    h.get_by_label("Zastosuj").click();
    h.run();
    assert_eq!(h.state().toolbar.groups.len(), groups);
    h.get_by_label("Przywróć domyślny pasek narzędzi").click();
    h.run();
    h.get_by_label("Zastosuj").click();
    h.run();
    assert!(h.state().wb.toolbars().is_empty());
    h.get_by_label("Zamknij").click();
    h.run();
    assert!(h.state().tool_dialog.is_none());
}

#[test]
fn a_tool_is_drawn_with_its_icon() {
    let png = |color: [u8; 3]| {
        let image = image::RgbImage::from_pixel(200, 100, image::Rgb(color));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    };
    let mut h = harness("A = (0, 0)\nB = (2, 0)\nM = Midpoint(A, B)\n");
    for (name, icon) in [
        ("First", png([9, 8, 7])),
        ("Second", b"no picture".to_vec()),
    ] {
        menu(&mut h, "Utwórz nowe narzędzie…");
        let app = h.state_mut();
        let Some(Dialog::Create(mut creation)) = app.tool_dialog.take() else {
            panic!("no dialog");
        };
        creation.add_output("M");
        creation.propose_inputs();
        creation.texts.name = name.into();
        creation.texts.icon = "icon.png".into();
        creation.texts.icon_data = icon.into();
        creation.name_changed();
        let made = creation.finish(app);
        assert_eq!(made, geo_app_core::tool_dialog::Made::Done);
        h.run();
    }
    let last = h.state().toolbar.groups.len() - 1;
    click(&mut h, group_button(last));
    h.run();
    let name = "icon of a custom tool";
    let textures = h
        .ctx
        .tex_manager()
        .read()
        .allocated()
        .filter(|(_, t)| t.name == name)
        .count();
    assert_eq!(textures, 1);
    menu(&mut h, "Zarządzaj narzędziami…");
    let textures = h
        .ctx
        .tex_manager()
        .read()
        .allocated()
        .filter(|(_, t)| t.name == name)
        .count();
    assert_eq!(textures, 1);
}

#[test]
fn the_toolbar_dialog_switches_to_calculator_and_analysis_definitions() {
    let mut h = harness("A = (0, 0)");
    menu(&mut h, "Dostosuj pasek narzędzi…");
    for (name, panel, group_count) in [
        ("Kalkulator prawdopodobieństwa", 64, 1),
        ("Analiza danych", 70, 4),
    ] {
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Pasek widoku")
            .click();
        h.run();
        super::property_window::click_label(&mut h, name);
        let Some(Dialog::Toolbar(toolbar)) = &h.state().tool_dialog else {
            panic!("toolbar dialog closed while selecting {name}");
        };
        assert_eq!(toolbar.view(), Some(panel));
        assert_eq!(toolbar.menus().len(), group_count);
    }
    h.get_by_label("Usuń >").click();
    h.run();
    h.get_by_label("Zastosuj").click();
    h.run();
    let bars = h.state().wb.toolbars();
    assert_eq!(bars.panel(70), Some("2020 | 2021 | 2022"));
    assert_eq!(bars.panel(64), None);
    assert_eq!(bars.general(), None);
}
