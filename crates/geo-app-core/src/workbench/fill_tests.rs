//! Interior fills and decorations in the document: what the dialog offers,
//! the journal, the files, and the pick of a filled inside.

use super::*;
use crate::hit;
use crate::properties::{Dialog, EditError, Field, Field::*};

/// A triangle saved with a crosshatch, the inversion on and no opacity.
const SAVED: &str = "<geogebra><construction>\
<expression label=\"A\" exp=\"(0, 0)\" type=\"point\"/>\
<expression label=\"B\" exp=\"(4, 0)\" type=\"point\"/>\
<expression label=\"C\" exp=\"(0, 4)\" type=\"point\"/>\
<element type=\"point\" label=\"A\"><show object=\"true\" label=\"true\"/><coords x=\"0\" y=\"0\" z=\"1\"/></element>\
<element type=\"point\" label=\"B\"><show object=\"true\" label=\"true\"/><coords x=\"4\" y=\"0\" z=\"1\"/></element>\
<element type=\"point\" label=\"C\"><show object=\"true\" label=\"true\"/><coords x=\"0\" y=\"4\" z=\"1\"/></element>\
<command name=\"Polygon\"><input a0=\"A\" a1=\"B\" a2=\"C\"/><output a0=\"q\" a1=\"c\" a2=\"a\" a3=\"b\"/></command>\
<element type=\"polygon\" label=\"q\">\
<objColor r=\"0\" g=\"100\" b=\"0\" alpha=\"0.0\" fillType=\"2\" hatchAngle=\"60\" hatchDistance=\"7\" inverseFill=\"true\"/>\
<show object=\"true\" label=\"true\"/></element>\
<element type=\"segment\" label=\"c\"><show object=\"true\" label=\"false\"/></element>\
<element type=\"segment\" label=\"a\"><show object=\"true\" label=\"false\"/></element>\
<element type=\"segment\" label=\"b\"><show object=\"true\" label=\"false\"/></element>\
</construction></geogebra>";

fn script() -> Workbench {
    Workbench::from_script(
        "A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nq = Polygon(A, B, C)\nk = Circle(A, B)\n\
         arc = CircularArc(A, B, C)\nsector = CircularSector(A, B, C)\nα = Angle(B, A, C)\n\
         f(x) = x^2\ns = Segment(A, B)\n\
         u = Segment((0, 5), (0, 7))\nw = Segment((1, 5), (1, 7))\nL = Dilate({u, w}, 1)\n\
         k1 = Circle((0, 5), 0.4)\nk2 = Circle((2, 5), 0.4)\ndots = Dilate({k1, k2}, 1)\n",
    )
    .unwrap()
}

fn id(w: &Workbench, label: &str) -> Id {
    w.construction()
        .id(label)
        .unwrap_or_else(|| panic!("{label}"))
}

fn value(w: &Workbench, label: &str, field: Field) -> String {
    w.property_value(id(w, label), field)
}

fn edit(w: &mut Workbench, label: &str, field: Field, raw: &str) -> Result<(), EditError> {
    w.edit_property(&[label.to_owned()], field, raw, None)
}

fn fields(w: &Workbench, label: &str) -> Vec<Field> {
    Dialog::open(w, [id(w, label)]).unwrap().fields
}

const FILL_FIELDS: [Field; 5] = [FillType, FillInverse, HatchAngle, HatchDistance, FillSymbol];

fn shown(w: &Workbench, label: &str) -> Vec<Field> {
    let all = fields(w, label);
    FILL_FIELDS
        .iter()
        .copied()
        .filter(|field| all.contains(field))
        .collect()
}

