//! Edits of single bars and slices in the properties window, against the files
//! `saved-chart-parts-*` records and the rules read in `FillingModel` and
//! `ColorPanel`.

use super::chart_parts_tests::{
    bar_chart, color_tags, opened, pictures, read_again, recorded, restored, saved, tags_of,
};
use super::Workbench;
use crate::chart_parts::Parts;
use crate::properties::{EditError, Field};
use geo_kernel::kernel::chart_parts::PartStyle;
use Field::{Color, FillOpacity, FillSymbol, FillType, HatchAngle, HatchDistance};

/// The charts every case of the topic `chart-parts` starts with.
fn charts() -> Workbench {
    Workbench::from_script(
        "bars = BarChart({2, 3, 4}, {2, 3, 4})\npie = PieChart({1, 2, 3})\nA = (1, 1)",
    )
    .unwrap()
}

type Step<'a> = (&'a str, usize, Field, &'a str);

fn set(wb: &mut Workbench, (label, part, field, raw): Step) -> Result<(), EditError> {
    wb.edit_chart_part(&[label.to_owned()], field, raw, part)
}

fn set_all(wb: &mut Workbench, steps: &[Step]) {
    for &step in steps {
        assert_eq!(set(wb, step), Ok(()), "{step:?}");
    }
}

fn set_image(wb: &mut Workbench, label: &str, part: usize, bytes: &[u8]) {
    wb.set_fill_image(&[label.to_owned()], part, bytes.to_vec())
        .unwrap();
}

fn value(wb: &Workbench, label: &str, field: Field, part: usize) -> String {
    let id = wb.construction.id(label).unwrap();
    wb.chart_part_value(id, field, part)
}

fn style(wb: &Workbench, label: &str, part: usize) -> PartStyle {
    let id = wb.construction.id(label).unwrap();
    let parts = Parts::of(&wb.construction, wb.saved_style(label), id);
    parts
        .get(part)
        .map_or_else(PartStyle::default, |part| part.style.clone())
}

const CASE_5: &[Step] = &[
    ("bars", 1, FillType, "1"),
    ("bars", 1, HatchAngle, "60"),
    ("bars", 1, HatchDistance, "25"),
    ("bars", 2, FillType, "0"),
    ("bars", 3, FillType, "8"),
    ("pie", 1, FillType, "8"),
    ("pie", 1, FillSymbol, "@"),
    ("pie", 2, FillType, "6"),
    ("pie", 2, HatchAngle, "90"),
    ("pie", 2, HatchDistance, "12"),
];

/// The recording clears the fills of the bars with the opacity of the Style
/// tab, which this window does not have. The type clears the same tags.
const CASE_6: &[Step] = &[
    ("bars", 1, Color, "#C80A14"),
    ("bars", 1, FillOpacity, "50"),
    ("bars", 1, FillType, "1"),
    ("pie", 2, FillOpacity, "50"),
    ("pie", 2, FillType, "8"),
    ("pie", 2, FillSymbol, "@"),
    ("bars", 0, FillType, "0"),
    ("pie", 0, FillType, "7"),
];

#[test]
fn edits_of_single_parts_are_saved_as_the_reference_saves_them() {
    for (case, steps) in [(5, CASE_5), (6, CASE_6)] {
        let mut wb = charts();
        set_all(&mut wb, steps);
        assert_eq!(saved(&wb), tags_of(&recorded(case)), "{case}");
    }
    let mut wb = charts();
    set_all(&mut wb, CASE_6);
    let all = |label, field| value(&wb, label, field, 0);
    assert_eq!(all("bars", FillType), "0");
    assert_eq!(all("bars", FillOpacity), "10");
    assert_eq!(all("pie", FillType), "7");
}

#[test]
fn pictures_of_single_parts_are_saved_as_the_reference_saves_them() {
    let file = recorded(7);
    let theirs = opened(&file);
    let bar = pictures(&theirs, "bars")[0].1.clone();
    let slice = pictures(&theirs, "pie")[0].1.clone();
    let mut wb = charts();
    set_all(&mut wb, &[("bars", 2, FillType, "1")]);
    set_image(&mut wb, "bars", 2, &bar);
    set_all(&mut wb, &[("bars", 3, FillOpacity, "40")]);
    set_image(&mut wb, "bars", 3, &bar);
    set_image(&mut wb, "pie", 1, &slice);
    // The Color tab has an opacity in 32 bits.
    assert_eq!(saved(&wb), read_again(tags_of(&file)));
    for wb in [&wb, &restored(&wb)] {
        assert_eq!(pictures(wb, "bars"), pictures(&theirs, "bars"));
        assert_eq!(pictures(wb, "pie"), pictures(&theirs, "pie"));
    }
    // For all bars it is the picture of the object, and no bar keeps a fill.
    set_image(&mut wb, "bars", 0, &slice);
    assert!(pictures(&wb, "bars").is_empty());
    assert_eq!(value(&wb, "bars", FillType, 0), "9");
    assert_eq!(value(&wb, "bars", FillOpacity, 0), "100");
    assert_eq!(style(&wb, "bars", 2), PartStyle::default());
    assert_eq!(value(&wb, "bars", FillOpacity, 3), "40");
}

