use super::Workbench;
use geo_kernel::Value;

#[test]
fn saved_element_of_an_angle_list_keeps_the_angle_kind() {
    let xml = r#"<geogebra format="5.0"><construction>
        <expression label="L" exp="{30°, 120°}" type="list"/>
        <element type="list" label="L"/>
        <command name="Element"><input a0="L" a1="2"/><output a0="a"/></command>
        <element type="angle" label="a"/>
        <expression label="b" exp="Element[L, 1]" type="angle"/>
        <element type="angle" label="b"/>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "angle-list.ggb").unwrap();
    let c = wb.construction();
    for (label, degrees) in [("a", 120.0_f64), ("b", 30.0)] {
        let id = c.id(label).unwrap();
        assert_eq!(c.kind(id), geo_kernel::Kind::Angle);
        let Value::Number(angle) = c.value(id) else {
            panic!("undefined angle {label}")
        };
        assert!((angle.to_degrees() - degrees).abs() < 1e-12);
    }
}

#[test]
fn saved_scripts_assign_self_referential_slider_and_boolean_values() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="limit"><value val="10"/></element>
        <element type="numeric" label="n"><value val="1"/><slider min="1" max="limit"/></element>
        <element type="boolean" label="shown"><value val="false"/></element>
        <element type="button" label="b"><ggbscript val="n = n + 1&#10;shown = 1 - shown"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "script-scalar.ggb").unwrap();
    wb.set_scripts_allowed(true);
    for (number, flag) in [(2.0, true), (3.0, false)] {
        wb.click("b", None).unwrap();
        let c = wb.construction();
        let n = c.id("n").unwrap();
        assert_eq!(c.value(n), Value::Number(number));
        assert_eq!(c.slider_interval(n), Some((1.0, 10.0)));
        assert_eq!(c.value(c.id("shown").unwrap()), Value::Bool(flag));
    }
    wb.run_command("n = Slider(0, n)").unwrap();
    let c = wb.construction();
    let n = c.id("n").unwrap();
    assert_eq!(c.slider_interval(n), Some((0.0, 3.0)));
}

#[test]
fn saved_table_text_keeps_the_foreground_colors_of_its_cells() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><value val="7"/>
            <objColor r="255" g="127" b="0" alpha="0"/>
        </element>
        <element type="numeric" label="b"><value val="8"/>
            <objColor r="0" g="0" b="0" alpha="0"/>
        </element>
        <expression label="txt" exp="&quot;&quot; + LaTeX[TableText[{{a, b}}]]" type="text"/>
        <element type="text" label="txt"><isLaTeX val="true"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "table-colors.ggb").unwrap();
    let saved = wb.export_ggb(None).unwrap();
    let saved_xml = geo_import::archive::extract_xml(&saved).unwrap();
    assert!(!saved_xml.contains("<lineStyle"), "{saved_xml}");
    for pass in 0..2 {
        if pass == 1 {
            wb.load_bytes(&saved, "table-colors-reopened.ggb").unwrap();
        }
        let c = wb.construction();
        let text = c.text(c.id("txt").unwrap()).unwrap();
        assert!(text.contains(r"\textcolor{#FF7F00}{7}&8"), "{text}");
    }
}

#[test]
fn saved_function_interval_reads_live_line_coefficients() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="0" y="2" z="1"/></element>
        <element type="point" label="B"><coords x="2" y="6" z="1"/></element>
        <command name="Line"><input a0="A" a1="B"/><output a0="g"/></command>
        <element type="line" label="g"/>
        <command name="Function">
            <input a0="(-(x(g) / y(g))) * x - z(g) / y(g)" a1="0" a2="100"/>
            <output a0="f"/>
        </command>
        <element type="function" label="f"/>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "line-function.ggb").unwrap();
    let f = wb.construction().id("f").unwrap();
    assert_eq!(wb.construction().function_value(f, 2.0), Some(6.0));
    assert_eq!(wb.construction().function_value(f, -2.0), Some(-2.0));
    wb.set_scripts_allowed(true);
    wb.run_command("SetCoords(A, 0, 3)").unwrap();
    assert_eq!(wb.construction().function_value(f, 0.0), Some(3.0));

    let saved = wb.export_ggb(None).unwrap();
    wb.load_bytes(&saved, "line-function-reopened.ggb").unwrap();
    let f = wb.construction().id("f").unwrap();
    assert_eq!(wb.construction().function_value(f, 0.0), Some(3.0));
}

#[test]
fn saved_parse_to_function_updates_the_source_of_a_function_argument() {
    let xml = r#"<geogebra format="5.0"><construction>
        <expression label="f" exp="f(x) = 2x"/><element type="function" label="f"/>
        <expression label="g" exp="g(t) = 3t"/><element type="function" label="g"/>
        <expression label="h" exp="h(u) = 4u"/><element type="function" label="h"/>
        <command name="Intersect"><input a0="f" a1="xAxis"/><output a0="P"/></command>
        <element type="point" label="P"><coords x="0" y="0" z="1"/></element>
        <element type="button" label="b"><ggbscript val="ParseToFunction[f(x), &quot;5-x&quot;]&#10;ParseToFunction[g(t), &quot;3+x&quot;]&#10;ParseToFunction[h(x), &quot;8-x&quot;]"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "parse-function.ggb").unwrap();
    wb.set_scripts_allowed(true);
    wb.click("b", None).unwrap();
    let c = wb.construction();
    for (label, expected) in [("f", 3.0), ("g", 5.0), ("h", 6.0)] {
        assert_eq!(c.function_value(c.id(label).unwrap(), 2.0), Some(expected));
    }
    assert_eq!(c.point(c.id("P").unwrap()), Some((5.0, 0.0)));
}

#[test]
fn saved_dynamic_colors_follow_boolean_channels_through_reopen() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="boolean" label="e"><value val="false"/></element>
        <element type="point" label="P"><coords x="1" y="2" z="1"/>
            <objColor r="0" g="0" b="0" alpha="0" colorSpace="0"
                      dynamicr="e / 2" dynamicg="e / 2" dynamicb="e"/>
        </element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "boolean-color.ggb").unwrap();
    let point = wb.construction().id("P").unwrap();
    let flag = wb.construction().id("e").unwrap();
    assert_eq!(wb.construction().dynamic_color(point, [0; 3]), Some([0; 3]));
    assert!(wb.set_boolean(flag, true));
    assert_eq!(
        wb.construction().dynamic_color(point, [0; 3]),
        Some([127, 127, 255])
    );

    let saved = wb.export_ggb(None).unwrap();
    wb.load_bytes(&saved, "boolean-color-reopened.ggb").unwrap();
    let point = wb.construction().id("P").unwrap();
    let flag = wb.construction().id("e").unwrap();
    assert_eq!(
        wb.construction().dynamic_color(point, [0; 3]),
        Some([127, 127, 255])
    );
    assert!(wb.set_boolean(flag, false));
    assert_eq!(wb.construction().dynamic_color(point, [0; 3]), Some([0; 3]));
}

#[test]
fn saved_value_text_matches_the_reference_templates() {
    let xml = r#"<geogebra format="5.0"><kernel><decimals val="2"/></kernel><construction>
        <element type="numeric" label="a"><value val="-2.5999999999999996"/></element>
        <command name="Textfield"><input a0="a"/><output a0="boxA"/></command>
        <element type="textfield" label="boxA"><linkedGeo exp="a"/></element>
        <command name="Point"><input a0="xAxis"/><output a0="P"/></command>
        <element type="point" label="P"><coords x="27.13736893310503" y="0" z="1"/></element>
        <command name="Textfield"><input a0="P"/><output a0="boxP"/></command>
        <element type="textfield" label="boxP"><linkedGeo exp="P"/></element>
        <expression label="v" exp="(80; -90°)" type="vector"/>
        <element type="vector" label="v"><coords x="0" y="-80" z="0"/><coordStyle style="polar"/></element>
        <element type="point" label="Q"><coords x="110.625" y="-15.625" z="1"/></element>
        <element type="point" label="Z"><coords x="27.13736893310503" y="-101.09970063821541" z="1"/></element>
        <command name="Textfield"><input a0="Z"/><output a0="boxZ"/></command>
        <element type="textfield" label="boxZ"><linkedGeo exp="Z"/></element>
        <element type="point" label="A"><coords x="0.0001" y="2" z="1"/></element>
        <element type="point" label="B"><coords x="0.00000000000001" y="2" z="1"/></element>
        <command name="Circle"><input a0="A" a1="20"/><output a0="c"/></command>
        <element type="conic" label="c"><eqnStyle style="specific"/></element>
        <command name="Circle"><input a0="B" a1="20"/><output a0="d"/></command>
        <element type="conic" label="d"><eqnStyle style="specific"/></element>
        <expression label="L" exp="{(0,0), (0/0, 0/0), (1, 0/0), If[false, 60°], 0/0}" type="list"/>
        <element type="list" label="L"/>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "value-text.ggb").unwrap();
    let _format = crate::describe::in_format(wb.number_format());
    let c = wb.construction();
    for (label, expected) in [
        ("boxA", "-2.6"),
        ("boxP", "(27.13737, 0)"),
        ("boxZ", "(27.13737, -101.0997)"),
        ("v", "(80; 270°)"),
        ("Q", "(110.63, -15.63)"),
        ("c", "(x - 0)² + (y - 2)² = 400"),
        ("d", "x² + (y - 2)² = 400"),
        ("L", "{(0, 0), (?, ?), (?, ?), ?, ?}"),
    ] {
        let id = c.id(label).unwrap();
        assert_eq!(crate::describe::object_text(c, id), expected, "{label}");
    }
    assert_eq!(
        c.input_box_value_text(c.id("boxA").unwrap()),
        "-2.5999999999999996"
    );
    assert_eq!(
        c.input_box_value_text(c.id("boxZ").unwrap()),
        "(27.13736893310503, -101.09970063821541)"
    );
}

#[test]
fn saved_formula_text_of_a_curve_shows_coordinates_and_live_interval() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="b"><value val="2"/></element>
        <command name="CurveCartesian">
            <input a0="k^(2)" a1="k^(3) - (3 * k)" a2="k" a3="-2" a4="b"/>
            <output a0="c"/>
        </command>
        <element type="curve" label="c"/>
        <command name="LaTeX"><input a0="c" a1="true"/><output a0="formula"/></command>
        <element type="text" label="formula"><isLaTeX val="true"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "curve-formula.ggb").unwrap();
    let id = |label| wb.construction().id(label).unwrap();
    let (b, c, formula) = (id("b"), id("c"), id("formula"));
    assert_eq!(
        wb.construction().curve_text(c).as_deref(),
        Some("(k², k³ - 3k)")
    );
    assert_eq!(
        wb.construction().text(formula),
        Some(
            r"\left.\begin{array}{lll}x = k^{2}\\ y = k^{3} - 3 \; k \end{array}\right\} \; -2 \le k \le 2"
        )
    );
    assert!(wb.set_number(b, 3.0));
    assert!(wb.construction().text(formula).unwrap().ends_with(r"\le 3"));
}

