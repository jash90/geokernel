//! Saving texts with characters that XML 1.0 has no place for.

use super::Workbench;
use crate::properties::Field;

fn saved_xml(w: &Workbench) -> String {
    let bytes = w.export_ggb(None).unwrap();
    geo_import::archive::extract_xml(&bytes)
        .unwrap()
        .into_owned()
}

#[test]
fn a_document_with_control_characters_is_saved_and_read_back() {
    // `XMLStringBuilder.appendEncoded` writes them as references.
    let all: String = ('\u{1}'..='\u{1f}').collect();
    for (text, saved) in [
        ("a\u{b}b", "a&#xb;b"),
        ("a\u{fffe}\u{ffff}b", "a\u{fffe}\u{ffff}b"),
        (&format!("a{all}b"), "&#x8;&#9;&#10;&#xb;&#xc;&#13;&#xe;"),
    ] {
        let mut w = Workbench::from_script("A = (1, 2)").unwrap();
        w.run_line(&format!("t = {}", geo_kernel::script::text::literal(text)))
            .unwrap();
        w.edit_property(&["A".to_owned()], Field::Caption, text, None)
            .unwrap();
        let c = w.construction();
        assert_eq!(c.text(c.id("t").unwrap()), Some(text));
        let xml = saved_xml(&w);
        assert_eq!(xml.matches(saved).count(), 2, "{xml}");
        let mut reopened = Workbench::default();
        let bytes = w.export_ggb(None).unwrap();
        reopened.load_for_export(&bytes, "control.ggb").unwrap();
        let c = reopened.construction();
        assert_eq!(c.text(c.id("t").unwrap()), Some(text));
        let a = c.id("A").unwrap();
        assert_eq!(reopened.property_value(a, Field::Caption), text);
    }
}

#[test]
fn a_null_character_is_still_no_saved_text() {
    let mut w = Workbench::from_script("A = (1, 2)").unwrap();
    let caption = w.edit_property(&["A".to_owned()], Field::Caption, "a\0b", None);
    assert!(caption.is_err() || w.export_ggb(None).is_err());
}

#[test]
fn a_partly_read_file_with_a_control_character_is_saved_over() {
    let xml = r#"<geogebra format="5.0"><construction>
<element type="point" label="A"><coords x="1" y="2" z="1"/><caption val="a&#xb;b"/></element>
<element type="point" label="P"><coords x="3" y="4" z="1"/></element>
<command name="NoSuchCommand"><input a0="A"/><output a0="Native"/></command>
<element type="point" label="Native"><coords x="1" y="1" z="1"/></element>
</construction></geogebra>"#;
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "partly.ggb").unwrap();
    assert_eq!(w.file_import_losses(), (1, 0));
    assert!(w.can_save_native());
    let p = w.construction().id("P").unwrap();
    assert!(w.move_point(p, 5.0, 6.0));
    let bytes = w.preserve_native_save(w.export_ggb(None).unwrap()).unwrap();
    let saved = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(saved.contains(r#"<caption val="a&#xb;b"/>"#), "{saved}");
    assert!(saved.contains("NoSuchCommand"), "{saved}");
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "saved.ggb").unwrap();
    let c = reopened.construction();
    assert_eq!(c.point(c.id("P").unwrap()), Some((5.0, 6.0)));
    let a = c.id("A").unwrap();
    assert_eq!(reopened.property_value(a, Field::Caption), "a\u{b}b");
}
