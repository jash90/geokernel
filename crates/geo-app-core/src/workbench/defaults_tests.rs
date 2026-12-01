use super::*;
use crate::defaults::{self, Labeling};
use crate::properties::Field;
use geo_import::options::Section;

fn with(lines: &[&str]) -> Workbench {
    let mut wb = Workbench::default();
    for line in lines {
        wb.run_line(line).unwrap();
    }
    wb
}

fn value(wb: &Workbench, label: &str, field: Field) -> String {
    wb.property_value(wb.construction().id(label).unwrap(), field)
}

#[test]
fn the_factory_styles_leave_the_journal_alone() {
    let wb = with(&[
        "A = (1, 2)",
        "B = (3, 4)",
        "s = Segment(A, B)",
        "f(x) = x^2",
    ]);
    let styled = wb
        .snapshot_text()
        .lines()
        .any(|line| line.contains("Appearance") || line.contains("DrawingStyle"));
    assert!(!styled, "{}", wb.snapshot_text());
}

#[test]
fn every_kind_of_the_dialog_has_values_in_the_factory_styles() {
    for &(kind, name) in defaults::KINDS {
        let style = geo_import::defaults::Defaults::factory()
            .style(kind)
            .unwrap_or_else(|| panic!("{name}"));
        for field in defaults::fields(kind) {
            // A label that follows the kind, and what a list or a
            // function of several variables leaves open.
            if matches!(
                field,
                Field::LabelMode | Field::AnimationSpeed | Field::ConicEquation
            ) {
                continue;
            }
            assert!(defaults::value(style, field).is_some(), "{name}: {field:?}");
        }
    }
}

#[test]
fn a_value_reads_back_as_it_was_set() {
    use crate::properties::Input;
    for &(kind, name) in defaults::KINDS {
        for field in defaults::fields(kind) {
            let raw = match field.input() {
                Input::Check => "true",
                Input::Choice(_) => "1",
                Input::Integer(..) | Input::Number(..) => "10",
                Input::Color => "#0A0B0C",
                Input::Text => "x",
            };
            let raw = if matches!(field, Field::PointSize | Field::PointStyle) {
                "7"
            } else {
                raw
            };
            let mut styles = geo_import::defaults::Defaults::default();
            assert!(
                defaults::set(&mut styles, kind, field, raw),
                "{name}: {field:?}"
            );
            let read = defaults::value(styles.style(kind).unwrap(), field);
            assert_eq!(read.as_deref(), Some(raw), "{name}: {field:?}");
            assert!(
                !defaults::set(&mut styles, kind, field, "\u{1}")
                    || matches!(field.input(), Input::Text)
            );
        }
    }
}

#[test]
fn new_objects_take_a_changed_style_and_old_ones_keep_theirs() {
    let mut wb = with(&["A = (1, 2)"]);
    wb.set_default(defaults::POINT_FREE, Field::Color, "#FF0000")
        .unwrap();
    wb.set_default(defaults::POINT_FREE, Field::PointSize, "8")
        .unwrap();
    wb.run_line("B = (3, 4)").unwrap();
    assert_eq!(value(&wb, "A", Field::Color), "#4D4DFF");
    assert_eq!(value(&wb, "B", Field::Color), "#FF0000");
    assert_eq!(value(&wb, "B", Field::PointSize), "8");
    // one undo step for the object and its style
    wb.undo();
    assert!(wb.construction().id("B").is_none());
    wb.redo();
    assert_eq!(value(&wb, "B", Field::Color), "#FF0000");
    // and the journal replays the style
    let copy = {
        let mut copy = Workbench::default();
        copy.restore_text(&wb.snapshot_text()).unwrap();
        copy
    };
    assert_eq!(value(&copy, "B", Field::PointSize), "8");
}

#[test]
fn a_redefinition_keeps_the_style_of_the_object() {
    let mut wb = with(&["A = (1, 2)"]);
    wb.set_default(defaults::POINT_FREE, Field::PointSize, "8")
        .unwrap();
    wb.run_line("A = (5, 5)").unwrap();
    assert_eq!(value(&wb, "A", Field::PointSize), "5");
}