#[test]
fn saved_graphics_view_initializes_corner_and_its_dependents() {
    let xml = r#"<geogebra format="5.0">
        <euclidianView>
            <size width="300" height="200"/>
            <coordSystem xZero="120" yZero="160" scale="20" yscale="10"/>
        </euclidianView>
        <construction>
            <command name="Corner"><input a0="1" a1="1"/><output a0="P"/></command>
            <element type="point" label="P"/>
            <expression label="Q" exp="P + (1, 2)" type="point"/>
            <element type="point" label="Q"/>
        </construction>
    </geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "corner.ggb").unwrap();
    let value = |w: &Workbench, label| {
        let c = w.construction();
        c.value(c.id(label).unwrap())
    };
    assert_eq!(value(&wb, "P"), Value::Point { x: -6.05, y: -4.1 });
    let Value::Point { x, y } = value(&wb, "Q") else {
        panic!("Q is undefined");
    };
    assert!((x + 5.05).abs() < 1e-12 && (y + 2.1).abs() < 1e-12);

    wb.set_scripts_allowed(true);
    wb.run_command("ZoomIn(0, 0, 15, 20)").unwrap();
    assert_eq!(value(&wb, "P"), Value::Point { x: -0.05, y: -0.1 });
}

#[test]
fn a_saved_script_can_assign_a_boolean_from_its_own_value() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="boolean" label="shown_{1}"><value val="false"/></element>
        <element type="point" label="P">
            <coords x="2" y="3" z="1"/><condition showObject="shown_{1}"/>
        </element>
        <element type="button" label="toggle">
            <ggbscript val="shown_{1} = !shown_{1}"/>
        </element>
        <element type="button" label="toggleAlias">
            <ggbscript val="shown_1 = !shown_1"/>
        </element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "toggle.ggb").unwrap();
    wb.set_scripts_allowed(true);
    let visible = |w: &Workbench| w.is_visible(w.construction().id("P").unwrap());
    assert!(!visible(&wb));
    wb.click("toggle", None).unwrap();
    assert!(visible(&wb));
    wb.click("toggleAlias", None).unwrap();
    assert!(!visible(&wb));
    assert!(wb.undo());
    assert!(visible(&wb));
}

/// A file with a command the kernel cannot run, an object that reads its
/// output, and two free points.
const PARTLY_READABLE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<geogebra format="5.0" version="5.4.936.0" app="classic" platform="a">
<construction title="" author="" date="">
<element type="point" label="A">
	<show object="true" label="true"/>
	<coords x="1" y="2" z="1"/>
</element>
<command name="NoSuchCommandOfTheReference">
	<input a0="A"/>
	<output a0="B"/>
</command>
<element type="point" label="B">
	<show object="true" label="true"/>
	<coords x="3" y="4" z="1"/>
</element>
<command name="Midpoint">
	<input a0="A" a1="B"/>
	<output a0="C"/>
</command>
<element type="point" label="C">
	<show object="true" label="true"/>
	<coords x="2" y="3" z="1"/>
</element>
<element type="point" label="D">
	<show object="true" label="true"/>
	<coords x="-1" y="5" z="1"/>
</element>
</construction>
</geogebra>
"#;

#[test]
fn a_file_read_in_part_saves_what_was_read() {
    // `MyXMLHandler.endDocument` reports the failed lines once the file is
    // read and leaves the rest of the construction open, to be saved.
    let mut w = Workbench::default();
    w.load_bytes(PARTLY_READABLE.as_bytes(), "partly.xml")
        .unwrap();
    assert_eq!(w.file_import_losses().0, 2);
    let saved = w.export_ggb(None).expect("a partly read file saves");
    let mut reopened = Workbench::default();
    reopened.load_bytes(&saved, "saved.ggb").unwrap();
    assert_eq!(reopened.file_import_losses(), (0, 0));
    let c = reopened.construction();
    for (label, x, y) in [("A", 1.0, 2.0), ("D", -1.0, 5.0)] {
        assert_eq!(
            c.value(c.id(label).unwrap()),
            Value::Point { x, y },
            "{label}"
        );
    }
}

#[test]
fn a_saved_zero_thickness_segment_stays_hidden_until_its_width_changes() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="1" y="2" z="1"/></element>
        <element type="point" label="B"><coords x="3" y="2" z="1"/></element>
        <element type="boolean" label="b"><value val="true"/></element>
        <command name="Segment"><input a0="A" a1="B"/><output a0="s"/></command>
        <element type="segment" label="s">
            <show object="true" label="false"/>
            <condition showObject="b"/>
            <lineStyle thickness="0" type="0"/>
        </element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "segment.xml").unwrap();
    let s = wb.construction().id("s").unwrap();
    assert!(matches!(wb.construction().value(s), Value::Segment { .. }));
    assert!(!wb.is_visible(s));

    let archive = wb.export_ggb(None).unwrap();
    wb.load_bytes(&archive, "segment.ggb").unwrap();
    wb.set_scripts_allowed(true);
    let s = wb.construction().id("s").unwrap();
    assert!(!wb.is_visible(s));
    wb.run_command("SetLineThickness(s, 4)").unwrap();
    assert!(wb.is_visible(s));
    wb.run_command("SetValue(b, false)").unwrap();
    assert!(!wb.is_visible(s));
}

#[test]
fn a_saved_conditional_update_script_controls_visibility() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="boolean" label="shown"><value val="true"/></element>
        <element type="point" label="P">
            <coords x="2" y="3" z="1"/><condition showObject="shown"/>
        </element>
        <element type="numeric" label="a">
            <value val="1"/>
            <ggbscript onUpdate="If[a &gt; 0, SetValue[shown, true], If[a == 0, SetValue[shown, false], SetValue[shown, true]]]"/>
        </element>
    </construction></geogebra>"#;
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "conditional-update.ggb")
        .unwrap();
    w.set_scripts_allowed(true);
    for (number, visible) in [(0, false), (-1, true), (2, true)] {
        w.run_command(&format!("SetValue(a, {number})")).unwrap();
        let c = w.construction();
        assert_eq!(c.value(c.id("shown").unwrap()), Value::Bool(visible));
        assert_eq!(w.is_visible(c.id("P").unwrap()), visible);
    }
    w.run_line("If(1 > 0, SetValue(shown, false), SetValue(shown, true))")
        .unwrap();
    assert!(!w.is_visible(w.construction().id("P").unwrap()));
}

#[test]
fn native_save_keeps_an_unreadable_command_and_its_dependents() {
    let mut wb = Workbench::default();
    wb.load_bytes(PARTLY_READABLE.as_bytes(), "partly.ggb")
        .unwrap();
    assert!(wb.can_save_native());
    let a = wb.construction().id("A").unwrap();
    assert!(wb.move_point(a, 2.0, 3.0));
    wb.run_line("E = Midpoint(A, D)").unwrap();

    let save = |wb: &Workbench| {
        wb.preserve_native_save(wb.export_ggb(None).unwrap())
            .unwrap()
    };
    let bytes = save(&wb);
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let (_, original) = PARTLY_READABLE
        .split_once("<command name=\"NoSuchCommand")
        .unwrap();
    let (unchanged, _) = original
        .split_once("<element type=\"point\" label=\"D\">")
        .unwrap();
    assert!(xml.contains(unchanged));

    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "edited.ggb").unwrap();
    let c = reopened.construction();
    assert_eq!(reopened.file_import_losses(), (2, 0));
    assert_eq!(c.point(c.id("A").unwrap()), Some((2.0, 3.0)));
    assert_eq!(c.point(c.id("E").unwrap()), Some((0.5, 4.0)));

    assert!(wb.undo());
    let bytes = save(&wb);
    reopened.load_bytes(&bytes, "undo.ggb").unwrap();
    assert!(reopened.construction().id("E").is_none());
    assert_eq!(reopened.file_import_losses(), (2, 0));
}

/// Saves over the source file and opens the result again.
fn saved_over(wb: &Workbench) -> (String, Workbench) {
    let bytes = wb
        .preserve_native_save(wb.export_ggb(None).unwrap())
        .unwrap();
    let xml = geo_import::archive::extract_xml(&bytes)
        .unwrap()
        .into_owned();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "saved.ggb").unwrap();
    (xml, reopened)
}