#[test]
fn the_dialog_offers_a_fill_where_the_reference_does() {
    let w = script();
    // A plain polygon: the type and the inversion, nothing of a pattern yet.
    assert_eq!(shown(&w, "q"), [FillType, FillInverse]);
    // `isInverseFillable`: an angle, a part and a list have no inversion.
    assert_eq!(shown(&w, "k"), [FillType, FillInverse]);
    assert_eq!(shown(&w, "α"), [FillType]);
    assert_eq!(shown(&w, "arc"), [FillType]);
    assert_eq!(shown(&w, "sector"), [FillType]);
    // A list of circles is filled through its members; a list of segments
    // has no fill but hands its marks to them.
    assert_eq!(shown(&w, "dots"), [FillType]);
    assert!(shown(&w, "L").is_empty());
    assert!(fields(&w, "L").contains(&SegmentDecoration));
    assert!(!fields(&w, "dots").contains(&FillInverse));
    // A function of x is not an inequality, a segment and a point have no
    // fill, and an angle has no segment marks.
    for label in ["f", "s", "A"] {
        assert!(shown(&w, label).is_empty(), "{label}");
        assert!(!fields(&w, label).contains(&FillOpacity), "{label}");
    }
    assert!(fields(&w, "α").contains(&AngleDecoration));
    assert!(!fields(&w, "α").contains(&SegmentDecoration));
    assert!(!fields(&w, "s").contains(&AngleDecoration));
    assert!(!fields(&w, "L").contains(&AngleDecoration));
    // The opacity slider is offered with the fill (`ColorObjectModel`).
    for label in ["q", "k", "α", "arc", "sector", "dots"] {
        assert!(fields(&w, label).contains(&FillOpacity), "{label}");
    }
    // What the file saved decides as well: a crosshatch shows its angle.
    let w = Workbench::default();
    let mut w = w;
    w.load_bytes(SAVED.as_bytes(), "saved").unwrap();
    assert_eq!(
        shown(&w, "q"),
        [FillType, FillInverse, HatchAngle, HatchDistance]
    );
    assert_eq!(
        [
            value(&w, "q", FillType),
            value(&w, "q", FillInverse),
            value(&w, "q", HatchAngle),
            value(&w, "q", HatchDistance),
            value(&w, "q", FillOpacity),
        ],
        ["2", "true", "60", "7", "0"]
    );
}

#[test]
fn a_pattern_brings_its_own_fields_and_the_edit_is_one_undo_step() {
    let mut w = script();
    edit(&mut w, "q", FillType, "1").unwrap();
    assert_eq!(
        shown(&w, "q"),
        [FillType, FillInverse, HatchAngle, HatchDistance]
    );
    assert_eq!(
        [value(&w, "q", HatchAngle), value(&w, "q", HatchDistance)],
        ["45", "10"]
    );
    // Symbols start as a dollar (`FillingModel.updateGeoFillType`).
    edit(&mut w, "q", FillType, "8").unwrap();
    assert_eq!(
        shown(&w, "q"),
        [FillType, FillInverse, HatchDistance, FillSymbol]
    );
    assert_eq!(value(&w, "q", FillSymbol), "$");
    edit(&mut w, "q", FillSymbol, "★").unwrap();
    // The angle is of no use for dots and symbols (`FillingPanelD`).
    edit(&mut w, "q", FillType, "4").unwrap();
    assert_eq!(shown(&w, "q"), [FillType, FillInverse, HatchDistance]);
    edit(&mut w, "q", HatchDistance, "7").unwrap();
    assert_eq!(
        [
            value(&w, "q", FillType),
            value(&w, "q", HatchAngle),
            value(&w, "q", HatchDistance),
        ],
        ["4", "45", "7"]
    );
    assert_eq!(w.undo_depth(), (5, 0));
    // The journal holds each edit, so undo and redo step through them:
    // the distance, the symbol, then the types back to the plain fill.
    assert!(w.snapshot_text().contains("$objectAppearance("));
    for expected in [4, 8, 8, 1, 0] {
        assert!(w.undo());
        assert_eq!(value(&w, "q", FillType), expected.to_string());
    }
    assert_eq!(w.undo_depth(), (0, 5));
    assert!(w.redo());
    assert_eq!(value(&w, "q", FillType), "1");
    // The same value again is no step.
    let depth = w.undo_depth();
    edit(&mut w, "q", FillType, "1").unwrap();
    assert_eq!(w.undo_depth(), depth);
}