#[test]
fn every_kind_of_object_takes_its_own_style() {
    let mut wb = Workbench::default();
    wb.set_default_auto_color(defaults::FUNCTION, false);
    for &(kind, _) in defaults::KINDS {
        if defaults::fields(kind).contains(&Field::Color) {
            wb.set_default(kind, Field::Color, &format!("#0000{kind:02X}"))
                .unwrap();
        }
    }
    for line in [
        "A = (0, 0)",
        "B = (4, 0)",
        "C = (0, 3)",
        "M = Midpoint(A, B)",
        "l = Line(A, B)",
        "s = Segment(A, C)",
        "r = Ray(B, C)",
        "v = Vector(A, C)",
        "k = Circle(A, B)",
        "P = Point(k)",
        "t = Polygon(A, B, C)",
        "Q = PointIn(t)",
        "e = CircularSector(A, B, C)",
        "q = CircularArc(A, B, C)",
        "f(x) = x^2",
        "g(x, y) = x y",
        "h: x + y > 1",
        "pl = PolyLine(A, B, C)",
        "w = \"text\"",
        "al = Angle(B, A, C)",
        "L = {1, 2}",
    ] {
        wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    for (label, kind) in [
        ("A", defaults::POINT_FREE),
        ("M", defaults::POINT_DEPENDENT),
        ("l", defaults::LINE),
        ("s", defaults::SEGMENT),
        ("r", defaults::RAY),
        ("v", defaults::VECTOR),
        ("k", defaults::CONIC),
        ("P", defaults::POINT_ON_PATH),
        ("t", defaults::POLYGON),
        ("Q", defaults::POINT_IN_REGION),
        ("e", defaults::SECTOR),
        ("q", defaults::CONIC),
        ("f", defaults::FUNCTION),
        ("g", defaults::FUNCTION_NVAR),
        ("h", defaults::INEQUALITY),
        ("pl", defaults::POLYLINE),
        ("w", defaults::TEXT),
        ("al", defaults::ANGLE),
        ("L", defaults::LIST),
    ] {
        let id = wb.construction().id(label).unwrap();
        assert_eq!(defaults::kind_of(wb.construction(), id), kind, "{label}");
        assert_eq!(
            value(&wb, label, Field::Color),
            format!("#0000{kind:02X}"),
            "{label}"
        );
    }
}

#[test]
fn a_command_a_tool_and_a_script_give_the_same_style() {
    let styled = || {
        let mut wb = with(&["A = (1, 2)", "B = (3, 4)"]);
        for (field, raw) in [
            (Field::Color, "#00AA00"),
            (Field::Thickness, "9"),
            (Field::LineOpacity, "40"),
            (Field::ShowLabel, "false"),
        ] {
            wb.set_default(defaults::SEGMENT, field, raw).unwrap();
        }
        wb
    };
    let line = "s = Segment(A, B)";
    let mut typed = styled();
    typed.run_line(line).unwrap();
    let mut tool = styled();
    tool.run_tool_lines(&[line.to_owned()]).unwrap();
    for field in [
        Field::Color,
        Field::Thickness,
        Field::LineOpacity,
        Field::ShowLabel,
    ] {
        assert_eq!(value(&typed, "s", field), value(&tool, "s", field));
    }
    assert_eq!(value(&typed, "s", Field::Thickness), "9");
    assert_eq!(
        typed.export_ggb(None).unwrap(),
        tool.export_ggb(None).unwrap()
    );
}

#[test]
fn labels_follow_the_labelling_style() {
    let shown = |code: &str, label: &str| {
        let mut wb = Workbench::default();
        let mut options = geo_import::options::Options::default();
        options.set(
            Section::Gui,
            "labelingStyle",
            None,
            "val",
            Some(code.into()),
        );
        wb.options = std::sync::Arc::new(options);
        for line in ["A = (0, 0)", "B = (1, 0)", "s = Segment(A, B)", "n = 2"] {
            wb.run_line(line).unwrap();
        }
        value(&wb, label, Field::ShowLabel)
    };
    for (code, point, segment) in [
        ("0", "true", "true"),
        ("1", "true", "true"),
        ("2", "false", "false"),
        ("3", "true", "false"),
        ("4", "true", "true"),
    ] {
        assert_eq!(shown(code, "A"), point, "{code}");
        assert_eq!(shown(code, "s"), segment, "{code}");
        assert_eq!(shown(code, "n"), "true", "{code}");
    }
    assert_eq!(Labeling::from_code(77), Labeling::Automatic);
}

#[test]
fn a_label_content_of_the_default_style_wins_over_the_labelling_style() {
    let mut wb = Workbench::default();
    let mut options = geo_import::options::Options::default();
    options.set(Section::Gui, "labelingStyle", None, "val", Some("2".into()));
    wb.options = std::sync::Arc::new(options);
    wb.set_default(defaults::POINT_FREE, Field::LabelMode, "1")
        .unwrap();
    wb.run_line("A = (0, 0)").unwrap();
    assert_eq!(value(&wb, "A", Field::ShowLabel), "true");
    assert_eq!(value(&wb, "A", Field::LabelMode), "1");
}

#[test]
fn a_new_object_goes_on_the_topmost_layer() {
    let mut wb = with(&["A = (0, 0)"]);
    wb.edit_property(&["A".into()], Field::Layer, "3", None)
        .unwrap();
    wb.run_line("B = (1, 0)").unwrap();
    assert_eq!(value(&wb, "B", Field::Layer), "3");
    wb.edit_property(&["A".into()], Field::Layer, "9", None)
        .unwrap();
    wb.run_line("C = (1, 1)").unwrap();
    assert_eq!(value(&wb, "C", Field::Layer), "8");
}

#[test]
fn the_styles_travel_with_the_file() {
    let mut wb = with(&["A = (1, 2)"]);
    wb.set_default(defaults::POINT_FREE, Field::PointStyle, "3")
        .unwrap();
    wb.set_default(defaults::TEXT, Field::TextBold, "true")
        .unwrap();
    let bytes = wb.export_ggb(None).unwrap();
    let mut read = Workbench::default();
    read.load_bytes(&bytes, "x.ggb").unwrap();
    assert_eq!(read.defaults(), wb.defaults());
    read.run_line("B = (3, 4)").unwrap();
    assert_eq!(value(&read, "A", Field::PointStyle), "0");
    assert_eq!(value(&read, "B", Field::PointStyle), "3");
    // A document without styles of its own keeps those of the program run.
    read.load_script("A = (0, 0)").unwrap();
    assert_eq!(read.defaults(), wb.defaults());
    read.restore_defaults();
    assert!(read.defaults().is_factory());
}

#[test]
fn the_styles_of_a_kind_are_given_to_selected_objects() {
    let mut wb = with(&["A = (1, 2)", "B = (2, 2)"]);
    wb.set_default(defaults::POINT_FREE, Field::PointSize, "2")
        .unwrap();
    wb.apply_defaults(&["A".into()]).unwrap();
    assert_eq!(value(&wb, "A", Field::PointSize), "2");
    assert_eq!(value(&wb, "B", Field::PointSize), "5");
    wb.undo();
    assert_eq!(value(&wb, "A", Field::PointSize), "5");
}

#[test]
fn a_default_style_refuses_what_it_cannot_have() {
    let mut wb = Workbench::default();
    for (kind, field, raw) in [
        (defaults::POINT_FREE, Field::PointSize, "10"),
        (defaults::POINT_FREE, Field::Thickness, "5"),
        (defaults::LINE, Field::Color, "red"),
        (defaults::LINE, Field::LineType, "5"),
        (4, Field::Color, "#000000"),
    ] {
        assert!(wb.set_default(kind, field, raw).is_err(), "{field:?}");
    }
    assert!(wb.defaults().is_factory());
}

#[test]
fn functions_take_the_colours_in_turn() {
    let mut wb = Workbench::default();
    let colors = |wb: &Workbench, labels: &[&str]| {
        labels
            .iter()
            .map(|label| value(wb, label, Field::Color))
            .collect::<Vec<_>>()
    };
    wb.run_line("f(x) = x^2").unwrap();
    wb.run_line("g(x) = x^3").unwrap();
    // an equation of a line or a conic is no function
    wb.run_line("c: x^2 + y^2 = 4").unwrap();
    wb.run_line("h(x) = sin(x)").unwrap();
    assert_eq!(colors(&wb, &["f", "g", "h"]), defaults::AUTO_COLORS[..3]);
    // a new definition keeps its colour and takes none from the turn, and
    // an undone function does not give its colour back
    wb.run_line("g(x) = x^4").unwrap();
    assert_eq!(colors(&wb, &["g"]), defaults::AUTO_COLORS[1..2]);
    wb.undo();
    wb.undo();
    wb.run_line("p(x) = x").unwrap();
    assert_eq!(colors(&wb, &["p"]), defaults::AUTO_COLORS[3..4]);
    // the colour belongs to the object, also after undo and redo
    wb.undo();
    wb.redo();
    assert_eq!(colors(&wb, &["p"]), defaults::AUTO_COLORS[3..4]);

    wb.set_default_auto_color(defaults::FUNCTION, false);
    wb.set_default(defaults::FUNCTION, Field::Color, "#123456")
        .unwrap();
    wb.run_line("q(x) = 2 x").unwrap();
    assert_eq!(colors(&wb, &["q"]), ["#123456"]);
}
