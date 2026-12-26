//! The place of the moving point of a locus in a saved file.

/// A file with a locus whose moving point has the parameter 0.0004 on a
/// hyperbola and is saved at the coordinates `place`.
fn mismatched(place: &str) -> Vec<String> {
    let xml = format!(
        r#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="1" y="1" z="1"/></element>
        <element type="point" label="B"><coords x="4" y="2" z="1"/></element>
        <command name="Hyperbola"><input a0="A" a1="B" a2="1"/><output a0="f"/></command>
        <element type="conic" label="f"/>
        <command name="Point"><input a0="f" a1="0.0004"/><output a0="P"/></command>
        <element type="point" label="P"><coords {place} z="1"/></element>
        <expression label="X" exp="(x(P) + 1, y(P))" type="point"/>
        <element type="point" label="X"/>
        <command name="Locus"><input a0="X" a1="P"/><output a0="L"/></command>
        <element type="locus" label="L"/>
    </construction></geogebra>"#
    );
    let imported = geo_import::import(xml.as_bytes()).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let labels = imported.mismatched.into_iter();
    labels.map(|mismatch| mismatch.label).collect()
}

/// The place is the one recorded in `locusdriver-reopened-001`.
#[test]
fn the_place_where_a_locus_puts_its_moving_point_is_accepted() {
    let place = r#"x="3.448683298050514" y="1.816227766016838""#;
    assert!(mismatched(place).is_empty());
}

#[test]
fn another_place_of_the_moving_point_is_reported() {
    assert_eq!(mismatched(r#"x="3" y="3""#), ["P"]);
}
