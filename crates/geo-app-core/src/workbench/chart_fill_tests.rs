//! The colour and the fill of the numbers that are drawn, charts and areas,
//! against the files `saved-chart-defaults-*` records.
//!
//! The fixtures use GeoGebra Desktop 112919f. A chart or area is a
//! GeoNumeric with a drawing. A new drawing takes the polygon colour,
//! then the numeric line and label settings. The two window recordings
//! `saved-window-look-001` and `-002` cover the panels. The
//! `saved-copy-look` cases cover Copy Visual Style. Numeric colours
//! are written only after a base colour has been chosen (the
//! `saved-new-look` cases, including the first slider drawing in -008).
//!
//! Applying a template or resetting defaults clears isDrawable.
//! The value still updates, but the object loses its drawing, including
//! hit targets and SVG bounds. Desktop writes neither show nor line
//! style and rebuilds the drawing on file read and checkpoint restore.
//! See `saved-template-016` (BarChart), `-018` (Slope) and
//! `GeoNumeric.setAllVisualPropertiesExceptEuclidianVisible`.
//! A pie chart is a separate kind (`saved-template-006`).
//!
//! The two renderers also share the dot widths and order recorded in
//! `saved-drawall-007`, `-008` and `saved-chart-pixels-010`.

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
fn the_numeric_fill_default_and_an_explicit_fill_have_different_precision() {
    // Desktop 112919f. ConstructionDefaults.DEFAULT_NUMBER_ALPHA is
    // widened on creation. A value set by SetFilling stays a double
    // until the construction is read again.
    fn check(wb: &Workbench, alpha: f64) {
        let c = wb.construction();
        for line in DRAWN {
            let name = label(line);
            let id = c.id(name).unwrap();
            assert_eq!(
                crate::fill::opacity(c, wb.saved_style(name), id),
                alpha,
                "{name}"
            );
        }
    }
    let mut wb = drawn();
    check(&wb, f64::from(0.1_f32));
    check(&reopened(&wb), f64::from(0.1_f32));
    for line in DRAWN {
        wb.run_line(&format!("SetFilling({},0.333)", label(line)))
            .unwrap();
    }
    check(&wb, 0.333);
    check(&reopened(&wb), f64::from(0.333_f32));
}

/// CopyPasteD reads a temporary numeric element. It has no drawing
/// until the construction is read again, even if the source had one.
#[test]
fn pasting_or_inserting_a_drawn_number_reads_only_its_written_style() {
    for line in DRAWN {
        let name = label(line);
        for reset in [false, true] {
            for hidden in [false, true] {
                let mut from = Workbench::default();
                run(&mut from, &["f(x)=x^2", "g(x)=2x", "l:y=2x", line]);
                let id = from.construction().id(name).unwrap();
                from.set_style(id, Layer, "4");
                if hidden {
                    from.toggle_visible(id);
                }
                let names = [name.to_owned()];
                if reset {
                    from.apply_defaults(&names).unwrap();
                }
                let locked = name == "box" && !reset;
                assert_eq!(from.fixed(id), locked, "{name} reset={reset}");
                let val = from.construction().value(id);
                for mode in ["paste", "insert", "overwrite"] {
                    let mut to = Workbench::default();
                    run(&mut to, &["D=(8,0)", "SetLayer(D,2)"]);
                    if mode == "paste" {
                        let clip = from.copy_objects(&names).unwrap();
                        if locked {
                            assert!(clip.is_none());
                            continue;
                        }
                        to.paste_objects(&mut clip.unwrap()).unwrap();
                    } else {
                        let mut clip = from.copy_for_insert().unwrap().unwrap();
                        to.insert_objects(&mut clip, mode == "overwrite").unwrap();
                    }
                    let c = to.construction();
                    let copy = c.id(name).unwrap();
                    assert_eq!(c.value(copy), val);
                    assert!(c.number_off_drawing(copy), "{line} {mode} reset={reset}");
                    assert!(!to.is_euclidian_visible(copy));
                    assert_eq!(to.show_flag(copy), reset || !hidden);
                    assert_eq!(to.fixed(copy), locked);
                    assert_eq!(value(&to, name, Layer), if reset { "2" } else { "4" });
                    assert_eq!(
                        value(&to, name, Color),
                        if reset { "#1C1C1F" } else { "#993300" }
                    );
                    assert!(to.undo());
                    assert!(to.construction().id(name).is_none());
                    assert!(to.redo());
                    let back = to.construction().id(name).unwrap();
                    assert!(to.is_euclidian_visible(back));
                    assert_eq!(to.fixed(back), name == "box");
                    assert_eq!(value(&to, name, Color), "#993300");
                    assert_eq!(value(&to, name, Layer), if reset { "2" } else { "4" });
                    assert_eq!(from.show_flag(id), !hidden);
                    assert_eq!(from.construction().number_off_drawing(id), reset);
                }
            }
        }
    }
}

