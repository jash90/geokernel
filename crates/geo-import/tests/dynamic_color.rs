//! A temporarily undefined input is still part of the dynamic colour list.

use geo_import::export::{ggb, Definition, Presentation};
use geo_import::{import, Imported};
use geo_kernel::script;

fn check_channels(file: &Imported) {
    assert!(file.skipped.is_empty(), "{:?}", file.skipped);
    assert!(file.mismatched.is_empty(), "{:?}", file.mismatched);
    assert!(file.notes.is_empty(), "{:?}", file.notes);

    let mut c = script::load(&file.script.join("\n")).unwrap();
    let a = c.id("a").unwrap();
    let point = c.id("P").unwrap();
    let style = &file.object_styles["P"];
    let base = style.color.unwrap();
    assert_eq!(base, [10, 20, 30]);
    let dynamic = style.dynamic_color.as_ref().unwrap();
    let mut appearance = c.appearance(point).clone();
    appearance.dynamic.channels = [
        Some(dynamic.red.clone()),
        Some(dynamic.green.clone()),
        Some(dynamic.blue.clone()),
        dynamic.alpha.clone(),
    ];
    c.set_appearance(point, appearance).unwrap();

    // GeoElement.getRGBFromList initializes undefined RGB channels to zero.
    // getAlphaValueWhenVisible instead falls back to the saved opacity.
    for (number, rgb, alpha) in [
        (-1.0, [0, 0, 255], None),
        (0.25, [127, 63, 255], Some(0.5)),
        (-1.0, [0, 0, 255], None),
        (1.0, [255, 127, 255], Some(1.0)),
    ] {
        c.set_number(a, number).unwrap();
        assert_eq!(c.dynamic_color(point, base), Some(rgb));
        assert_eq!(c.dynamic_fill_opacity(point), alpha);
    }
}

#[test]
fn undefined_dynamic_color_channels_recover_after_edits_and_archive_reload() {
    // The target comes before the channel inputs in the file. The red
    // channel names a number, while the green and alpha channels use expressions.
    let file = import(
        br#"<geogebra format="5.0"><construction>
        <element type="point" label="P"><coords x="1" y="2" z="1"/>
            <objColor r="10" g="20" b="30" alpha="0.4"
                dynamicr="r" dynamicg="sqrt(a) / 2" dynamicb="1" dynamica="sqrt(a)"/>
        </element>
        <element type="numeric" label="a"><value val="-1"/></element>
        <expression label="r" exp="sqrt(a)"/>
        <element type="numeric" label="r"><value val="NaN"/></element>
    </construction></geogebra>"#,
    )
    .unwrap();
    check_channels(&file);

    let c = script::load(&file.script.join("\n")).unwrap();
    let outputs = [["P".to_owned()], ["a".to_owned()], ["r".to_owned()]];
    let definitions = file
        .script
        .iter()
        .zip(&outputs)
        .map(|(line, outputs)| Definition { line, outputs });
    let mut presentation = Presentation::default();
    presentation
        .object_styles
        .insert("P", &file.object_styles["P"]);
    let bytes = ggb(&c, definitions, &presentation).unwrap();
    check_channels(&import(&bytes).unwrap());
}

#[test]
fn omitted_channels_keep_the_base_but_undefined_ones_do_not() {
    let mut c = script::load("a = -1\nr = sqrt(a)\nP = (1, 2)").unwrap();
    let point = c.id("P").unwrap();
    let mut appearance = c.appearance(point).clone();
    let base = [10, 20, 30];
    appearance.dynamic.channels = [None, None, None, Some("r".into())];
    c.set_appearance(point, appearance.clone()).unwrap();
    assert_eq!(c.dynamic_color(point, base), None);
    appearance.dynamic.channels[0] = Some("r".into());
    c.set_appearance(point, appearance.clone()).unwrap();
    assert_eq!(c.dynamic_color(point, base), Some([0, 20, 30]));
    appearance.dynamic.channels.fill(Some("r".into()));
    c.set_appearance(point, appearance).unwrap();
    assert_eq!(c.dynamic_color(point, base), Some([0, 0, 0]));
}

#[test]
fn saved_color_channels_read_list_elements_and_variance() {
    let file = import(
        br#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><value val="1"/></element>
        <expression label="L" exp="{0,a}"/>
        <element type="list" label="L"/>
        <element type="point" label="P"><coords x="1" y="2" z="1"/>
          <objColor r="10" g="20" b="30" alpha="0.4"
            dynamicr="Element[L,2]" dynamicg="Variance[L]" dynamicb="SD[L]"/>
        </element>
    </construction></geogebra>"#,
    )
    .unwrap();
    assert!(file.notes.is_empty(), "{:?}", file.notes);
    let mut c = script::load(&file.script.join("\n")).unwrap();
    let point = c.id("P").unwrap();
    let dynamic = file.object_styles["P"].dynamic_color.as_ref().unwrap();
    let mut appearance = c.appearance(point).clone();
    appearance.dynamic.channels = [
        Some(dynamic.red.clone()),
        Some(dynamic.green.clone()),
        Some(dynamic.blue.clone()),
        None,
    ];
    c.set_appearance(point, appearance).unwrap();
    for (a, expected) in [(1.0, [255, 63, 127]), (0.0, [0; 3])] {
        c.set_number(c.id("a").unwrap(), a).unwrap();
        assert_eq!(c.dynamic_color(point, [10, 20, 30]), Some(expected));
    }
}

#[test]
fn random_channels_draw_on_update_and_keep_the_command_when_saved() {
    let file = import(br#"<geogebra format="5.0"><construction>
        <element type="point" label="P"><coords x="2" y="1" z="1"/>
        <objColor r="0" g="0" b="0" dynamicr="x(P)" dynamicg="y(P)" dynamicb="Random[0, 1]" dynamica="0" colorSpace="0"/>
        </element></construction></geogebra>"#).unwrap();
    let mut c = script::load(&file.script.join("\n")).unwrap();
    c.set_random_seed(1);
    let id = c.id("P").unwrap();
    let style = &file.object_styles["P"];
    let mut appearance = c.appearance(id).clone();
    let dynamic = style.dynamic_color.as_ref().unwrap();
    appearance.dynamic.channels = [
        Some(dynamic.red.clone()),
        Some(dynamic.green.clone()),
        Some(dynamic.blue.clone()),
        dynamic.alpha.clone(),
    ];
    c.set_appearance(id, appearance).unwrap();
    for _ in 0..5 {
        assert_eq!(c.dynamic_color(id, [0; 3]), Some([0, 255, 255]));
    }
    let mut presentation = Presentation::default();
    presentation.object_styles.insert("P", style);
    let outputs = ["P".to_owned()];
    let bytes = ggb(
        &c,
        [Definition {
            line: &file.script[0],
            outputs: &outputs,
        }],
        &presentation,
    )
    .unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains("dynamicb=\"Random[0, 1]\""));
    assert!(import(&bytes).unwrap().object_styles["P"]
        .dynamic_color
        .is_some());
    assert!(c.redraw_random_numbers());
    assert_eq!(c.dynamic_color(id, [0; 3]), Some([0, 255, 0]));
}
