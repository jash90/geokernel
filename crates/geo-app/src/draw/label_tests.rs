//! The texts and places of the labels against the ones the reference gave
//! its drawables (`KindHits.java`, the key `labels` of `kind_hits.json`).

use super::*;
use crate::workbench::Workbench;
use eframe::egui::Context;
use geo_app_core::describe::{in_format, Format};
use geo_app_core::properties::Field;
use geo_kernel::svg::View;
use serde_json::Value as Json;

fn cases(pick: impl Fn(&str) -> bool) -> Vec<Json> {
    let recorded: Json = serde_json::from_str(include_str!(
        "../../../geo-golden/tests/fixtures/kind_hits.json"
    ))
    .unwrap();
    let Json::Array(cases) = &recorded["labels"] else {
        panic!("no labels recorded");
    };
    let script = |case: &Json| case["script"].as_array().unwrap().clone();
    cases
        .iter()
        .filter(|case| pick(script(case).last().unwrap().as_str().unwrap()))
        .cloned()
        .collect()
}

/// The label of `id` in a view of `width` by 400 pixels, the origin at
/// (200, 200) and 50 pixels a unit: its text and its lower left corner.
fn painted(wb: &Workbench, id: Id, width: f64) -> Option<(String, Pos2)> {
    painted_from(wb, id, width, (200.0, 200.0))
}

/// The same with the origin at `zero`.
fn painted_from(wb: &Workbench, id: Id, width: f64, zero: (f64, f64)) -> Option<(String, Pos2)> {
    let _format = in_format(Format {
        font_size: 12,
        ..Format::default()
    });
    let view = View {
        xmin: -zero.0 / 50.0,
        xmax: (width - zero.0) / 50.0,
        ymin: (zero.1 - 400.0) / 50.0,
        ymax: zero.1 / 50.0,
    };
    let t = ViewTransform::new(view, width, 400.0);
    let rects = RefCell::new(Vec::new());
    let ctx = Context::default();
    ctx.set_fonts(theme::fonts());
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(width as f32, 400.0));
        let scene = Scene {
            visible: &|id| wb.is_drawn(id),
            ghost: &|_| false,
            selected: None,
            also_selected: &[],
            hovered: None,
            palette: wb.palette(),
            cull: true,
            generation: wb.rebuilds(),
            label_offset: &|id| wb.label_offset(id),
            label_rects: Some(&rects),
            text_rects: None,
            input_box_rects: None,
        };
        paint(ui.painter(), rect, wb.construction(), &t, &scene);
    });
    out.textures_delta.clear();
    let at = rects.borrow().iter().find(|(of, _)| *of == id)?.1;
    let top = Pos2::new(at.min.x, at.min.y);
    let corner = Pos2::new(at.min.x, at.max.y);
    let text = out.shapes.iter().find_map(|shape| match &shape.shape {
        Shape::Text(text) if text.pos.distance(top) < 0.01 => Some(text.galley.text().to_owned()),
        _ => None,
    })?;
    Some((text, corner))
}

