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
    // DecoAngleModel accepts every GeoList through AngleProperties.
    assert!(fields(&w, "L").contains(&AngleDecoration));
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
    edit(&mut w, "s", FillOpacity, "30").unwrap();
    assert_eq!(hit(&w, "s", (0.5, 0.5)), Some(hit::HitType::Filling));
    edit(&mut w, "shaded", FillType, "0").unwrap();
    assert_eq!(hit(&w, "shaded", (0.5, 0.5)), None);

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
    let bytes = w.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_bytes(&bytes, "filled circle").unwrap();
    assert_eq!(at(&reopened), Some(hit::HitType::Filling));
    edit(&mut reopened, "k", FillOpacity, "0").unwrap();
    assert_eq!(at(&reopened), None);
    assert!(reopened.undo());
    assert_eq!(at(&reopened), Some(hit::HitType::Filling));
    let restored = Workbench::from_script(&reopened.snapshot_text()).unwrap();
    assert_eq!(at(&restored), Some(hit::HitType::Filling));
    assert_eq!(value(&restored, "k", FillOpacity), "50");
    assert!(w.undo());
    assert_eq!(at(&w), None);
}

#[test]
fn a_reopened_curve_uses_its_inverse_fill_for_picking() {
    let mut w = Workbench::from_script("c = Curve(2 cos(t), 2 sin(t), t, 0, 2π)").unwrap();
    edit(&mut w, "c", FillOpacity, "30").unwrap();
    edit(&mut w, "c", FillInverse, "true").unwrap();
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&w.export_ggb(None).unwrap(), "curve")
        .unwrap();
    for w in [w, reopened] {
        let c = w.construction();
        let id = c.id("c").unwrap();
        let tr = crate::view::Camera::STANDARD.transform(800.0, 600.0);
        let probe = |x, y| {
            hit::hit(
                c,
                id,
                &tr,
                tr.world_to_screen(x, y),
                3.0,
                &hit::Reach::square(3.0),
            )
        };
        assert_eq!(probe(0.0, 0.0), None);
        assert_eq!(probe(3.0, 0.0), Some(hit::HitType::Filling));
    }
}

#[test]
fn a_pie_chart_takes_opacity_and_hatch_edits_with_undo_and_saving() {
    // `GeoPieChart.isFillable` is true, so the Filling panel and the
    // opacity slider are offered (`FillingPanelD`, `ColorObjectModel`).
    let mut w = Workbench::from_script("chart = PieChart({1, 2, 3}, (4, 0), 2)").unwrap();
    assert!(fields(&w, "chart").contains(&FillOpacity));
    // A plain fill: the type only. No inversion: `GeoPieChart` does not
    // override `isInverseFillable`.
    assert_eq!(shown(&w, "chart"), [FillType]);
    // The slices are opaque: the constructor sets alpha 1.
    assert_eq!(value(&w, "chart", FillOpacity), "100");
    edit(&mut w, "chart", FillOpacity, "40").unwrap();
    assert_eq!(value(&w, "chart", FillOpacity), "40");
    // A hatch brings its angle and distance.
    edit(&mut w, "chart", FillType, "1").unwrap();
    assert_eq!(shown(&w, "chart"), [FillType, HatchAngle, HatchDistance]);
    assert_eq!(
        [
            value(&w, "chart", HatchAngle),
            value(&w, "chart", HatchDistance)
        ],
        ["45", "10"]
    );
    edit(&mut w, "chart", HatchAngle, "30").unwrap();
    edit(&mut w, "chart", HatchDistance, "12").unwrap();
    // Symbols show the symbol field instead of the angle.
    edit(&mut w, "chart", FillType, "8").unwrap();
    assert_eq!(shown(&w, "chart"), [FillType, HatchDistance, FillSymbol]);
    // Each edit is one undo step, and the last one is undone first.
    assert_eq!(w.undo_depth(), (5, 0));
    assert!(w.undo());
    assert_eq!(value(&w, "chart", FillType), "1");
    assert_eq!(value(&w, "chart", HatchDistance), "12");
    assert!(w.undo());
    assert_eq!(value(&w, "chart", HatchDistance), "10");
    assert!(w.undo());
    assert_eq!(value(&w, "chart", HatchAngle), "45");
    // Then the pattern goes back to the plain fill, and the opacity edit,
    // which came before the pattern ones, is undone last.
    assert_eq!(value(&w, "chart", FillOpacity), "40");
    assert!(w.undo());
    assert_eq!(value(&w, "chart", FillType), "0");
    assert!(w.undo());
    assert_eq!(value(&w, "chart", FillOpacity), "100");
    assert!(w.redo());
    assert_eq!(value(&w, "chart", FillOpacity), "40");

    // The edits survive both save formats.
    edit(&mut w, "chart", FillType, "2").unwrap();
    edit(&mut w, "chart", HatchDistance, "20").unwrap();
    let mut native = Workbench::default();
    assert!(native.restore_text(&w.snapshot_text()).unwrap().is_empty());
    let mut archive = Workbench::default();
    archive
        .load_bytes(&w.export_ggb(None).unwrap(), "pie")
        .unwrap();
    for restored in [&native, &archive] {
        assert_eq!(value(restored, "chart", FillOpacity), "40");
        assert_eq!(value(restored, "chart", FillType), "2");
        assert_eq!(value(restored, "chart", HatchAngle), "45");
        assert_eq!(value(restored, "chart", HatchDistance), "20");
    }
}

