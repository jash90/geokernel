use super::{exported_xml, review_oracle, Workbench};
use geo_kernel::Value;

const PERCENT_TABLE: &str = r#"l = {"50%", "25%", "25%"}
v = FrequencyTable(l)
m = Length(v)
k = m + 1
b = m > 78
q = Length(l)
p = {"50", "25", "25"}
w = FrequencyTable(p)
r = Length(w)"#;

fn assert_readers(wb: &Workbench, reloaded: bool) {
    let c = wb.construction();
    let value = |label| c.value(c.id(label).unwrap());
    let length = if reloaded { 79.0 } else { 77.0 };
    assert_eq!(value("m"), Value::Number(length));
    assert_eq!(value("k"), Value::Number(length + 1.0));
    assert_eq!(value("b"), Value::Bool(reloaded));
    assert_eq!(value("q"), Value::Number(3.0));
    assert_eq!(value("r"), Value::Number(75.0));
    let text = c.text(c.id("v").unwrap()).unwrap();
    assert_eq!(text.contains(r"25\%"), reloaded);
}

#[test]
fn the_xml_template_changes_only_the_reloaded_readers() {
    let wb = Workbench::from_script(PERCENT_TABLE).unwrap();
    let mut bytes = wb.export_ggb(None).unwrap();
    assert_readers(&wb, false);
    for _ in 0..2 {
        let mut again = Workbench::default();
        again.load_for_export(&bytes, "table").unwrap();
        assert_readers(&again, true);
        bytes = again.export_ggb(None).unwrap();
    }
}

#[test]
fn strict_load_rejects_stale_or_damaged_table_readers() {
    for s in [
        PERCENT_TABLE,
        r#"l = {"50%", "25%", "25%"}
m = Length(FrequencyTable(l))"#,
    ] {
        let xml = exported_xml(&Workbench::from_script(s).unwrap());
        Workbench::default()
            .load_for_export(xml.as_bytes(), "original")
            .unwrap();
        let correct = r#"<value val="79"/>"#;
        assert_eq!(xml.matches(correct).count(), 1);
        for bad in ["77", "78", "81"] {
            let damaged = xml.replace(correct, &format!(r#"<value val="{bad}"/>"#));
            let error = Workbench::default()
                .load_for_export(damaged.as_bytes(), "damaged")
                .unwrap_err();
            assert!(error.contains("m: saved value"), "{error}");
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn desktop_reopens_both_named_and_inline_table_readers() {
    let wb = Workbench::from_script(PERCENT_TABLE).unwrap();
    let named = wb.export_ggb(None).unwrap();
    let inline =
        Workbench::from_script(&PERCENT_TABLE.replace("Length(v)", "Length(FrequencyTable(l))"))
            .unwrap()
            .export_ggb(None)
            .unwrap();
    let (a, b) = review_oracle(&named, &inline);
    for file in [a, b] {
        assert_eq!(file["objects"]["m"]["value"], 79.0);
        assert_eq!(file["objects"]["k"]["value"], 80.0);
        assert_eq!(file["objects"]["b"]["value"], true);
        assert_eq!(file["objects"]["r"]["value"], 75.0);
    }
}
