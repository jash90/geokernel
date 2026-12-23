//! File, Insert File: what the window asks before inserted scripts run.

use super::files::{file_row, press_button, Folder};
use super::*;
use crate::geom::ToEgui;
use geo_app_core::text::{self, Label};
use geo_app_core::workbench::Consent;

fn numbers(h: &Harness<'_, App>) -> [f64; 2] {
    let c = h.state().wb.construction();
    ["a", "a_{1}"].map(|label| match c.value(c.id(label).unwrap()) {
        geo_kernel::Value::Number(value) => value,
        value => panic!("{label} is {value:?}"),
    })
}

#[test]
fn an_inserted_button_changes_the_inserted_number_once_scripts_are_allowed() {
    let folder = Folder::new("insert-script");
    let path = folder.file(
        "button.ggb",
        r#"<geogebra><construction>
        <element type="numeric" label="a"><value val="1"/></element>
        <element type="button" label="b"><show object="true" label="true"/>
        <ggbscript val="SetValue(a, 5)"/><caption val="Run"/></element>
        </construction></geogebra>"#,
    );
    let mut h = harness("a = 1");
    h.state_mut().wb.set_scripts_allowed(true);
    file_row(&mut h, "Wstaw plik…");
    h.state_mut().files.construction_path.as_mut().unwrap().1 = path.to_string_lossy().into();
    h.run();
    press_button(&mut h, "Otwórz");
    press_button(&mut h, "Zmień nazwy wstawianych");
    assert_eq!(h.state().load_error, None);
    assert_eq!(h.state().wb.script_consent(), Consent::Undecided);
    let on_button = h.state().view.unwrap().0.min.egui() + egui::vec2(18.0, 14.0);
    click(&mut h, on_button);
    assert_eq!(numbers(&h), [1.0, 1.0]);
    h.get_by_label(text::label(Label::ScriptsRun)).click();
    h.run();
    let on_button = h.state().view.unwrap().0.min.egui() + egui::vec2(18.0, 14.0);
    click(&mut h, on_button);
    assert_eq!(numbers(&h), [1.0, 5.0]);
}
