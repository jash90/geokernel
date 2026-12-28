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
        assert_eq!(property(&wb, "r", Field::Definition), "0.7", "{change}");
        assert!(wb.undo());
        assert_eq!(property(&wb, "r", Field::Definition), "1 / 2", "{change}");
        assert!(wb.redo());
        assert_eq!(property(&wb, "r", Field::Definition), "0.7", "{change}");
        let wb = reopened(&wb);
        let r = wb.construction.id("r").unwrap();
        assert_eq!(wb.construction.value(r), Value::Number(0.7), "{change}");
        assert_eq!(property(&wb, "r", Field::Definition), "0.7", "{change}");
    }
}

#[test]
fn update_scripts_change_the_definition_before_the_next_save() {
    // The pinned template has SetValue(n,n+1) on A and
    // SetValue(n,10n) on B = A+(1,1).
    let mut wb = opened("saved-template-021.xml");
    wb.set_scripts_allowed(true);
    let definition = |w: &Workbench| property(w, "n", Field::Definition);
    assert_eq!(definition(&wb), "10");
    let a = wb.construction.id("A").unwrap();
    assert!(wb.move_point(a, 3., 4.));
    assert_eq!(definition(&wb), "110");
    assert_eq!(definition(&reopened(&wb)), "110");
    assert!(wb.undo());
    assert_eq!(definition(&wb), "10");
    assert!(wb.redo());
    assert_eq!(definition(&wb), "110");
}

#[test]
fn setting_a_scalar_uses_the_edit_precision_without_changing_the_number() {
    use crate::options::Opt;
    let mut wb = Workbench::from_script("a = 1+2").unwrap();
    let definition = |w: &Workbench| property(w, "a", Field::Definition);
    assert_eq!(definition(&wb), "1 + 2");
    wb.run_line("SetValue(a, 1/3)").unwrap();
    assert_eq!(definition(&wb), "0.33333");
    assert_eq!(wb.construction.numeric_value("a"), Some(1. / 3.));
    assert_eq!(definition(&reopened(&wb)), "0.33333");
    wb.set_option(Opt::Rounding, "6").unwrap();
    assert_eq!(definition(&wb), "0.3333333333");
    assert_eq!(definition(&reopened(&wb)), "0.3333333333");
    assert!(wb.undo() && wb.undo());
    assert_eq!(definition(&wb), "1 + 2");
    assert!(wb.redo());
    assert_eq!(definition(&wb), "0.33333");
    wb.run_line("a = 2/7").unwrap();
    assert_eq!(definition(&wb), "2 / 7");
    assert_eq!(definition(&reopened(&wb)), "2 / 7");
}

#[test]
fn even_an_equal_set_value_can_discard_a_definition() {
    for (formula, original, new) in [
        ("15°+15°", "15° + 15°", "30°"),
        ("1.234567890123", "1.234567890123", "1.23457"),
        ("1.234567890123°", "1.234567890123°", "1.23457°"),
        ("1E-8", "1*10^(-8)", "0"),
        ("2^3", "2³", "8"),
        ("2*pi", "2π", "6.28319"),
        ("3.14 rad", "3.14 rad", "179.90875°"),
    ] {
        let mut wb = Workbench::from_script(&format!("a = {formula}")).unwrap();
        let definition = |w: &Workbench| property(w, "a", Field::Definition);
        assert_eq!(definition(&wb), original, "{formula}");
        let depth = wb.undo_depth().0;
        wb.run_line("SetValue(a,a)").unwrap();
        assert_eq!(wb.undo_depth(), (depth + 1, 0), "{formula}");
        assert_eq!(definition(&wb), new, "{formula}");
        assert_eq!(definition(&reopened(&wb)), new, "{formula}");
        assert!(wb.undo());
        assert_eq!(definition(&wb), original, "{formula}");
        assert!(wb.redo());
        assert_eq!(definition(&wb), new, "{formula}");
    }
}

#[test]
fn a_new_name_follows_the_set_number_and_its_replacement_has_its_own_formula() {
    let mut wb = Workbench::from_script("k = 2\na = 2*k\nb = 1+2").unwrap();
    wb.run_line("SetValue(a, 5)").unwrap();
    assert_eq!(property(&wb, "a", Field::Definition), "2k");
    wb.run_line("SetValue(b, 5)").unwrap();
    wb.run_line("Rename(b, \"t\")").unwrap();
    wb.run_line("b = 2/3").unwrap();
    for w in [&wb, &reopened(&wb)] {
        assert_eq!(property(w, "t", Field::Definition), "5");
        assert_eq!(property(w, "b", Field::Definition), "2 / 3");
        assert_eq!(property(w, "a", Field::Definition), "2k");
        assert_eq!(w.construction.numeric_value("a"), Some(4.));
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
