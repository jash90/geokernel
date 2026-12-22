// The kinds and the rules follow GeoGebra
// (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/ConstructionDefaults.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/dialog/options/OptionsDefaultsD.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The default style of a new object: which kind an object belongs to, and
//! the tags of a default style in the values of the properties dialog.

use crate::properties::Field;
use geo_import::defaults::{Defaults, Style};
use geo_kernel::algo::path::PathDef;
use geo_kernel::algo::point::CoordMode;
use geo_kernel::{Construction, Def, Id, Kind};

pub const POINT_FREE: i32 = 10;
pub const POINT_DEPENDENT: i32 = 11;
pub const POINT_ON_PATH: i32 = 12;
pub const POINT_IN_REGION: i32 = 13;
pub const POINT_COMPLEX: i32 = 14;
pub const LINE: i32 = 20;
pub const SEGMENT: i32 = 21;
pub const INEQUALITY: i32 = 23;
pub const RAY: i32 = 25;
pub const VECTOR: i32 = 30;
pub const CONIC: i32 = 40;
pub const SECTOR: i32 = 41;
pub const NUMBER: i32 = 50;
pub const ANGLE: i32 = 52;
pub const FUNCTION: i32 = 60;
pub const FUNCTION_NVAR: i32 = 65;
pub const POLYGON: i32 = 70;
pub const POLYLINE: i32 = 71;
pub const LOCUS: i32 = 80;
pub const TEXT: i32 = 100;
pub const IMAGE: i32 = 110;
pub const BOOLEAN: i32 = 120;
pub const LIST: i32 = 130;

/// The colours new functions take in turn (`AutoColor.CURVES`).
pub const AUTO_COLORS: [&str; 7] = [
    "#006400", "#CC0000", "#0000FF", "#C75000", "#9933FF", "#666666", "#993300",
];
pub(crate) const SURFACE_COLORS: [&str; 5] =
    ["#975FA8", "#D500F9", "#D81B60", "#6557D2", "#C75000"];

/// Whether new objects of the kind of `style` take the next colour in turn.
pub fn auto_color(style: &Style) -> bool {
    style.get("autocolor", "val") == Some("true")
}

/// The kinds in the order of the tree of the dialog, with their names.
pub const KINDS: &[(i32, &str)] = &[
    (POINT_FREE, "Punkt swobodny"),
    (POINT_DEPENDENT, "Punkt zależny"),
    (POINT_ON_PATH, "Punkt na obiekcie"),
    (POINT_IN_REGION, "Punkt w obszarze"),
    (POINT_COMPLEX, "Liczba zespolona"),
    (LINE, "Prosta"),
    (SEGMENT, "Odcinek"),
    (RAY, "Półprosta"),
    (POLYLINE, "Łamana"),
    (VECTOR, "Wektor"),
    (CONIC, "Krzywa stożkowa"),
    (SECTOR, "Wycinek krzywej stożkowej"),
    (FUNCTION, "Funkcja"),
    (FUNCTION_NVAR, "Funkcja wielu zmiennych"),
    (POLYGON, "Wielokąt"),
    (LOCUS, "Miejsce geometryczne"),
    (TEXT, "Tekst"),
    (IMAGE, "Obraz"),
    (NUMBER, "Suwak"),
    (ANGLE, "Kąt"),
    (BOOLEAN, "Wartość logiczna"),
    (LIST, "Lista"),
    (INEQUALITY, "Nierówność"),
];