#[test]
fn a_list_takes_a_background_when_its_first_element_has_one() {
    let w = Workbench::from_script(
        "numbers = {1, 2}\ntexts = {Text(\"a\"), Text(\"b\")}\n\
         nested = {{Text(\"a\")}, {Text(\"b\")}}\na = 3.5\nbox = $inputBox(a, _)\n\
         widgets = {box, 2}\nempty = {}",
    )
    .unwrap();
    let offered = |label: &str| fields(&w, label).contains(&TextBackground);
    // `GeoList.hasBackgroundColor` follows the first element: a text, a
    // button or an input box has one, a number has none.
    assert!(!offered("numbers"));
    assert!(offered("texts"));
    assert!(offered("nested"));
    assert!(offered("widgets"));
    // An empty list guesses a number.
    assert!(!offered("empty"));
}

#[test]
fn the_fix_checkbox_reads_the_show_flag_not_the_condition() {
    let mut w = Workbench::from_script("a = Slider(0, 5)\ncond = false").unwrap();
    w.edit_property(&["a".to_owned()], Field::Condition, "cond", None)
        .unwrap();
    let a = w.construction().id("a").unwrap();
    // `GeoNumeric.isFixable` reads `isSetEuclidianVisible`: the condition
    // hides the slider but the flag stays on, so it is not fixable.
    assert!(!w.is_visible(a));
    assert!(w.show_flag(a));
    assert!(!fields(&w, "a").contains(&Fixed));
}

#[test]
fn inequality_fill_follows_axis_mode_and_inverts_only_the_painted_cells() {
    use geo_kernel::plot::{inequality, Frame};
    let frame = Frame::fit(
        geo_kernel::svg::View {
            xmin: -1.,
            xmax: 1.,
            ymin: -1.,
            ymax: 1.,
        },
        200.,
        200.,
    );
    let mut w =
        Workbench::from_script("f(x) = x > 0\ng(x,y) = x > 0 && y > 0\nh(x,y) = x^2+y^2 < 0.25")
            .unwrap();
    let area = |w: &Workbench, label| {
        let c = w.construction();
        inequality::draw(c, id(w, label), &frame)
            .fill
            .iter()
            .map(|poly| {
                poly.iter()
                    .zip(poly.iter().cycle().skip(1))
                    .map(|(a, b)| a.0 * b.1 - a.1 * b.0)
                    .sum::<f64>()
                    .abs()
                    / 2.
            })
            .sum::<f64>()
    };
    for (label, initial) in [("f", 20000.), ("g", 10000.)] {
        assert_eq!(area(&w, label), initial);
        assert!(shown(&w, label).contains(&FillInverse));
        edit(&mut w, label, FillInverse, "true").unwrap();
        assert_eq!(area(&w, label), 40000. - initial);
        assert!(inequality::draw(w.construction(), id(&w, label), &frame)
            .fill
            .iter()
            .flatten()
            .any(|&(x, _)| x < 50.));
    }
    let disc = area(&w, "h");
    assert!((disc - std::f64::consts::PI * 2500.).abs() < 80.);
    edit(&mut w, "h", FillInverse, "true").unwrap();
    assert!((area(&w, "h") + disc - 40000.).abs() < 1e-6);
    assert!(w.construction().inequality_contains(id(&w, "g"), 0.5, 0.5));
    edit(&mut w, "f", ShowOnAxis, "true").unwrap();
    assert!(shown(&w, "f").is_empty());
    assert!(!fields(&w, "f").contains(&FillOpacity));
    edit(&mut w, "f", ShowOnAxis, "false").unwrap();
    let mut archive = Workbench::default();
    archive
        .load_bytes(&w.export_ggb(None).unwrap(), "inverse")
        .unwrap();
    let mut native = Workbench::default();
    assert!(native
        .restore_text(&archive.snapshot_text())
        .unwrap()
        .is_empty());
    for doc in [&w, &archive, &native] {
        for label in ["f", "g"] {
            assert_eq!(value(doc, label, FillInverse), "true");
        }
        assert_eq!(area(doc, "g"), 30000.);
    }
}