#[test]
fn fill_edits_survive_archive_and_native_round_trips() {
    let mut w = script();
    let edits = [
        ("q", FillType, "5"),
        ("q", FillInverse, "true"),
        ("k", FillOpacity, "40"),
        ("k", FillType, "8"),
        ("k", FillSymbol, "#"),
        ("arc", FillType, "3"),
        ("arc", HatchDistance, "20"),
        ("sector", FillOpacity, "70"),
        ("α", AngleDecoration, "3"),
        ("L", SegmentDecoration, "2"),
        ("dots", FillType, "1"),
        ("dots", FillOpacity, "30"),
    ];
    for (label, field, raw) in edits {
        edit(&mut w, label, field, raw).unwrap_or_else(|e| panic!("{label} {field:?}: {e:?}"));
    }
    let mut native = Workbench::default();
    assert!(native.restore_text(&w.snapshot_text()).unwrap().is_empty());
    let mut archive = Workbench::default();
    archive
        .load_bytes(&w.export_ggb(None).unwrap(), "edited")
        .unwrap();
    for restored in [&native, &archive] {
        for (label, field, raw) in edits {
            assert_eq!(value(restored, label, field), raw, "{label} {field:?}");
        }
        // A plain fill keeps no pattern attributes (`appendObjectColorXML`).
        for field in [FillType, HatchAngle, HatchDistance] {
            assert_eq!(value(restored, "sector", field), value(&w, "sector", field));
        }
        assert_eq!(value(restored, "q", HatchDistance), "10");
    }
    // The archive reads as the document that made it.
    assert_eq!(value(&archive, "k", FillSymbol), "#");
    assert_eq!(value(&archive, "α", AngleRadius), "30");

    // It holds what the reference writes for these edits
    // (`GeoElement.appendObjectColorXML`): the angle and the distance with
    // every pattern, the symbol with symbols only, the inversion only on.
    let bytes = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let element = |label: &str| {
        let start = xml
            .find(&format!("label=\"{label}\">"))
            .unwrap_or_else(|| panic!("{label} is not in the archive"));
        &xml[start..start + xml[start..].find("</element>").unwrap()]
    };
    let color = |label: &str| {
        let element = element(label);
        let at = element.find("<objColor").unwrap();
        &element[at..at + element[at..].find("/>").unwrap() + 2]
    };
    assert!(
        color("q").ends_with(
            " fillType=\"5\" hatchAngle=\"45\" hatchDistance=\"10\" inverseFill=\"true\"/>"
        ),
        "{}",
        color("q")
    );
    assert!(
        color("k").ends_with(
            " alpha=\"0.4\" fillType=\"8\" hatchAngle=\"45\" hatchDistance=\"10\" fillSymbol=\"#\"/>"
        ),
        "{}",
        color("k")
    );
    assert!(
        color("arc").ends_with(" fillType=\"3\" hatchAngle=\"45\" hatchDistance=\"20\"/>"),
        "{}",
        color("arc")
    );
    assert!(
        color("sector").ends_with(" alpha=\"0.7\"/>"),
        "{}",
        color("sector")
    );
    assert!(element("α").contains("<decoration type=\"3\"/>"));
    assert!(element("L").contains("<decoration type=\"2\"/>"));
    // The marks of an arc of the file stay as they were.
    assert!(!element("arc").contains("inverseFill"));
}

#[test]
fn the_sliders_bounds_refuse_what_the_reference_cannot_set() {
    let mut w = script();
    edit(&mut w, "q", FillType, "1").unwrap();
    for (field, raw) in [
        (HatchAngle, "181"),
        (HatchAngle, "-5"),
        (HatchDistance, "4"),
        (HatchDistance, "51"),
        (FillType, "9"),
        (FillSymbol, "ab"),
        (FillSymbol, ""),
    ] {
        assert_eq!(
            edit(&mut w, "q", field, raw),
            Err(EditError::InvalidValue),
            "{field:?} {raw}"
        );
    }
    // Dots and symbols have no angle to edit.
    edit(&mut w, "q", FillType, "4").unwrap();
    assert_eq!(
        edit(&mut w, "q", HatchAngle, "45"),
        Err(EditError::InvalidValue)
    );
    // The angle of a crosshatch, a chessboard and a weaving reaches 45.
    edit(&mut w, "q", FillType, "2").unwrap();
    assert_eq!(
        edit(&mut w, "q", HatchAngle, "90"),
        Err(EditError::InvalidValue)
    );
    edit(&mut w, "q", HatchAngle, "45").unwrap();
    // The distance of symbols starts at 10.
    edit(&mut w, "q", FillType, "8").unwrap();
    assert_eq!(
        edit(&mut w, "q", HatchDistance, "9"),
        Err(EditError::InvalidValue)
    );
    // A kind without a fill refuses every fill field.
    for field in FILL_FIELDS {
        assert_eq!(edit(&mut w, "f", field, "1"), Err(EditError::InvalidValue));
    }
    assert_eq!(
        edit(&mut w, "s", AngleDecoration, "1"),
        Err(EditError::InvalidValue)
    );
    assert_eq!(
        edit(&mut w, "α", AngleDecoration, "8"),
        Err(EditError::InvalidValue)
    );
    assert_eq!(w.undo_depth(), (4, 0));
}