#[test]
fn native_save_renames_an_input_of_an_unreadable_command() {
    let mut wb = Workbench::default();
    wb.load_bytes(PARTLY_READABLE.as_bytes(), "partly.ggb")
        .unwrap();
    wb.rename_object("A", "Start").unwrap();
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (2, 0), "{xml}");
    assert!(xml.contains(r#"<input a0="Start"/>"#), "{xml}");
    assert!(xml.contains(r#"<input a0="Start" a1="B"/>"#), "{xml}");
    let c = reopened.construction();
    assert_eq!(c.point(c.id("Start").unwrap()), Some((1.0, 2.0)));
    assert!(c.id("A").is_none());

    assert!(wb.undo());
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (2, 0), "{xml}");
    assert!(xml.contains(r#"<input a0="A"/>"#), "{xml}");
    assert!(wb.redo());
    // `B` is free here: the file has an object of that name we cannot show.
    wb.rename_object("Start", "B").unwrap();
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (2, 0), "{xml}");
    assert!(xml.contains(r#"<input a0="B" a1="Native_{1}"/>"#), "{xml}");
    let c = reopened.construction();
    assert_eq!(c.point(c.id("B").unwrap()), Some((1.0, 2.0)));
}

#[test]
fn native_save_tells_a_reused_label_from_the_deleted_input() {
    let mut wb = Workbench::default();
    wb.load_bytes(PARTLY_READABLE.as_bytes(), "partly.ggb")
        .unwrap();
    assert!(wb.delete(wb.construction().id("A").unwrap()));
    wb.rename_object("D", "A").unwrap();
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (0, 0), "{xml}");
    assert!(!xml.contains("NoSuchCommand"), "{xml}");
    let c = reopened.construction();
    assert_eq!(c.point(c.id("A").unwrap()), Some((-1.0, 5.0)));
    assert!(wb.undo() && wb.undo());
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (2, 0), "{xml}");
}

#[test]
fn native_save_follows_a_point_dropped_on_another() {
    let mut wb = Workbench::default();
    wb.load_bytes(PARTLY_READABLE.as_bytes(), "partly.ggb")
        .unwrap();
    wb.run_line("New = (7, 8)").unwrap();
    let c = wb.construction();
    let (from, into) = (c.id("A").unwrap(), c.id("New").unwrap());
    assert!(wb.merge_point(from, into));
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (2, 0), "{xml}");
    assert!(reopened.construction().id("A").is_none(), "{xml}");
    let added = xml.find(r#"label="New""#).unwrap();
    assert!(added < xml.find(r#"<input a0="New"/>"#).unwrap(), "{xml}");
}

#[test]
fn native_save_moves_the_cells_an_unreadable_command_reads() {
    use crate::spreadsheet::{Insert, Selection};
    let xml = PARTLY_READABLE.replace("\"A\"", "\"A1\"");
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "cells.ggb").unwrap();
    let cell = geo_kernel::spreadsheet::Address::parse("A1").unwrap();
    wb.insert_cells(Selection::cells(cell, cell), Insert::Above)
        .unwrap();
    assert!(wb.construction().id("A2").is_some());
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (2, 0), "{xml}");
    assert!(xml.contains(r#"<input a0="A2"/>"#), "{xml}");
    assert!(reopened.construction().id("A1").is_none());
}

#[test]
fn native_save_keeps_the_readers_of_a_redefined_object() {
    let load = |label: &str| {
        let xml = PARTLY_READABLE
            .replace("\"A\"", &format!("\"{label}\""))
            .replacen(
                "<element",
                r#"<element type="point" label="Z"><coords x="9" y="9" z="1"/></element>
<element"#,
                1,
            );
        let mut wb = Workbench::default();
        wb.load_bytes(xml.as_bytes(), "redefined.ggb").unwrap();
        wb
    };
    let check = |wb: &Workbench, label: &str, edit: &str| {
        let (xml, reopened) = saved_over(wb);
        assert_eq!(reopened.file_import_losses(), (2, 0), "{edit}: {xml}");
        assert!(reopened.construction().id(label).is_some(), "{edit}: {xml}");
    };
    for label in ["A", "A1"] {
        let mut wb = load(label);
        for rhs in ["(5, 6)", "Z + (1, 1)", "(3, 4)"] {
            let line = format!("{label} = {rhs}");
            wb.run_line(&line)
                .unwrap_or_else(|error| panic!("{line}: {error}"));
            check(&wb, label, &line);
        }
    }
    let mut wb = load("A1");
    let cell = geo_kernel::spreadsheet::Address::parse("A1").unwrap();
    for input in ["(3, 3)", "=Z + (2, 2)", "8"] {
        wb.edit_spreadsheet_cell(cell, input)
            .unwrap_or_else(|error| panic!("{input}: {error}"));
        check(&wb, "A1", input);
    }
}

#[test]
fn native_save_drops_the_readers_of_a_deleted_object_whose_label_returns() {
    let mut wb = Workbench::default();
    wb.load_bytes(PARTLY_READABLE.as_bytes(), "partly.ggb")
        .unwrap();
    assert!(wb.delete(wb.construction().id("A").unwrap()));
    wb.run_line("A = 4").unwrap();
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (0, 0), "{xml}");
    assert!(!xml.contains("NoSuchCommand"), "{xml}");
    let c = reopened.construction();
    assert_eq!(c.value(c.id("A").unwrap()), Value::Number(4.0));
}

/// Renames, deletions, undo and redo in any order: every native command is in
/// the saved file while both its inputs live, and reads their current labels.
#[test]
fn native_save_keeps_exactly_the_native_commands_whose_inputs_live() {
    const POINTS: usize = 5;
    let mut xml = String::from(r#"<geogebra format="5.0"><construction>"#);
    for i in 0..POINTS {
        xml += &format!(
            r#"<element type="point" label="P{i}"><coords x="{i}" y="1" z="1"/></element>"#
        );
    }
    for i in 0..POINTS {
        let next = (i + 1) % POINTS;
        xml += &format!(
            r#"<command name="Native{i}"><input a0="P{i}" a1="2 ⌘ P{next}"/><output a0="N{i}"/></command>
            <element type="point" label="N{i}"><coords x="0" y="0" z="1"/></element>"#
        );
    }
    xml += "</construction></geogebra>";
    let names: Vec<String> = (0..POINTS)
        .flat_map(|i| [format!("P{i}"), format!("N{i}"), format!("Q{i}")])
        .collect();

    for seed in 1..=12_u64 {
        let mut state = seed;
        let mut random = |n: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) as usize % n
        };
        let mut wb = Workbench::default();
        wb.load_bytes(xml.as_bytes(), "native.ggb").unwrap();
        assert_eq!(wb.file_import_losses().0, POINTS);
        let mut labels: Vec<Option<String>> = (0..POINTS).map(|i| Some(format!("P{i}"))).collect();
        let (mut past, mut future) = (Vec::new(), Vec::new());
        let mut story = Vec::new();
        for _ in 0..14 {
            let (at, name) = (random(POINTS), &names[random(names.len())]);
            let before = labels.clone();
            match (random(8), labels[at].clone()) {
                (0, Some(label)) => {
                    story.push(format!("delete {label}"));
                    assert!(wb.delete(wb.construction().id(&label).unwrap()));
                    labels[at] = None;
                }
                (1 | 2, _) => {
                    let Some(earlier) = past.pop() else { continue };
                    story.push("undo".to_owned());
                    assert!(wb.undo());
                    future.push(std::mem::replace(&mut labels, earlier));
                    continue;
                }
                (3, _) => {
                    let Some(later) = future.pop() else { continue };
                    story.push("redo".to_owned());
                    assert!(wb.redo());
                    past.push(std::mem::replace(&mut labels, later));
                    continue;
                }
                (_, Some(label)) if !labels.contains(&Some(name.clone())) => {
                    story.push(format!("rename {label} to {name}"));
                    wb.rename_object(&label, name).unwrap();
                    labels[at] = Some(name.clone());
                }
                _ => continue,
            }
            past.push(before);
            future.clear();
            let (xml, reopened) = saved_over(&wb);
            let context = || format!("seed {seed}: {story:?}\n{xml}");
            let mut live = 0;
            for i in 0..POINTS {
                let inputs = (&labels[i], &labels[(i + 1) % POINTS]);
                let command = format!(r#"<command name="Native{i}">"#);
                let (Some(a), Some(b)) = inputs else {
                    assert!(!xml.contains(&command), "{}", context());
                    continue;
                };
                live += 1;
                let read = format!(r#"{command}<input a0="{a}" a1="2 ⌘ {b}"/>"#);
                assert!(xml.contains(&read), "{read} in {}", context());
            }
            assert_eq!(reopened.file_import_losses().0, live, "{}", context());
            for label in labels.iter().flatten() {
                assert!(reopened.construction().id(label).is_some(), "{}", context());
            }
        }
    }
}

/// The document of `script`, opened from a file that also has a command we
/// cannot read, with the object `input` as its argument.
fn with_native_reader(script: &str, input: &str) -> Workbench {
    let bytes = Workbench::from_script(script)
        .unwrap()
        .export_ggb(None)
        .unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let native = format!(
        r#"<command name="NoSuchCommand"><input a0="{input}"/><output a0="Native"/></command>
<element type="point" label="Native"><coords x="1" y="1" z="1"/></element>
</construction>"#
    );
    let xml = xml.replace("</construction>", &native);
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "native.ggb").unwrap();
    assert_eq!(wb.file_import_losses(), (1, 0));
    assert!(wb.construction().id(input).is_some());
    wb
}

fn native_input(wb: &Workbench) -> Option<String> {
    let (xml, _) = saved_over(wb);
    let (_, after) = xml.split_once(r#"<command name="NoSuchCommand"><input a0=""#)?;
    Some(after.split_once('"').unwrap().0.to_owned())
}

#[test]
fn native_save_keeps_the_readers_of_a_vertex_the_vector_polygon_tool_redefines() {
    let mut wb = with_native_reader("A = (0, 0)\nB = (4, 0)\nC = (4, 3)", "B");
    let mut tool = crate::tools::ToolState::new(crate::tools::Tool::VectorPolygon);
    for label in ["A", "B", "C"] {
        tool.click(
            Some((label, geo_kernel::kernel::Kind::Point)),
            (0.0, 0.0),
            &|_| false,
        );
    }
    wb.make_vector_polygon(tool.picks(), 0.0).unwrap();
    assert!(!wb
        .construction()
        .def(wb.construction().id("B").unwrap())
        .is_free());
    assert_eq!(native_input(&wb).as_deref(), Some("B"));
}

#[test]
fn native_save_follows_a_root_that_takes_its_label_back() {
    let script = "f(x) = sin(x)\nh(x) = 0\nb = 10\n{A, B, C} = Intersect(f, h, 1, b)\nd = x(C)";
    for rename in [false, true] {
        let mut wb = with_native_reader(script, "A");
        let b = wb.construction().id("b").unwrap();
        assert!(wb.set_number(b, 2.0));
        assert!(wb.construction().id("A").is_none());
        if rename {
            wb.run_line("Q = (6, 8)").unwrap();
            wb.rename_object("Q", "A").unwrap();
        } else {
            wb.run_line("A = (6, 8)").unwrap();
        }
        // The root is undefined and has no label: nothing to read for now.
        assert_eq!(native_input(&wb), None);
        assert!(wb.set_number(b, 10.0));
        let point = wb.construction().id("A_{1}").unwrap();
        assert_eq!(
            wb.construction().value(point),
            Value::Point { x: 6.0, y: 8.0 }
        );
        assert_eq!(native_input(&wb).as_deref(), Some("A"), "rename {rename}");
    }
}

#[test]
fn native_save_follows_the_objects_that_late_labels_move() {
    // The second pair of vertices takes `V_{3}` from the point.
    let script = "k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)\nV_{3} = (5, 5)";
    let mut wb = with_native_reader(script, "V_{3}");
    let k = wb.construction().id("k").unwrap();
    assert!(wb.set_number(k, 1.0));
    // A file has no name for the vertices.
    assert_eq!(native_input(&wb).as_deref(), Some("V_{3}"));
    let vertex = wb.construction().id("A").unwrap();
    wb.rename_object("A", "V_{5}").unwrap();
    assert!(wb.construction().value(vertex).is_defined());
    assert_eq!(native_input(&wb).as_deref(), Some("V_{3}"));
    wb.rename_object("V_{3}", "Q").unwrap();
    assert_eq!(native_input(&wb).as_deref(), Some("Q"));
    let (_, mut reopened) = saved_over(&wb);
    assert!(reopened.construction().id("V_{5}").is_some());
    let vertex = reopened.construction().id("V_{5}").unwrap();
    assert!(reopened.delete(vertex));
    assert!(reopened.construction().id("V_{1}").is_none());
    assert_eq!(native_input(&reopened).as_deref(), Some("Q"));

    // A vertex takes the label that a lost root of the file gave up, and
    // the root takes it back.
    let script = "f(x) = sin(x)\nh(x) = 0\nb = 10\n{A, B, C} = Intersect(f, h, 1, b)\nd = x(C)\n\
                  k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)";
    let mut wb = with_native_reader(script, "A");
    let [b, k] = ["b", "k"].map(|label| wb.construction().id(label).unwrap());
    assert!(wb.set_number(b, 2.0));
    assert!(wb.construction().id("A").is_none());
    assert!(wb.set_number(k, 1.0));
    assert_eq!(native_input(&wb), None);
    // The root still has its label where the vertices are made, so their
    // line cannot take it: the journal is replayed as it was.
    wb.rename_object("k", "m").unwrap();
    let vertex = wb.construction().id("A").unwrap();
    assert!(wb.construction().output_owner(vertex).is_some());
    let b = wb.construction().id("b").unwrap();
    assert!(wb.set_number(b, 10.0));
    assert_eq!(wb.construction().label(vertex), "A_{1}");
    assert_eq!(native_input(&wb).as_deref(), Some("A"));
}

#[test]
fn native_save_drops_the_reader_of_a_label_another_object_took() {
    // The kernel removes the second intersection with the new polygon.
    let mut wb = with_native_reader(
        "A = (0, 0)\nB = (0, 3)\ng = Line(A, (1, 0))\nc = Circle(A, 2)\nI = Intersect(g, c)",
        "I_{2}",
    );
    wb.run_line("p = RigidPolygon(A, I_{1}, B)").unwrap();
    assert!(wb.construction().id("I_{2}").is_none());
    wb.run_line("I_{2} = (5, 5)").unwrap();
    assert_eq!(native_input(&wb), None);
    assert!(wb.undo() && wb.undo());
    assert_eq!(native_input(&wb).as_deref(), Some("I_{2}"));
    // A vertex the polygon redefines is the same object.
    let mut wb = with_native_reader("A = (0, 0)\nB = (0, 3)\nC = (4, 0)", "B");
    wb.run_line("p = RigidPolygon(A, B, C)").unwrap();
    assert_eq!(native_input(&wb).as_deref(), Some("B"));
    // Deleting the first point of a list only frees its label.
    let mut wb = with_native_reader("l = {{1, 2}, {3, 4}}\nP = Point(l)", "P_{1}");
    assert!(wb.delete(wb.construction().id("P_{1}").unwrap()));
    wb.run_line("P_{1} = (5, 5)").unwrap();
    assert_eq!(native_input(&wb), None);
}

/// Inserts the objects of `script` into the document.
fn insert_script(wb: &mut Workbench, script: &str, overwrite: bool) {
    let source = Workbench::from_script(script).unwrap();
    let mut file = source.copy_for_insert().unwrap().unwrap();
    wb.insert_objects(&mut file, overwrite).unwrap();
}

#[test]
fn native_save_adds_the_objects_of_an_inserted_file() {
    let mut wb = Workbench::default();
    wb.load_bytes(PARTLY_READABLE.as_bytes(), "partly.ggb")
        .unwrap();
    // The file has a `B` too, which we cannot show.
    insert_script(&mut wb, "A = (7, 8)\nB = (9, 9)\nM = Midpoint(A, B)", false);
    let check = |wb: &Workbench| {
        let (xml, reopened) = saved_over(wb);
        assert_eq!(reopened.file_import_losses(), (2, 0), "{xml}");
        assert!(xml.contains(r#"<input a0="A"/>"#), "{xml}");
        assert!(xml.contains(r#"<input a0="A" a1="Native_{1}"/>"#), "{xml}");
        let c = reopened.construction();
        for (label, place) in [
            ("A", (1.0, 2.0)),
            ("A_{1}", (7.0, 8.0)),
            ("B", (9.0, 9.0)),
            ("M", (8.0, 8.5)),
        ] {
            assert_eq!(c.point(c.id(label).unwrap()), Some(place), "{label}: {xml}");
        }
    };
    check(&wb);
    assert!(wb.undo());
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (2, 0), "{xml}");
    assert!(reopened.construction().id("M").is_none(), "{xml}");
    assert!(wb.redo());
    check(&wb);
    // The inserted object is not the one of the file, whatever its label.
    wb.rename_object("A", "Start").unwrap();
    wb.rename_object("A_{1}", "A").unwrap();
    let (xml, _) = saved_over(&wb);
    assert!(xml.contains(r#"<input a0="Start"/>"#), "{xml}");
}

#[test]
fn native_save_drops_the_readers_of_an_object_an_inserted_file_replaces() {
    let mut wb = Workbench::default();
    wb.load_bytes(PARTLY_READABLE.as_bytes(), "partly.ggb")
        .unwrap();
    insert_script(&mut wb, "A = (7, 8)", true);
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (0, 0), "{xml}");
    assert!(!xml.contains("NoSuchCommand"), "{xml}");
    let c = reopened.construction();
    assert_eq!(c.point(c.id("A").unwrap()), Some((7.0, 8.0)));
    assert!(wb.undo());
    let (xml, reopened) = saved_over(&wb);
    assert_eq!(reopened.file_import_losses(), (2, 0), "{xml}");
    assert!(xml.contains(r#"<input a0="A"/>"#), "{xml}");
}

#[test]
fn native_save_tells_a_copied_object_from_the_output_whose_label_it_took() {
    let script = "f(x) = sin(x)\nh(x) = 0\nb = 10\n{A, B, C} = Intersect(f, h, 1, b)\nd = x(C)";
    for pasted in [false, true] {
        let mut wb = with_native_reader(script, "A");
        let b = wb.construction().id("b").unwrap();
        assert!(wb.set_number(b, 2.0));
        assert!(wb.construction().id("A").is_none());
        if pasted {
            let source = Workbench::from_script("A = (6, 8)").unwrap();
            let mut copied = source.copy_objects(&["A".into()]).unwrap().unwrap();
            assert_eq!(wb.paste_objects(&mut copied).unwrap(), ["A"]);
        } else {
            insert_script(&mut wb, "A = (6, 8)", false);
        }
        assert_eq!(native_input(&wb), None, "pasted {pasted}");
        // The output takes its label back, and its reader with it.
        let b = wb.construction().id("b").unwrap();
        assert!(wb.set_number(b, 10.0));
        let point = wb.construction().id("A_{1}").unwrap();
        assert_eq!(
            wb.construction().value(point),
            Value::Point { x: 6.0, y: 8.0 }
        );
        assert_eq!(native_input(&wb).as_deref(), Some("A"), "pasted {pasted}");
        assert!(wb.undo());
        assert_eq!(native_input(&wb), None, "pasted {pasted}");
        assert!(wb.undo());
        assert!(wb.construction().id("A").is_none());
        assert!(wb.redo());
        assert_eq!(native_input(&wb), None, "pasted {pasted}");
    }
}

#[test]
fn native_save_follows_the_original_whose_label_its_copy_takes() {
    let script = "O = (0, 0)\nk = Circle(O, 2)\nl: y = x\nS = Intersect(l, k)";
    let mut wb = with_native_reader(script, "S_{1}");
    let mut copied = wb.copy_objects(&["S_{2}".into()]).unwrap().unwrap();
    let pasted = wb.paste_objects(&mut copied).unwrap();
    assert!(pasted.contains(&"S_{1}".to_owned()), "{pasted:?}");
    assert_eq!(native_input(&wb).as_deref(), Some("S_{3}"));
    assert!(wb.undo());
    assert_eq!(native_input(&wb).as_deref(), Some("S_{1}"));
}

#[test]
fn a_fixed_point_from_a_file_stays_locked_after_saving() {
    let source = br#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="1" y="2" z="1"/><fixed val="true"/></element>
        <element type="point" label="B"><coords x="2" y="3" z="1"/></element>
        <command name="Segment"><input a0="A" a1="B"/><output a0="s"/></command>
        <element type="segment" label="s"/>
        </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_for_export(source, "fixed point").unwrap();
    let archive = wb.export_ggb(None).unwrap();
    wb.load_for_export(&archive, "saved fixed point").unwrap();
    let c = wb.construction();
    let a = c.id("A").unwrap();
    let b = c.id("B").unwrap();
    let s = c.id("s").unwrap();
    assert!(!crate::interact::movable(c, a));
    assert!(crate::interact::movable(c, b));
    assert!(!crate::interact::movable(c, s));
    assert!(crate::interact::selection_points(c, &[a, b]).is_empty());
}

#[test]
fn a_seeded_archive_redraws_sliders_before_dependent_random_commands() {
    // The pinned RealFiles harness (seed 1) opens this with a=1, n=4, d=5.
    let xml = r#"<geogebra format="5.0"><construction>
        <command name="Random"><input a0="1" a1="10"/><output a0="n"/></command>
        <element type="numeric" label="n"><value val="4"/></element>
        <element type="numeric" label="a"><value val="2" random="true"/>
            <slider min="0" max="10" width="100" x="10" y="10" fixed="false"
                    horizontal="true" absoluteScreenLocation="true"/>
            <animation step="1" speed="1" type="1" playing="false"/>
        </element>
        <expression label="d" exp="n + a"/>
        <element type="numeric" label="d"><value val="6"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.set_random_seed(1);
    wb.load_bytes(xml.as_bytes(), "seeded.ggb").unwrap();
    let values = |workbench: &Workbench| {
        let c = workbench.construction();
        ["a", "n", "d"].map(|label| c.value(c.id(label).unwrap()))
    };
    assert_eq!(values(&wb), [1.0, 4.0, 5.0].map(Value::Number));
    assert!(!wb.can_undo());
    wb.run_line("P = (0, 0)").unwrap();
    assert!(wb.undo());
    assert_eq!(values(&wb), [1.0, 4.0, 5.0].map(Value::Number));
}

#[test]
fn opening_a_nested_draw_consumes_its_anonymous_algorithm_update() {
    let xml = r#"<geogebra format="5.0"><construction>
        <command name="Random"><input a0="1" a1="10000"/><output a0="r_1"/></command>
        <element type="numeric" label="r_1"><value val="0"/></element>
        <expression label="r_2" exp="Random[1, 10000] / 2"/>
        <element type="numeric" label="r_2"><value val="0"/></element>
        <command name="Random"><input a0="1" a1="10000"/><output a0="r_3"/></command>
        <element type="numeric" label="r_3"><value val="0"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.set_random_seed(1);
    wb.load_bytes(xml.as_bytes(), "nested.ggb").unwrap();
    let c = wb.construction();
    let values = ["r_1", "r_2", "r_3"].map(|label| c.value(c.id(label).unwrap()));
    assert_eq!(values, [314.0, 2452.5, 4435.0].map(Value::Number));
}

#[test]
fn opening_random_sequences_updates_their_anonymous_inputs_first() {
    use geo_kernel::expr::Element;

    for (body, first, expected, last) in [
        (
            "Random[1, 10000]",
            6607.0,
            [6570.0, 8474.0, 318.0, 1264.0],
            5563.0,
        ),
        (
            "i + Random[1, 10000]",
            8474.0,
            [5594.0, 8599.0, 5380.0, 9315.0],
            9100.0,
        ),
        (
            "Random[i, 10000]",
            8474.0,
            [1235.0, 6908.0, 1436.0, 9326.0],
            9311.0,
        ),
    ] {
        let xml = format!(
            r#"<geogebra format="5.0"><construction>
            <command name="Random"><input a0="1" a1="10000"/><output a0="r_1"/></command>
            <element type="numeric" label="r_1"><value val="0"/></element>
            <command name="Sequence"><input a0="{body}" a1="i" a2="1" a3="4"/><output a0="L"/></command>
            <element type="list" label="L"/>
            <command name="Random"><input a0="1" a1="10000"/><output a0="r_2"/></command>
            <element type="numeric" label="r_2"><value val="0"/></element>
        </construction></geogebra>"#
        );
        let mut wb = Workbench::default();
        wb.set_random_seed(1);
        wb.load_bytes(xml.as_bytes(), "sequence.ggb").unwrap();
        let c = wb.construction();
        let list = c.elements(c.id("L").unwrap()).unwrap();
        let numbers: Vec<_> = list
            .iter()
            .map(|item| match item {
                Element::Value(_, Value::Number(number)) => number,
                _ => panic!("expected a number from {body}, got {item:?}"),
            })
            .collect();
        assert_eq!(numbers, expected, "{body}");
        let bookends = ["r_1", "r_2"].map(|label| c.value(c.id(label).unwrap()));
        assert_eq!(bookends, [first, last].map(Value::Number), "{body}");
    }
}

#[test]
fn nested_random_sequence_rows_update_in_reference_order() {
    use geo_kernel::expr::Element;

    // Recorded with the pinned RealFiles harness, seed 1.
    let xml = r#"<geogebra format="5.0"><construction>
        <command name="Random"><input a0="1" a1="10000"/><output a0="first"/></command>
        <element type="numeric" label="first"><value val="0"/></element>
        <command name="Random"><input a0="10" a1="10000"/><output a0="ceiling"/></command>
        <element type="numeric" label="ceiling"><value val="50"/></element>
        <command name="Sequence">
            <input a0="{k + Random[1, ceiling], 25 - (k + Random[1, ceiling])}"
                   a1="k" a2="1" a3="3"/><output a0="samples"/>
        </command>
        <element type="list" label="samples"/>
        <command name="Random"><input a0="1" a1="10000"/><output a0="last"/></command>
        <element type="numeric" label="last"><value val="0"/></element>
        <element type="button" label="run"><ggbscript val="UpdateConstruction[]"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.set_random_seed(1);
    wb.load_bytes(xml.as_bytes(), "nested-sequence.ggb")
        .unwrap();
    let snapshot = |workbench: &Workbench| {
        let c = workbench.construction();
        let numbers = ["first", "ceiling", "last"].map(|label| c.value(c.id(label).unwrap()));
        let list = c.elements(c.id("samples").unwrap()).unwrap();
        let rows: Vec<_> = list
            .iter()
            .map(|element| {
                let Element::List(row) = element else {
                    panic!("expected a list row");
                };
                row.iter()
                    .map(|entry| match entry {
                        Element::Value(_, value) => value,
                        _ => panic!("expected a number"),
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        (numbers, rows)
    };
    let expected_rows = |rows: [[f64; 2]; 3]| rows.map(|row| row.map(Value::Number).to_vec());
    let (numbers, rows) = snapshot(&wb);
    assert_eq!(numbers, [9100.0, 1529.0, 2334.0].map(Value::Number));
    assert_eq!(
        rows,
        expected_rows([[1092.0, -1468.0], [605.0, -1302.0], [1438.0, -272.0]])
    );

    wb.set_scripts_allowed(true);
    wb.click("run", None).unwrap();
    let (numbers, rows) = snapshot(&wb);
    assert_eq!(numbers, [3677.0, 9892.0, 7689.0].map(Value::Number));
    assert_eq!(
        rows,
        expected_rows([[3698.0, -5295.0], [5114.0, -3872.0], [8817.0, -1532.0]])
    );
}

#[test]
fn coordinate_spellings_in_a_saved_construction_round_trip() {
    // Parser.tuple accepts the Austrian coordinate separator; X_FUNC and
    // Y_FUNC recognize the long forms used by ExpressionSerializer.
    let xml = r#"<geogebra format="5.0"><construction>
        <expression label="A" exp="(2 | 3)"/>
        <element type="point" label="A"><coords x="2" y="3" z="1"/></element>
        <expression label="B" exp="(xcoord[A] + 1 | ycoord(A) + 2)"/>
        <element type="point" label="B"><coords x="3" y="5" z="1"/></element>
        <expression label="n" exp="|(ycoord(B) - 8)|"/>
        <element type="numeric" label="n"><value val="3"/></element>
    </construction></geogebra>"#;
    let check = |w: &Workbench| {
        assert_eq!(w.file_import_losses(), (0, 0));
        let c = w.construction();
        assert_eq!(c.value(c.id("B").unwrap()), Value::Point { x: 3.0, y: 5.0 });
        assert_eq!(c.value(c.id("n").unwrap()), Value::Number(3.0));
    };
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "coordinates.xml").unwrap();
    check(&w);
    let saved = w.export_ggb(None).unwrap();
    w.load_bytes(&saved, "coordinates.ggb").unwrap();
    check(&w);
}

#[test]
fn angle_literals_in_a_saved_construction_round_trip() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="k"><value val="1"/></element>
        <expression label="a" exp="k (-30°15′30″)"/>
        <element type="angle" label="a"/>
        <expression label="b" exp="k (15'30'')"/>
        <element type="angle" label="b"/>
        <expression label="d" exp="k 90″"/>
        <element type="angle" label="d"/>
        <expression label="g" exp="k 50ᵍ"/>
        <element type="angle" label="g"/>
        <expression label="r" exp="k 2 rad"/>
        <element type="angle" label="r"/>
    </construction></geogebra>"#;
    let check = |w: &Workbench| {
        assert_eq!(w.file_import_losses(), (0, 0));
        let c = w.construction();
        let radians = f64::to_radians;
        for (label, expected) in [
            ("a", radians(-(30.0 + 15.5 / 60.0))),
            ("b", radians(15.5 / 60.0)),
            ("d", radians(90.0 / 3600.0)),
            ("g", std::f64::consts::FRAC_PI_4),
            ("r", 2.0),
        ] {
            let id = c.id(label).unwrap();
            assert_eq!(c.kind(id), geo_kernel::Kind::Angle);
            let Value::Number(actual) = c.value(id) else {
                panic!("{label} has no value");
            };
            assert!((actual - expected).abs() < 1e-12, "{label}: {actual}");
        }
    };
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "angles.xml").unwrap();
    check(&w);
    let saved = w.export_ggb(None).unwrap();
    w.load_bytes(&saved, "angles.ggb").unwrap();
    check(&w);
}

#[test]
fn data_function_terms_and_local_command_arguments_round_trip() {
    let xml = r#"<geogebra format="5.0"><construction>
        <expression label="f" exp="f(x) = DataFunction[{1, 2, 4}, {3, 5, 1}, x] + 1"/>
        <element type="function" label="f"/>
        <command name="Sequence"><input a0="f(j)" a1="j" a2="1" a3="3"/>
            <output a0="L"/></command>
        <element type="list" label="L"/>
        <expression label="s" exp="Sum(L)"/>
        <element type="numeric" label="s"><value val="14"/></element>
        <command name="Text"><input a0="f"/><output a0="caption"/></command>
        <element type="text" label="caption"/>
    </construction></geogebra>"#;
    let check = |w: &Workbench| {
        assert_eq!(w.file_import_losses(), (0, 0));
        let c = w.construction();
        assert_eq!(c.value(c.id("s").unwrap()), Value::Number(14.0));
        assert_eq!(
            c.text(c.id("caption").unwrap()),
            Some("DataFunction[x] + 1")
        );
    };
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "data-function.xml").unwrap();
    check(&w);
    let saved = w.export_ggb(None).unwrap();
    w.load_bytes(&saved, "data-function.ggb").unwrap();
    check(&w);
}

#[test]
fn a_circle_with_a_cartesian_infinite_center_keeps_its_radius_in_a_file() {
    let xml = r#"<geogebra format="5.0"><construction>
        <expression label="P" exp="(1 / 0, 0)"/>
        <element type="point" label="P"><coords x="Infinity" y="0" z="1"/></element>
        <command name="Circle"><input a0="P" a1="3"/><output a0="c"/></command>
        <element type="conic" label="c"/>
        <command name="Radius"><input a0="c"/><output a0="r"/></command>
        <element type="numeric" label="r"><value val="3"/></element>
        <element type="point" label="O"><coords x="0" y="0" z="1"/></element>
        <command name="Circle"><input a0="P" a1="O"/><output a0="d"/></command>
        <element type="conic" label="d"/>
        <command name="Radius"><input a0="d"/><output a0="s"/></command>
        <element type="numeric" label="s"><value val="Infinity"/></element>
        <expression label="b" exp="IsDefined(c)"/>
        <element type="boolean" label="b"><value val="true"/></element>
    </construction></geogebra>"#;
    let check = |w: &Workbench| {
        assert_eq!(w.file_import_losses(), (0, 0));
        let c = w.construction();
        assert_eq!(c.value(c.id("r").unwrap()), Value::Number(3.0));
        assert_eq!(c.value(c.id("s").unwrap()), Value::Number(f64::INFINITY));
        assert_eq!(c.value(c.id("b").unwrap()), Value::Bool(true));
    };
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "infinite-center.xml").unwrap();
    check(&w);
    let saved = w.export_ggb(None).unwrap();
    w.load_bytes(&saved, "infinite-center.ggb").unwrap();
    check(&w);
}

#[test]
fn a_random_slider_takes_a_new_value_when_its_file_opens() {
    // `MyXMLio.doParseXML` updates the construction with its random numbers
    // (`updateConstruction(true)`): the saved value 3.5 is no value the
    // increment 1 reaches from 0, the kept slider keeps it.
    let xml = |random: &str| {
        format!(
            "<geogebra><construction>\
             <element type=\"numeric\" label=\"a\"><value val=\"3.5\"{random}/>\
             <slider min=\"0\" max=\"10\" width=\"200\" x=\"40\" y=\"40\" horizontal=\"true\"/>\
             <animation step=\"1\" speed=\"1\" type=\"0\" playing=\"false\"/></element>\
             <expression label=\"b\" exp=\"2a\"/>\
             <element type=\"numeric\" label=\"b\"><value val=\"7\"/></element>\
             </construction></geogebra>"
        )
    };
    let values = |w: &Workbench| {
        let c = w.construction();
        ["a", "b"].map(|label| match c.value(c.id(label).unwrap()) {
            Value::Number(v) => v,
            v => panic!("{v:?}"),
        })
    };
    let mut w = Workbench::default();
    w.load_bytes(xml(" random=\"true\"").as_bytes(), "random.ggb")
        .unwrap();
    let [a, b] = values(&w);
    assert!((0.0..=10.0).contains(&a) && a.fract() == 0.0, "{a}");
    assert_eq!(b, 2.0 * a);
    assert!(!w.undo());
    let mut w = Workbench::default();
    w.load_bytes(xml("").as_bytes(), "kept.ggb").unwrap();
    assert_eq!(values(&w), [3.5, 7.0]);
}

#[test]
fn an_older_input_box_links_the_object_its_linked_geo_names() {
    // Files before the `InputBox` command name the edited object in
    // `<linkedGeo exp=>` (`ConsElementXMLHandler.handleLinkedGeo`).
    let xml = "<geogebra format=\"4.2\"><construction>\
         <element type=\"numeric\" label=\"a\"><value val=\"2\"/></element>\
         <element type=\"textfield\" label=\"field\"><linkedGeo exp=\"a\"/>\
         <show object=\"true\" label=\"true\"/><length val=\"10\"/></element>\
         </construction></geogebra>";
    let linked = |w: &Workbench| {
        let c = w.construction();
        c.input_box_link(c.id("field").unwrap())
            .map(|link| c.label(link).to_owned())
    };
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "field.ggb").unwrap();
    assert_eq!(w.file_import_losses(), (0, 0));
    assert_eq!(linked(&w).as_deref(), Some("a"));
    // the link survives an undo rebuild of the session
    let a = w.construction().id("a").unwrap();
    w.set_number(a, 3.0);
    assert!(w.undo());
    assert_eq!(linked(&w).as_deref(), Some("a"));
    let saved = w.export_ggb(None).unwrap();
    let text = geo_import::archive::extract_xml(&saved).unwrap();
    // `processLinkedGeoList` links the free box only for the session:
    // `GeoInputBox` writes neither a command nor `<linkedGeo>`
    assert!(!text.contains("<input a0=\"a\"") && !text.contains("<linkedGeo"));
    assert!(text.contains("<element type=\"textfield\" label=\"field\""));
    let mut again = Workbench::default();
    again.load_bytes(&saved, "saved.ggb").unwrap();
    assert_eq!(again.file_import_losses(), (0, 0));
    assert_eq!(linked(&again), None);
}

#[test]
fn an_older_input_box_links_an_object_that_comes_later_in_the_file() {
    // `MyXMLHandler.processLinkedGeoList` runs after the construction is read.
    let xml = "<geogebra format=\"4.2\"><construction>\
         <element type=\"textfield\" label=\"field\"><linkedGeo exp=\"t\"/>\
         <show object=\"true\" label=\"true\"/><length val=\"10\"/></element>\
         <element type=\"textfield\" label=\"lost\"><linkedGeo exp=\"none\"/></element>\
         <element type=\"text\" label=\"t\"><value val=\"later\"/></element>\
         </construction></geogebra>";
    let linked = |w: &Workbench, field: &str| {
        let c = w.construction();
        c.input_box_link(c.id(field).unwrap())
            .map(|link| c.label(link).to_owned())
    };
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "field.ggb").unwrap();
    assert_eq!(w.file_import_losses(), (0, 0));
    assert_eq!(linked(&w, "field").as_deref(), Some("t"));
    // a name of no object leaves the field unlinked, as `lookupLabel` does
    assert_eq!(linked(&w, "lost"), None);
    // both boxes keep their places before the text
    let c = w.construction();
    assert!(c.id("lost").unwrap() < c.id("t").unwrap());
    assert!(c.id("field").unwrap() < c.id("t").unwrap());
    assert_eq!(c.input_box_value_text(c.id("field").unwrap()), "later");
    let saved = w.export_ggb(None).unwrap();
    let text = geo_import::archive::extract_xml(&saved).unwrap();
    let place = |label: &str| text.find(&format!("label=\"{label}\"")).unwrap();
    assert!(place("field") < place("t"));
    let mut again = Workbench::default();
    again.load_bytes(&saved, "saved.ggb").unwrap();
    assert_eq!(again.file_import_losses(), (0, 0));
    assert_eq!(linked(&again, "field"), None);
}

#[test]
fn a_shown_number_gets_the_endpoints_its_file_leaves_out() {
    // `<show>` makes the number a slider (`GeoNumeric.setEuclidianVisible`)
    // before the reader sets the endpoints the file names.
    let xml = "<geogebra format=\"5.0\"><construction>\
         <element type=\"numeric\" label=\"a\"><value val=\"7\"/>\
         <slider max=\"10\" width=\"200\"/><show object=\"true\" label=\"true\"/></element>\
         <element type=\"numeric\" label=\"b\"><value val=\"400\"/>\
         <show object=\"true\" label=\"true\"/></element>\
         <element type=\"numeric\" label=\"c\"><value val=\"-37.5\"/>\
         <slider min=\"-100\" width=\"200\"/><show object=\"true\" label=\"true\"/></element>\
         <element type=\"numeric\" label=\"d\"><value val=\"2\"/>\
         <slider min=\"1\" width=\"200\"/><show object=\"false\" label=\"true\"/></element>\
         </construction></geogebra>";
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "sliders.xml").unwrap();
    let bounds = |w: &Workbench, label: &str| {
        let c = w.construction();
        c.slider_bounds(c.id(label).unwrap())
    };
    let expected = [
        ("a", [Some(-5.0), Some(10.0)]),
        ("b", [Some(-5.0), Some(500.0)]),
        ("c", [Some(-100.0), Some(5.0)]),
        ("d", [Some(1.0), None]),
    ];
    for (label, interval) in expected {
        assert_eq!(bounds(&w, label), interval, "{label}");
    }
    assert_eq!(
        w.construction().value(w.construction().id("b").unwrap()),
        Value::Number(400.0)
    );
    let saved = w.export_ggb(None).unwrap();
    let text = geo_import::archive::extract_xml(&saved).unwrap();
    let d = &text[text.find("label=\"d\"").unwrap()..];
    let tag = &d[d.find("<slider").unwrap()..];
    let tag = &tag[..tag.find("/>").unwrap()];
    assert!(tag.contains("min=\"1\"") && !tag.contains("max="), "{tag}");
    let mut again = Workbench::default();
    again.load_bytes(&saved, "saved.ggb").unwrap();
    for (label, interval) in expected {
        assert_eq!(bounds(&again, label), interval, "{label} reopened");
    }
}

#[test]
fn a_dependent_interval_function_keeps_its_whole_body() {
    // `a < x <= 4` is no function with the body `4`
    let xml = "<geogebra format=\"5.0\"><construction>\
         <element type=\"numeric\" label=\"a\"><value val=\"1\"/></element>\
         <expression label=\"f\" exp=\"a &lt; x &lt;= 4\"/>\
         <element type=\"function\" label=\"f\"/>\
         </construction></geogebra>";
    let values = |w: &Workbench| {
        let c = w.construction();
        let f = c.id("f").unwrap();
        [0.0, 2.0, 4.0, 5.0].map(|x| c.function_value(f, x))
    };
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "interval.ggb").unwrap();
    assert_eq!(w.file_import_losses(), (0, 0));
    let inside = values(&w);
    assert_ne!(inside[1], Some(4.0), "{inside:?}");
    assert_eq!(inside[1], inside[2]);
    assert_ne!(inside[0], inside[1]);
    assert_eq!(inside[0], inside[3]);
    let saved = w.export_ggb(None).unwrap();
    let mut again = Workbench::default();
    again.load_bytes(&saved, "saved.ggb").unwrap();
    assert_eq!(again.file_import_losses(), (0, 0));
    assert_eq!(values(&again), inside);
}

#[test]
fn a_typed_free_number_is_hidden_until_it_is_shown_as_a_slider() {
    // `GeoNumeric` hides itself; `setEuclidianVisible` makes it a slider
    let mut w = Workbench::default();
    w.run_line("a = 7").unwrap();
    w.run_line("b = Slider(0, 10)").unwrap();
    w.run_line("c = a + 1").unwrap();
    w.run_line("d = 30°").unwrap();
    let id = |w: &Workbench, label: &str| w.construction().id(label).unwrap();
    assert!(!w.is_drawn(id(&w, "a")));
    assert!(w.is_drawn(id(&w, "b")));
    // A numeric expression with no drawing algorithm also starts
    // hidden (GeoNumeric, including c = a + 1 in the input bar).
    assert!(!w.is_drawn(id(&w, "c")));
    assert!(!w.show_flag(id(&w, "c")));
    let saved = w.export_ggb(None).unwrap();
    let text = geo_import::archive::extract_xml(&saved)
        .unwrap()
        .into_owned();
    // Desktop 112919f. A simple independent decimal writes a hidden
    // show tag. It has no slider, layer or animation until edited.
    let element = &text[text.find(r#"<element type="numeric" label="a">"#).unwrap()..];
    let element = &element[..element.find("</element>").unwrap()];
    assert!(
        element.contains(r#"<show object="false" label="true"/>"#),
        "{element}"
    );
    for tag in [
        "<slider ",
        "<layer ",
        "<labelMode ",
        "<animation ",
        "<lineStyle ",
    ] {
        assert!(!element.contains(tag), "{element}");
    }
    let mut again = Workbench::default();
    again.load_bytes(&saved, "saved.ggb").unwrap();
    assert!(!again.is_drawn(id(&again, "a")));
    // shown, it becomes a slider around its value
    w.toggle_visible(id(&w, "a"));
    let c = w.construction();
    assert_eq!(c.slider_interval(id(&w, "a")), Some((-5.0, 10.0)));
    assert!(w.is_drawn(id(&w, "a")));
    // a typed angle too (`GeoAngle` is a `GeoNumeric`)
    assert!(!w.is_drawn(id(&w, "d")));
    w.toggle_visible(id(&w, "d"));
    let c = w.construction();
    let interval = c.slider_interval(id(&w, "d"));
    assert_eq!(interval, Some((0.0, std::f64::consts::TAU)));
    while w.construction().slider_interval(id(&w, "a")).is_some() {
        assert!(w.undo());
    }
    assert!(!w.is_drawn(id(&w, "a")));
}

#[test]
fn a_slider_set_past_its_end_twice_saves_as_it_replays() {
    let mut wb = Workbench::default();
    wb.run_line("n = Slider(-5, 5)").unwrap();
    let id = wb.construction().id("n").unwrap();
    assert!(wb.set_number(id, 91.8));
    wb.run_line("P = (1, 2)").unwrap();
    // still at the end of the interval: no change, and nothing to replay
    assert!(!wb.set_number(id, 136.7));
    assert_eq!(wb.construction().value(id), Value::Number(5.0));
    let text = wb.snapshot_text();
    let mut strict = Workbench::default();
    strict.load_script(&text).unwrap();
    assert_eq!(strict.log, wb.log, "\n{text}");
}

#[test]
fn a_scripted_free_angle_without_an_interval_is_saved_hidden() {
    let w = Workbench::from_script("w = 30°").unwrap();
    let saved = w.export_ggb(None).unwrap();
    let text = geo_import::archive::extract_xml(&saved)
        .unwrap()
        .into_owned();
    let element = &text[text.find("label=\"w\"").unwrap()..];
    let element = &element[..element.find("</element>").unwrap()];
    // drawable, so the tag is there; shown it would be a slider
    assert!(element.contains("<show object=\"false\""), "{element}");
    let mut again = Workbench::default();
    again.load_bytes(&saved, "saved.ggb").unwrap();
    let id = again.construction().id("w").unwrap();
    assert!(!again.is_drawn(id));
    assert_eq!(again.construction().slider_interval(id), None);
}

#[test]
fn numbers_angles_and_lists_saved_without_a_show_tag_stay_hidden() {
    // `GeoNumeric` hides itself in its constructor and the writer leaves
    // `<show>` out of what cannot be drawn: the reader keeps them hidden,
    // and a save leaves the tag out again.
    let xml = "<geogebra format=\"5.0\"><construction>\
         <element type=\"point\" label=\"A\"><show object=\"true\" label=\"true\"/>\
         <coords x=\"0\" y=\"0\" z=\"1\"/></element>\
         <element type=\"point\" label=\"B\"><show object=\"true\" label=\"true\"/>\
         <coords x=\"3\" y=\"4\" z=\"1\"/></element>\
         <command name=\"Distance\"><input a0=\"A\" a1=\"B\"/><output a0=\"d\"/></command>\
         <element type=\"numeric\" label=\"d\"><value val=\"5\"/></element>\
         <expression label=\"β\" exp=\"30°\"/>\
         <element type=\"angle\" label=\"β\"><value val=\"0.5235987755982988\"/></element>\
         <expression label=\"L\" exp=\"{1, 2, 3}\"/>\
         <element type=\"list\" label=\"L\"/>\
         <command name=\"Segment\"><input a0=\"A\" a1=\"B\"/><output a0=\"s\"/></command>\
         <element type=\"segment\" label=\"s\"/>\
         </construction></geogebra>";
    let visible = |w: &Workbench, label: &str| w.is_visible(w.construction().id(label).unwrap());
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "hidden.ggb").unwrap();
    for label in ["d", "β", "L"] {
        assert!(!visible(&w, label), "{label}");
    }
    assert!(visible(&w, "s"));
    let saved = w.export_ggb(None).unwrap();
    let text = geo_import::archive::extract_xml(&saved).unwrap();
    for label in ["d", "β", "L"] {
        let start = text.find(&format!("label=\"{label}\">")).unwrap();
        let element = &text[start..start + text[start..].find("</element>").unwrap()];
        assert!(!element.contains("<show"), "{label}: {element}");
    }
    let mut again = Workbench::default();
    again.load_bytes(&saved, "saved.ggb").unwrap();
    for label in ["d", "β", "L"] {
        assert!(!visible(&again, label), "{label}");
    }
}

/// The `<element>` tag of `label` in the saved XML `text`.
fn saved_element<'a>(text: &'a str, label: &str) -> &'a str {
    let start = text.find(&format!("label=\"{label}\">")).unwrap();
    &text[start..start + text[start..].find("</element>").unwrap()]
}

/// Desktop 112919f. Line style, background and explicit foreground
/// vary independently. Without a foreground, drawing the track gives
/// it both its initial width and opacity.
#[test]
fn the_first_slider_drawing_can_replace_an_inherited_track() {
    for (background, foreground, line, width, opacity) in [
        (Some(255), false, false, 10, 100),
        (Some(255), true, false, 4, 255),
        (Some(64), false, false, 10, 100),
        (Some(64), true, false, 4, 64),
        (Some(255), false, true, 10, 100),
        (Some(255), true, true, 8, 187),
        (None, false, false, 10, 100),
        (None, true, false, 4, 100),
        (None, true, true, 8, 187),
    ] {
        let bg = background.map_or_else(String::new, |alpha| {
            format!(r#"<bgColor r="9" g="8" b="7" alpha="{alpha}"/>"#)
        });
        let color = if foreground {
            r#"<objColor r="28" g="28" b="31" alpha="0.1"/>"#
        } else {
            ""
        };
        let stroke = if line {
            r#"<lineStyle thickness="8" type="0" typeHidden="1" opacity="187"/>"#
        } else {
            ""
        };
        let xml = format!(
            r#"<geogebra format="5.0"><construction>
            <element type="numeric" label="n"><value val="1"/>
            <slider min="0" max="5" width="3" x="-4" y="-2" fixed="true" horizontal="true" showAlgebra="true"/>
            <show object="true" label="true"/>{bg}{color}{stroke}</element></construction></geogebra>"#
        );
        let mut book = Workbench::default();
        book.load_bytes(xml.as_bytes(), "track").unwrap();
        for again in [false, true] {
            if again {
                book.reload_current_ggb().unwrap();
            }
            let id = book.construction.id("n").unwrap();
            assert_eq!(
                book.construction.drawing_style(id).line_thickness,
                width,
                "{xml} reload={again}"
            );
            assert_eq!(book.line_opacity(id), opacity, "{xml} reload={again}");
            if background.is_some() {
                assert_eq!(
                    book.saved_style("n").unwrap().background,
                    Some([9, 8, 7, 255]),
                    "{xml}"
                );
            }
            let archive = book.export_ggb(None).unwrap();
            let saved = geo_import::archive::extract_xml(&archive).unwrap();
            let element = saved_element(&saved, "n");
            assert!(
                element.contains(&format!("opacity=\"{opacity}\""))
                    && element.contains(&format!("thickness=\"{width}\"")),
                "{element}"
            );
        }
    }
}

#[test]
fn a_save_writes_the_animation_and_line_opacity_the_reader_gave() {
    // `getXMLAnimationTags` leaves out a speed of 1; the reader gives a
    // number with a `<slider>` tag and no line opacity the alpha of its
    // background, else 100, and any other number 255, and a number always
    // writes its opacity (`ConsElementXMLHandler`, `GeoNumeric`).
    let xml = "<geogebra format=\"5.0\"><construction>\
         <element type=\"point\" label=\"A\"><show object=\"true\" label=\"true\"/>\
         <coords x=\"0\" y=\"0\" z=\"1\"/>\
         <animation step=\"0.1\" speed=\"1\" type=\"0\" playing=\"false\"/></element>\
         <element type=\"numeric\" label=\"a\"><value val=\"1\"/>\
         <slider min=\"0\" max=\"5\" width=\"200\" x=\"40\" y=\"40\" fixed=\"true\" horizontal=\"true\" showAlgebra=\"true\"/>\
         <show object=\"true\" label=\"true\"/>\
         <lineStyle thickness=\"10\" type=\"0\" typeHidden=\"1\"/>\
         <animation step=\"0.1\" speed=\"1\" type=\"0\" playing=\"false\"/></element>\
         <element type=\"numeric\" label=\"b\"><value val=\"2\"/>\
         <slider min=\"0\" max=\"5\" width=\"200\" x=\"40\" y=\"80\" fixed=\"true\" horizontal=\"true\" showAlgebra=\"true\"/>\
         <show object=\"true\" label=\"true\"/>\
         <bgColor r=\"10\" g=\"20\" b=\"30\" alpha=\"64\"/>\
         <lineStyle thickness=\"10\" type=\"0\" typeHidden=\"1\"/>\
         <animation step=\"0.1\" speed=\"2\" type=\"0\" playing=\"false\"/></element>\
         <expression label=\"c\" exp=\"a + b\"/>\
         <element type=\"numeric\" label=\"c\"><value val=\"3\"/>\
         <lineStyle thickness=\"2\" type=\"0\" typeHidden=\"1\"/></element>\
         <element type=\"numeric\" label=\"d\"><value val=\"2\"/>\
         <slider min=\"0\" max=\"5\" width=\"200\" x=\"40\" y=\"80\" fixed=\"true\" horizontal=\"true\" showAlgebra=\"true\"/>\
         <show object=\"true\" label=\"true\"/>\
         <bgColor r=\"10\" g=\"20\" b=\"30\" alpha=\"64\"/>\
         <objColor r=\"28\" g=\"28\" b=\"31\" alpha=\"0.1\"/>\
         <lineStyle thickness=\"10\" type=\"0\" typeHidden=\"1\"/></element>\
         </construction></geogebra>";
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "styles.ggb").unwrap();
    let saved = w.export_ggb(None).unwrap();
    let text = geo_import::archive::extract_xml(&saved).unwrap();
    for label in ["A", "a"] {
        let element = saved_element(&text, label);
        assert!(
            element.contains("<animation") && !element.contains("speed="),
            "{element}"
        );
    }
    let b = saved_element(&text, "b");
    assert!(b.contains("speed=\"2\""), "{b}");
    // GeoGebra 112919f. Drawing the slider sets an opacity of
    // 100 when it also supplies the missing colour. With an explicit
    // objColor the opacity imported from the background survives.
    assert!(
        b.contains("alpha=\"255\"") && b.contains("opacity=\"100\""),
        "{b}"
    );
    let d = saved_element(&text, "d");
    assert!(
        d.contains("alpha=\"255\"") && d.contains("opacity=\"64\""),
        "{d}"
    );
    assert!(saved_element(&text, "a").contains("opacity=\"100\""));
    assert!(saved_element(&text, "c").contains("opacity=\"255\""));
}

#[test]
fn saved_cells_and_lists_keep_their_visual_tags() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="A1"><value val="7"/>
            <show object="false" label="true"/><layer val="3"/><labelMode val="1"/>
        </element>
        <expression label="A2" exp="9"/>
        <element type="numeric" label="A2"><value val="9"/>
            <show object="false" label="true"/><layer val="3"/><labelMode val="1"/>
        </element>
        <expression label="A3" exp="2 / 3"/>
        <element type="numeric" label="A3">
            <value val="NaN"/><animation step="1" speed="1" type="0" playing="false"/>
        </element>
        <expression label="L" exp="{A1, A2}"/>
        <element type="list" label="L">
            <lineStyle thickness="2" type="0"/>
            <show object="false" label="true"/><layer val="3"/><labelMode val="0"/>
        </element>
        <expression label="M" exp="{1, 2}"/>
        <element type="list" label="M">
            <lineStyle thickness="2" type="0"/><pointStyle val="-1"/>
            <show object="false" label="true"/><layer val="3"/><labelMode val="0"/>
        </element>
    </construction></geogebra>"#;
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "cell-styles.ggb").unwrap();
    let file = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&file).unwrap();
    assert!(!xml.contains("<expression label=\"A1\""));
    assert!(xml.contains("<expression label=\"A2\""));
    assert!(xml.contains("<expression label=\"A3\" exp=\"2 / 3\""));
    assert!(!saved_element(&xml, "A3").contains("<layer"));
    let standalone = saved_element(&xml, "A1");
    let defined = saved_element(&xml, "A2");
    assert!(standalone.contains("<layer val=\"3\""));
    assert!(standalone.contains("<labelMode val=\"1\""));
    assert!(standalone.contains("<animation type=\"0\" playing=\"false\""));
    assert!(!defined.contains("<layer"));
    assert!(!defined.contains("<labelMode"));
    let named_elements = saved_element(&xml, "L");
    let literals = saved_element(&xml, "M");
    assert!(named_elements.contains("<layer val=\"3\""));
    assert!(!literals.contains("<layer"));
    for list in [named_elements, literals] {
        assert!(list.contains("typeHidden=\"1\""));
        assert!(list.contains("<pointStyle val=\"0\""));
    }

    w.load_bytes(&file, "cell-styles.ggb").unwrap();
    let c = w.construction();
    assert_eq!(c.value(c.id("A1").unwrap()), Value::Number(7.0));
}

#[test]
fn saved_angle_sliders_keep_both_endpoints() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="angle" label="alpha">
            <value val="0.5"/><show object="false" label="true"/>
            <slider min="0.25" max="1.5" width="100" fixed="false"
                    horizontal="true" absoluteScreenLocation="true"/>
        </element>
    </construction></geogebra>"#;
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "angle-slider.ggb").unwrap();
    let file = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&file).unwrap();
    let angle = saved_element(&xml, "alpha");
    assert!(angle.contains("min=\"0.25\""), "{angle}");
    assert!(angle.contains("max=\"1.5\""), "{angle}");
    w.load_bytes(&file, "angle-slider.ggb").unwrap();
    let c = w.construction();
    assert_eq!(c.slider_interval(c.id("alpha").unwrap()), Some((0.25, 1.5)));
}

