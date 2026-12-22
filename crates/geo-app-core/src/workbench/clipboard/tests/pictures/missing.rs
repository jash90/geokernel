//! Copies whose pictures cannot come along are refused as a whole.

use super::*;
use geo_kernel::kernel::appearance::FillStyle;
use geo_kernel::script::saved::Property;

/// A picture whose pixels take half the memory of a document.
fn large(shade: u8) -> Vec<u8> {
    const SIDE: usize = 4096;
    encode_png(SIDE, SIDE, &vec![shade; 3 * SIDE * SIDE]).unwrap()
}

const TOO_LARGE: &str = "construction image assets exceed the memory limit";
const MISSING: &str = "an image asset of the copied objects is missing";

/// The document must be the one it was after a refused copy.
fn refused(
    w: &mut Workbench,
    error: &str,
    copy: impl FnOnce(&mut Workbench) -> Result<Vec<String>, String>,
) {
    let before = (w.snapshot_text(), shown(w), w.undo_depth());
    assert_eq!(copy(w).unwrap_err(), error);
    assert!((w.snapshot_text(), shown(w), w.undo_depth()) == before);
}

#[test]
fn a_copy_beyond_the_picture_memory_is_refused() {
    let (one, two) = (large(1), large(2));
    let mut target = circles(&[("c", &one)]);
    let source = circles(&[("d", &two)]);
    refused(&mut target, TOO_LARGE, |w| {
        w.insert_objects(&mut source.copy_for_insert().unwrap().unwrap(), false)
    });
    refused(&mut target, TOO_LARGE, |w| {
        w.paste_objects(&mut copy(&source, &["d"]))
    });
    // The picture the document has takes no more memory.
    let same = circles(&[("d", &one)]);
    insert(&same, false)(&mut target);
    assert_eq!(shown(&target), expected(&[("c", &one), ("d", &one)]));
    // The one of a replaced object leaves its room.
    let mut target = circles(&[("d", &one)]);
    insert(&source, true)(&mut target);
    assert_eq!(shown(&target), expected(&[("d", &two)]));
}

/// Fills `label` with a picture that is not in the document.
fn fill_with_missing(w: &mut Workbench, label: &str, name: &str) {
    let id = w.construction().id(label).unwrap();
    let mut style = w.construction().appearance(id).clone();
    style.fill = Some(FillStyle {
        pattern: FillStyle::IMAGE,
        image: Some(name.into()),
        ..Default::default()
    });
    let property = Property::Appearance {
        label: label.into(),
        style: Box::new(style),
    };
    property.apply(&mut w.construction).unwrap();
    w.log.record_saved_property(property);
}

#[test]
fn a_copy_does_not_show_a_picture_of_the_document_it_joins() {
    let one = png(1);
    let mut source = wb("d = Circle((0, 0), 1)");
    fill_with_missing(&mut source, "d", "fill1");
    assert_eq!(shown(&source), expected(&[]));
    for mut target in [Workbench::default(), circles(&[("c", &one)])] {
        refused(&mut target, MISSING, |w| {
            w.insert_objects(&mut source.copy_for_insert().unwrap().unwrap(), false)
        });
    }
}

/// A copy of one intersection point renames the other one first.
#[test]
fn a_refused_copy_leaves_the_labels_as_they_were() {
    let mut w =
        wb("O = (0, 0)\nk = Circle(O, 2)\nl: y = x\nS = Intersect(l, k)\nd = Circle((5, 5), 1)");
    fill_with_missing(&mut w, "d", "fill1");
    let points = state(&w);
    refused(&mut w, MISSING, |w| {
        w.paste_objects(&mut copy(w, &["S_{2}", "d"]))
    });
    assert_eq!(state(&w), points);
    let pasted = w.paste_objects(&mut copy(&w, &["S_{2}"])).unwrap();
    assert!(pasted.contains(&"S_{1}".to_owned()), "{pasted:?}");
}

/// An image object without a picture is empty, not incomplete.
#[test]
fn an_image_object_without_a_picture_is_copied() {
    let elements = image("p", "").replace(r#"<file name=""/>"#, "") + &image("q", "");
    let source = file(&elements, &[]);
    let empty =
        |labels: &[&str]| expected(&labels.iter().map(|l| (*l, &[][..])).collect::<Vec<_>>());
    assert_eq!(shown(&source), empty(&["p", "q"]));
    let mut target = Workbench::default();
    insert(&source, false)(&mut target);
    assert_eq!(shown(&target), empty(&["p", "q"]));
    target
        .paste_objects(&mut copy(&source, &["p", "q"]))
        .unwrap();
    let labels = ["p", "p_{1}", "q", "q_{1}"];
    assert_eq!(shown(&target), empty(&labels));
}
