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