#[test]
fn inverse_fill_distinguishes_an_implicit_border_from_a_compound_region() {
    use geo_kernel::plot::{inequality, Frame};
    let frame = Frame::fit(
        geo_kernel::svg::View {
            xmin: -2.,
            xmax: 2.,
            ymin: -2.,
            ymax: 2.,
        },
        200.,
        200.,
    );
    let mut wb =
        Workbench::from_script("p(x,y) = x^4 + y^4 <= 1\nq(x,y) = x^4 + y^4 <= 1 && x > 0")
            .unwrap();
    let sample = |w: &Workbench, label| {
        let c = w.construction();
        let id = id(w, label);
        let drawing = inequality::draw(c, id, &frame);
        assert!(drawing
            .borders
            .iter()
            .any(|(path, strict)| !strict && path.len() > 2));
        let area = drawing
            .fill
            .iter()
            .map(|poly| {
                poly.iter()
                    .zip(poly.iter().cycle().skip(1))
                    .map(|(a, b)| a.0 * b.1 - a.1 * b.0)
                    .sum::<f64>()
                    .abs()
                    / 2.
            })
            .sum::<f64>();
        let cells = inequality::tiles(c, id, &frame);
        let painted = [(0.3, 0.1), (-0.3, 0.1), (1.5, 0.1)].map(|(x, y)| {
            let (x, y) = frame.world_to_screen(x, y);
            cells
                .iter()
                .any(|&[a, b, r, t]| a <= x && x < r && b <= y && y < t)
        });
        (area, painted, drawing.borders)
    };
    let single = sample(&wb, "p");
    let compound = sample(&wb, "q");
    assert!((8800.0..9700.0).contains(&single.0));
    assert_eq!(single.1, [true, true, false]);
    assert_eq!(compound.1, [true, false, false]);
    for label in ["p", "q"] {
        edit(&mut wb, label, FillInverse, "true").unwrap();
    }
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&wb.export_ggb(None).unwrap(), "implicit")
        .unwrap();
    for doc in [&wb, &reopened] {
        assert_eq!(value(doc, "p", FillInverse), "true");
        assert_eq!(sample(doc, "p"), single);
        let inverted = sample(doc, "q");
        assert!((inverted.0 + compound.0 - 40000.).abs() < 1e-6);
        assert_eq!(inverted.1, [false, true, true]);
        assert_eq!(inverted.2, compound.2);
        assert!(doc
            .construction()
            .inequality_contains(id(doc, "q"), 0.3, 0.1));
    }
}

#[test]
fn picture_fill_embeds_one_asset_for_the_selection_and_undo_restores_both_styles() {
    const PNG: &[u8] =
        include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
    let mut w = script();
    let targets = ["q".to_string(), "k".to_string()];
    edit(&mut w, "q", FillInverse, "true").unwrap();
    edit(&mut w, "k", FillOpacity, "30").unwrap();
    let before = w.snapshot_text();
    let depth = w.undo_depth().0;
    let count = w.construction().len();
    assert!(w.set_fill_image(&targets, 0, vec![1, 2, 3]).is_err());
    assert!(w
        .set_fill_image(&["q".into(), "s".into()], 0, PNG.to_vec())
        .is_err());
    assert_eq!(w.snapshot_text(), before);
    assert_eq!(w.construction().image_asset_count(), 0);
    w.set_fill_image(&targets, 0, PNG.to_vec()).unwrap();
    assert_eq!(w.construction().len(), count);
    assert_eq!(w.construction().image_asset_count(), 1);
    assert_eq!(w.undo_depth().0, depth + 1);
    assert!(w.undo());
    assert_eq!(value(&w, "q", FillInverse), "true");
    assert_eq!(value(&w, "k", FillOpacity), "30");
    assert_eq!(w.construction().image_asset_count(), 0);
    for label in &targets {
        assert_eq!(value(&w, label, FillType), "0");
    }
    assert!(w.redo());
    let mut native = Workbench::default();
    assert!(native.restore_text(&w.snapshot_text()).unwrap().is_empty());
    let mut archive = Workbench::default();
    archive
        .load_bytes(&native.export_ggb(None).unwrap(), "fill")
        .unwrap();
    let mut snapshot = Workbench::default();
    assert!(snapshot
        .restore_text(&archive.snapshot_text())
        .unwrap()
        .is_empty());
    for doc in [&w, &native, &archive, &snapshot] {
        assert_eq!(value(doc, "q", FillInverse), "true");
        for label in &targets {
            assert_eq!(value(doc, label, FillType), "9");
            assert_eq!(value(doc, label, FillOpacity), "100");
            let picture =
                crate::fill::image(doc.construction(), doc.saved_style(label), id(doc, label));
            let Some(crate::fill::FillImage::Raster(asset)) = picture else {
                panic!("missing image for {label}")
            };
            assert_eq!(asset.bytes(), PNG);
        }
    }
}