#[test]
fn a_mixed_paste_reads_layers_in_construction_order_and_keeps_selection_allowed() {
    for point_first in [true, false] {
        for colour in [false, true] {
            let mut from = Workbench::default();
            let point = "P = (0,0)";
            let chart = DRAWN[0];
            let lines = if point_first {
                [point, chart]
            } else {
                [chart, point]
            };
            run(&mut from, &lines);
            run(&mut from, &["SetLayer(P,7)", "SetLayer(bars,4)"]);
            from.apply_defaults(&["bars".into()]).unwrap();
            let id = from.construction().id("bars").unwrap();
            if colour {
                from.set_style(id, Color, "#1B5FD2");
            }
            from.set_style(id, Selectable, "false");
            from.set_style(id, LabelMode, "2");
            from.set_style(id, Tooltip, "1");
            for insert in [true, false] {
                let mut to = Workbench::default();
                run(&mut to, &["D=(8,0)", "SetLayer(D,2)"]);
                if insert {
                    let mut clip = from.copy_for_insert().unwrap().unwrap();
                    to.insert_objects(&mut clip, false).unwrap();
                } else {
                    let mut clip = from
                        .copy_objects(&["P".into(), "bars".into()])
                        .unwrap()
                        .unwrap();
                    to.paste_objects(&mut clip).unwrap();
                }
                let check = |wb: &Workbench, layer: &str| {
                    let at = format!("point_first={point_first} colour={colour} insert={insert}");
                    assert_eq!(value(wb, "bars", Layer), layer, "{at}");
                    assert_eq!(value(wb, "bars", Selectable), "false", "{at}");
                    assert_eq!(value(wb, "bars", LabelMode), "1", "{at}");
                    assert_eq!(value(wb, "bars", Tooltip), "0", "{at}");
                };
                check(&to, if point_first { "7" } else { "2" });
                assert!(to.undo());
                assert!(to.redo());
                check(&to, "7");
            }
        }
    }
}

#[test]
fn a_box_plot_lock_blocks_selection_but_not_a_copied_dependency() {
    let mut from = Workbench::default();
    run(&mut from, &[DRAWN[4], "d=2*box"]);
    for labels in [vec!["d".into()], vec!["d".into(), "box".into()]] {
        let mut to = Workbench::default();
        let mut clip = from.copy_objects(&labels).unwrap().unwrap();
        to.paste_objects(&mut clip).unwrap();
        let c = to.construction();
        let id = c.id("box").unwrap();
        assert_eq!(c.value(c.id("d").unwrap()), geo_kernel::Value::Number(4.));
        assert!(to.fixed(id));
        assert!(!to.show_flag(id));
        assert!(c.number_off_drawing(id));
    }
    let names = ["box".to_owned()];
    from.edit_property(&names, Fixed, "false", None).unwrap();
    let mut clip = from.copy_objects(&names).unwrap().unwrap();
    let mut to = Workbench::default();
    to.paste_objects(&mut clip).unwrap();
    assert_eq!(value(&to, "box", Fixed), "false");
    assert_eq!(value(&reopened(&to), "box", Fixed), "true");
    assert!(to.undo());
    assert!(to.redo());
    assert_eq!(value(&to, "box", Fixed), "true");
}

