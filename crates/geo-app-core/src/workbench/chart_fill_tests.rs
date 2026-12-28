//! The colour and the fill of the numbers that are drawn, charts and areas,
//! against the files `saved-chart-defaults-*` records.

use super::chart_parts_tests::restored;
use super::template_tests::{different, recorded as opened, NOTHING};
use super::*;
use crate::defaults;
use crate::properties::Dialog;
use crate::properties::Field::{self, *};
use geo_kernel::kernel::appearance::FillStyle;

/// One number for every drawing the reference has for one.
const DRAWN: [&str; 9] = [
    "bars = BarChart({1, 2}, {2, 4}, 1)",
    "stick = StickGraph({1, 2}, {2, 4})",
    "step = StepGraph({1, 2}, {2, 4})",
    "hist = Histogram({0, 1, 2}, {3, 4})",
    "box = BoxPlot(1, 1, {1, 2, 3})",
    "area = Integral(f, 0, 1)",
    "between = IntegralBetween(f, g, 0, 1)",
    "sum = LowerSum(f, 0, 1, 4)",
    "slope = Slope(l)",
];

fn label(line: &str) -> &str {
    line.split_once(" = ").unwrap().0
}

fn run(wb: &mut Workbench, lines: &[&str]) {
    for line in lines {
        wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}

fn drawn() -> Workbench {
    let mut wb = Workbench::default();
    run(&mut wb, &["f(x) = x^2", "g(x) = 2x", "l: y = 2x"]);
    run(&mut wb, &DRAWN);
    wb
}

fn value(wb: &Workbench, label: &str, field: Field) -> String {
    let id = wb.construction().id(label).unwrap();
    wb.property_value(id, field)
}

fn look(wb: &Workbench, label: &str) -> [String; 5] {
    [Color, FillOpacity, FillType, HatchAngle, HatchDistance].map(|field| value(wb, label, field))
}

fn reopened(wb: &Workbench) -> Workbench {
    let mut back = Workbench::default();
    back.load_bytes(&wb.export_ggb(None).unwrap(), "charts.ggb")
        .unwrap();
    back
}

fn recorded(case: u32) -> Workbench {
    changed(case, |file| file)
}

fn changed(case: u32, change: impl Fn(String) -> String) -> Workbench {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let file = std::fs::read_to_string(format!("{dir}/saved-chart-defaults-{case:03}.xml"));
    let mut wb = Workbench::default();
    wb.load_bytes(change(file.unwrap()).as_bytes(), "charts.xml")
        .unwrap();
    wb
}

#[test]
fn the_window_offers_a_colour_and_a_fill_for_every_number_that_is_drawn() {
    let mut wb = drawn();
    run(&mut wb, &["n = f(3)", "k = Slider(0, 5)"]);
    let offered = |label: &str| {
        let id = wb.construction().id(label).unwrap();
        let fields = Dialog::open(&wb, [id]).unwrap().fields;
        [Color, FillOpacity, FillType].map(|field| fields.contains(&field))
    };
    for line in DRAWN {
        assert_eq!(offered(label(line)), [true; 3], "{line}");
    }
    assert_eq!(offered("n"), [false; 3]);
    assert_eq!(offered("k"), [true, false, false]);
}

#[test]
fn an_edit_of_a_chart_is_one_step_and_is_saved() {
    let png = include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
    for line in DRAWN {
        let name = label(line);
        let mut wb = drawn();
        let first = look(&wb, name);
        let labels = [name.to_owned()];
        let mut looks = vec![first];
        for (field, raw) in [
            (Color, "#0000FF"),
            (FillOpacity, "50"),
            (FillType, "1"),
            (HatchAngle, "30"),
            (HatchDistance, "20"),
        ] {
            let depth = wb.undo_depth().0;
            wb.edit_property(&labels, field, raw, None).unwrap();
            assert_eq!(wb.undo_depth().0, depth + 1, "{line} {field:?}");
            looks.push(look(&wb, name));
        }
        assert_eq!(looks[5], ["#0000FF", "50", "1", "30", "20"], "{line}");
        assert_eq!(look(&reopened(&wb), name), looks[5], "{line}");
        assert_eq!(look(&restored(&wb), name), looks[5], "{line}");
        wb.set_fill_image(&labels, 0, png.to_vec()).unwrap();
        looks.push(look(&wb, name));
        for back in [reopened(&wb), restored(&wb)] {
            let id = back.construction().id(name).unwrap();
            let image = crate::fill::image(back.construction(), back.saved_style(name), id);
            assert!(image.is_some(), "{line}");
            assert_eq!(look(&back, name)[..3], looks[6][..3], "{line}");
        }
        for want in looks.iter().rev().skip(1) {
            assert!(wb.undo());
            assert_eq!(look(&wb, name), *want, "{line}");
        }
        for want in &looks[1..] {
            assert!(wb.redo());
            assert_eq!(look(&wb, name), *want, "{line}");
        }
    }
}

/// `functionvariable-integrals-001` records an integral with factory styles.
#[test]
fn a_new_chart_or_area_is_brown() {
    let wb = drawn();
    for line in DRAWN {
        assert_eq!(value(&wb, label(line), Color), "#993300", "{line}");
        let back = reopened(&wb);
        assert_eq!(value(&back, label(line), Color), "#993300", "{line}");
    }
}

/// The reference gives a new one the default colour of polygons when it is
/// drawn first, never the one of numbers.
#[test]
fn a_new_chart_or_area_takes_the_default_colour_of_polygons() {
    let recorded = recorded(1);
    let mut wb = Workbench::default();
    run(&mut wb, &["f(x) = x^2", "g(x) = 2x", "l: y = 2x"]);
    for (kind, color) in [
        (defaults::NUMBER, "#008000"),
        (defaults::POLYGON, "#0000FF"),
    ] {
        wb.set_default(kind, Color, color).unwrap();
    }
    run(&mut wb, &DRAWN);
    for line in DRAWN {
        let name = label(line);
        assert_eq!(value(&recorded, name, Color), "#0000FF", "{line}");
        assert_eq!(look(&wb, name)[..3], look(&recorded, name)[..3], "{line}");
    }
}

/// "Apply defaults to selection" and Apply Template take such a number off the
/// drawing in the reference. Here they leave all it shows as it was.
#[test]
fn applied_default_styles_leave_a_chart_or_an_area_as_it_looks() {
    let styles = [
        (Color, "#008000"),
        (Thickness, "9"),
        (LineOpacity, "20"),
        (ShowLabel, "false"),
        (LabelMode, "2"),
        (Tooltip, "1"),
    ];
    let names: Vec<String> = DRAWN.iter().map(|line| label(line).to_owned()).collect();
    let all = |wb: &Workbench| -> Vec<Vec<String>> {
        let fields = |name| Field::ALL.iter().map(move |&field| (name, field));
        let one = |name| fields(name).map(|(name, field)| value(wb, name, field));
        names.iter().map(|name| one(name).collect()).collect()
    };
    for turn in [false, true] {
        let mut wb = drawn();
        wb.edit_property(&names, FillOpacity, "50", None).unwrap();
        let before = all(&wb);
        let mut template = Workbench::default();
        for wb in [&mut wb, &mut template] {
            for (field, raw) in styles {
                assert!(wb.set_default(defaults::NUMBER, field, raw).is_ok() || field == Tooltip);
            }
            wb.set_default_auto_color(defaults::NUMBER, turn);
        }
        wb.apply_defaults(&names).unwrap();
        assert!(before == all(&wb));
        wb.apply_template(&template, &names);
        assert!(before == all(&wb));
    }
}

#[test]
fn copy_visual_style_takes_colour_and_fill_to_a_chart_and_from_it() {
    let recorded = recorded(2);
    let mut wb = Workbench::default();
    run(
        &mut wb,
        &[
            "A = (0, 0)",
            "B = (4, 0)",
            "C = (0, 4)",
            "q = Polygon(A, B, C)",
            "r = Polygon(C, B, A)",
            "s = Segment(A, C)",
            "f(x) = x^2",
            DRAWN[0],
            DRAWN[3],
            DRAWN[5],
            "other = BarChart({3, 4}, {2, 4}, 1)",
            "plain = BarChart({5, 6}, {2, 4}, 1)",
        ],
    );
    let styled = ["q".to_owned(), "other".to_owned()];
    for (field, raw) in [
        (Color, "#C80A14"),
        (FillOpacity, "50"),
        (FillType, "1"),
        (HatchAngle, "30"),
        (HatchDistance, "20"),
    ] {
        wb.edit_property(&styled, field, raw, None).unwrap();
    }
    let s = ["s".to_owned()];
    wb.edit_property(&s, Color, "#008000", None).unwrap();
    wb.edit_property(&s, ShowLabel, "false", None).unwrap();
    let copies = [
        ("bars", "q"),
        ("area", "q"),
        ("hist", "s"),
        ("r", "other"),
        ("plain", "area"),
    ];
    for (target, source) in copies {
        let [target, source] = [target, source].map(|name| wb.construction().id(name).unwrap());
        wb.copy_visual_style(source, target);
        wb.finish_style_edits();
    }
    for (target, _) in copies {
        assert_eq!(look(&wb, target), look(&recorded, target), "{target}");
        for field in [ShowLabel, LabelMode, LineType, LineOpacity, Layer, Tooltip] {
            assert_eq!(
                value(&wb, target, field),
                value(&recorded, target, field),
                "{target} {field:?}"
            );
        }
    }
    assert_eq!(look(&recorded, "plain")[..3], ["#C80A14", "50", "1"]);
    assert_eq!(look(&recorded, "hist")[..3], ["#008000", "10", "0"]);
}

/// `bars` and `q` have no look but the one of their file.
#[test]
fn copy_visual_style_takes_the_hatch_of_a_file() {
    let mut wb = recorded(2);
    run(
        &mut wb,
        &[
            "chart = BarChart({1, 2}, {2, 4}, 1)",
            "region = Polygon(A, B, C)",
        ],
    );
    for (source, target) in [("bars", "chart"), ("q", "region"), ("bars", "region")] {
        let ids = [source, target].map(|name| wb.construction().id(name).unwrap());
        wb.copy_visual_style(ids[0], ids[1]);
        wb.finish_style_edits();
        assert_eq!(
            look(&wb, target),
            ["#C80A14", "50", "1", "30", "20"],
            "{source} {target}"
        );
        assert!(wb.undo());
    }
}

/// `setColorVisualStyle` sets the angle and the distance whatever hatch the
/// target has.
#[test]
fn copy_visual_style_replaces_a_hatch_of_a_file() {
    for (source, target) in [("q", "r"), ("bars", "r"), ("q", "bars")] {
        let mut wb = changed(2, |file| {
            let (before, element) = file.split_once(&format!("label=\"{target}\">")).unwrap();
            let hatch = [
                "hatchAngle=\"30\" hatchDistance=\"20\"",
                "hatchAngle=\"60\" hatchDistance=\"35\"",
            ];
            let element = element.replacen(hatch[0], hatch[1], 1);
            format!("{before}label=\"{target}\">{element}")
        });
        assert_eq!(look(&wb, target)[2..], ["1", "60", "35"], "{target}");
        let ids = [source, target].map(|name| wb.construction().id(name).unwrap());
        wb.copy_visual_style(ids[0], ids[1]);
        wb.finish_style_edits();
        for wb in [&wb, &reopened(&wb)] {
            assert_eq!(
                look(wb, target)[2..],
                ["1", "30", "20"],
                "{source} {target}"
            );
        }
        assert!(wb.undo());
        assert_eq!(look(&wb, target)[2..], ["1", "60", "35"], "{target}");
    }
}

/// `GlobalKeyDispatcher.setGeoProperties` and `setDefaultVisualStyles`.
#[test]
fn black_and_white_takes_the_colour_and_the_fill_of_a_chart() {
    let mut wb = drawn();
    wb.change_fonts_and_objects(16, true, false, &[]).unwrap();
    run(&mut wb, &["new = BarChart({1, 2}, {2, 4}, 1)"]);
    for name in DRAWN.map(label).into_iter().chain(["new"]) {
        assert_eq!(look(&wb, name)[..2], ["#000000", "0"], "{name}");
    }
}

#[test]
fn a_script_gives_a_chart_a_hatch_and_a_picture() {
    let picture = "$imageAsset(_66697273742e706e67, _89504e470d0a1a0a0000000d494844520000000c\
                   000000080802000000428689a60000001149444154789c63102c9f4910318c2a020079\
                   4a6c61e52114330000000049454e44ae426082)\n\
                   pic = $image(_66697273742e706e67, 1, false, true, _, screen(10, 40))\n";
    let mut wb = Workbench::default();
    wb.load_script(&format!("{picture}{}\n{}", DRAWN[0], DRAWN[3]))
        .unwrap();
    wb.set_scripts_allowed(true);
    wb.run_command("SetDecoration(bars, 1)").unwrap();
    wb.run_command("SetImage(hist, pic)").unwrap();
    for wb in [&reopened(&wb), &restored(&wb), &wb] {
        assert_eq!(value(wb, "bars", FillType), "1");
        let id = wb.construction().id("hist").unwrap();
        let fill = crate::fill::fill(wb.construction(), wb.saved_style("hist"), id).unwrap();
        assert_eq!(fill.pattern, crate::hatching::Pattern::Image);
        assert!(fill.image.is_some());
    }
    assert!(wb.undo());
    assert!(wb.undo());
    assert_eq!(value(&wb, "bars", FillType), "0");
}

fn copy(wb: &mut Workbench, target: &str, source: &str) {
    let ids = [source, target].map(|name| wb.construction().id(name).unwrap());
    wb.copy_visual_style(ids[0], ids[1]);
    wb.finish_style_edits();
}

/// What `different` finds of the objects named.
fn of(labels: &[&str], lines: Vec<String>) -> Vec<String> {
    let named = |line: &String| labels.contains(&line.split(' ').next().unwrap());
    lines.into_iter().filter(named).collect()
}

/// The numbers and the Boolean values of `saved-window-look-*`.
fn window_look() -> Workbench {
    let mut wb = Workbench::default();
    run(
        &mut wb,
        &[
            "show = true",
            "f(x) = x^2",
            "l: y = 2x",
            DRAWN[0],
            DRAWN[5],
            DRAWN[8],
            "n = 5",
            "d = n + 1",
            "b = true",
            "c = n > 1",
        ],
    );
    wb
}

#[test]
fn the_window_offers_a_drawn_number_all_it_has() {
    let mut wb = window_look();
    run(&mut wb, &[DRAWN[4]]);
    let offered = |label: &str, fields: &[Field]| -> Vec<bool> {
        let id = wb.construction().id(label).unwrap();
        let dialog = Dialog::open(&wb, [id]).unwrap().fields;
        fields.iter().map(|field| dialog.contains(field)).collect()
    };
    let common = [Caption, Selectable];
    let drawable = [ShowLabel, LabelMode, Layer, Tooltip];
    let shown = [
        Condition,
        Thickness,
        LineType,
        LineOpacity,
        DynamicRed,
        DynamicSpace,
    ];
    for name in ["bars", "area", "slope", "box"] {
        for fields in [&common[..], &drawable, &shown] {
            assert!(!offered(name, fields).contains(&false), "{name}");
        }
        // `ShowObjectModel`: a box plot is locked
        assert_eq!(offered(name, &[Visible]), [name != "box"], "{name}");
        assert_eq!(offered(name, &[SliderMin, Animating]), [false; 2], "{name}");
    }
    // `GeoNumeric.isDrawable`: a number typed as such
    assert_eq!(offered("n", &drawable), [true; 4]);
    assert_eq!(offered("d", &drawable), [false; 4]);
    assert_eq!(offered("c", &drawable), [false, false, true, true]);
    for name in ["n", "d", "c"] {
        assert_eq!(offered(name, &common), [true; 2], "{name}");
        assert_eq!(offered(name, &shown), [false; 6], "{name}");
        assert_eq!(offered(name, &[Visible]), [false], "{name}");
    }
}

#[test]
fn the_window_sets_on_a_drawn_number_what_a_file_holds() {
    let mut wb = window_look();
    let mut set = |label: &str, fields: &[(Field, &str)]| {
        for &(field, raw) in fields {
            wb.edit_property(&[label.to_owned()], field, raw, None)
                .unwrap_or_else(|e| panic!("{label} {field:?}: {e:?}"));
        }
    };
    for (label, thickness, layer, tooltip) in [
        ("bars", "3", "2", "1"),
        ("area", "4", "3", "2"),
        ("slope", "5", "4", "3"),
    ] {
        let line = value(&opened("saved-window-look-001"), label, LineType);
        set(
            label,
            &[
                (LineType, &line),
                (Thickness, thickness),
                (LineOpacity, "39"),
                (Layer, layer),
                (ShowLabel, "true"),
                (LabelMode, "3"),
                (Caption, "Shown"),
                (Selectable, "false"),
                (Tooltip, tooltip),
                (DynamicRed, "0.25"),
                (DynamicGreen, "0.5"),
                (DynamicBlue, "0.75"),
                (DynamicAlpha, "0.5"),
                (DynamicSpace, "1"),
                (InSecondView, "true"),
                (InFirstView, "true"),
                (Condition, "show"),
            ],
        );
    }
    let plain = [(Selectable, "false")];
    set("n", &[(Caption, "Plain"), (Tooltip, "2"), plain[0]]);
    set("d", &[(Caption, "Computed"), plain[0]]);
    set(
        "b",
        &[
            (Layer, "3"),
            (LabelMode, "3"),
            (Caption, "Box"),
            (Tooltip, "2"),
            plain[0],
        ],
    );
    set(
        "c",
        &[
            (Layer, "3"),
            (Caption, "Compared"),
            (Tooltip, "2"),
            plain[0],
        ],
    );
    let there = opened("saved-window-look-001");
    let looks = |wb: &Workbench| {
        let names = ["bars", "area", "slope", "n", "d", "b", "c"];
        let mut lines = of(&names, different(wb, &there, true));
        // GeoGebra writes the opacity that the fourth channel gives now, and
        // fixes the box of a value
        let other = [" FillOpacity ", "b CheckboxFixed "];
        lines.retain(|line| !other.iter().any(|of| line.contains(of)));
        lines
    };
    for wb in [&wb, &reopened(&wb), &restored(&wb)] {
        assert_eq!(looks(wb), NOTHING);
    }
}

#[test]
fn a_chart_hidden_in_the_window_is_one_step_and_is_saved() {
    let names = ["bars", "area", "slope"];
    let shown = |wb: &Workbench| names.map(|name| value(wb, name, Visible));
    let mut wb = window_look();
    let labels = names.map(str::to_owned);
    wb.edit_property(&labels, Visible, "false", None).unwrap();
    assert_eq!(shown(&wb), ["false"; 3]);
    for wb in [&reopened(&wb), &opened("saved-window-look-002")] {
        assert_eq!(shown(wb), ["false"; 3]);
    }
    assert!(wb.undo());
    assert_eq!(shown(&wb), ["true"; 3]);
    assert!(wb.redo());
    assert_eq!(shown(&wb), ["false"; 3]);
    assert_eq!(shown(&restored(&wb)), ["false"; 3]);
}

/// In `saved-template-016` GeoGebra typed `u2` after a template whose numbers
/// have lines of 12.
#[test]
fn a_new_chart_takes_the_lines_of_the_default_numbers() {
    let mut wb = opened("saved-template-019");
    wb.apply_template(&opened("saved-template-001"), &[]);
    run(&mut wb, &["u2 = BarChart({1, 2}, {2, 4}, 1)"]);
    let there = opened("saved-template-016");
    for field in [
        Thickness,
        LineType,
        LineOpacity,
        ShowLabel,
        LabelMode,
        Layer,
    ] {
        assert_eq!(
            value(&wb, "u2", field),
            value(&there, "u2", field),
            "{field:?}"
        );
    }
}

fn picture(wb: &Workbench, label: &str) -> Option<String> {
    let c = wb.construction();
    let image = crate::fill::image(c, wb.saved_style(label), c.id(label).unwrap())?;
    Some(format!("{image:?}"))
}

/// Whether the recorded file names a picture as the fill of `label`.
fn names_a_picture(file: &str, label: &str) -> bool {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let xml = std::fs::read_to_string(format!("{dir}/{file}.xml")).unwrap();
    let element = format!("label=\"{label}\">");
    let of = |part: &str| part.contains(&element) && part.contains(" image=\"");
    xml.split("<element ").skip(1).any(of)
}

/// The objects of `saved-copy-look-*` before a style was copied.
fn copy_look() -> Workbench {
    let mut wb = Workbench::default();
    run(&mut wb, &["A = (0, 0)", "B = (4, 0)", "C = (0, 4)"]);
    for name in ["q", "r", "s", "t", "u", "v"] {
        run(&mut wb, &[&format!("{name} = Polygon(A, B, C)")]);
    }
    let tile = include_bytes!("../../../../tools/ggb-harness/cases/editor_tools/fixture.png");
    wb.set_fill_image(&["q".to_owned()], 0, tile.to_vec())
        .unwrap();
    wb
}

#[test]
fn copy_visual_style_takes_a_picture_along() {
    let there = opened("saved-copy-look-001");
    let mut wb = copy_look();
    run(&mut wb, &["bars = BarChart({1, 2}, {2, 4}, 1)"]);
    let q = ["q".to_owned()];
    wb.edit_property(&q, FillOpacity, "50", None).unwrap();
    wb.edit_property(&q, Layer, "4", None).unwrap();
    let before = picture(&wb, "q");
    assert!(before.is_some());
    let image = FillStyle::IMAGE.to_string();
    for target in ["r", "bars"] {
        let depth = wb.undo_depth().0;
        copy(&mut wb, target, "q");
        assert_eq!(wb.undo_depth().0, depth + 1, "{target}");
        for wb in [&wb, &reopened(&wb), &restored(&wb)] {
            assert!(picture(wb, target).is_some(), "{target}");
            assert_eq!(value(wb, target, FillType), image, "{target}");
            for field in [FillOpacity, Layer, Color] {
                let recorded = value(&there, target, field);
                assert_eq!(value(wb, target, field), recorded, "{target} {field:?}");
            }
        }
        assert_eq!(picture(&wb, target), before, "{target}");
        assert!(names_a_picture("saved-copy-look-001", target), "{target}");
        assert!(wb.undo());
        assert_eq!(picture(&wb, target), None, "{target}");
        assert!(wb.redo());
        assert_eq!(picture(&wb, target), before, "{target}");
    }
    // the copy does not depend on its source
    run(&mut wb, &["Delete(q)"]);
    assert!(wb.construction().id("q").is_none());
    for wb in [&reopened(&wb), &restored(&wb), &wb] {
        assert!(picture(wb, "r").is_some());
        assert!(picture(wb, "bars").is_some());
    }
}

/// The picture takes the place of another one and of a symbol, and goes with
/// the style of an object that has none.
#[test]
fn copy_visual_style_replaces_the_picture_of_a_file() {
    let mut made = copy_look();
    let other = include_bytes!("../../../geo-app/tests/fixtures/gif/reference-0.png");
    made.set_fill_image(&["s".to_owned()], 0, other.to_vec())
        .unwrap();
    let symbols = crate::hatching::Pattern::Symbols.code().to_string();
    made.edit_property(&["t".to_owned()], FillType, &symbols, None)
        .unwrap();
    let mut wb = reopened(&made);
    let [q, s, t] = ["q", "s", "t"].map(|name| picture(&wb, name));
    assert!(q.is_some() && s.is_some() && q != s && t.is_none());
    for target in ["s", "t", "r"] {
        copy(&mut wb, target, "q");
        assert_eq!(picture(&wb, target), q, "{target}");
        assert!(picture(&reopened(&wb), target).is_some(), "{target}");
        assert!(names_a_picture("saved-copy-look-002", target), "{target}");
        assert_eq!(value(&wb, target, FillType), FillStyle::IMAGE.to_string());
    }
    // read in the source: `setImageFileName` of no name
    copy(&mut wb, "q", "u");
    for wb in [&wb, &reopened(&wb)] {
        assert_eq!(value(wb, "q", FillType), "0");
        assert_eq!(picture(wb, "q"), None);
    }
}

/// A file and a script hold any angle and any distance. GeoGebra copies both
/// as they are and leaves the inverse filling of the target.
#[test]
fn copy_visual_style_takes_a_hatch_beyond_the_window() {
    let mut wb = opened("saved-copy-look-001");
    let look = |wb: &Workbench, label: &str| {
        let id = wb.construction().id(label).unwrap();
        let fill = crate::fill::fill(wb.construction(), wb.saved_style(label), id).unwrap();
        (fill.pattern, fill.angle, fill.distance, fill.inverse)
    };
    let source = look(&wb, "s");
    assert_eq!((source.1, source.2), (200, 80));
    let inverted = ["r".to_owned()];
    wb.edit_property(&inverted, FillInverse, "true", None)
        .unwrap();
    for (recorded, target) in [("t", "r"), ("plain", "bars")] {
        let want = look(&wb, recorded);
        copy(&mut wb, target, "s");
        for wb in [&wb, &reopened(&wb), &restored(&wb)] {
            assert_eq!(look(wb, target), want, "{target}");
        }
    }
}

/// `GeoElement.isColorSet`: the colour a template gives to a number is not
/// written, the one chosen for it is.
#[test]
fn a_number_is_saved_with_the_colour_chosen_for_it() {
    let there = opened("saved-copy-look-004");
    let mut wb = Workbench::default();
    run(
        &mut wb,
        &["a = Slider(0, 5)", "b = Slider(0, 5)", "d = Slider(0, 5)"],
    );
    run(&mut wb, &["w = 30°", "v = 40°"]);
    let styled = ["a", "d", "w", "v"].map(str::to_owned);
    wb.apply_template(&opened("saved-template-001"), &styled);
    let given = value(&wb, "a", Color);
    assert_eq!(given, "#0A6E3C");
    let chosen = ["d".to_owned(), "v".to_owned()];
    wb.edit_property(&chosen, Color, "#0A141E", None).unwrap();
    copy(&mut wb, "b", "a");
    assert_eq!(value(&wb, "b", Color), given);
    for name in ["a", "b", "d", "w", "v"] {
        let recorded = value(&there, name, Color);
        for wb in [&reopened(&wb), &reopened(&restored(&wb))] {
            assert_eq!(value(wb, name, Color), recorded, "{name}");
        }
    }
    // the open document keeps what it shows
    assert_eq!(value(&restored(&wb), "a", Color), given);
    // the same colour chosen, and one that a script gives
    let same = ["d".to_owned(), "w".to_owned()];
    wb.edit_property(&same, Color, &given, None).unwrap();
    assert_eq!(value(&reopened(&wb), "d", Color), given);
    assert_eq!(value(&reopened(&wb), "w", Color), given);
    wb.set_scripts_allowed(true);
    wb.run_command("SetColor(a, \"Red\")").unwrap();
    assert_eq!(value(&reopened(&wb), "a", Color), "#FF0000");
    // The inherited foreground and the dynamic channel are
    // independent. A snapshot holds the channel. The file names
    // it once the user chooses the foreground (saved-copy-look-004).
    let channel = ["b".to_owned()];
    wb.edit_property(&channel, DynamicRed, "1", None).unwrap();
    assert_eq!(value(&wb, "b", DynamicRed), "1");
    assert_eq!(value(&restored(&wb), "b", DynamicRed), "1");
    assert_eq!(
        value(&reopened(&wb), "b", DynamicRed),
        value(&there, "h", DynamicRed)
    );
    wb.edit_property(&channel, Color, &given, None).unwrap();
    assert_eq!(value(&reopened(&wb), "b", DynamicRed), "1");
}

/// The files of `geo-golden/tests/options`: a typed number has the label mode
/// that labels switched off give it, and no layer.
#[test]
fn a_plain_number_takes_no_layer_from_the_defaults() {
    for (algebra, mode) in [(true, "1"), (false, "2")] {
        let mut wb = Workbench::default();
        wb.set_algebra_shown(algebra);
        run(&mut wb, &["A = (1, 2)"]);
        wb.edit_property(&["A".to_owned()], Layer, "3", None)
            .unwrap();
        run(
            &mut wb,
            &["n = 5", "m = 2 * 3", "bars = BarChart({1, 2}, {2, 4}, 1)"],
        );
        let journal = wb.snapshot_text();
        let has = |entry: &str| journal.contains(entry);
        assert!(!has("$drawingStyle(_6e,"), "{journal}");
        assert!(!has("$drawingStyle(_6d,"), "{journal}");
        assert_eq!(value(&wb, "n", LabelMode), mode);
        assert_eq!(has("$objectAppearance(_6e,"), !algebra, "{journal}");
        assert!(!has("$objectAppearance(_6d,"), "{journal}");
        // the chart is drawn, on the topmost layer in use
        assert!(has("$drawingStyle(_62617273, 3,"), "{journal}");
    }
}