#[test]
fn replacing_a_picture_fill_reuses_the_existing_asset_across_edits() {
    const PNG: &[u8] =
        include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
    let mut w = script();
    for label in ["k", "k", "q", "k"] {
        w.set_fill_image(&[label.into()], 0, PNG.to_vec()).unwrap();
        assert_eq!(w.construction().image_asset_count(), 1);
    }
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    assert_eq!(restored.construction().image_asset_count(), 1);
    for label in ["k", "q"] {
        assert_eq!(value(&restored, label, FillType), "9");
    }
}

#[test]
fn reselecting_a_picture_skips_unchanged_targets_but_restores_opacity() {
    const PNG: &[u8] =
        include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
    let mut w = script();
    let plain = value(&w, "q", FillType);
    let targets = ["k".to_string(), "q".to_string()];
    w.set_fill_image(&targets[..1], 0, PNG.to_vec()).unwrap();
    let depth = w.undo_depth();
    let before = w.snapshot_text();
    w.set_fill_image(&targets[..1], 0, PNG.to_vec()).unwrap();
    assert_eq!(w.undo_depth(), depth);
    assert_eq!(w.snapshot_text(), before);
    w.set_fill_image(&targets, 0, PNG.to_vec()).unwrap();
    assert_eq!(value(&w, "q", FillType), "9");
    edit(&mut w, "q", FillOpacity, "30").unwrap();
    w.set_fill_image(&targets, 0, PNG.to_vec()).unwrap();
    assert_eq!(value(&w, "q", FillOpacity), "100");
    assert!(w.undo());
    assert_eq!(value(&w, "q", FillOpacity), "30");
    assert!(w.undo());
    assert!(w.undo());
    assert_eq!(value(&w, "q", FillType), plain);
    assert_eq!(value(&w, "k", FillType), "9");
}

#[test]
fn a_button_shares_a_picture_with_a_circle_through_undo_and_both_file_formats() {
    const PNG: &[u8] =
        include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
    let mut w = Workbench::from_script(
        "A = (0,0)\nk = Circle(A,1)\nrun = Button(\"Apply\")\nn = 3\nbox1 = $inputBox(n, _)",
    )
    .unwrap();
    let targets = ["k".to_string(), "run".to_string()];
    assert_eq!(shown(&w, "run"), [FillType]);
    assert!(!fields(&w, "run").contains(&FillOpacity));
    assert_eq!(value(&w, "run", FillType), "9");
    assert!(shown(&w, "box1").is_empty());
    let before = w.snapshot_text();
    assert_eq!(
        w.edit_property(&targets, FillType, "1", None),
        Err(EditError::InvalidValue)
    );
    assert_eq!(w.snapshot_text(), before);
    let depth = w.undo_depth().0;
    w.set_fill_image(&targets, 0, PNG.to_vec()).unwrap();
    assert_eq!(w.undo_depth().0, depth + 1);
    assert_eq!(w.construction().image_asset_count(), 1);
    assert!(w.undo());
    assert_eq!(w.snapshot_text(), before);
    assert!(w.redo());

    let mut native = Workbench::default();
    assert!(native.restore_text(&w.snapshot_text()).unwrap().is_empty());
    let mut archive = Workbench::default();
    archive
        .load_bytes(&native.export_ggb(None).unwrap(), "button")
        .unwrap();
    let mut reopened = Workbench::default();
    assert!(reopened
        .restore_text(&archive.snapshot_text())
        .unwrap()
        .is_empty());
    for doc in [&w, &native, &archive, &reopened] {
        for label in &targets {
            let picture =
                crate::fill::image(doc.construction(), doc.saved_style(label), id(doc, label));
            let Some(crate::fill::FillImage::Raster(asset)) = picture else {
                panic!("missing image for {label}")
            };
            assert_eq!(asset.bytes(), PNG);
        }
    }
}

