#[test]
fn list_intervals_apply_before_dependent_elements_are_checked() {
    for tags in [
        r#"<angleStyle val="2"/>"#,
        r#"<allowReflexAngle val="false"/><forceReflexAngle val="true"/>"#,
    ] {
        let xml = format!(
            r#"<geogebra format="5.0"><construction>
            <expression label="L" exp="{{90°, 45°}}"/>
            <element type="list" label="L">{tags}</element>
            <command name="Element"><input a0="L" a1="1"/><output a0="a"/></command>
            <element type="angle" label="a"><value val="4.71238898038469"/></element>
        </construction></geogebra>"#
        );
        let imported = geo_import::import(xml.as_bytes()).unwrap();
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
        let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
        let geo_kernel::Value::Number(value) = c.value(c.id("a").unwrap()) else {
            panic!("expected an angle")
        };
        assert!((value - 1.5 * std::f64::consts::PI).abs() < 1e-9);
    }
}