#[test]
fn a_slider_with_coincident_bounds_is_hidden_until_the_interval_reopens() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="limit"><value val="3"/></element>
        <element type="numeric" label="n">
            <value val="1"/><show object="true" label="true"/>
            <slider min="0" max="limit" width="100" fixed="false"
                    horizontal="true" absoluteScreenLocation="true"/>
        </element>
    </construction></geogebra>"#;
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "slider.ggb").unwrap();
    let n = w.construction().id("n").unwrap();
    let limit = w.construction().id("limit").unwrap();
    assert!(w.is_visible(n));
    assert!(w.set_number(limit, 0.0));
    assert_eq!(w.construction().value(n), Value::Number(0.0));
    assert!(!w.is_visible(n));
    assert!(w.set_number(limit, 2.0));
    assert!(w.is_visible(n));
}

#[test]
fn an_equation_prints_in_the_rounding_of_its_document() {
    // `toValueString(defaultTemplate)` writes the coefficients with the
    // kernel's `<decimals>`, the form of the equation aside.
    let xml = "<geogebra format=\"5.0\"><kernel><decimals val=\"3\"/></kernel>\
         <construction>\
         <element type=\"point\" label=\"A\"><show object=\"true\" label=\"true\"/>\
         <coords x=\"0\" y=\"1.23456\" z=\"1\"/></element>\
         <command name=\"Circle\"><input a0=\"A\" a1=\"2\"/><output a0=\"c\"/></command>\
         <element type=\"conic\" label=\"c\"><show object=\"true\" label=\"true\"/>\
         <eqnStyle style=\"specific\"/></element>\
         </construction></geogebra>";
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "rounding.ggb").unwrap();
    let _format = crate::describe::in_format(w.number_format());
    let c = w.construction();
    assert_eq!(
        crate::describe::object_text(c, c.id("c").unwrap()),
        "x² + (y - 1.235)² = 4"
    );
}