#[test]
fn a_file_only_button_icon_sizes_the_hit_box_after_a_snapshot() {
    use geo_import::export::{self, Definition, ObjectStyle, Presentation};
    use geo_kernel::kernel::image::{encode_png, RasterAsset};
    let line = r#"btn = Button("Run")"#;
    let w = Workbench::from_script(line).unwrap();
    let png = encode_png(96, 48, &[140; 96 * 48 * 3]).unwrap();
    for visible in [true, false] {
        let style = ObjectStyle {
            show_label: Some(visible),
            widget_icon: Some((
                geo_kernel::Kind::Button,
                RasterAsset::decode(png.clone()).unwrap().into(),
            )),
            ..Default::default()
        };
        let mut presentation = Presentation::default();
        presentation.object_styles.insert("btn", &style);
        let bytes = export::ggb(
            w.construction(),
            [Definition {
                line,
                outputs: &["btn".into()],
            }],
            &presentation,
        )
        .unwrap();
        let mut loaded = Workbench::default();
        loaded.load_bytes(&bytes, "button.ggb").unwrap();
        let mut restored = Workbench::default();
        restored.restore_text(&loaded.snapshot_text()).unwrap();
        for doc in [&loaded, &restored] {
            let c = doc.construction();
            let id = c.id("btn").unwrap();
            let look = crate::widget::Look::of(c, None, id);
            assert_eq!(look.picture_size, Some([96, 48]));
            assert_eq!(look.button_caption(c, id), if visible { "Run" } else { "" });
            let [_, _, width, height] = look.button_rect(c, id);
            assert_eq!(width, 116.);
            assert_eq!(
                height,
                59. + if visible {
                    look.button_font_size() + 4.
                } else {
                    0.
                }
            );
            // The file tag stays the only place that names the icon.
            let mut saved = Workbench::default();
            saved
                .load_bytes(&doc.export_ggb(None).unwrap(), "button.ggb")
                .unwrap();
            let style = saved.saved_style("btn").unwrap();
            assert!(style.widget_icon.is_some());
            assert!(style.fill.as_ref().is_none_or(|fill| fill.image.is_none()));
        }
    }
}

#[test]
fn fixing_a_picture_button_keeps_its_fitted_bounds() {
    let mut w = Workbench::from_script(r#"btn = Button("")"#).unwrap();
    let png = geo_kernel::kernel::image::encode_png(96, 48, &[140; 96 * 48 * 3]).unwrap();
    w.set_fill_image(&["btn".into()], 0, png).unwrap();
    let bounds = |w: &Workbench| {
        let c = w.construction();
        let id = c.id("btn").unwrap();
        let look = crate::widget::Look::of(c, None, id);
        (look.button_rect(c, id), look.fixed_size)
    };
    let (fitted, fixed) = bounds(&w);
    assert_eq!(fixed, None);
    assert_eq!(fitted[2..], [116., 59.]);
    edit(&mut w, "btn", ButtonFixedSize, "true").unwrap();
    assert_eq!(bounds(&w), (fitted, Some([116., 59.])));
    assert!(w.undo());
    assert_eq!(bounds(&w), (fitted, None));
    assert!(w.redo());
    assert_eq!(bounds(&w), (fitted, Some([116., 59.])));
}

#[test]
fn application_widget_icon_paths_survive_archive_reload() {
    const ICON: &str = "/org/geogebra/common/icons/svg/common/play.svg";
    let xml = format!(
        r#"<geogebra format="5.0"><construction>
        <element type="button" label="b"><file name="{ICON}"/><show object="true" label="true"/></element>
        <element type="textfield" label="t"><file name="{ICON}"/><show object="true" label="true"/></element>
        </construction></geogebra>"#
    );
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "widget icons").unwrap();
    let mut archive = Workbench::default();
    archive
        .load_bytes(&w.export_ggb(None).unwrap(), "widget icons.ggb")
        .unwrap();
    for doc in [&w, &archive] {
        for label in ["b", "t"] {
            let style = doc.saved_style(label).unwrap();
            assert_eq!(style.widget_icon_path.as_ref().unwrap().1, ICON);
            assert_eq!(style.widget_icon.as_ref().unwrap().1.size(), [24, 24]);
        }
    }
    let mut native = Workbench::default();
    native.restore_text(&w.snapshot_text()).unwrap();
    let b = id(&native, "b");
    let look = crate::widget::Look::of(native.construction(), None, b);
    assert_eq!(look.picture_size, Some([24, 24]));
    let saved = through_presets(&native);
    for label in ["b", "t"] {
        let style = saved.saved_style(label).unwrap();
        assert_eq!(style.widget_icon_path.as_ref().unwrap().1, ICON);
    }
}

