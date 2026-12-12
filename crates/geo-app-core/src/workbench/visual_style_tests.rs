use super::*;
use crate::properties::Field;

fn edit(wb: &mut Workbench, label: &str, field: Field, raw: &str) {
    wb.edit_property(&[label.to_owned()], field, raw, None)
        .unwrap_or_else(|e| panic!("{field:?} = {raw}: {e:?}"));
}

fn value(wb: &Workbench, label: &str, field: Field) -> String {
    wb.property_value(wb.construction().id(label).unwrap(), field)
}

#[test]
fn the_advanced_style_goes_over_as_one_step() {
    let mut wb = Workbench::from_script("A = (2, 1)\nB = (4, 1)\nt = true").unwrap();
    for (field, raw) in [
        (Field::PointSize, "7"),
        (Field::PointStyle, "2"),
        (Field::Layer, "3"),
        (Field::Color, "#285AA0"),
        (Field::ShowLabel, "false"),
        (Field::Fixed, "true"),
        (Field::Auxiliary, "true"),
        (Field::Condition, "t"),
        (Field::DynamicRed, "0.5"),
        (Field::Caption, "own"),
    ] {
        edit(&mut wb, "A", field, raw);
    }
    let steps = wb.undo.depth().0;
    let c = wb.construction();
    let (a, b) = (c.id("A").unwrap(), c.id("B").unwrap());
    wb.copy_visual_style(a, b);
    for field in [
        Field::PointSize,
        Field::PointStyle,
        Field::Layer,
        Field::Color,
        Field::ShowLabel,
        Field::Fixed,
        Field::Auxiliary,
        Field::Condition,
        Field::DynamicRed,
    ] {
        assert_eq!(value(&wb, "B", field), value(&wb, "A", field), "{field:?}");
    }
    // the caption is no part of the style
    assert_eq!(value(&wb, "B", Field::Caption), "");
    wb.finish_style_edits();
    assert_eq!(wb.undo.depth().0, steps + 1);
    assert!(wb.undo());
    assert_eq!(value(&wb, "B", Field::PointSize), "5");
    assert_eq!(value(&wb, "B", Field::Condition), "");
}

#[test]
fn the_equation_form_goes_only_to_the_same_class() {
    let mut wb = Workbench::from_script(
        "A = (0, 0)\nB = (1, 1)\nf = Line(A, B)\ng = Line(A, (2, 0))\ns = Segment(A, B)",
    )
    .unwrap();
    edit(&mut wb, "f", Field::LineEquation, "1");
    edit(&mut wb, "f", Field::LineType, "2");
    let c = wb.construction();
    let (f, g, s) = (c.id("f").unwrap(), c.id("g").unwrap(), c.id("s").unwrap());
    wb.copy_visual_style(f, g);
    wb.copy_visual_style(f, s);
    assert_eq!(value(&wb, "g", Field::LineEquation), "1");
    assert_eq!(value(&wb, "g", Field::LineType), "2");
    assert_eq!(value(&wb, "s", Field::LineType), "2");
}

#[test]
fn a_fill_goes_with_its_pattern_and_an_unfilled_source_gives_the_default() {
    let mut wb = Workbench::from_script(
        "A = (0, 0)\nB = (2, 0)\nC = (0, 2)\np = Polygon(A, B, C)\nD = (3, 0)\nE = (5, 0)\nF = (3, 2)\nq = Polygon(D, E, F)\nk = Line(A, B)",
    )
    .unwrap();
    edit(&mut wb, "p", Field::FillType, "1");
    edit(&mut wb, "p", Field::HatchAngle, "45");
    edit(&mut wb, "p", Field::FillOpacity, "80");
    edit(&mut wb, "q", Field::FillOpacity, "60");
    let c = wb.construction();
    let (p, q) = (c.id("p").unwrap(), c.id("q").unwrap());
    wb.copy_visual_style(p, q);
    for field in [Field::FillType, Field::HatchAngle, Field::FillOpacity] {
        assert_eq!(value(&wb, "q", field), value(&wb, "p", field), "{field:?}");
    }
    let mut wb = Workbench::from_script(
        "A = (0, 0)\nB = (2, 0)\nD = (3, 0)\nE = (5, 0)\nF = (3, 2)\nq = Polygon(D, E, F)\nk = Line(A, B)",
    )
    .unwrap();
    edit(&mut wb, "q", Field::FillOpacity, "60");
    let c = wb.construction();
    let (f, q) = (c.id("k").unwrap(), c.id("q").unwrap());
    let default = (100.0 * crate::style::default_fill_opacity(c, q)).round();
    wb.copy_visual_style(f, q);
    assert_eq!(value(&wb, "q", Field::FillOpacity), default.to_string());
}