#[test]
fn a_button_writes_an_animation_tag_and_a_command_input_box_none() {
    // `needsAnimationAttributes` depends on whether the widget is independent.
    let xml = "<geogebra format=\"5.0\"><construction>\
         <element type=\"button\" label=\"go\"><show object=\"true\" label=\"true\"/>\
         <caption val=\"Go\"/></element>\
         <element type=\"numeric\" label=\"a\"><value val=\"2\"/></element>\
         <command name=\"InputBox\"><input a0=\"a\"/><output a0=\"field\"/></command>\
         <element type=\"textfield\" label=\"field\"><show object=\"true\" label=\"true\"/>\
         <animation step=\"1\" speed=\"1\" type=\"0\" playing=\"false\"/></element>\
         </construction></geogebra>";
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "controls.ggb").unwrap();
    let saved = w.export_ggb(None).unwrap();
    let text = geo_import::archive::extract_xml(&saved).unwrap();
    let go = saved_element(&text, "go");
    assert!(
        go.contains("<animation step=\"0.1\" type=\"0\" playing=\"false\"/>"),
        "{go}"
    );
    let field = saved_element(&text, "field");
    assert!(!field.contains("<animation"), "{field}");
}

/// A data function beside other terms is saved as typed and read again.
#[test]
fn a_data_function_beside_other_terms_is_saved_and_reopened() {
    let mut wb = Workbench::default();
    wb.load_script("f(x) = 2DataFunction({1, 2, 3}, {4, 5, 6}, x) + 1")
        .unwrap();
    let at = |wb: &mut Workbench, label: &str| {
        wb.set_scripts_allowed(true);
        wb.run_command(&format!("{label} = f(2.5)")).unwrap();
        let c = wb.construction();
        c.value(c.id(label).unwrap())
    };
    assert_eq!(at(&mut wb, "a"), Value::Number(12.0));
    let file = wb.export_ggb(None).unwrap();
    let mut read = Workbench::default();
    read.load_bytes(&file, "file").unwrap();
    assert_eq!(read.file_import_losses(), (0, 0));
    assert_eq!(at(&mut read, "b"), Value::Number(12.0));
}

