//! The colours of input boxes and drop-down lists in a picture of the view.

use super::charts::pixel_tests::{picture, SIZE};
use crate::workbench::Workbench;

/// The picture of a list and an input box with `tags`, one above the other,
/// their fields right of the pixel 330.
fn boxes(tags: &str) -> Vec<[u8; 3]> {
    let place = |y| format!(r#"<labelOffset x="300" y="{y}"/>{tags}"#);
    let file = format!(
        r#"<geogebra format="5.0"><construction>
<expression label="L" exp="{{1, 2, 3}}"/>
<element type="list" label="L"><show object="true" label="true"/>
<objColor r="28" g="28" b="31" alpha="0"/><comboBox val="true"/>{}</element>
<expression label="a" exp="1"/><element type="numeric" label="a"><value val="1"/></element>
<command name="InputBox"><input a0="a"/><output a0="s"/></command>
<element type="textfield" label="s"><show object="true" label="true"/>
<objColor r="28" g="28" b="31" alpha="0"/>{}</element>
</construction></geogebra>"#,
        place(100),
        place(200),
    );
    let mut wb = Workbench::default();
    wb.load_bytes(file.as_bytes(), "construction.xml").unwrap();
    picture(wb)
}

fn rows(pixels: &[[u8; 3]], rows: std::ops::Range<usize>) -> &[[u8; 3]] {
    &pixels[rows.start * SIZE..rows.end * SIZE]
}

#[test]
fn only_a_drop_down_box_keeps_the_opacity_of_its_background() {
    let pixels = boxes(r#"<bgColor r="255" g="0" b="0" alpha="128"/>"#);
    let has = |rows: &[[u8; 3]], colour: [u8; 3]| {
        let near = |p: &&[u8; 3]| p.iter().zip(colour).all(|(a, b)| a.abs_diff(b) <= 2);
        rows.iter().filter(near).count() > 100
    };
    let (list, field) = (rows(&pixels, 100..140), rows(&pixels, 200..240));
    assert!(has(list, [255, 127, 127]) && !has(list, [255, 0, 0]));
    assert!(has(field, [255, 0, 0]) && !has(field, [255, 127, 127]));
}

#[test]
fn a_box_that_cannot_be_selected_is_faint_with_its_label() {
    let dark = |tags: &str| {
        let pixels = boxes(tags);
        [100..140, 200..240].map(|r| rows(&pixels, r).iter().any(|p| p[0] < 100))
    };
    assert_eq!(dark(""), [true; 2]);
    assert_eq!(dark(r#"<selectionAllowed val="false"/>"#), [false; 2]);
}
