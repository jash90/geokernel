// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/TextDispatcher.java
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianController.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The texts of the measuring tools (`TextDispatcher`): the distance of two
//! points or of a point and a line, the circumference or the arc length of
//! a conic, the perimeter of a polyline, the area of a conic, the value
//! label of a segment and of a slope. The polygon's area and perimeter are
//! in `toolpress::polygon_area`.

use super::Outcome;
use crate::describe::exact;
use geo_kernel::kernel::appearance::Appearance;
use geo_kernel::kernel::{Construction, DrawingStyle, Id, Kind};
use geo_kernel::script::{saved::Property, text::literal};

/// The captions of the Polish menu (`menu_pl.properties`): `CircumferenceOfA`
/// and `PerimeterOfA`, `ArcLengthOfA`, `AreaOfA`.
const CIRCUMFERENCE: &str = "Obwód";
const ARC_LENGTH: &str = "Długość łuku";
const AREA: &str = "Pole";

/// Candidate labels allowed for each named output.
const LABEL_CANDIDATES: usize = 2048;

/// `removeUnderscoresAndBraces`.
fn stem(label: &str) -> String {
    label.replace(['_', '{', '}'], "")
}

/// `base`, or the first free `base_{i}`.
fn free(base: String, taken: &dyn Fn(&str) -> bool) -> Option<String> {
    if !taken(&base) {
        return Some(base);
    }
    (1..LABEL_CANDIDATES)
        .map(|i| format!("{base}_{{{i}}}"))
        .find(|label| !taken(label))
}

fn background(text: &str) -> String {
    Property::Appearance {
        label: text.to_owned(),
        style: Box::new(Appearance {
            text_background: Some([255; 4]),
            ..Appearance::default()
        }),
    }
    .to_string()
}

/// The lines of the distance of two points, or of a point and a line
/// (`createDistanceText`): the number `distanceAB`, and the text `TextAB`
/// `AB = 5` at the midpoint of the points, or of the point and its foot on
/// the line, with a white background.
pub(super) fn distance_text(
    point: &str,
    other: &str,
    other_is_point: bool,
    taken: &dyn Fn(&str) -> bool,
) -> Option<Vec<String>> {
    if point.len() + other.len() > super::MAX_PLACED_TEXT_CHARS {
        return None;
    }
    let pair = stem(&format!("{point}{other}"));
    let number = free(format!("distance{pair}"), taken)?;
    let text = free(format!("Text{pair}"), &|l| taken(l) || l == number)?;
    let corner = if other_is_point {
        format!("Midpoint({point}, {other})")
    } else {
        format!("({point} + ClosestPoint({other}, {point})) / 2")
    };
    Some(vec![
        format!("{number} = Distance({point}, {other})"),
        format!(
            "{text} = Text(Name({point}) + Name({other}) + {} + {number}, {corner})",
            literal(" = ")
        ),
        background(&text),
    ])
}

/// `makeLabelNameVisible`: the measured objects show their names.
pub(super) fn show_names(c: &Construction, labels: &[&str], lines: &mut Vec<String>) {
    for label in labels {
        let Some(id) = c.id(label) else { continue };
        let mut style = c.drawing_style(id);
        let mode = c.appearance(id).label_mode();
        if !style.show_label {
            style.show_label = true;
            style.label_edited = true;
            lines.push(
                Property::DrawingStyle {
                    label: (*label).to_owned(),
                    style,
                }
                .to_string(),
            );
            if mode.is_some_and(|mode| mode != 1) {
                lines.push(label_mode(label, 0));
            }
        } else if mode == Some(2) {
            lines.push(label_mode(label, 1));
        }
    }
}

pub(super) fn label_mode(label: &str, mode: i32) -> String {
    Property::Appearance {
        label: label.to_owned(),
        style: Box::new(Appearance {
            label_mode: Some(mode),
            ..Appearance::default()
        }),
    }
    .to_string()
}