#[test]
fn function_bounds_queries_resolve_unknown_3d_view_membership() {
    let xml = r#"<geogebra format="5.0"><construction>
        <expression label="f" exp="f(x) = x + 1" type="function"/>
        <element type="function" label="f"><show object="true" label="false"/></element>
        <expression label="g" exp="g(x) = x * x" type="function"/>
        <element type="function" label="g"><show object="true" label="false"/></element>
        <expression label="h" exp="h(x) = x + 2" type="function"/>
        <element type="function" label="h"><show object="false" label="false"/></element>
        <command name="Point"><input a0="h"/><output a0="P"/></command>
        <element type="point" label="P"><coords x="1" y="3" z="1"/></element>
        <expression label="j" exp="j(x) = x * x * x" type="function"/>
        <element type="function" label="j"><show object="true" label="false" ev="8"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "function-views.ggb").unwrap();
    let saved = wb.export_ggb(None).unwrap();
    let doc = geo_import::import(&saved).unwrap();
    for (label, views) in [("f", 0), ("g", 4), ("h", 4), ("j", 8)] {
        assert_eq!(doc.object_styles[label].views, Some(views), "{label}");
    }
}

#[test]
fn scripted_lists_and_numbers_report_visibility_of_their_drawables() {
    let xml = r#"<geogebra format="5.0"><construction>
        <element type="button" label="b"><ggbscript
            val="L = Sequence(k, k, 1, 3)&#10;r = Sum(L)&#10;M = Sequence((k, k), k, 1, 3)"/>
        </element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "script-drawables.ggb")
        .unwrap();
    wb.set_scripts_allowed(true);
    wb.click("b", None).unwrap();
    for (label, visible) in [("L", false), ("r", false), ("M", true)] {
        let id = wb.construction().id(label).unwrap();
        assert_eq!(wb.is_euclidian_visible(id), visible, "{label}");
    }
}

