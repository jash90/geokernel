//! The drawing tags of numbers and angles that no view shows, against the
//! recordings `saved-number-show-*`.

use super::kept_look_tests::{left, played};
use super::saved_tag_tests::{differ, recorded_file, saved};
use super::template_tests::{case_of, recorded};
use super::*;

const TAGS: &[&str] = &[
    "show",
    "layer",
    "labelMode",
    "slider",
    "lineStyle",
    "arcSize",
    "animation",
];

fn name(n: u32) -> String {
    format!("saved-number-show-{n:03}")
}

/// GeoGebra opened the file `n` and saved it as the file `n + 1`; the last of
/// three does not change any more.
fn opened(first: u32) -> Vec<String> {
    let mut all = Vec::new();
    for (n, next) in [(0, 1), (1, 2), (2, 2)].map(|(a, b)| (first + a, first + b)) {
        let lines = left(&recorded(&name(n)), &name(next), TAGS);
        all.extend(lines.iter().map(|line| format!("{n} {line}")));
    }
    all
}

/// `GeoElement.isSimple`: without a definition a number is drawable whatever
/// its value is, so `XMLBuilder.getXMLVisualTags` writes `<show>`. The same
/// undefined value typed as a definition is not.
#[test]
fn a_number_without_a_definition_keeps_its_drawing_tags_when_opened() {
    assert_eq!(opened(1), Vec::<String>::new());
    let wb = recorded(&name(2));
    for label in ["a", "q"] {
        assert_eq!(wb.shown_definition(label).as_deref(), Some("?"), "{label}");
    }
}

/// `GeoNumeric.copy` hands on `isDrawable`: an element of a list, a branch of
/// `If` and a plain reference are drawable when the object they copy is.
#[test]
fn a_copy_of_a_drawable_number_or_angle_keeps_its_drawing_tags() {
    assert_eq!(opened(4), Vec::<String>::new());
}

/// The same copies before their first file: only a drawable one has the show
/// tag, and a number among them the line of a drawn number.
#[test]
fn a_typed_copy_of_a_drawable_number_or_angle_has_a_show_tag() {
    let copies = [
        "a", "b", "c", "d", "f", "h", "j", "l", "m", "o", "q", "r", "s", "t", "u",
    ];
    for n in 4..=6 {
        let wb = played(Workbench::default(), &name(n), "");
        let (here, there) = (saved(&wb), recorded_file(&name(n)));
        for label in copies {
            let id = wb.construction().id(label).unwrap();
            let number = wb.construction().kind(id) == Kind::Number;
            let tags: &[_] = if number {
                &["show", "lineStyle"]
            } else {
                &["show"]
            };
            assert_eq!(differ(&here, &there, label, tags), Vec::<String>::new());
        }
    }
}

/// `GeoNumeric.needsAnimationAttributes`: a number with a definition and no
/// track has an animation only for its speed, and the reader leaves the speed
/// 1 out (`ConsElementXMLHandler.handleAnimation`).
#[test]
fn a_defined_number_keeps_an_animation_only_with_a_speed_of_its_own() {
    let case = case_of(&name(7));
    let mut wb = Workbench::default();
    let xml = case["steps"][0]["xml"].as_str().unwrap();
    wb.load_bytes(xml.as_bytes(), "numbers.xml").unwrap();
    assert_eq!(left(&wb, &name(7), TAGS), Vec::<String>::new());
    for n in 7..=8 {
        let lines = left(&recorded(&name(n)), &name(8), TAGS);
        assert_eq!(lines, Vec::<String>::new(), "{n}");
    }
}