/// The value label of `label` (a segment the distance tool measures, a new
/// slope): its value, after its name when the name is shown
/// (`LABEL_NAME_VALUE` or `LABEL_VALUE`, then `setLabelVisible(true)`).
pub(super) fn value_label(label: &str, style: DrawingStyle) -> Vec<String> {
    if style.show_label {
        return vec![label_mode(label, 1)];
    }
    vec![
        Property::DrawingStyle {
            label: label.to_owned(),
            style: DrawingStyle {
                show_label: true,
                label_edited: true,
                ..style
            },
        }
        .to_string(),
        label_mode(label, 2),
    ]
}

/// What a click of the distance or area tool makes of one object at once:
/// the value label of a segment, the circumference, arc length or
/// perimeter text of a conic or a polyline, the area text of a conic.
/// `None` leaves the click to the tool.
pub fn single_pick(
    c: &Construction,
    tool: super::Tool,
    id: Id,
    (x, y): (f64, f64),
) -> Option<Outcome> {
    use super::Tool;
    let label = c.label(id);
    if label.starts_with('\0') || label.len() > super::MAX_PLACED_TEXT_CHARS {
        return None;
    }
    let kind = c.kind(id);
    let taken = |l: &str| c.id(l).is_some();
    let (caption, number) = match (tool, kind) {
        (Tool::Distance, Kind::Segment) => {
            return Some(Outcome::Run(value_label(label, c.drawing_style(id))));
        }
        (Tool::Distance, Kind::Circle | Kind::Conic) => (
            CIRCUMFERENCE,
            Some((
                free(format!("circumference{}", stem(label)), &taken)?,
                format!("Circumference({label})"),
            )),
        ),
        (Tool::Distance, Kind::Arc | Kind::Sector) => (
            ARC_LENGTH,
            Some((
                crate::labels::next_label(Kind::Number, taken),
                format!("Length({label})"),
            )),
        ),
        (Tool::Distance, Kind::PolyLine) => (CIRCUMFERENCE, None),
        (Tool::Area, Kind::Circle | Kind::Conic | Kind::Sector) => (
            AREA,
            Some((
                crate::labels::next_label(Kind::Number, taken),
                format!("Area({label})"),
            )),
        ),
        _ => return None,
    };
    let point = free(format!("Point{}", stem(label)), &|l| {
        taken(l) || number.as_ref().is_some_and(|(n, _)| n == l)
    })?;
    let text = free(format!("Text{}", stem(label)), &|l| {
        taken(l) || l == point || number.as_ref().is_some_and(|(n, _)| n == l)
    })?;
    let mut lines = Vec::new();
    let value = match number {
        Some((name, command)) => {
            lines.push(format!("{name} = {command}"));
            name
        }
        // `createPerimeterText(GeoPolyLine)`: the polyline is its own value.
        None => format!("Text({label})"),
    };
    // A region takes a point in it, a path a point on it (`getPointForDynamicText`).
    let anchor = if kind == Kind::PolyLine {
        "Point"
    } else {
        "PointIn"
    };
    lines.extend([
        format!("{point} = {anchor}({label})"),
        format!("SetCoords({point}, {}, {})", exact(x), exact(y)),
        format!("SetVisibleInView({point}, 1, false)"),
        format!(
            "{text} = Text({} + Name({label}) + {} + {value}, {point})",
            literal(&format!("{caption} ")),
            literal(" = ")
        ),
        Property::Appearance {
            label: point,
            style: Box::new(Appearance {
                auxiliary: Some(true),
                ..Appearance::default()
            }),
        }
        .to_string(),
        background(&text),
    ]);
    Some(Outcome::Run(lines))
}

/// The distance text of two picked objects shows their names: the points
/// placed by the same click are new and show theirs already.
pub fn show_measured_names(c: &Construction, outcome: &mut Outcome) {
    match outcome {
        Outcome::Place { then, .. } => show_measured_names(c, then),
        Outcome::Run(lines) if lines.len() > 1 => {
            let Some((_, rhs)) = lines[0].split_once(" = ") else {
                return;
            };
            let Some(("Distance", args)) = geo_kernel::script::split_call(rhs) else {
                return;
            };
            let args: Vec<String> = args.iter().map(|arg| arg.trim().to_owned()).collect();
            let labels: Vec<&str> = args.iter().map(String::as_str).collect();
            show_names(c, &labels, lines);
        }
        _ => {}
    }
}