#[test]
fn a_saved_hatch_is_kept_through_an_edit_and_exported_as_the_reference_writes_it() {
    let mut w = Workbench::default();
    w.load_bytes(SAVED.as_bytes(), "saved").unwrap();
    // The inversion changes; the rest of the record stays.
    assert_eq!(value(&w, "q", FillInverse), "true");
    edit(&mut w, "q", FillInverse, "false").unwrap();
    assert_eq!(value(&w, "q", FillInverse), "false");
    let mut again = Workbench::default();
    again
        .load_bytes(&w.export_ggb(None).unwrap(), "again")
        .unwrap();
    assert_eq!(
        [
            value(&again, "q", FillType),
            value(&again, "q", FillInverse),
            value(&again, "q", HatchAngle),
            value(&again, "q", HatchDistance),
            value(&again, "q", FillOpacity),
        ],
        ["2", "false", "60", "7", "0"]
    );
    assert!(w.undo());
    assert_eq!(value(&w, "q", FillInverse), "true");
    let mut undone = Workbench::default();
    undone
        .load_bytes(&w.export_ggb(None).unwrap(), "undone")
        .unwrap();
    assert_eq!(value(&undone, "q", FillInverse), "true");
}

#[test]
fn angle_marks_grow_the_arc_until_they_fit() {
    let mut w = script();
    assert_eq!(value(&w, "α", AngleDecoration), "0");
    edit(&mut w, "α", AngleRadius, "10").unwrap();
    // Ticks fit a small arc (`AngleArcSizeModel.getMinSizeForDecoration`).
    edit(&mut w, "α", AngleDecoration, "3").unwrap();
    assert_eq!(value(&w, "α", AngleRadius), "10");
    edit(&mut w, "α", AngleDecoration, "1").unwrap();
    assert_eq!(value(&w, "α", AngleRadius), "20");
    assert!(w.undo());
    assert_eq!(value(&w, "α", AngleRadius), "10");
    assert_eq!(value(&w, "α", AngleDecoration), "3");
    assert!(w.redo());
    assert_eq!(value(&w, "α", AngleRadius), "20");
}

#[test]
fn a_fill_of_the_dialog_makes_an_inside_pickable() {
    use crate::view::Camera;
    let mut w = Workbench::default();
    // A quarter sector saved as an outline (`s`), and one saved hatched.
    w.load_bytes(
        include_bytes!("../../../../golden/ggb/saved/saved-canvas-sector-001.xml"),
        "saved",
    )
    .unwrap();
    assert_eq!(w.file_import_losses(), (0, 0));
    let t = Camera::STANDARD.transform(800.0, 600.0);
    let hit = |w: &Workbench, label: &str, (x, y): (f64, f64)| {
        let c = w.construction();
        let (sx, sy) = t.world_to_screen(x, y);
        hit::hit(
            c,
            c.id(label).unwrap(),
            &t,
            (sx, sy),
            3.0,
            &hit::Reach::square(3.0),
        )
    };
    // Saved as an outline: only its boundary is hit; a saved hatch is hit
    // inside.
    assert_eq!(hit(&w, "s", (0.5, 0.5)), None);
    assert_eq!(hit(&w, "shaded", (0.5, 0.5)), Some(hit::HitType::Filling));
    edit(&mut w, "s", FillType, "1").unwrap();
    assert_eq!(hit(&w, "s", (0.5, 0.5)), Some(hit::HitType::Filling));
    assert!(w.undo());
    assert_eq!(hit(&w, "s", (0.5, 0.5)), None);

    // A circle the dialog fills is hit inside (`DrawConic.hit`).
    let mut w = Workbench::from_script("A = (0, 0)\nk = Circle(A, 3)\n").unwrap();
    let at = |w: &Workbench| {
        let c = w.construction();
        let (sx, sy) = t.world_to_screen(1.0, 1.0);
        hit::hit(
            c,
            c.id("k").unwrap(),
            &t,
            (sx, sy),
            3.0,
            &hit::Reach::square(3.0),
        )
    };
    assert_eq!(at(&w), None);
    edit(&mut w, "k", FillOpacity, "50").unwrap();
    assert_eq!(at(&w), Some(hit::HitType::Filling));
    assert!(w.undo());
    assert_eq!(at(&w), None);
}
