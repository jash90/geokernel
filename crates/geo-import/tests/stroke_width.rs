//! Regression coverage for the `line_thickness` and `slider_line_thickness`
//! rows of `docs/property-matrix.csv`: a thickness saved in the file is kept
//! exactly, the reference's class default applies when it is absent, and the
//! reader's `finish()` rule for a two-variable function without a line style
//! is honoured.

use geo_import::{import, Imported};
use geo_kernel::Construction;

fn file(body: &str) -> String {
    format!("<geogebra><construction>{body}</construction></geogebra>")
}

fn ok(body: &str) -> Imported {
    import(file(body).as_bytes()).unwrap()
}

fn loaded(r: &Imported) -> Construction {
    geo_kernel::script::load(&r.script.join("\n")).unwrap()
}

/// The stroke width the kernel draws `label` with.
fn thickness(body: &str, label: &str) -> i32 {
    let r = ok(body);
    let c = loaded(&r);
    c.drawing_style(c.id(label).unwrap()).line_thickness
}

#[test]
fn a_line_keeps_its_saved_thickness_exactly() {
    let body = "<element type=\"point\" label=\"A\"><coords x=\"0\" y=\"0\" z=\"1\"/></element>\
                <element type=\"point\" label=\"B\"><coords x=\"3\" y=\"1\" z=\"1\"/></element>\
                <command name=\"Line\"><input a0=\"A\" a1=\"B\"/><output a0=\"f\"/></command>\
                <element type=\"line\" label=\"f\"><lineStyle thickness=\"7\" type=\"0\"/></element>";
    let r = ok(body);
    let c = loaded(&r);
    let f = c.id("f").unwrap();
    assert_eq!(c.drawing_style(f).line_thickness, 7);
    // The raw saved value is kept beside the document as well.
    assert_eq!(
        r.object_styles["f"].line.as_ref().unwrap().thickness,
        Some(7)
    );
}

#[test]
fn a_slider_track_keeps_its_saved_thickness_and_its_class_default() {
    let slider = |style: &str| {
        format!(
            "<element type=\"numeric\" label=\"n\"><value val=\"2\"/>\
             <slider min=\"0\" max=\"5\"/>{style}</element>"
        )
    };
    // The file wins over the track default of the reference.
    assert_eq!(
        thickness(&slider("<lineStyle thickness=\"9\" type=\"0\"/>"), "n"),
        9
    );
    // Without a line style a slider keeps the reference's track default.
    assert_eq!(thickness(&slider(""), "n"), 10);
    // `GeoElement.setLineThickness` keeps any thickness and clamps at zero;
    // `MAX_LINE_WIDTH` bounds only the slider of the properties window.
    assert_eq!(
        thickness(&slider("<lineStyle thickness=\"300\" type=\"0\"/>"), "n"),
        300
    );
    assert_eq!(
        thickness(&slider("<lineStyle thickness=\"-4\" type=\"0\"/>"), "n"),
        0
    );
}

#[test]
fn a_two_variable_function_without_a_line_style_has_no_stroke() {
    let function = "<expression label=\"g\" exp=\"g(x, y) = x + y\"/>\
                    <element type=\"functionnvar\" label=\"g\"/>";
    assert_eq!(thickness(function, "g"), 0);
    // A line style, even with a thickness the properties window would not
    // offer, is read after the default and wins.
    let styled = "<expression label=\"g\" exp=\"g(x, y) = x + y\"/>\
                  <element type=\"functionnvar\" label=\"g\">\
                  <lineStyle thickness=\"7\" type=\"0\"/></element>";
    assert_eq!(thickness(styled, "g"), 7);
    // A line style without a thickness still counts as a line style, so the
    // reader stops at it and the class default stays.
    let type_only = "<expression label=\"g\" exp=\"g(x, y) = x + y\"/>\
                     <element type=\"functionnvar\" label=\"g\">\
                     <lineStyle type=\"0\"/></element>";
    assert_eq!(thickness(type_only, "g"), 5);
    let no_type = type_only.replace(r#"type="0""#, r#"thickness="7""#);
    assert_eq!(thickness(&no_type, "g"), 5);
}

#[test]
fn the_zero_width_default_excludes_regions_and_higher_arities() {
    for (definition, expected) in [
        ("g(x, y) = x &gt; y", 5),
        ("g(x, y, z) = x + y + z", 5),
        ("g(u, v) = u + v", 0),
    ] {
        let body = format!(
            r#"<expression label="g" exp="{definition}"/><element type="functionnvar" label="g"/>"#
        );
        assert_eq!(thickness(&body, "g"), expected, "{definition}");
    }
}

#[test]
fn a_saved_angle_slider_uses_the_classic_angle_default_unless_overridden() {
    for (style, expected) in [
        ("", 5),
        (r#"<lineStyle thickness="10"/>"#, 5),
        (r#"<lineStyle type="0" thickness="10"/>"#, 10),
    ] {
        let body = format!(
            r#"<element type="angle" label="α"><value val="1"/>
            <slider min="0" max="3"/><show object="true" label="true"/>{style}</element>"#
        );
        let c = loaded(&ok(&body));
        let id = c.id("α").unwrap();
        assert!(c.has_slider_bounds(id));
        assert_eq!(c.kind(id), geo_kernel::Kind::Angle);
        assert_eq!(c.drawing_style(id).line_thickness, expected);
    }
}

#[test]
fn objects_without_line_styles_keep_their_class_widths() {
    let c = loaded(&ok(r#"
        <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
        <element type="point" label="B"><coords x="1" y="0" z="1"/></element>
        <element type="point" label="C"><coords x="0" y="1" z="1"/></element>
        <command name="Line"><input a0="A" a1="B"/><output a0="f"/></command>
        <element type="line" label="f"/>
        <command name="PolyLine"><input a0="A" a1="B" a2="C"/><output a0="p"/></command>
        <element type="polyline" label="p"/>
        <command name="CircleSector"><input a0="A" a1="B" a2="C"/><output a0="s"/></command>
        <element type="conicpart" label="s"/>
        <expression label="L" exp="{1,2,3}"/><element type="list" label="L"/>
        <command name="PieChart"><input a0="L" a1="A"/><output a0="pie"/></command>
        <element type="piechart" label="pie"/>"#));
    for (label, width) in [("f", 5), ("p", 5), ("s", 5), ("L", 5), ("pie", 0)] {
        let id = c.id(label).unwrap_or_else(|| panic!("missing {label}"));
        assert_eq!(c.drawing_style(id).line_thickness, width, "{label}");
    }
}
