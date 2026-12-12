use geo_kernel::expr::Element;
use geo_kernel::kernel::text::ValueTemplate;
use geo_kernel::{script, Kind, Value};

#[test]
fn remove_undefined_keeps_the_line_named_by_the_zip_variable() {
    let c = script::load(
        r#"a:x=y
l1 = RemoveUndefined(Zip(Object(xx), xx, {"y","a","x"}))"#,
    )
    .unwrap();
    let id = c.id("l1").unwrap();
    let lines = c.elements(id).unwrap();
    assert_eq!(lines.len(), 1);
    let Some(Element::Value(Kind::Line, Value::Line { a, b, c: offset })) = lines.get(0) else {
        panic!("missing line");
    };
    assert_eq!([a, b, offset], [1.0, -1.0, 0.0]);
    assert_eq!(
        c.template_value_string(id, ValueTemplate::Xml).as_deref(),
        Some("{x - y = 0}")
    );
    assert_eq!(
        c.template_value_string(c.id("a").unwrap(), ValueTemplate::Xml)
            .as_deref(),
        Some("x = y")
    );
}

#[test]
fn zip_object_names_use_the_last_resolved_class_and_track_edits() {
    let mut c = script::load(
        r#"n = 2
A = (1, 2)
m = 3
L = RemoveUndefined[Zip[Object[k], k, {"n", "A", "m", "n", "missing"}]]"#,
    )
    .unwrap();
    for n in [2.0, 5.0] {
        c.set_number(c.id("n").unwrap(), n).unwrap();
        let list = c.elements(c.id("L").unwrap()).unwrap();
        assert_eq!(list.len(), 3);
        for (i, expected) in [n, 3.0, n].into_iter().enumerate() {
            assert!(
                matches!(list.get(i), Some(Element::Value(Kind::Number, Value::Number(x))) if x == expected)
            );
        }
    }
}