#[test]
fn the_window_shows_the_style_of_a_part_or_the_one_of_its_object() {
    let five = opened(&recorded(5));
    let three = opened(&recorded(3));
    for (wb, label, part, shown) in [
        (&five, "bars", 0, ["#993300", "10", "0", "45", "10", ""]),
        (&five, "bars", 1, ["#993300", "10", "1", "60", "25", ""]),
        (&five, "bars", 2, ["#993300", "10", "0", "45", "10", ""]),
        (&five, "bars", 3, ["#993300", "10", "8", "45", "10", "$"]),
        (&five, "pie", 1, ["#6557D2", "100", "8", "45", "10", ""]),
        (&five, "pie", 2, ["#E0BF00", "100", "6", "90", "12", ""]),
        (&five, "pie", 3, ["#3BB4A6", "100", "0", "45", "10", ""]),
        (&three, "bars", 1, ["#993300", "30", "0", "45", "10", ""]),
        (&three, "bars", 2, ["#993300", "10", "0", "45", "10", ""]),
        (&three, "pie", 3, ["#3BB4A6", "70", "0", "45", "10", ""]),
    ] {
        let fields = [
            Color,
            FillOpacity,
            FillType,
            HatchAngle,
            HatchDistance,
            FillSymbol,
        ];
        let values = fields.map(|field| value(wb, label, field, part));
        assert_eq!(values, shown, "{label} {part}");
    }
}

/// `ColorPanel.updateBarsColorAndAlpha`: a colour gives a single part an
/// opacity too, the one the slider shows. For all parts any of the two clears
/// both in every part.
#[test]
fn the_color_tab_writes_the_opacity_of_a_part_with_its_color() {
    let of = |color, alpha: Option<f32>| PartStyle {
        color,
        alpha: alpha.map(f64::from),
        ..PartStyle::default()
    };
    let red = Some([200, 10, 20]);
    let mut wb = charts();
    set_all(&mut wb, &[("bars", 1, Color, "#C80A14")]);
    assert_eq!(style(&wb, "bars", 1), of(red, Some(0.1)));
    set_all(&mut wb, &[("bars", 2, FillOpacity, "30")]);
    assert_eq!(style(&wb, "bars", 2), of(None, Some(0.3)));
    set_all(&mut wb, &[("bars", 2, Color, "#C80A14")]);
    assert_eq!(style(&wb, "bars", 2), of(red, Some(0.3)));
    // The bar of the case 4 is the one of the case 3 read again.
    let mut again = charts();
    set_all(&mut again, &[("bars", 1, FillOpacity, "30")]);
    assert_eq!(saved(&again)["bars"], tags_of(&recorded(4))["bars"]);

    set_all(&mut wb, &[("bars", 3, FillType, "1")]);
    for (field, raw) in [(Color, "#0A0B0C"), (FillOpacity, "80")] {
        let mut wb = restored(&wb);
        set_all(&mut wb, &[("bars", 0, field, raw)]);
        assert_eq!(value(&wb, "bars", field, 0), raw);
        for part in [1, 2] {
            assert_eq!(style(&wb, "bars", part), PartStyle::default(), "{field:?}");
        }
        assert_eq!(value(&wb, "bars", FillType, 3), "1", "the fill stays");
    }
}