#[test]
fn a_second_copy_reads_the_numeric_element_left_by_the_first_paste() {
    let mut from = Workbench::default();
    run(&mut from, &[DRAWN[0], "SetLayer(bars,4)"]);
    from.toggle_visible(from.construction().id("bars").unwrap());
    let names = ["bars".to_owned()];
    for layer in ["2", "3"] {
        let mut clip = from.copy_objects(&names).unwrap().unwrap();
        let mut to = Workbench::default();
        run(&mut to, &["D=(8,0)", &format!("SetLayer(D,{layer})")]);
        to.paste_objects(&mut clip).unwrap();
        let id = to.construction().id("bars").unwrap();
        assert!(to.construction().number_off_drawing(id));
        assert_eq!(to.show_flag(id), layer == "3");
        assert_eq!(
            value(&to, "bars", Layer),
            if layer == "2" { "4" } else { "3" }
        );
        assert_eq!(value(&to, "bars", Color), "#993300");
        from = to;
    }
}

#[test]
fn an_explicit_colour_survives_a_paste_but_an_unwritten_line_does_not() {
    for reset in [false, true] {
        let mut wb = drawn();
        let labels = ["bars".to_owned()];
        let id = wb.construction().id("bars").unwrap();
        wb.toggle_visible(id);
        wb.set_style(id, Layer, "4");
        if reset {
            wb.apply_defaults(&labels).unwrap();
        }
        wb.set_style(id, Color, "#1B5FD2");
        wb.set_style(id, ShowLabel, "false");
        wb.set_style(id, Thickness, "9");
        wb.set_look(id, |style| style.fill_opacity = Some(0.333));
        let mut clip = wb.copy_objects(&labels).unwrap().unwrap();
        let copied = wb.paste_objects(&mut clip).unwrap();
        let name = &copied[0];
        let copy = wb.construction().id(name).unwrap();
        assert!(!wb.show_flag(wb.construction().id("bars").unwrap()));
        assert_eq!(value(&wb, name, Color), "#1B5FD2");
        assert_eq!(value(&wb, name, Layer), "4");
        assert_eq!(value(&wb, name, Thickness), if reset { "4" } else { "9" });
        assert_eq!(value(&wb, name, ShowLabel), reset.to_string());
        assert_eq!(wb.show_flag(copy), reset);
        assert!(wb.construction().number_off_drawing(copy));
        let alpha = |book: &Workbench| {
            let c = book.construction();
            crate::fill::opacity(c, book.saved_style(name), c.id(name).unwrap())
        };
        assert_eq!(alpha(&wb), f64::from(0.333_f32));
        assert!(wb.undo());
        assert!(wb.redo());
        let copy = wb.construction().id(name).unwrap();
        assert!(wb.is_euclidian_visible(copy));
        assert_eq!(value(&wb, name, Thickness), "4");
        assert_eq!(value(&wb, name, ShowLabel), "true");
        assert_eq!(value(&wb, name, Color), "#1B5FD2");
        assert_eq!(alpha(&wb), f64::from(0.333_f32));
    }
}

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

/// Only the visual fields supplied by the numeric default change.
/// The algorithm still computes its value.
#[test]
fn applied_default_styles_change_the_visibility_of_charts_and_areas() {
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
        let mut expected = all(&wb);
        let update = |rows: &mut Vec<Vec<String>>, first: usize| {
            for (i, row) in rows.iter_mut().enumerate() {
                let colour = if turn {
                    defaults::AUTO_COLORS[(first + i) % defaults::AUTO_COLORS.len()]
                } else {
                    "#008000"
                };
                for (field, raw) in [
                    (Visible, "false"),
                    (Fixed, "false"),
                    (ShowLabel, "false"),
                    (LabelMode, "2"),
                    (Color, colour),
                    (FillOpacity, "10"),
                    (Thickness, "18"),
                    (LineOpacity, "20"),
                    (Tooltip, "1"),
                ] {
                    let at = Field::ALL.iter().position(|&f| f == field).unwrap();
                    row[at] = raw.to_owned();
                }
            }
        };
        let mut template = Workbench::default();
        for wb in [&mut wb, &mut template] {
            for (field, raw) in styles {
                assert!(wb.set_default(defaults::NUMBER, field, raw).is_ok() || field == Tooltip);
            }
            wb.set_default_auto_color(defaults::NUMBER, turn);
        }
        let check = |rows: Vec<Vec<String>>, expected: &[Vec<String>]| {
            for (name, (actual, expected)) in names.iter().zip(rows.iter().zip(expected)) {
                for (field, (a, b)) in Field::ALL.iter().zip(actual.iter().zip(expected)) {
                    assert_eq!(a, b, "{name} {field:?} turn={turn}");
                }
            }
        };
        update(&mut expected, wb.auto_color);
        wb.apply_defaults(&names).unwrap();
        check(all(&wb), &expected);
        // Template application assigns colours to the default objects
        // before it visits the selection. Surfaces use a separate palette.
        let consumed = template
            .defaults
            .styles()
            .filter(|s| s.kind != defaults::FUNCTION_NVAR && defaults::auto_color(s))
            .count();
        let first = (wb.auto_color + consumed) % defaults::AUTO_COLORS.len();
        update(&mut expected, first);
        wb.apply_template(&template, &names);
        let selected = if turn { names.len() } else { 0 };
        assert_eq!(
            wb.auto_color,
            (first + selected) % defaults::AUTO_COLORS.len()
        );
        check(all(&wb), &expected);
    }
}