/// The kind of default style an object takes
/// (`ConstructionDefaults.getDefaultType`).
pub fn kind_of(c: &Construction, id: Id) -> i32 {
    match c.kind(id) {
        Kind::Point => {
            if c.coordinate_mode(id) == Some(CoordMode::Complex) {
                POINT_COMPLEX
            } else {
                match c.def(id) {
                    def if def.is_free() => POINT_FREE,
                    Def::Path(PathDef::On { .. } | PathDef::OnParam { .. }) => POINT_ON_PATH,
                    Def::Path(PathDef::InRegion { .. }) => POINT_IN_REGION,
                    _ => POINT_DEPENDENT,
                }
            }
        }
        Kind::Angle => ANGLE,
        Kind::Boolean => BOOLEAN,
        Kind::Circle | Kind::Conic | Kind::Arc => CONIC,
        Kind::Sector => SECTOR,
        Kind::FunctionNVar if c.is_plane_inequality(id) => INEQUALITY,
        Kind::FunctionNVar => FUNCTION_NVAR,
        Kind::Function if matches!(c.def(id), Def::Chart(_)) => NUMBER,
        Kind::Function if c.is_boolean_function(id) => INEQUALITY,
        Kind::Function => FUNCTION,
        Kind::Image => IMAGE,
        Kind::List => LIST,
        Kind::Locus => LOCUS,
        Kind::Number => NUMBER,
        Kind::Polygon => POLYGON,
        Kind::PolyLine => POLYLINE,
        Kind::Text => TEXT,
        Kind::Vector => VECTOR,
        Kind::Segment => SEGMENT,
        Kind::Ray => RAY,
        // every other object takes the style of a line
        _ => LINE,
    }
}

/// The properties the dialog offers for the default style `kind`: the
/// panels of `PropertiesPanelD` for its default object. The layer is left
/// out, a new object goes on the topmost layer in use.
pub fn fields(kind: i32) -> Vec<Field> {
    use Field::*;
    Field::ALL
        .iter()
        .copied()
        .filter(|&field| {
            let fill = matches!(
                kind,
                CONIC | SECTOR | POLYGON | ANGLE | LOCUS | FUNCTION_NVAR | INEQUALITY
            );
            let point = (POINT_FREE..=POINT_COMPLEX).contains(&kind);
            let label = !matches!(kind, TEXT | IMAGE);
            let line = matches!(
                kind,
                LINE | SEGMENT
                    | RAY
                    | POLYLINE
                    | VECTOR
                    | CONIC
                    | SECTOR
                    | FUNCTION
                    | POLYGON
                    | LOCUS
                    | NUMBER
                    | ANGLE
            );
            match field {
                // the visibility of a number is not taken over
                Visible => kind != NUMBER && kind != ANGLE,
                ShowLabel | LabelMode => label,
                Fixed => !matches!(kind, NUMBER | BOOLEAN),
                Auxiliary | Tooltip | Selectable => true,
                CheckboxFixed => kind == BOOLEAN,
                Color => kind != IMAGE,
                FillOpacity => fill || kind == IMAGE,
                FillType | FillInverse | HatchAngle | HatchDistance => {
                    fill && !matches!(kind, FUNCTION_NVAR | INEQUALITY)
                }
                TextBackground | TextSize | TextSerif | TextBold | TextItalic | TextLatex => {
                    kind == TEXT
                }
                PointSize | PointStyle => point || kind == LIST,
                Thickness | LineOpacity => line,
                LineType => matches!(kind, LINE | SEGMENT | RAY),
                AngleInterval | RightAngle | AngleRadius | AngleDecoration => kind == ANGLE,
                OutlyingIntersections => matches!(kind, SEGMENT | RAY | SECTOR),
                SegmentStart | SegmentEnd | SegmentDecoration => kind == SEGMENT,
                VectorArrow => kind == VECTOR,
                LineEquation => kind == LINE,
                ConicEquation => kind == CONIC,
                SliderMin | SliderMax => matches!(kind, NUMBER | ANGLE),
                SliderWidth | SliderHorizontal | SliderFixed => kind == NUMBER,
                AnimationSpeed | AnimationMode => {
                    matches!(kind, NUMBER | ANGLE | POINT_ON_PATH)
                }
                _ => false,
            }
        })
        .collect()
}

const LINE_TYPES: [&str; 5] = ["0", "10", "15", "20", "30"];
const ENDS: [&str; 8] = [
    "default",
    "line",
    "arrow",
    "crows_foot",
    "arrow_outline",
    "arrow_filled",
    "circle_outline",
    "circle",
];

