//! Saved visibility conditions are bound after the whole construction is read
//! (`ConsElementXMLHandler.processShowObjectConditionList`).

use geo_import::export::{ggb, Definition, Presentation};
use geo_import::{import, Imported};
use geo_kernel::kernel::control::visibility_boolean;
use geo_kernel::{script, Value};

fn check_live_conditions(file: &Imported) {
    assert!(file.skipped.is_empty(), "{:?}", file.skipped);
    assert!(file.mismatched.is_empty(), "{:?}", file.mismatched);
    assert!(file.notes.is_empty(), "{:?}", file.notes);
    let mut c = script::load(&file.script.join("\n")).unwrap();
    let a = c.id("a").unwrap();
    let r = c.id("r").unwrap();
    assert_eq!(c.value(r), Value::Undefined);

    // Rebuild the same named and anonymous booleans the window reads.
    let conditions: Vec<_> = file
        .conditions
        .iter()
        .map(|(owner, source)| {
            (
                owner.as_str(),
                visibility_boolean(&mut c, owner, source).unwrap(),
            )
        })
        .collect();
    assert_eq!(conditions.len(), 2);
    assert_eq!(conditions[0], ("A", c.id("b").unwrap()));
    assert_eq!(conditions[1].0, "B");
    let named = conditions[0].1;
    let inline = conditions[1].1;
    assert_ne!(named, inline);
    // GeoBoolean.setUndefined sets false while keeping the dependency.
    assert_eq!(c.value(named), Value::Bool(false));
    assert_eq!(c.value(inline), Value::Bool(false));
    for (number, first, second) in [
        (4.0, true, true),
        (1.0, false, true),
        (-1.0, false, false),
        (9.0, true, true),
    ] {
        c.set_number(a, number).unwrap();
        assert_eq!(c.value(named), Value::Bool(first));
        assert_eq!(c.value(inline), Value::Bool(second));
    }
}

#[test]
fn undefined_visibility_inputs_recover_after_edits_and_archive_reload() {
    // The points precede the inputs and the named condition in the file.
    let file = import(
        br#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="1" y="2" z="1"/>
            <condition showObject="b"/></element>
        <element type="point" label="B"><coords x="3" y="4" z="1"/>
            <condition showObject="If[a &gt; 0, r &gt; 0]"/></element>
        <element type="numeric" label="a"><value val="-1"/></element>
        <expression label="r" exp="sqrt(a)"/>
        <element type="numeric" label="r"><value val="NaN"/></element>
        <expression label="b" exp="r &gt; 1"/>
        <element type="boolean" label="b"><value val="false"/></element>
    </construction></geogebra>"#,
    )
    .unwrap();
    check_live_conditions(&file);

    // Save while the square root is still undefined.
    let c = script::load(&file.script.join("\n")).unwrap();
    let outputs: Vec<_> = file
        .script
        .iter()
        .map(|line| [line.split_once(" = ").unwrap().0.to_owned()])
        .collect();
    let definitions = file
        .script
        .iter()
        .zip(&outputs)
        .map(|(line, outputs)| Definition { line, outputs });
    let presentation = Presentation {
        conditions: file
            .conditions
            .iter()
            .map(|(owner, source)| (owner.as_str(), source.as_str()))
            .collect(),
        ..Default::default()
    };
    let bytes = ggb(&c, definitions, &presentation).unwrap();
    check_live_conditions(&import(&bytes).unwrap());
}

fn checkbox_style_lines(file: &Imported) -> Vec<&str> {
    let mut lines: Vec<_> = file
        .script
        .iter()
        .map(String::as_str)
        .filter(|line| line.starts_with("$checkboxStyle("))
        .collect();
    lines.sort_unstable();
    lines
}

fn position_locked(c: &geo_kernel::Construction, label: &str) -> bool {
    c.checkbox_style(c.id(label).unwrap()).fixed
}

/// The constructor of `GeoBoolean` sets `checkboxFixed = true` for every
/// Boolean value, and only an independent one is a control on the canvas
/// (`showInEuclidianView`). So a comparison read without a `<checkbox>` tag
/// is in the state the kernel gives it and its script is definitions only.
#[test]
fn a_dependent_boolean_in_its_constructor_state_adds_no_style_line() {
    let file = import(
        br#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><value val="-1"/></element>
        <expression label="r" exp="sqrt(a)"/>
        <element type="numeric" label="r"><value val="NaN"/></element>
        <expression label="b" exp="r &gt; 1"/>
        <element type="boolean" label="b"><value val="false"/></element>
        <expression label="d" exp="a &gt; 0"/>
        <element type="boolean" label="d"><value val="false"/>
            <checkbox fixed="true"/></element>
    </construction></geogebra>"#,
    )
    .unwrap();
    assert!(file.skipped.is_empty(), "{:?}", file.skipped);
    assert!(file.mismatched.is_empty(), "{:?}", file.mismatched);
    assert!(file.notes.is_empty(), "{:?}", file.notes);
    assert_eq!(checkbox_style_lines(&file), [""; 0], "{:?}", file.script);
    let mut labels: Vec<_> = file
        .script
        .iter()
        .map(|line| {
            line.split_once(" = ")
                .unwrap_or_else(|| panic!("`{line}` is no definition"))
                .0
        })
        .collect();
    labels.sort_unstable();
    assert_eq!(labels, ["a", "b", "d", "r"]);

    let mut c = script::load(&file.script.join("\n")).unwrap();
    for label in ["b", "d"] {
        let id = c.id(label).unwrap();
        assert!(!c.def(id).is_free(), "{label}");
        assert!(position_locked(&c, label), "{label}");
        assert_eq!(c.checkbox_style(id).position, None, "{label}");
        assert_eq!(c.checkbox_position(id), None, "{label}");
        assert_eq!(c.value(id), Value::Bool(false), "{label}");
    }
    let a = c.id("a").unwrap();
    c.set_number(a, 4.0).unwrap();
    assert_eq!(c.value(c.id("b").unwrap()), Value::Bool(true));
    assert_eq!(c.value(c.id("d").unwrap()), Value::Bool(true));
}

