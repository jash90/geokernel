//! The step `look`: the presentation of an object, or of the view, against
//! what the reference recorded.

use geo_app_core::app::Decor;
use geo_app_core::view::{Camera, ScaleLimits};
use geo_app_core::workbench::Workbench;
use geo_import::export::{FillImage, ObjectStyle};
use geo_kernel::kernel::turtle::TurtleStep;
use geo_kernel::Kind;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// `EuclidianStyleConstants.DEFAULT_POINT_SIZE`.
const DEFAULT_POINT_SIZE: i32 = 5;

/// `GeoNumeric.DEFAULT_SLIDER_INCREMENT`, of an automatic increment.
const DEFAULT_INCREMENT: f64 = 0.1;

const FILL_TYPES: [&str; 10] = [
    "STANDARD",
    "HATCH",
    "CROSSHATCHED",
    "CHESSBOARD",
    "DOTTED",
    "HONEYCOMB",
    "BRICK",
    "WEAVING",
    "SYMBOLS",
    "IMAGE",
];

/// The view of a new document of the reference.
pub(crate) fn open_default_view(document: &mut Workbench) {
    let view = geo_import::export::View::default();
    document.set_view_size(f64::from(view.size[0]), f64::from(view.size[1]));
    if let Some(camera) = Camera::from_file(view, ScaleLimits::REFERENCE) {
        document.set_camera(camera);
    }
    document.set_decor(Decor {
        grid: false,
        axes: true,
    });
}

/// The objects that read the window follow it, as on a frame of the app.
pub(crate) fn publish_view(document: &mut Workbench) {
    let (width, height) = document.view_size();
    document.set_view(document.current_view().transform(width, height));
}

pub(crate) fn check(
    document: &Workbench,
    label: Option<&str>,
    seen: &BTreeMap<String, Value>,
) -> Result<(), String> {
    let what = label.unwrap_or("the view");
    for (field, expected) in seen {
        let actual = match label {
            Some(label) => object_field(document, label, field)?,
            None => view_field(document, field)?,
        };
        // No caption is an empty one.
        let expected = match expected {
            Value::Null if field == "caption" => &json!(""),
            other => other,
        };
        if !same(expected, &actual) {
            return Err(format!(
                "`{field}` of {what}: expected {expected}, got {actual}"
            ));
        }
    }
    Ok(())
}

/// Numbers agree to seven digits (a file keeps an opacity as a `float`), anything else exactly; the definition of a
/// color channel may be spaced another way.
fn same(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Number(a), Value::Number(b)) => match (a.as_f64(), b.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() <= 1e-7 * a.abs().max(b.abs()).max(1.0),
            _ => false,
        },
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| same(value, other)))
        }
        (Value::String(a), Value::String(b)) => {
            let dense = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            dense(a) == dense(b)
        }
        _ => expected == actual,
    }
}

fn view_field(document: &Workbench, field: &str) -> Result<Value, String> {
    let camera = document.current_view();
    let (width, height) = document.view_size();
    let decor = document.decor();
    Ok(match field {
        "origin" => json!([
            0.5 * width - camera.cx * camera.xscale,
            0.5 * height + camera.cy * camera.yscale
        ]),
        "scale" => json!([camera.xscale, camera.yscale]),
        "axes" => json!([decor.axes, decor.axes]),
        "grid" => json!(decor.grid),
        "selected" => json!(document.script_selection()),
        "background" => {
            json!(geo_app_core::options::Opt::Background.color(document.options()))
        }
        _ => return Err(format!("no field `{field}` of the view")),
    })
}