/// The cases `pick` names, each label switched on and dragged as recorded.
/// The reference draws a label from its base line; the port takes the same
/// place for the lower edge of the text.
fn compare(count: usize, pick: impl Fn(&str) -> bool) {
    let cases = cases(pick);
    assert_eq!(cases.len(), count);
    let mut wrong = Vec::new();
    for case in &cases {
        let lines: Vec<String> = (case["script"].as_array().unwrap().iter())
            .map(|line| line.as_str().unwrap().to_owned())
            .collect();
        let mut wb = Workbench::from_script(&lines.join("\n"))
            .unwrap_or_else(|e| panic!("{}: {e}", case["id"]));
        let label = case["target"].as_str().unwrap();
        let id = wb.construction().id(label).unwrap();
        let width = case["width"].as_f64().unwrap();
        let shown = painted(&wb, id, width).is_some();
        if case["label_shown"] != shown {
            wrong.push(format!("{} is labelled when new: {shown}", case["id"]));
        }
        if case["label_shown"] == false {
            wb.edit_property(&[label.into()], Field::ShowLabel, "true", None)
                .unwrap();
        }
        if let Some(offset) = case["offset"].as_array() {
            let offset = [&offset[0], &offset[1]].map(|v| v.as_f64().unwrap());
            wb.set_label_offset(id, offset.into());
        }
        let found = painted(&wb, id, width);
        let place = |key: &str| case[key].as_f64().unwrap() as f32;
        let at = Pos2::new(place("x_label"), place("y_label"));
        let text = case["label_desc"].as_str().unwrap();
        if !matches!(&found, Some((t, p)) if t == text && p.distance(at) < 0.01) {
            wrong.push(format!(
                "{} {}: {found:?}, recorded {text} {at:?}",
                case["id"],
                lines.last().unwrap()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_sum_shows_its_name_and_value() {
    compare(1, |line| line.contains("UpperSum("));
}

/// Only the text: the reference starts the triangle of a tangent at the
/// point of contact, the port at the y-axis.
#[test]
fn a_slope_shows_its_name_and_value() {
    let case = &cases(|line| line.contains("Slope("))[0];
    let lines: Vec<&str> = (case["script"].as_array().unwrap().iter())
        .map(|line| line.as_str().unwrap())
        .collect();
    let wb = Workbench::from_script(&lines.join("\n")).unwrap();
    let id = wb.construction().id("a").unwrap();
    assert_eq!(painted(&wb, id, 400.0).unwrap().0, case["label_desc"]);
}

#[test]
fn every_chart_is_labelled_at_the_recorded_place() {
    compare(13, |line| {
        [
            "BarChart(",
            "BoxPlot(",
            "Histogram(",
            "StickGraph(",
            "StepGraph(",
        ]
        .iter()
        .any(|command| line.contains(command))
    });
}

#[test]
fn an_integral_is_labelled_under_the_axis_and_the_area_between_two_functions_inside() {
    compare(4, |line| line.contains("Integral("));
}

#[test]
fn a_polygon_is_labelled_at_the_mean_of_its_vertices() {
    compare(3, |line| line.starts_with("p = Polygon("));
}

/// `Drawable.addLabelOffset` leaves the label where it was.
#[test]
fn an_offset_that_moves_the_label_of_a_polygon_out_of_the_view_is_refused() {
    let mut wb = Workbench::from_script("p = Polygon({(0, 0), (3, 0), (1, 2)})").unwrap();
    let id = wb.construction().id("p").unwrap();
    assert_eq!(painted(&wb, id, 400.0), None);
    wb.toggle_label(id);
    let at = |wb: &Workbench| painted(wb, id, 400.0).unwrap().1;
    assert_eq!(at(&wb), Pos2::new(266.0, 166.0));
    wb.set_label_offset(id, (119.0, 0.0));
    assert_eq!(at(&wb), Pos2::new(385.0, 166.0));
    wb.set_label_offset(id, (120.0, 0.0));
    assert_eq!(at(&wb), Pos2::new(266.0, 166.0));
}

/// The reference paints a label only when the path of its area meets the
/// view (`DrawIntegral.update`, `DrawUpperLowerSum.update`,
/// `DrawBarGraph.update`, `DrawBoxPlot.update`: `isVisible = false`).
#[test]
fn an_area_outside_the_view_shows_no_label() {
    const FUNCTIONS: &str = "f(x) = -1 - x^2\ng(x) = -5\n";
    for (command, below) in [
        ("Integral(f, -1, 1)", (200.0, 410.0)),
        ("IntegralBetween(f, g, -1, 1)", (200.0, 410.0)),
        ("UpperSum(f, -1, 1, 4)", (200.0, 410.0)),
        ("BarChart({1, 2, 3}, {-1, -1, -1})", (200.0, 410.0)),
        ("Histogram({0, 1, 2}, {-2, -3})", (200.0, 410.0)),
        ("StickGraph({1, 2, 3}, {-1, -2, -1})", (200.0, 410.0)),
        ("StepGraph({1, 2, 3}, {-1, -2, -1})", (200.0, 400.0)),
        ("BoxPlot(-3, 0.5, {0, 1, 2, 3, 4})", (200.0, 300.0)),
    ] {
        let mut wb = Workbench::from_script(&format!("{FUNCTIONS}a = {command}")).unwrap();
        let id = wb.construction().id("a").unwrap();
        if painted_from(&wb, id, 400.0, (200.0, 100.0)).is_none() {
            wb.toggle_label(id);
        }
        let found = painted_from(&wb, id, 400.0, (200.0, 100.0));
        assert!(found.is_some(), "{command}: no label in the view");
        let found = painted_from(&wb, id, 400.0, below);
        assert_eq!(found, None, "{command}");
    }
}

/// `DrawUpperLowerSum.update`: a rounded middle less six pixels, and the
/// whole pixel of the axis less the font size.
#[test]
fn a_sum_is_labelled_at_whole_pixels() {
    let wb = Workbench::from_script("f(x) = x^2 / 4 + 1\na = UpperSum(f, -1, 2, 4)").unwrap();
    let id = wb.construction().id("a").unwrap();
    let (_, at) = painted_from(&wb, id, 400.0, (200.4, 200.7)).unwrap();
    assert!(at.distance(Pos2::new(219.0, 188.0)) < 0.01, "{at:?}");
}