/// What the labels of a default style show, when it says so itself: a style
/// keeps its codes 5 to 9 for that, the lower ones stand for the usual
/// label of the kind (`GeoElement.setLabelMode`).
pub fn label_mode(style: &Style) -> Option<i32> {
    let mode = style.get("labelMode", "val")?.parse::<i32>().ok()?;
    (5..=9).contains(&mode).then(|| mode - 5)
}

/// The topmost layer of the default styles. The reference counts it as a
/// layer in use.
pub fn top_layer(styles: &Defaults) -> i32 {
    styles
        .styles()
        .filter_map(|style| style.get("layer", "val")?.parse().ok())
        .max()
        .unwrap_or(0)
}

/// The value of `field` in a default style, as the properties dialog shows
/// it; `None` for a property the style says nothing about.
pub fn value(style: &Style, field: Field) -> Option<String> {
    use Field::*;
    let text = |tag, key| style.get(tag, key).map(str::to_owned);
    let number = |tag, key| style.get(tag, key)?.parse::<f64>().ok();
    let flag = |tag: &str, key: &str, default: bool| {
        Some(
            style
                .get(tag, key)
                .map_or(default, |value| value == "true")
                .to_string(),
        )
    };
    let percent = |value: f64| Some((value * 100.0).round().to_string());
    let choice = |tag, key, names: &[&str]| {
        let value = style.get(tag, key)?;
        names
            .iter()
            .position(|name| *name == value)
            .map(|i| i.to_string())
    };
    match field {
        Visible => flag("show", "object", true),
        ShowLabel => flag("show", "label", true),
        LabelMode => {
            let mode = label_mode(style);
            let usual = i32::from(matches!(style.kind, NUMBER | ANGLE));
            Some(mode.unwrap_or(usual).to_string())
        }
        Fixed => flag("fixed", "val", false),
        Auxiliary => flag("auxiliary", "val", false),
        Selectable => flag("selectionAllowed", "val", true),
        Tooltip => text("tooltipMode", "val").or_else(|| Some("0".into())),
        CheckboxFixed => flag("checkbox", "fixed", false),
        Color => rgb(style, "objColor"),
        FillOpacity => number("objColor", "alpha")
            .filter(|alpha| (0.0..=1.0).contains(alpha))
            .and_then(percent),
        FillType => text("objColor", "fillType").or_else(|| Some("0".into())),
        FillInverse => flag("objColor", "inverseFill", false),
        HatchAngle => text("objColor", "hatchAngle").or_else(|| Some("45".into())),
        HatchDistance => text("objColor", "hatchDistance").or_else(|| Some("10".into())),
        TextBackground => match number("bgColor", "alpha") {
            Some(0.0) => Some(String::new()),
            _ => rgb(style, "bgColor").or_else(|| Some(String::new())),
        },
        TextSize => Some(
            number("font", "sizeM")
                .map_or(100.0, |size| size * 100.0)
                .to_string(),
        ),
        TextSerif => flag("font", "serif", false),
        TextBold | TextItalic => {
            let bits = number("font", "style").unwrap_or(0.0) as i32;
            let bit = if field == TextBold { 1 } else { 2 };
            Some((bits & bit != 0).to_string())
        }
        TextLatex => flag("isLaTeX", "val", false),
        PointSize => text("pointSize", "val"),
        PointStyle => text("pointStyle", "val"),
        // a slider shows half of the saved thickness
        Thickness if style.kind == NUMBER => {
            number("lineStyle", "thickness").map(|v| (v / 2.0).to_string())
        }
        Thickness => text("lineStyle", "thickness"),
        LineType => choice("lineStyle", "type", &LINE_TYPES),
        LineOpacity => number("lineStyle", "opacity").and_then(|v| percent(v / 255.0)),
        AngleRadius => text("arcSize", "val"),
        AngleInterval => text("angleStyle", "val"),
        RightAngle => flag("emphasizeRightAngle", "val", true),
        OutlyingIntersections => flag("outlyingIntersections", "val", false),
        AngleDecoration | SegmentDecoration => {
            text("decoration", "type").or_else(|| Some("0".into()))
        }
        SegmentStart => choice("startStyle", "val", &ENDS),
        SegmentEnd => choice("endStyle", "val", &ENDS),
        VectorArrow => choice("headStyle", "val", &["0", "1"]).or_else(|| Some("0".into())),
        LineEquation => choice("eqnStyle", "style", &["implicit", "explicit", "parametric"]),
        ConicEquation => choice("eqnStyle", "style", &["implicit", "specific", "parametric"]),
        SliderMin => text("slider", "min"),
        SliderMax => text("slider", "max"),
        SliderWidth => text("slider", "width"),
        SliderHorizontal => flag("slider", "horizontal", true),
        SliderFixed => flag("slider", "fixed", false),
        AnimationSpeed => Some(number("animation", "speed").unwrap_or(1.0).to_string()),
        AnimationMode => text("animation", "type"),
        _ => None,
    }
}

