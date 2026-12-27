//! The place of the moving point of a locus in a saved file.

/// A point at parameter 0.0004 on a hyperbola, with the locus still
/// present or already deleted. Either file can have the displaced point.
fn mismatched(place: &str, with_locus: bool, reader: &str) -> Vec<String> {
    let locus = if with_locus {
        r#"<command name="Locus"><input a0="X" a1="P"/><output a0="L"/></command>
        <element type="locus" label="L"/>"#
    } else {
        ""
    };
    let xml = format!(
        r#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="1" y="1" z="1"/></element>
        <element type="point" label="B"><coords x="4" y="2" z="1"/></element>
        <command name="Hyperbola"><input a0="A" a1="B" a2="1"/><output a0="f"/></command>
        <element type="conic" label="f"/>
        <command name="Point"><input a0="f" a1="0.0004"/><output a0="P"/></command>
        <element type="point" label="P"><coords {place} z="1"/></element>
        <expression label="X" exp="(x(P) + 1, y(P))" type="point"/>
        <element type="point" label="X">{reader}</element>
        {locus}
    </construction></geogebra>"#
    );
    let imported = geo_import::import(xml.as_bytes()).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let labels = imported.mismatched.into_iter();
    labels.map(|mismatch| mismatch.label).collect()
}

/// The place recorded in `locusdriver-reopened-001`.
const DISPLACED: &str = r#"x="3.448683298050514" y="1.816227766016838""#;

#[test]
fn the_place_where_a_locus_puts_its_moving_point_is_accepted() {
    for with_locus in [true, false] {
        assert!(mismatched(DISPLACED, with_locus, "").is_empty());
    }
}

#[test]
fn another_place_of_the_moving_point_is_reported() {
    for with_locus in [true, false] {
        for place in [
            r#"x="3" y="3""#,
            // The opposite vertex of the same hyperbola.
            r#"x="1.5513167019494862" y="1.183772233983162""#,
            // Just outside the relative tolerance of the recorded place.
            r#"x="3.448683308050514" y="1.816227766016838""#,
        ] {
            assert_eq!(mismatched(place, with_locus, ""), ["P"], "{place}");
        }
    }
}

#[test]
fn the_reader_can_use_the_saved_place_of_the_point() {
    let reader = r#"<coords x="4.448683298050514" y="1.816227766016838" z="1"/>"#;
    for with_locus in [true, false] {
        assert!(mismatched(DISPLACED, with_locus, reader).is_empty());
    }
}

#[test]
fn a_moved_point_does_not_hide_a_wrong_value_of_its_reader() {
    let reader = r#"<coords x="100" y="100" z="1"/>"#;
    for with_locus in [true, false] {
        assert_eq!(mismatched(DISPLACED, with_locus, reader), ["X"]);
    }
}

/// Snapshot before the reload of locusdriver-readpath-003. The replay
/// constructs L before d and projects H on a temporarily displaced circle.
fn circle_mismatches(command: &str, position: &str, x: &str) -> Vec<String> {
    let xml = format!(
        r#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="1" y="1" z="1"/></element>
        <element type="point" label="B"><coords x="4" y="2" z="1"/></element>
        <command name="Circle"><input a0="A" a1="2"/><output a0="c"/></command>
        <element type="conic" label="c"/>
        <command name="Point"><input a0="c"/><output a0="E"/></command>
        <element type="point" label="E"/>
        <command name="Midpoint"><input a0="E" a1="B"/><output a0="F"/></command>
        <element type="point" label="F"/>
        <command name="Locus"><input a0="F" a1="E"/><output a0="f"/></command>
        <element type="locus" label="f"/>
        <command name="Point"><input a0="f" a1="0.0004"/><output a0="P"/></command>
        <element type="point" label="P"><coords x="1.774265210096917" y="0.8378652094609169" z="1"/></element>
        <expression label="X" exp="(x(P) + 1, y(P))" type="point"/>
        <element type="point" label="X"/>
        <command name="Locus"><input a0="X" a1="P"/><output a0="L"/></command>
        <element type="locus" label="L"/>
        <command name="Circle"><input a0="P" a1="1"/><output a0="d"/></command>
        <element type="conic" label="d"/>
        <command name="{command}"><input a0="d"/><output a0="H"/></command>
        <element type="point" label="H"><coords {position}/></element>
        <expression label="h" exp="x(H)" type="numeric"/>
        <element type="numeric" label="h"><value val="{x}"/></element>
    </construction></geogebra>"#
    );
    let imported = geo_import::import(xml.as_bytes()).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert_eq!(imported.locus_readers.len(), 1);
    imported.mismatched.into_iter().map(|m| m.label).collect()
}

#[test]
fn the_free_point_and_its_reader_are_checked_on_the_saved_circle() {
    let place = r#"x="0.8700200561276212" y="0.4108515076631355" z="1""#;
    for command in ["Point", "PointIn"] {
        assert_eq!(
            circle_mismatches(command, place, "0.8700200561276212"),
            Vec::<String>::new()
        );
        assert_eq!(circle_mismatches(command, place, "100"), ["h"]);
        for invalid in [r#"x="100" y="100" z="1""#, r#"x="1" y="1" z="0""#] {
            let mismatched = circle_mismatches(command, invalid, "100");
            assert!(
                mismatched.iter().any(|label| label == "H"),
                "{command} {invalid}: {mismatched:?}"
            );
        }
    }
    let inside = r#"x="1.5" y="1" z="1""#;
    assert!(circle_mismatches("PointIn", inside, "1.5").is_empty());
    assert!(circle_mismatches("Point", inside, "1.5").contains(&"H".to_owned()));
}

#[test]
fn the_infinite_matrix_term_does_not_hide_another_center() {
    let mismatched = |term: &str, x: &str| {
        let xml = format!(
            r#"<geogebra format="5.0"><construction>
            <element type="point" label="A"><coords x="1e160" y="1" z="1"/></element>
            <command name="Circle"><input a0="A" a1="1"/><output a0="c"/></command>
            <element type="conic" label="c"><matrix A0="1" A1="1" A2="{term}" A3="0" A4="{x}" A5="-1"/></element>
        </construction></geogebra>"#
        );
        let imported = geo_import::import(xml.as_bytes()).unwrap();
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        imported
            .mismatched
            .into_iter()
            .map(|m| m.label)
            .collect::<Vec<_>>()
    };
    assert!(mismatched("Infinity", "-1e160").is_empty());
    assert_eq!(mismatched("Infinity", "-1e150"), ["c"]);
    assert_eq!(mismatched("-Infinity", "-1e160"), ["c"]);
    assert_eq!(mismatched("NaN", "-1e160"), ["c"]);
}
