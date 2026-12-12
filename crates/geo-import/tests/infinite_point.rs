//! A point on a function graph at a pole keeps its infinite coordinate
//! (`GeoPoint.updateCoords` with weight 1), also after saving and reopening.

use geo_kernel::{script, Construction, Value};

fn build(lines: &[&str]) -> Construction {
    let mut c = Construction::new();
    for line in lines {
        script::exec(&mut c, line).unwrap();
    }
    c
}

fn value(c: &Construction, label: &str) -> Value {
    c.value(c.id(label).unwrap())
}

#[test]
fn a_point_at_a_pole_survives_saving_and_reopening() {
    let lines = ["f(x) = ln(x)", "A = Point(f)", "t = Text(A)"];
    let c = build(&lines);
    assert_eq!(
        value(&c, "A"),
        Value::Point {
            x: 0.0,
            y: f64::NEG_INFINITY
        }
    );
    assert_eq!(c.text(c.id("t").unwrap()), Some("(0, -∞)"));
    let definitions: Vec<(String, Vec<String>)> = lines
        .iter()
        .map(|line| {
            let label = line.split(" = ").next().unwrap();
            (
                line.to_string(),
                vec![label.split('(').next().unwrap().to_owned()],
            )
        })
        .collect();
    let bytes = geo_import::export::ggb(
        &c,
        definitions
            .iter()
            .map(|(line, outputs)| geo_import::export::Definition { line, outputs }),
        &Default::default(),
    )
    .unwrap();
    let again = geo_import::import(&bytes).unwrap();
    assert!(again.skipped.is_empty(), "{:?}", again.skipped);
    let mut d = Construction::new();
    for line in &again.script {
        script::exec(&mut d, line).unwrap();
    }
    assert_eq!(value(&d, "A"), value(&c, "A"));
}