fn rgb(style: &Style, tag: &str) -> Option<String> {
    let channel = |key| style.get(tag, key)?.parse::<u8>().ok();
    let (r, g, b) = (channel("r")?, channel("g")?, channel("b")?);
    Some(format!("#{r:02X}{g:02X}{b:02X}"))
}

/// Changes one property of a default style. The answer is whether the
/// value is one the property can have.
pub fn set(styles: &mut Defaults, kind: i32, field: Field, raw: &str) -> bool {
    use crate::properties::Input;
    use Field::*;
    let raw = raw.trim();
    if !fields(kind).contains(&field) {
        return false;
    }
    let slider = kind == NUMBER && field == Thickness;
    let valid = match field.input() {
        Input::Integer(min, max) if !slider => {
            raw.parse::<i32>().is_ok_and(|v| (min..=max).contains(&v))
        }
        Input::Integer(..) => raw
            .parse::<f64>()
            .is_ok_and(|v| (0.5..=f64::from(i32::MAX) / 2.0).contains(&v)),
        Input::Number(min, max) => raw.parse::<f64>().is_ok_and(|v| (min..=max).contains(&v)),
        Input::Choice(choices) => raw.parse::<usize>().is_ok_and(|v| v < choices.len()),
        Input::Check => raw.parse::<bool>().is_ok(),
        Input::Color => hex(raw).is_some() || raw.is_empty() && field == TextBackground,
        Input::Text if matches!(field, SliderMin | SliderMax) => {
            raw.parse::<f64>().is_ok_and(f64::is_finite)
        }
        Input::Text | Input::Multiline => true,
    };
    if !valid {
        return false;
    }
    let index = || raw.parse::<usize>().unwrap_or(0);
    let number = || raw.parse::<f64>().unwrap_or(0.0);
    let owned = raw.to_owned();
    let mut put = |tag: &str, key: &str, value: String| styles.set(kind, tag, key, value);
    match field {
        Visible => put("show", "object", owned),
        ShowLabel => put("show", "label", owned),
        LabelMode => put("labelMode", "val", (index() + 5).to_string()),
        Fixed => put("fixed", "val", owned),
        Auxiliary => put("auxiliary", "val", owned),
        Selectable => put("selectionAllowed", "val", owned),
        Tooltip => put("tooltipMode", "val", owned),
        CheckboxFixed => put("checkbox", "fixed", owned),
        Color => {
            let [r, g, b] = hex(raw).unwrap_or_default();
            put("objColor", "r", r.to_string())
                && put("objColor", "g", g.to_string())
                && put("objColor", "b", b.to_string())
        }
        FillOpacity => put("objColor", "alpha", (number() / 100.0).to_string()),
        FillType => put("objColor", "fillType", owned),
        FillInverse => put("objColor", "inverseFill", owned),
        HatchAngle => put("objColor", "hatchAngle", owned),
        HatchDistance => put("objColor", "hatchDistance", owned),
        TextBackground => {
            let [r, g, b] = hex(raw).unwrap_or([255; 3]);
            let alpha = if raw.is_empty() { "0" } else { "255" };
            put("bgColor", "r", r.to_string())
                && put("bgColor", "g", g.to_string())
                && put("bgColor", "b", b.to_string())
                && put("bgColor", "alpha", alpha.into())
        }
        TextSize => put("font", "sizeM", (number() / 100.0).to_string()),
        TextSerif => put("font", "serif", owned),
        TextBold | TextItalic => {
            let bit = if field == TextBold { 1 } else { 2 };
            let bits = styles
                .style(kind)
                .and_then(|style| style.get("font", "style")?.parse::<i32>().ok())
                .unwrap_or(0);
            let bits = if raw == "true" {
                bits | bit
            } else {
                bits & !bit
            };
            styles.set(kind, "font", "style", bits.to_string())
        }
        TextLatex => put("isLaTeX", "val", owned),
        PointSize => put("pointSize", "val", owned),
        PointStyle => put("pointStyle", "val", owned),
        Thickness if slider => put(
            "lineStyle",
            "thickness",
            (number() * 2.0).round().to_string(),
        ),
        Thickness => put("lineStyle", "thickness", owned),
        LineType => put("lineStyle", "type", LINE_TYPES[index()].into()),
        LineOpacity => put(
            "lineStyle",
            "opacity",
            (number() * 255.0 / 100.0).round().to_string(),
        ),
        AngleRadius => put("arcSize", "val", owned),
        AngleInterval => put("angleStyle", "val", owned),
        RightAngle => put("emphasizeRightAngle", "val", owned),
        OutlyingIntersections => put("outlyingIntersections", "val", owned),
        AngleDecoration | SegmentDecoration => put("decoration", "type", owned),
        SegmentStart => put("startStyle", "val", ENDS[index()].into()),
        SegmentEnd => put("endStyle", "val", ENDS[index()].into()),
        VectorArrow => put("headStyle", "val", ["0", "1"][index().min(1)].into()),
        LineEquation => put(
            "eqnStyle",
            "style",
            ["implicit", "explicit", "parametric"][index()].into(),
        ),
        ConicEquation => put(
            "eqnStyle",
            "style",
            ["implicit", "specific", "parametric"][index()].into(),
        ),
        SliderMin => put("slider", "min", owned),
        SliderMax => put("slider", "max", owned),
        SliderWidth => put("slider", "width", owned),
        SliderHorizontal => put("slider", "horizontal", owned),
        SliderFixed => put("slider", "fixed", owned),
        AnimationSpeed => put("animation", "speed", owned),
        AnimationMode => put("animation", "type", owned),
        _ => false,
    }
}

