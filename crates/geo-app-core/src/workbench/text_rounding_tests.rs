use super::*;
use crate::properties::Field;

/// Texts with roundings of their own, as the pinned harness saved them.
const SAVED: &str = include_str!("../../../../golden/ggb/saved/saved-text-rounding-001.xml");

fn text<'a>(w: &'a Workbench, label: &str) -> &'a str {
    let c = w.construction();
    c.text(c.id(label).unwrap()).unwrap()
}

#[test]
fn the_rounding_the_window_gives_a_text_prints_its_numbers_and_is_saved() {
    let mut w = Workbench::default();
    w.load_bytes(SAVED.as_bytes(), "saved").unwrap();
    let places4 = w.construction().id("places4").unwrap();
    assert_eq!(w.property_value(places4, Field::DecimalPlaces), "4");
    assert_eq!(text(&w, "places4"), "a = 3.1416, b = 2.5, c = 12345.678");
    assert_eq!(text(&w, "plain"), "a = 3.14");
    // the window's rounding comes before the saved one
    w.edit_property(&["places4".into()], Field::SignificantFigures, "3", None)
        .unwrap();
    assert_eq!(text(&w, "places4"), "a = 3.14, b = 2.50, c = 123");
    w.edit_property(&["plain".into()], Field::DecimalPlaces, "4", None)
        .unwrap();
    assert_eq!(text(&w, "plain"), "a = 3.1416");
    assert!(w.undo());
    assert_eq!(text(&w, "plain"), "a = 3.14");
    assert!(w.redo());
    assert_eq!(text(&w, "plain"), "a = 3.1416");
    // the file keeps both, and the reader prints the texts with them again
    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "archive").unwrap();
    assert_eq!(text(&reopened, "plain"), "a = 3.1416");
    assert_eq!(text(&reopened, "places4"), "a = 3.14, b = 2.50, c = 123");
    assert_eq!(text(&reopened, "list"), "L = {1.2, 2.5, 100}");
}

#[test]
fn a_text_keeps_its_saved_rounding_after_a_rename_and_in_a_pasted_copy() {
    let mut w = Workbench::default();
    w.load_bytes(SAVED.as_bytes(), "saved").unwrap();
    w.edit_property(&["places4".into()], Field::Name, "p4", None)
        .unwrap();
    assert_eq!(text(&w, "p4"), "a = 3.1416, b = 2.5, c = 12345.678");
    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "archive").unwrap();
    assert_eq!(text(&reopened, "p4"), "a = 3.1416, b = 2.5, c = 12345.678");
    // the pasted copy carries the rounding under its own label
    let mut clipboard = w.copy_objects(&["p4".into()]).unwrap().expect("a copy");
    let pasted = w.paste_objects(&mut clipboard).unwrap();
    let c = w.construction();
    let copy = pasted
        .iter()
        .find(|label| c.id(label.as_str()).is_some_and(|id| c.text(id).is_some()))
        .expect("a pasted text");
    assert_eq!(text(&w, copy), "a = 3.1416, b = 2.5, c = 12345.678");
}

/// Options > Rounding prints again the texts without a rounding of their
/// own, as one undo step, and the file keeps it.
#[test]
fn the_rounding_of_the_document_prints_the_texts_without_their_own() {
    use crate::options::Opt;
    let mut w = Workbench::default();
    w.load_bytes(SAVED.as_bytes(), "saved").unwrap();
    // 0 places
    w.set_option(Opt::Rounding, "0").unwrap();
    assert_eq!(text(&w, "plain"), "a = 3");
    assert_eq!(text(&w, "point"), "A = (1.235, -7.891)");
    assert_eq!(text(&w, "places4"), "a = 3.1416, b = 2.5, c = 12345.678");
    // 5 figures
    w.set_option(Opt::Rounding, "10").unwrap();
    assert_eq!(text(&w, "plain"), "a = 3.1416");
    assert!(w.undo());
    assert_eq!(text(&w, "plain"), "a = 3");
    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "archive").unwrap();
    assert_eq!(text(&reopened, "plain"), "a = 3");
}