fn object_field(document: &Workbench, label: &str, field: &str) -> Result<Value, String> {
    let c = document.construction();
    let id = c
        .id(label)
        .ok_or_else(|| format!("unknown object `{label}`"))?;
    let style: ObjectStyle = document.exported_style(label).unwrap_or_default();
    let drawing = c.drawing_style(id);
    let line = style.line.unwrap_or_default();
    Ok(match field {
        "color" => json!(c
            .dynamic_color(id, {
                let base = document.palette().static_color(id);
                [base.r, base.g, base.b]
            })
            .or(drawing.color)
            .or(style.color)
            .or_else(|| {
                let color = geo_app_core::style::color(c, id);
                c.turtle(id).map(|_| [color.r, color.g, color.b])
            })),
        "alpha" => {
            let alpha = c
                .dynamic_fill_opacity(id)
                .or(style.alpha)
                .unwrap_or_else(|| geo_app_core::style::fill_opacity(c, id));
            if alpha.is_nan() {
                json!("NaN")
            } else {
                json!(alpha)
            }
        }
        "thickness" => json!(drawing.line_thickness),
        "line_type" => json!(line.kind),
        "line_opacity" => json!(line.opacity),
        "point_size" => json!(style
            .point_size
            .or((c.kind(id) == Kind::Point).then_some(DEFAULT_POINT_SIZE))),
        "point_style" => json!(style.point_style),
        // `GeoTurtle.getFillType`, `GeoButton.getFillType`
        "fill_type" if c.turtle(id).is_some() || c.kind(id) == Kind::Button => json!("IMAGE"),
        "fill_type" => json!(FILL_TYPES[usize::from(style.fill.map_or(0, |fill| fill.pattern))]),
        "selected_index" => json!(document.selected_index(id)),
        "fillable" => json!(document.takes_fill(id)),
        "fill_image" => json!(match style.fill.and_then(|fill| fill.image) {
            Some(FillImage::Internal(name)) => name,
            // the archive of a reload names the pictures anew
            Some(FillImage::Raster(asset)) => c
                .images()
                .find(|(_, image)| {
                    c.image_asset(&image.name)
                        .is_some_and(|own| own.bytes() == asset.bytes())
                })
                .map(|(_, image)| image.name.to_string())
                .unwrap_or_default(),
            None => c
                .image(id)
                .map(|image| image.name.to_string())
                .unwrap_or_default(),
        }),
        "decoration" => json!(style.decoration.unwrap_or_default()),
        "start_style" | "end_style" => {
            let end = style.ends[usize::from(field == "end_style")];
            json!(end.map_or("DEFAULT".to_owned(), |end| end
                .xml_name()
                .to_ascii_uppercase()))
        }
        "label_shown" => json!(drawing.show_label),
        "label_mode" => {
            // a slider shows its name and value
            let default = i32::from(c.slider_interval(id).is_some());
            json!(style.label_mode.unwrap_or(default))
        }
        "caption" => {
            let own = c.control(id).map(|control| control.caption.clone());
            json!(Some(style.caption)
                .filter(|caption| !caption.is_empty())
                .or(own)
                .unwrap_or_default())
        }
        "layer" => json!(drawing.layer),
        "fixed" => json!(style.fixed.unwrap_or_default()),
        "selectable" => json!(style.selection_allowed.unwrap_or(true)),
        "tooltip_mode" => json!(style.tooltip_mode.unwrap_or_default()),
        "trace" => json!(style.trace.unwrap_or_default()),
        "background" => json!(style.background.filter(|color| color[3] != 0)),
        "knob_size" => json!(style.knob_size),
        "visible" => json!(document.is_visible(id)),
        "in_view" => json!(document.in_view(id, geo_app_core::views::ViewId::First)),
        "animating" => json!(c.animation(id).is_some_and(|animation| animation.playing)),
        "random" => json!(c.is_random_slider(id)),
        "input_link" => json!(match c.def(id) {
            geo_kernel::Def::InputBox(Some(link)) => Some(c.label(link)),
            _ => None,
        }),
        "slider_width" => json!(c.slider_style(id).width),
        "horizontal" => json!(c.slider_style(id).horizontal),
        "position" if c.has_slider_bounds(id) => {
            let style = c.slider_style(id);
            let camera = document.current_view();
            let (width, height) = document.view_size();
            let position = style.position.map(|(x, y)| {
                if style.absolute {
                    [x as i32, y as i32]
                } else {
                    [
                        (width / 2.0 + (x - camera.cx) * camera.xscale) as i32,
                        (height / 2.0 - (y - camera.cy) * camera.yscale) as i32,
                    ]
                }
            });
            json!(position.unwrap_or_default())
        }
        "interval" => {
            let (min, max) = c.slider_interval(id).ok_or("no slider")?;
            let [step, speed] = c.slider_animation_options(id).map(|option| {
                option
                    .and_then(|source| c.numeric_value(source))
                    .filter(|value| value.is_finite())
            });
            json!([
                min,
                max,
                step.unwrap_or(DEFAULT_INCREMENT),
                speed.unwrap_or(1.0)
            ])
        }
        "condition" => json!(document.visibility_condition(label)),
        "dynamic_color" => json!(style
            .dynamic_color
            .map(|color| color.channels().map(str::to_owned).collect::<Vec<_>>())),
        _ if field.starts_with("turtle_") => turtle_field(document, label, field)?,
        _ => return Err(format!("no field `{field}` of an object")),
    })
}

fn turtle_field(document: &Workbench, label: &str, field: &str) -> Result<Value, String> {
    let c = document.construction();
    let turtle = c
        .id(label)
        .and_then(|id| c.turtle(id))
        .ok_or_else(|| format!("`{label}` is not a turtle"))?;
    Ok(match field {
        "turtle_commands" => turtle
            .steps()
            .iter()
            .map(|step| match *step {
                TurtleStep::Move { x, y, .. } => json!(["move", number(x), number(y)]),
                TurtleStep::Turn { angle, .. } => json!(["turn", number(angle)]),
                TurtleStep::Pen(down) => json!(["pen", down]),
            })
            .collect(),
        "turtle_completed" => json!(turtle.completed()),
        "turtle_progress" => number(turtle.progress()),
        "turtle_angle" => number(turtle.turn_angle()),
        "turtle_pen" => json!(turtle.pen_down()),
        // no command changes it
        "turtle_speed" => json!(1.0),
        _ => return Err(format!("no field `{field}` of a turtle")),
    })
}

/// A number, or its name when JSON has none for it.
fn number(value: f64) -> Value {
    if value.is_nan() {
        json!("NaN")
    } else if value.is_infinite() {
        json!(if value > 0.0 { "Infinity" } else { "-Infinity" })
    } else {
        json!(value)
    }
}