/// The hit area follows the filling and the thickness through undo and redo,
/// the thickness also through a saved file.
#[test]
fn the_hit_area_follows_the_filling_and_the_thickness() {
    let mut wb =
        Workbench::from_script("q = Polygon((0, 0), (3, 0), (1, 2))\nk = Circle((0, 0), 2)")
            .unwrap();
    wb.set_scripts_allowed(true);
    // whether the inside of `q` is hit, and `k` from 6 px outside
    let hits = |wb: &Workbench| {
        let t = geo_kernel::svg::View {
            xmin: -4.0,
            ymin: -4.0,
            xmax: 4.0,
            ymax: 4.0,
        };
        let t = crate::interact::ViewTransform::new(t, 400.0, 400.0);
        let hit = |label: &str, x, y| {
            let id = wb.construction.id(label).unwrap();
            let p = t.world_to_screen(x, y);
            hit::hit(&wb.construction, id, &t, p, 3.0, &hit::Reach::square(3.0)).is_some()
        };
        (hit("q", 1.3, 0.8), hit("k", 0.0, 2.12))
    };
    assert_eq!(hits(&wb), (true, false));
    wb.run_command("SetFilling(q, 0)").unwrap();
    wb.run_command("SetLineThickness(k, 13)").unwrap();
    assert_eq!(hits(&wb), (false, true));
    assert!(wb.undo());
    assert!(wb.undo());
    assert_eq!(hits(&wb), (true, false));
    assert!(wb.redo());
    assert!(wb.redo());
    assert_eq!(hits(&wb), (false, true));
    let mut again = Workbench::default();
    again
        .load_bytes(&wb.export_ggb(None).unwrap(), "file.ggb")
        .unwrap();
    // `load_bytes` does not hand the hit test the opacity of a polygon
    assert!(hits(&again).1);
}

fn through_presets(w: &Workbench) -> Workbench {
    let mut native = Workbench::default();
    assert!(native.restore_text(&w.snapshot_text()).unwrap().is_empty());
    let mut reopened = Workbench::default();
    reopened
        .load_bytes(&native.export_ggb(None).unwrap(), "presets.ggb")
        .unwrap();
    assert_eq!(reopened.construction().image_asset_count(), 0);
    reopened
}

#[test]
fn preset_buttons_and_regions_share_one_edit_and_clear_without_reviving_a_saved_picture() {
    use crate::fill::{image, opacity, FillImage, PRESET_IMAGES};
    let mut w = Workbench::from_script(
        "A = (0,0)\nk = Circle(A,2)\nb = Button(\"Run\")\np = PieChart({1,3,2})\nh = BarChart({1,2,3}, {1,3,2})",
    ).unwrap();
    let targets = ["k".into(), "b".into(), "p".into(), "h".into()];
    let play = &PRESET_IMAGES[0];
    let start = w.snapshot_text();
    let depth = w.undo_depth().0;
    assert!(w
        .set_fill_preset(&["b".into(), "A".into()], 0, Some(play))
        .is_err());
    assert_eq!(w.snapshot_text(), start);
    w.set_fill_preset(&targets, 0, Some(play)).unwrap();
    assert_eq!(w.undo_depth().0, depth + 1);
    assert!(w.undo());
    assert_eq!(w.snapshot_text(), start);
    assert!(w.redo());
    let check = |doc: &Workbench, set: bool| {
        let c = doc.construction();
        assert_eq!(c.image_asset_count(), 0);
        let bytes = doc.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        for label in &targets {
            let at = id(doc, label);
            let saved = doc.saved_style(label);
            assert_eq!(
                image(c, saved, at),
                set.then(|| FillImage::Internal(play.path.into())),
                "{label}"
            );
            assert_eq!(
                opacity(c, saved, at),
                if set { 1.0 } else { 0.0 },
                "{label}"
            );
            let start = xml.find(&format!("label=\"{label}\">")).unwrap();
            let element = xml[start..].split("</element>").next().unwrap();
            if label == "b" {
                assert_eq!(element.contains("<file "), set, "{element}");
                assert!(!element.contains(" image="), "{element}");
                assert_eq!(
                    crate::widget::Look::of(c, saved, at).picture_size.is_some(),
                    set
                );
            } else {
                let name = if set { play.path } else { "" };
                assert!(element.contains(&format!(" image=\"{name}\"")), "{element}");
            }
        }
    };
    check(&w, true);
    let mut archive = through_presets(&w);
    check(&archive, true);
    check(&through_presets(&archive), true);
    archive.set_fill_preset(&targets, 0, None).unwrap();
    check(&archive, false);
    assert!(archive.undo());
    check(&archive, true);
    assert!(archive.redo());
    check(&archive, false);
    check(&through_presets(&archive), false);
}