/// Desktop 112919f. A reset keeps advanced properties and a template
/// clears them. A fresh reader creates the missing drawing with its
/// own settings. The input file supplies the explicit colour, if any.
#[test]
fn the_number_style_lasts_until_the_chart_draws_again() {
    let labels = ["bars".to_owned(), "area".to_owned(), "slope".to_owned()];
    let fields = [
        Color,
        Thickness,
        LineOpacity,
        Layer,
        ShowLabel,
        FillOpacity,
        LabelMode,
        Tooltip,
        DynamicRed,
    ];
    for reset in [true, false] {
        let mut wb = Workbench::default();
        let mut template = Workbench::default();
        run(
            &mut wb,
            &[
                "n = 2",
                "f(x) = n*x",
                "l: y = n x",
                "A = (0,0)",
                "bars = BarChart({1,2},{n,4},1)",
                "area = Integral(f,0,1)",
                "slope = Slope(l)",
            ],
        );
        for name in &labels {
            wb.run_line(&format!(r##"SetColor({name},"#0A6E3C")"##))
                .unwrap();
            wb.run_line(&format!("SetDynamicColor({name},n/10,0.25,0.75)"))
                .unwrap();
        }
        for (f, v) in [
            (Thickness, "9"),
            (LineOpacity, "50"),
            (Layer, "3"),
            (ShowLabel, "false"),
            (FillOpacity, "70"),
        ] {
            wb.edit_property(&labels, f, v, None).unwrap();
        }
        wb.edit_property(&["A".into()], Layer, "6", None).unwrap();
        for book in [&mut wb, &mut template] {
            for (f, v) in [
                (Color, "#008000"),
                (Thickness, "3.5"),
                (LineOpacity, "20"),
                (ShowLabel, "false"),
                (LabelMode, "2"),
                (Tooltip, "1"),
            ] {
                book.set_default(defaults::NUMBER, f, v).unwrap();
            }
        }
        if reset {
            wb.apply_defaults(&labels).unwrap();
        } else {
            wb.apply_template(&template, &labels);
        }
        wb.run_line("SetValue(n,3)").unwrap();
        let state = |book: &Workbench, name: &str| fields.map(|f| value(book, name, f));
        let read = reopened(&wb);
        let mut edited = restored(&wb);
        for name in &labels {
            edited
                .run_line(&format!(r##"SetColor({name},"#ABCDEF")"##))
                .unwrap();
        }
        let explicit = reopened(&edited);
        for name in &labels {
            let channel = if reset { "n/10" } else { "" };
            let layer = if reset { "3" } else { "6" };
            assert_eq!(
                state(&wb, name),
                ["#008000", "7", "20", layer, "false", "10", "2", "1", channel]
            );
            for (book, colour) in [(&read, "#993300"), (&explicit, "#ABCDEF")] {
                let channel = if reset && colour == "#ABCDEF" {
                    "n / 10"
                } else {
                    ""
                };
                assert_eq!(
                    state(book, name),
                    [colour, "4", "100", "6", "true", "10", "1", "0", channel],
                    "{name} reset={reset}"
                );
            }
        }
        let rebuilt = |book: &Workbench| {
            for name in &labels {
                assert_eq!(
                    state(book, name),
                    ["#993300", "7", "100", "6", "false", "10", "2", "1", ""],
                    "{name} reset={reset}"
                );
                assert!(book.is_euclidian_visible(book.construction.id(name).unwrap()));
            }
        };
        assert!(wb.undo());
        rebuilt(&wb);
        assert!(wb.redo());
        rebuilt(&wb);
        wb.apply_defaults(&labels).unwrap();
        wb.reload_current_ggb().unwrap();
        rebuilt(&wb);
    }
}

/// The dialog shows a whole percentage but the numeric default can
/// come from a file and is copied with its original precision.
#[test]
fn a_number_takes_the_unrounded_alpha_before_losing_its_drawing() {
    for reset in [true, false] {
        let mut wb = drawn();
        let mut template = Workbench::default();
        for book in [&mut wb, &mut template] {
            assert!(Arc::make_mut(&mut book.defaults).set(
                defaults::NUMBER,
                "objColor",
                "alpha",
                "0.333".into()
            ));
        }
        let labels = ["bars".to_owned()];
        if reset {
            wb.apply_defaults(&labels).unwrap();
        } else {
            wb.apply_template(&template, &labels);
        }
        let opacity = |book: &Workbench| {
            let c = book.construction();
            crate::fill::opacity(c, book.saved_style("bars"), c.id("bars").unwrap())
        };
        assert_eq!(opacity(&wb), 0.333, "reset={reset}");
        wb.run_line(r##"SetColor(bars,"#008000")"##).unwrap();
        let archive = wb.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&archive).unwrap();
        let (_, part) = xml.split_once(r#"label="bars">"#).unwrap();
        let (body, _) = part.split_once("</element>").unwrap();
        assert!(body.contains(r#"alpha="0.333""#), "{body}");
        assert!(wb.undo());
        assert_eq!(opacity(&wb), 0.333);
        assert!(wb.redo());
        let from_xml = f64::from(0.333_f32);
        assert_eq!(opacity(&wb), from_xml);
        assert_eq!(opacity(&reopened(&wb)), from_xml);
    }
}

/// GeoNumeric writes selectionAllowed even when it has no drawing.
/// The other settings take the opening defaults unless supplied in XML.
#[test]
fn rebuilding_a_chart_keeps_the_visual_tags_present_in_the_file() {
    let mut wb = Workbench::default();
    run(&mut wb, &["A = (1,1)", DRAWN[0]]);
    wb.edit_property(&["A".into()], Layer, "6", None).unwrap();
    for (field, raw) in [
        (Color, "#008000"),
        (ShowLabel, "false"),
        (LabelMode, "2"),
        (Tooltip, "1"),
    ] {
        wb.set_default(defaults::NUMBER, field, raw).unwrap();
    }
    wb.apply_defaults(&["bars".into()]).unwrap();
    wb.run_line(r##"SetColor(bars,"#008000")"##).unwrap();
    let id = wb.construction.id("bars").unwrap();
    for (field, raw) in [
        (Layer, "5"),
        (ShowLabel, "true"),
        (LabelMode, "0"),
        (Tooltip, "2"),
        (Selectable, "false"),
    ] {
        wb.set_style(id, field, raw);
    }
    let fields = |book: &Workbench| {
        [Color, Layer, ShowLabel, LabelMode, Tooltip, Selectable].map(|f| value(book, "bars", f))
    };
    assert_eq!(fields(&wb), ["#008000", "5", "true", "0", "2", "false"]);
    let archive = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&archive).unwrap();
    let (_, part) = xml.split_once(r#"label="bars">"#).unwrap();
    let (body, _) = part.split_once("</element>").unwrap();
    assert!(
        body.contains(r#"<selectionAllowed val="false"/>"#),
        "{body}"
    );
    for tag in [
        "<layer",
        "<show",
        "<labelMode",
        "<tooltipMode",
        "<lineStyle",
    ] {
        assert!(!body.contains(tag), "{body}");
    }
    let expected = ["#008000", "6", "false", "2", "1", "false"];
    wb.run_line("P = (7,2)").unwrap();
    assert!(wb.undo());
    assert_eq!(fields(&wb), expected, "undo");
    wb.load_bytes(xml.as_bytes(), "untagged").unwrap();
    assert_eq!(fields(&wb), expected, "unmodified XML");
    let tagged = xml.replacen(
        r#"label="bars">"#,
        r#"label="bars"><layer val="5"/><labelMode val="0"/><tooltipMode val="2"/>"#,
        1,
    );
    wb.load_bytes(tagged.as_bytes(), "tagged").unwrap();
    assert_eq!(
        fields(&wb),
        ["#008000", "5", "false", "0", "2", "false"],
        "explicit XML"
    );
}

/// Even an unfiltered canvas cannot hit or export the drawing
/// GeoNumeric lost when the defaults were applied.
#[test]
fn a_box_plot_without_its_drawing_has_no_hit_or_svg_bounds() {
    use crate::hit::{hit, HitType, Reach};
    use crate::interact::ViewTransform;
    use geo_kernel::svg::{render, render_visible, View};
    let mut wb = Workbench::default();
    wb.run_line("box = BoxPlot(1,1,{1,2,3,4,5})").unwrap();
    let view = View {
        xmin: -2.,
        xmax: 10.,
        ymin: -3.,
        ymax: 5.,
    };
    let tr = ViewTransform::new(view, 600., 400.);
    let at = tr.world_to_screen(3., 1.);
    let state = |book: &Workbench| {
        let c = book.construction();
        let id = c.id("box").unwrap();
        let picked = hit(c, id, &tr, at, 3., &Reach::square(3.));
        let painted = render(c, view, 600, 400) != render_visible(c, view, 600, 400, |_| false);
        let fitted = View::fit(c) != View::fit_visible(c, |_| false);
        (picked, painted, fitted)
    };
    let drawn = (Some(HitType::Boundary), true, true);
    assert_eq!(state(&wb), drawn);
    wb.apply_defaults(&["box".into()]).unwrap();
    assert_eq!(state(&wb), (None, false, false));
    assert_eq!(state(&reopened(&wb)), drawn);
}

/// Desktop 112919f. A reset number can be the only object on
/// the highest layer. Only selectionAllowed survives in its XML.
#[test]
fn the_only_object_on_the_top_layer_returns_there_after_undo() {
    let mut wb = Workbench::default();
    run(&mut wb, &["n = 2", "bars = BarChart({1,2},{n,4},1)"]);
    for (field, raw) in [(ShowLabel, "false"), (LabelMode, "2"), (Tooltip, "1")] {
        wb.set_default(defaults::NUMBER, field, raw).unwrap();
    }
    assert!(Arc::make_mut(&mut wb.defaults).set(
        defaults::NUMBER,
        "objColor",
        "alpha",
        "0.333".into()
    ));
    let labels = ["bars".to_owned()];
    wb.edit_property(&labels, Layer, "5", None).unwrap();
    wb.apply_defaults(&labels).unwrap();
    let id = wb.construction.id("bars").unwrap();
    for (field, raw) in [(LabelMode, "0"), (Tooltip, "2"), (Selectable, "false")] {
        wb.set_style(id, field, raw);
    }
    let fields =
        |book: &Workbench| [Layer, LabelMode, Tooltip, Selectable].map(|f| value(book, "bars", f));
    assert_eq!(fields(&wb), ["5", "0", "2", "false"]);
    wb.run_line("SetValue(n,3)").unwrap();
    let check = |book: &Workbench, raw: f64| {
        let c = book.construction();
        let id = c.id("bars").unwrap();
        assert_eq!(fields(book), ["5", "2", "1", "false"]);
        assert!(book.is_euclidian_visible(id));
        assert_eq!(crate::fill::opacity(c, book.saved_style("bars"), id), raw);
    };
    assert!(wb.undo());
    check(&wb, 0.333);
    assert!(wb.redo());
    check(&wb, 0.333);
    wb.reload_current_ggb().unwrap();
    check(&wb, f64::from(0.333_f32));
}

#[test]
fn the_drawing_stays_off_when_the_number_is_redefined() {
    let mut wb = Workbench::default();
    run(
        &mut wb,
        &["n = 3", "f(x) = n*x", "bars = BarChart({1,2},{n,4},1)"],
    );
    wb.apply_defaults(&["bars".into()]).unwrap();
    for (rhs, value) in [
        ("BarChart({1,2},{3,5},1)", 8.),
        ("Integral(f,0,2)", 6.),
        ("n+4", 7.),
        ("BarChart({1,2},{n,1},2)", 8.),
    ] {
        wb.run_line(&format!("bars = {rhs}")).unwrap();
        let id = wb.construction.id("bars").unwrap();
        assert_eq!(
            wb.construction.value(id),
            geo_kernel::Value::Number(value),
            "{rhs}"
        );
        assert!(!wb.is_euclidian_visible(id), "{rhs}");
        let bytes = wb.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        let (_, rest) = xml
            .split_once(r#"<element type="numeric" label="bars""#)
            .unwrap();
        let (element, _) = rest.split_once("</element>").unwrap();
        assert!(
            !element.contains("<objColor ") && !element.contains("<show "),
            "{rhs} {element}"
        );
    }
    let book = reopened(&wb);
    assert!(book.is_euclidian_visible(book.construction.id("bars").unwrap()));
}

/// In Desktop a numeric default clears isDrawable without touching the
/// show flag. Saving then omits the visual tags. Rebuilding the algorithm
/// on a file read (including undo and redo) supplies its initial drawing.
#[test]
fn numeric_defaults_take_only_the_selected_drawings_off_the_view_until_reload() {
    let labels: Vec<_> = DRAWN.iter().map(|line| label(line).to_owned()).collect();
    for template in [false, true] {
        for hidden in [false, true] {
            let mut wb = drawn();
            wb.run_line("control = Integral(f,0,2)").unwrap();
            if hidden {
                // The box plot is fixed. Hide it via the view, as in the
                // reference, without unlocking any object in the selection.
                for name in &labels {
                    wb.toggle_visible(wb.construction().id(name).unwrap());
                }
            }
            let state = |book: &Workbench, name: &str| {
                let c = book.construction();
                let id = c.id(name).unwrap();
                (
                    book.is_euclidian_visible(id),
                    book.show_flag(id),
                    c.value(id),
                )
            };
            let initial: Vec<_> = labels.iter().map(|name| state(&wb, name)).collect();
            let control = state(&wb, "control");
            assert!(control.0);
            let check = |book: &Workbench, drawn: bool, flag: bool| {
                for (name, old) in labels.iter().zip(&initial) {
                    let actual = state(book, name);
                    assert_eq!(
                        actual,
                        (drawn, flag, old.2),
                        "{name} hidden={hidden}, template={template}"
                    );
                }
                assert_eq!(state(book, "control"), control);
            };
            check(&wb, !hidden, !hidden);
            if template {
                wb.apply_template(&Workbench::default(), &labels);
            } else {
                wb.apply_defaults(&labels).unwrap();
            }
            check(&wb, false, !hidden);
            check(&restored(&wb), false, !hidden);
            let data = wb.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&data).unwrap();
            for name in &labels {
                let header = format!(r#"<element type="numeric" label="{name}""#);
                let (_, rest) = xml.split_once(&header).unwrap();
                let (element, _) = rest.split_once("</element>").unwrap();
                assert!(element.contains("<value "), "{name} {element}");
                for tag in [
                    "<show ",
                    "<objColor ",
                    "<lineStyle ",
                    "<layer ",
                    "<labelMode ",
                ] {
                    assert!(!element.contains(tag), "{name} {tag} {element}");
                }
            }
            check(&reopened(&wb), true, true);
            assert!(wb.undo());
            check(&wb, !hidden, !hidden);
            assert!(wb.redo());
            check(&wb, true, true);
            wb.apply_defaults(&labels).unwrap();
            wb.run_line("Z = (3,4)").unwrap();
            check(&wb, false, true);
            assert!(wb.undo());
            check(&wb, true, true);
        }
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
