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