/// `ConsElementXMLHandler` reads a `<checkbox>` tag on any `GeoBoolean`, so
/// one that frees a comparison is still journalled, and a free check box
/// keeps its style line. `GeoBoolean.getStyleXML` writes the tag for a
/// locked box only: the freed value is saved without it and opens locked.
#[test]
fn a_freed_dependent_boolean_keeps_its_style_line_until_it_is_saved() {
    let file = import(
        br#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><value val="2"/></element>
        <expression label="r" exp="a &gt; 3"/>
        <element type="boolean" label="r"><value val="false"/>
            <checkbox fixed="false"/></element>
        <expression label="d" exp="a &gt; 0"/>
        <element type="boolean" label="d"><value val="true"/></element>
        <element type="boolean" label="p"><value val="true"/></element>
    </construction></geogebra>"#,
    )
    .unwrap();
    assert!(file.skipped.is_empty(), "{:?}", file.skipped);
    assert!(file.mismatched.is_empty(), "{:?}", file.mismatched);
    assert!(file.notes.is_empty(), "{:?}", file.notes);
    // `p` and `r` in hexadecimal; `d` has no line
    assert_eq!(
        checkbox_style_lines(&file),
        [
            "$checkboxStyle(_70, _, _, true)",
            "$checkboxStyle(_72, _, _, false)"
        ],
        "{:?}",
        file.script
    );

    let c = script::load(&file.script.join("\n")).unwrap();
    assert!(c.def(c.id("p").unwrap()).is_free());
    for label in ["r", "d"] {
        assert!(!c.def(c.id(label).unwrap()).is_free(), "{label}");
    }
    assert!(!position_locked(&c, "r"));
    assert!(position_locked(&c, "d"));
    assert!(position_locked(&c, "p"));
    assert_eq!(c.value(c.id("r").unwrap()), Value::Bool(false));
    assert_eq!(c.value(c.id("d").unwrap()), Value::Bool(true));
    assert_eq!(c.value(c.id("p").unwrap()), Value::Bool(true));

    // The style lines are no definitions and are not given to the writer.
    let lines: Vec<_> = file
        .script
        .iter()
        .filter_map(|line| Some((line, [line.split_once(" = ")?.0.to_owned()])))
        .collect();
    let mut labels: Vec<_> = lines.iter().map(|(_, [label])| label.as_str()).collect();
    labels.sort_unstable();
    assert_eq!(labels, ["a", "d", "p", "r"], "{:?}", file.script);
    let definitions = lines
        .iter()
        .map(|(line, outputs)| Definition { line, outputs });
    let bytes = ggb(&c, definitions, &Presentation::default()).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let element = |label: &str| {
        let open = format!(r#"<element type="boolean" label="{label}""#);
        let body = xml.split_once(&open).unwrap_or_else(|| panic!("{label}")).1;
        body.split_once("</element>").unwrap().0.to_owned()
    };
    assert!(!element("r").contains("<checkbox"), "{}", element("r"));
    for label in ["d", "p"] {
        let body = element(label);
        assert!(body.contains(r#"<checkbox fixed="true"/>"#), "{body}");
        assert_eq!(body.matches("<checkbox").count(), 1, "{body}");
    }

    let again = import(&bytes).unwrap();
    assert!(again.skipped.is_empty(), "{:?}", again.skipped);
    assert!(again.mismatched.is_empty(), "{:?}", again.mismatched);
    let styles = checkbox_style_lines(&again);
    assert_eq!(styles.len(), 1, "{:?}", again.script);
    assert!(
        styles[0].starts_with("$checkboxStyle(_70, ") && styles[0].ends_with(", true)"),
        "{styles:?}"
    );
    let reopened = script::load(&again.script.join("\n")).unwrap();
    for label in ["r", "d", "p"] {
        assert!(position_locked(&reopened, label), "{label}");
    }
    assert_eq!(
        reopened.value(reopened.id("r").unwrap()),
        Value::Bool(false)
    );
    assert_eq!(reopened.value(reopened.id("d").unwrap()), Value::Bool(true));
    assert_eq!(reopened.value(reopened.id("p").unwrap()), Value::Bool(true));
}

#[test]
fn non_boolean_visibility_inputs_are_still_reported() {
    let file = import(
        br#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><value val="-1"/></element>
        <element type="point" label="A"><coords x="1" y="2" z="1"/>
            <condition showObject="sqrt(a)"/></element>
    </construction></geogebra>"#,
    )
    .unwrap();
    assert!(file.conditions.is_empty());
    assert!(file
        .notes
        .iter()
        .any(|note| note.contains("visibility condition for `A`")));
}