#[test]
fn preset_on_a_bar_or_slice_preserves_other_parts_and_does_not_change_opacity() {
    use crate::chart_parts::Parts;
    use crate::fill::{opacity, PRESET_IMAGES};
    for line in ["p = PieChart({1,3,2})", "p = BarChart({1,2,3}, {1,3,2})"] {
        let mut w = Workbench::from_script(line).unwrap();
        let targets = ["p".into()];
        let alpha = opacity(w.construction(), None, id(&w, "p"));
        let add = &PRESET_IMAGES[16];
        let play = &PRESET_IMAGES[0];
        let check = |doc: &Workbench, set: bool| {
            let c = doc.construction();
            let at = id(doc, "p");
            let saved = doc.saved_style("p");
            assert!((opacity(c, saved, at) - alpha).abs() <= 1e-9);
            let parts = Parts::of(c, saved, at);
            let first = parts.get(1).unwrap();
            assert_eq!(first.image.cloned(), play.asset());
            let second = parts.get(2).unwrap();
            assert_eq!(second.style.fill, Some(9));
            assert_eq!(second.style.alpha, None);
            assert_eq!(second.image.cloned(), if set { add.asset() } else { None });
            assert!(parts.get(3).is_none());
        };
        w.set_fill_preset(&targets, 1, Some(play)).unwrap();
        w.set_fill_preset(&targets, 2, Some(add)).unwrap();
        check(&w, true);
        let mut loaded = through_presets(&w);
        check(&loaded, true);
        check(&through_presets(&loaded), true);
        loaded.set_fill_preset(&targets, 2, None).unwrap();
        check(&loaded, false);
        let bytes = loaded.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        assert!(
            xml.contains(r#"key="barImage" barNumber="2" value="""#),
            "{xml}"
        );
        let mut cleared = through_presets(&loaded);
        check(&cleared, false);
        let bytes = cleared.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        assert!(!xml.contains(r#"key="barImage" barNumber="2""#));
        cleared.set_fill_preset(&targets, 0, Some(add)).unwrap();
        let parts = Parts::of(
            cleared.construction(),
            cleared.saved_style("p"),
            id(&cleared, "p"),
        );
        assert!(parts.get(1).is_none() && parts.get(2).is_none());
    }
}

#[test]
fn preset_beyond_the_shortened_chart_returns_with_its_bar() {
    use crate::chart_parts::Parts;
    use crate::fill::PRESET_IMAGES;
    let icon = &PRESET_IMAGES[0];
    let mut w = Workbench::from_script("n = 3\nh = BarChart(Sequence(i,i,1,n), Sequence(i,i,1,n))")
        .unwrap();
    w.set_fill_preset(&["h".into()], 3, Some(icon)).unwrap();
    let check = |doc: &Workbench, count| {
        let c = doc.construction();
        let h = id(doc, "h");
        assert_eq!(c.chart(h).unwrap().parts(), count);
        let parts = Parts::of(c, doc.saved_style("h"), h);
        assert!(parts.get(1).is_none());
        assert!(parts.get(2).is_none());
        assert_eq!(parts.get(3).and_then(|p| p.image.cloned()), icon.asset());
    };
    check(&w, 3);
    w.run_line("SetValue(n,2)").unwrap();
    check(&w, 2);
    w.run_line("SetValue(n,3)").unwrap();
    check(&w, 3);
    check(&through_presets(&w), 3);
}

#[test]
fn resource_names_outside_the_button_menu_are_preserved_without_reading_files() {
    const POINT: &str = "/org/geogebra/common/icons/svg/web/toolIcons/mode_point.svg";
    const COPY: &str = "/org/geogebra/common/icons/svg/web/matDesignIcons/fontawesome/copy.svg";
    let mut w = Workbench::default();
    w.load_bytes(
        include_bytes!("../../../../golden/ggb/saved/saved-export-limits-004.xml"),
        "icons.xml",
    )
    .unwrap();
    let check = |doc: &Workbench| {
        let c = doc.construction();
        assert_eq!(doc.file_import_losses(), (0, 0));
        assert_eq!(c.image_asset_count(), 0);
        let bytes = doc.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        for (label, path) in [("b", POINT), ("field", COPY)] {
            let at = id(doc, label);
            let image = crate::fill::image(c, doc.saved_style(label), at)
                .unwrap_or_else(|| panic!("missing resource for {label}"));
            assert!(image.widget_raster().is_none());
            assert_eq!(image, crate::fill::FillImage::Internal(path.into()));
            let start = xml.find(&format!("label=\"{label}\">")).unwrap();
            let element = xml[start..].split("</element>").next().unwrap();
            assert!(
                element.contains(&format!("<file name=\"{path}\"")),
                "{element}"
            );
            assert!(!element.contains(" image="), "{element}");
        }
    };
    check(&w);
    let restored = through_presets(&w);
    check(&restored);
    check(&through_presets(&restored));
    w.set_fill_preset(&["b".into()], 0, Some(&crate::fill::PRESET_IMAGES[1]))
        .unwrap();
    let bytes = w.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains(COPY) && !xml.contains(POINT));
    assert!(w.undo());
    check(&w);
}

fn widgets_with_pictures(before: &str, color: &str, after: &str) -> Workbench {
    let mut xml = String::from(r#"<geogebra format="5.0"><construction>"#);
    for (kind, label) in [("button", "b"), ("textfield", "field"), ("turtle", "T")] {
        if kind == "turtle" {
            xml.push_str(r#"<command name="Turtle"><input/><output a0="T"/></command>"#);
        }
        xml.push_str(&format!(r#"<element type="{kind}" label="{label}">{before}<objColor r="0" g="0" b="0" alpha="0" {color}/>{after}</element>"#));
    }
    xml.push_str("</construction></geogebra>");
    let mut w = Workbench::default();
    w.load_bytes(xml.as_bytes(), "pictures.xml").unwrap();
    assert_eq!(w.file_import_losses(), (0, 0));
    assert!(w.construction().turtle(id(&w, "T")).is_some());
    w
}

#[test]
fn widget_files_preserve_the_other_fill_attributes_on_save_edit_and_clear() {
    use crate::fill::PRESET_IMAGES;
    let pause = format!(r#"<file name="{}"/>"#, PRESET_IMAGES[1].path);
    for pattern in [
        r#"fillType="1" hatchAngle="30" hatchDistance="15""#,
        r#"fillType="8" hatchAngle="45" hatchDistance="10" fillSymbol="S""#,
    ] {
        let mut w = widgets_with_pictures("", pattern, &pause);
        let check = |doc: &Workbench, n| {
            let bytes = doc.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&bytes).unwrap();
            assert_eq!(xml.matches(pattern).count(), 3, "{xml}");
            assert_eq!(xml.matches("<file ").count(), n, "{xml}");
            assert!(!xml.contains(" image="), "{xml}");
        };
        check(&w, 3);
        check(&through_presets(&w), 3);
        w.set_fill_preset(&["b".into()], 0, Some(&PRESET_IMAGES[0]))
            .unwrap();
        check(&through_presets(&w), 3);
        w.set_fill_preset(&["b".into()], 0, None).unwrap();
        check(&through_presets(&w), 2);
        assert!(w.undo());
        check(&through_presets(&w), 3);
    }
}

#[test]
fn a_widget_has_one_picture_even_when_two_tags_set_its_name() {
    use crate::fill::PRESET_IMAGES;
    let play = PRESET_IMAGES[0].path;
    let pause = PRESET_IMAGES[1].path;
    let file = format!(r#"<file name="{pause}"/>"#);
    let color = format!(r#"image="{play}""#);
    for (first, last, expected) in [
        ("", file.as_str(), pause),
        (file.as_str(), "", play),
        ("", "", play),
    ] {
        let w = widgets_with_pictures(first, &color, last);
        for doc in [&w, &through_presets(&w)] {
            let bytes = doc.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&bytes).unwrap();
            for tag in [
                format!(r#"image="{expected}""#),
                format!(r#"<file name="{expected}""#),
            ] {
                assert_eq!(xml.matches(&tag).count(), 3, "{xml}");
            }
        }
    }
}