pub(crate) fn hex(raw: &str) -> Option<[u8; 3]> {
    let raw = raw.strip_prefix('#')?;
    if raw.len() != 6 {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(raw, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

/// Which labels of new objects are shown (`LabelVisibility`), the value of
/// `<labelingStyle>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Labeling {
    Automatic,
    On,
    Off,
    PointsOnly,
    Defaults,
}

impl Labeling {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Automatic, "Automatycznie"),
        (Self::On, "Wszystkie nowe obiekty"),
        (Self::Off, "Żadne nowe obiekty"),
        (Self::PointsOnly, "Tylko nowe punkty"),
        (Self::Defaults, "Według stylów domyślnych"),
    ];

    pub fn from_code(code: i32) -> Self {
        usize::try_from(code)
            .ok()
            .and_then(|i| Self::ALL.get(i))
            .map_or(Self::Automatic, |(style, _)| *style)
    }

    pub fn shows_everything(self) -> bool {
        matches!(self, Self::Automatic | Self::Defaults)
    }

    /// Whether the label of a new object is shown. `None` leaves it to the
    /// default style.
    pub fn shows(self, c: &Construction, id: Id) -> Option<bool> {
        let kind = c.kind(id);
        match self {
            // without the algebra view automatic is `Off` (`Workbench::labeling`)
            Self::Automatic | Self::Defaults => None,
            Self::On => Some(true),
            Self::Off => Some(
                kind == Kind::Boolean
                    || kind == Kind::Angle
                    || kind == Kind::Number && c.def(id).is_free(),
            ),
            Self::PointsOnly => Some(matches!(
                kind,
                Kind::Point | Kind::Number | Kind::Angle | Kind::Boolean
            )),
        }
    }
}