/// `FillingModel.updateBarsFillType`: the type, the angle and the distance are
/// written together, and a new one of them gives a symbol back.
#[test]
fn a_hatch_of_a_part_is_written_whole() {
    let mut wb = charts();
    set_all(
        &mut wb,
        &[
            ("bars", 0, FillType, "1"),
            ("bars", 0, HatchAngle, "30"),
            ("bars", 1, FillType, "2"),
        ],
    );
    let hatch = |fill: Option<u8>, distance, angle, symbol: Option<&str>| PartStyle {
        fill,
        distance: Some(distance),
        angle,
        symbol: symbol.map(str::to_owned),
        ..PartStyle::default()
    };
    assert_eq!(style(&wb, "bars", 1), hatch(Some(2), 10, Some(30), None));
    set_all(&mut wb, &[("bars", 1, FillType, "8")]);
    assert_eq!(style(&wb, "bars", 1), hatch(Some(8), 10, None, Some("$")));
    set_all(&mut wb, &[("bars", 1, FillSymbol, "@")]);
    assert_eq!(style(&wb, "bars", 1), hatch(Some(8), 10, None, None));
    set_all(&mut wb, &[("bars", 1, HatchDistance, "20")]);
    assert_eq!(style(&wb, "bars", 1), hatch(Some(8), 20, None, Some("$")));
    // Read in `FillingModel.applyFillType`: a new type is written with the
    // angle of the slider, which gets the range of the type only then.
    set_all(
        &mut wb,
        &[
            ("bars", 2, FillType, "1"),
            ("bars", 2, HatchAngle, "60"),
            ("bars", 2, FillType, "2"),
        ],
    );
    assert_eq!(style(&wb, "bars", 2), hatch(Some(2), 10, Some(60), None));
    set_all(&mut wb, &[("bars", 2, HatchDistance, "20")]);
    assert_eq!(style(&wb, "bars", 2), hatch(Some(2), 20, Some(45), None));
}

#[test]
fn an_edit_of_a_part_is_one_undo_step_and_survives_every_way_back() {
    let many = bar_chart(2000, &color_tags(1..=2000));
    let fresh: (Workbench, &[Step]) = (charts(), CASE_5);
    let tagged: (Workbench, &[Step]) = (opened(&recorded(6)), CASE_5);
    let in_file: (Workbench, &[Step]) = (
        opened(many.as_bytes()),
        &[
            ("bars", 0, Color, "#C80A14"),
            ("bars", 2000, FillType, "1"),
            ("bars", 2000, Color, "#0A0B0C"),
        ],
    );
    for (mut wb, steps) in [fresh, tagged, in_file] {
        for &step in steps {
            let before = wb.snapshot_text();
            assert_eq!(set(&mut wb, step), Ok(()), "{step:?}");
            let after = wb.snapshot_text();
            assert_ne!(before, after, "{step:?}");
            let tags = saved(&wb);
            assert!(wb.undo());
            assert_eq!(wb.snapshot_text(), before, "{step:?}");
            assert!(wb.redo());
            assert_eq!(wb.snapshot_text(), after, "{step:?}");
            assert_eq!(saved(&wb), tags, "{step:?}");
            assert_eq!(saved(&restored(&wb)), tags, "{step:?}");
            let reopened = opened(&wb.export_ggb(None).unwrap());
            assert_eq!(saved(&reopened), tags, "{step:?}");
        }
    }
}

#[test]
fn a_refused_edit_of_a_part_changes_nothing() {
    use EditError::{InvalidValue, MissingTarget, SelectionTooLarge};
    let many = bar_chart(2000, &color_tags(1..=2000));
    let cases: [(Workbench, &[(Step, EditError)]); 2] = [
        (
            charts(),
            &[
                (("bars", 1, Color, "red?"), InvalidValue),
                (("bars", 1, FillOpacity, "101"), InvalidValue),
                (("bars", 1, FillType, "10"), InvalidValue),
                (("bars", 1, FillType, "9"), InvalidValue),
                (("bars", 1, HatchAngle, "60"), InvalidValue),
                (("bars", 1, FillSymbol, "@"), InvalidValue),
                (("bars", usize::MAX, FillType, "1"), InvalidValue),
                (("bars", 1, Field::Auxiliary, "true"), InvalidValue),
                (("bars", 0, Field::Auxiliary, "true"), InvalidValue),
                (("A", 1, Color, "#C80A14"), InvalidValue),
                (("A", 0, Color, "#C80A14"), InvalidValue),
                (("B", 1, Color, "#C80A14"), MissingTarget),
            ],
        ),
        // Their styles have no room in the journal, so they stay in the file.
        (
            opened(many.as_bytes()),
            &[(("bars", 1, Color, "#C80A14"), SelectionTooLarge)],
        ),
    ];
    for (mut wb, steps) in cases {
        let before = wb.snapshot_text();
        let undo = wb.can_undo();
        for &(step, error) in steps {
            assert_eq!(set(&mut wb, step), Err(error), "{step:?}");
            assert_eq!(wb.snapshot_text(), before, "{step:?}");
            assert_eq!(wb.can_undo(), undo, "{step:?}");
        }
    }
}
