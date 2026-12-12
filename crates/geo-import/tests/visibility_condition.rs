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
