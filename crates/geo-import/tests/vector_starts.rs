//! The start points of vectors in a file, and the points on the vectors
//! (recorded: the `vector_point_on_*`, `vector_between_*` and
//! `vector_translated_*` parity captures).

const A: &str = r#"<element type="point" label="A"><coords x="1" y="1" z="1"/></element>"#;

fn free(start: &str) -> String {
    format!(
        r#"<expression label="u" exp="(4, 0)" type="vector"/><element type="vector" label="u"><coords x="4" y="0" z="0"/>{start}</element>"#
    )
}

fn made(command: &str, inputs: [&str; 2], (x, y): (f64, f64), start: &str) -> String {
    let [a, b] = inputs;
    format!(
        r#"<command name="{command}"><input a0="{a}" a1="{b}"/><output a0="u"/></command><element type="vector" label="u"><coords x="{x}" y="{y}" z="0"/>{start}</element>"#
    )
}

fn on(x: f64, y: f64) -> String {
    format!(
        r#"<command name="Point"><input a0="u"/><output a0="P"/></command><element type="point" label="P"><coords x="{x}" y="{y}" z="1"/></element>"#
    )
}

/// The labels of the objects whose saved values the kernel does not agree with.
fn mismatched(parts: &[String]) -> Vec<String> {
    let xml = format!(
        r#"<geogebra format="5.0"><construction>{}</construction></geogebra>"#,
        parts.concat()
    );
    let file = geo_import::import(xml.as_bytes()).unwrap();
    assert!(file.skipped.is_empty(), "{:?}", file.skipped);
    file.mismatched.into_iter().map(|m| m.label).collect()
}

#[test]
fn a_point_on_a_vector_is_read_where_the_file_has_it() {
    let slider = r#"<element type="numeric" label="a"><value val="1"/></element>"#;
    let at = r#"<startPoint x="1" y="1" z="1"/>"#;
    let named = r#"<startPoint exp="A"/>"#;
    let typed = made("Vector", ["(1, 1)", "(3, 2)"], (2.0, 1.0), at);
    let moving = made("Vector", ["(a, 1)", "(3, 2)"], (2.0, 1.0), at);
    let v = r#"<expression label="v" exp="(4, 0)" type="vector"/><element type="vector" label="v"><coords x="4" y="0" z="0"/></element>"#;
    let moved = made("Translate", ["v", "(1, 1)"], (4.0, 0.0), at);
    let elsewhere = made(
        "Translate",
        ["v", "(1, 1)"],
        (4.0, 0.0),
        r#"<startPoint x="-1" y="2" z="1"/>"#,
    );
    let expression = r#"<startPoint exp="A + (0, 1)"/>"#;
    let text = str::to_owned;
    for parts in [
        vec![free(at), on(3.0, 1.0)],
        vec![free(""), on(3.0, 0.0)],
        vec![text(A), free(named), on(3.0, 1.0)],
        vec![free(named), text(A), on(3.0, 1.0)],
        vec![free(named), on(3.0, 1.0), text(A)],
        vec![text(A), free(expression), on(3.0, 2.0)],
        vec![free(expression), on(3.0, 2.0), text(A)],
        vec![typed, on(2.0, 1.5)],
        vec![text(slider), moving, on(2.0, 1.5)],
        vec![text(v), moved, on(3.0, 1.0)],
        vec![text(v), elsewhere, on(1.0, 2.0)],
    ] {
        assert_eq!(mismatched(&parts), Vec::<String>::new(), "{parts:?}");
    }
}

/// `AlgoVector` puts the start point at the first point once the file is
/// open, and the point on the vector goes along.
#[test]
fn a_start_point_that_the_command_replaces_moves_the_point() {
    let between = |start: &str| made("Vector", ["A", "(3, 2)"], (2.0, 1.0), start);
    let other = between(r#"<startPoint x="-1" y="2" z="1"/>"#);
    let a = || A.to_owned();
    assert_eq!(mismatched(&[a(), other, on(0.0, 2.5)]), ["P"]);
    let own = between(r#"<startPoint exp="A"/>"#);
    assert!(mismatched(&[a(), own, on(2.0, 1.5)]).is_empty());
}