#[test]
fn independent_input_boxes_keep_their_origin_and_animation_through_both_formats() {
    // Desktop's element reader creates a free input box. Textfield[] has
    // no arguments either, but its result belongs to an algorithm.
    let xml=br#"<geogebra format="5.0"><construction>
        <element type="textfield" label="u"/>
        <element type="textfield" label="v"><animation step="0.7" type="0" playing="false"/></element>
        <command name="Textfield"><input/><output a0="w"/></command>
        <element type="textfield" label="w"><animation step="0.7" type="0" playing="false"/></element>
    </construction></geogebra>"#;
    let mut w = Workbench::default();
    w.load_bytes(xml, "input boxes").unwrap();
    let mut native = Workbench::default();
    assert!(native.restore_text(&w.snapshot_text()).unwrap().is_empty());
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&native.export_ggb(None).unwrap(), "input boxes.ggb")
        .unwrap();
    for doc in [&w, &native, &reopened] {
        let c = doc.construction();
        let data = doc.export_ggb(None).unwrap();
        let text = geo_import::archive::extract_xml(&data).unwrap();
        assert_eq!(
            text.matches(r#"<command name="Textfield""#).count(),
            1,
            "{text}"
        );
        for (label, step) in [("u", "0.1"), ("v", "0.7")] {
            assert_eq!(c.input_box_style(c.id(label).unwrap()).position, [0, 0]);
            let el = saved_element(&text, label);
            assert!(!el.contains("<labelOffset"), "{el}");
            let (_, rest) = el
                .split_once("<animation ")
                .unwrap_or_else(|| panic!("{el}"));
            let tag = rest.split_once("/>").unwrap().0;
            for expected in [
                format!(r#"step="{step}""#),
                r#"type="0""#.into(),
                r#"playing="false""#.into(),
            ] {
                assert!(
                    tag.split_ascii_whitespace().any(|attr| attr == expected),
                    "{el}"
                );
            }
        }
        let el = saved_element(&text, "w");
        assert!(el.contains(r#"<labelOffset x="30" y="30""#), "{el}");
        assert!(!el.contains("<animation"), "{el}");
    }
}
