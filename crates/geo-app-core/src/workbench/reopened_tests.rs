//! What a document from a file holds when it is saved and opened again, and
//! what the properties window reads of it.

use super::*;

fn opened(name: &str) -> Workbench {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let mut wb = Workbench::default();
    let bytes = std::fs::read(format!("{dir}/{name}")).unwrap();
    wb.load_bytes(&bytes, name).unwrap();
    wb
}

fn reopened(wb: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    again
        .load_bytes(&wb.export_ggb(None).unwrap(), "file.ggb")
        .unwrap();
    again
}

fn property(wb: &Workbench, label: &str, field: Field) -> String {
    wb.property_value(wb.construction.id(label).unwrap(), field)
}

#[test]
fn a_number_keeps_its_fraction_until_its_value_changes() {
    let wb = opened("saved-template-017.xml");
    assert_eq!(property(&wb, "r", Field::Definition), "1 / 2");
    assert_eq!(property(&reopened(&wb), "r", Field::Definition), "1 / 2");
    for change in ["r = 0.7", "SetValue(r, 0.7)"] {
        let mut wb = opened("saved-template-017.xml");
        wb.run_line(change).unwrap();
        let wb = reopened(&wb);
        let r = wb.construction.id("r").unwrap();
        assert_eq!(wb.construction.value(r), Value::Number(0.7), "{change}");
        assert_eq!(property(&wb, "r", Field::Definition), "0.7", "{change}");
    }
}

#[test]
fn the_properties_window_shows_the_caption_of_a_control_from_a_file() {
    let wb = opened("saved-styles-007.xml");
    assert_eq!(property(&wb, "run", Field::Caption), "Go");
    assert_eq!(property(&wb, "field", Field::Caption), "Value");
    let wb = opened("saved-styles-003.xml");
    assert_eq!(property(&wb, "check", Field::Caption), "Caption 19");
}

#[test]
fn a_new_animation_mode_keeps_a_speed_without_a_value() {
    let mut wb = opened("saved-styles-012.xml");
    let speed = property(&wb, "n", Field::AnimationSpeed);
    assert_eq!(speed, "x(Q) + 1");
    wb.edit_property(&["n".into()], Field::AnimationMode, "3", None)
        .unwrap();
    assert_eq!(property(&wb, "n", Field::AnimationSpeed), speed);
    assert_eq!(property(&reopened(&wb), "n", Field::AnimationSpeed), speed);
}

/// The definition of a cell was the whole saved line after opening, which the
/// next save refused.
#[test]
fn a_cell_with_a_formula_can_be_saved_again_after_opening() {
    for formula in ["1 / 2", "2^3", "(1 / 2, 3)", "(2; 45°)", "2 + 3ί"] {
        let typed = Workbench::from_script(&format!("B1 = {formula}")).unwrap();
        let once = reopened(&typed);
        let twice = reopened(&once);
        let cell = |wb: &Workbench| {
            let id = wb.construction.id("B1").unwrap();
            let definition = property(wb, "B1", Field::Definition);
            (wb.construction.value(id), definition)
        };
        assert_eq!(cell(&once), cell(&typed), "{formula}");
        assert_eq!(cell(&twice), cell(&typed), "{formula}");
    }
}
