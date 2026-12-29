//! Optional presentation overrides and numeric expressions owned by color channels.

use super::chart_parts::ChartParts;
use super::{AngleStyle, Construction, Def, Id, Kind, Value};
use crate::spreadsheet::Address;
use crate::{bound, expr};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub caption: Option<String>,
    pub label_mode: Option<i32>,
    pub fixed: Option<bool>,
    pub auxiliary: Option<bool>,
    pub selection_allowed: Option<bool>,
    pub tooltip: Option<i32>,
    pub point_size: Option<i32>,
    pub point_style: Option<i32>,
    pub line_type: Option<i32>,
    pub line_opacity: Option<i32>,
    /// `typeHidden` of `<lineStyle>`, which only the 3D view draws.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden_line_type: Option<i32>,
    #[serde(with = "saved_opacity")]
    pub fill_opacity: Option<f64>,
    pub fill: Option<FillStyle>,
    /// The fill read from a construction file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_fill: Option<SavedFill>,
    /// The colour a template gave a number or an angle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_color: Option<TemplateColor>,
    /// A numeric default can clear the algorithm's drawing, even when
    /// the visibility flag stays set. Recreating the number restores it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off_drawing: bool,
    pub text_background: Option<[u8; 4]>,
    /// The foreground read from the file, available to commands such as TableText.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_foreground: Option<[u8; 3]>,
    pub angle_radius: Option<i32>,
    pub right_angle: Option<bool>,
    pub label_offset: [Option<i32>; 2],
    pub segment_ends: [Option<u8>; 2],
    pub vector_arrow: Option<bool>,
    pub decoration: Option<u8>,
    pub slider_track_color: Option<[u8; 3]>,
    pub image_background: Option<bool>,
    pub image_interpolate: Option<bool>,
    pub playback: Option<Playback>,
    /// Whether the object leaves a trace.
    pub trace: Option<bool>,
    pub input_rounding: Option<super::control::NumberRounding>,
    /// An explicit reset overrides the rounding of an imported text.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub default_rounding: bool,
    /// The selected element of a drop-down list, from 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_index: Option<i32>,
    /// `<ordering val=>`, the order of the whiteboard's layer manager.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ordering: Option<f64>,
    /// Element tags a file saved that have no field of their own, kept for
    /// a snapshot. `file_tags` edits them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_tags: Option<SavedTags>,
    /// The styles of single bars or slices of a chart. Without a record the
    /// ones of the file count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parts: Option<ChartParts>,
    /// `<algebra labelVisible=>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub algebra_label: Option<bool>,
    /// The saved slider control flag, independent of the row label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slider_show_algebra: Option<bool>,
    /// `<fixedSize val=>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixed_size: Option<bool>,
    /// The `<animation>` a file saved for an object that is no slider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_animation: Option<SavedAnimation>,
    /// Definition labels of detached slider inputs, read again by
    /// processMinMaxList and processAnimationSpeedList on XML load.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detached_slider: Option<Box<DetachedSlider>>,
    /// Whether an intersection point draws only the parts of its lines
    /// near it (`<showTrimmed>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_trimmed: Option<bool>,
    /// Whether a slope field draws arrows (`drawArrow` of `<lineStyle>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draw_arrows: Option<bool>,
    /// Element tags of the file without a live field that the properties
    /// window edited, by name: the attributes in effect, none when the
    /// edit removed the tag. An edit wins over the tag of the same name the
    /// file saved (`saved_tags`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub file_tags: BTreeMap<String, Vec<(String, String)>>,
    /// The properties window evaluated an anonymous point again. Even
    /// identical text constructs a new point. Only the local journal
    /// needs this distinction. The XML always creates a fresh point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_point_revision: Option<u32>,
    pub edited_layer: bool,
    pub edited_thickness: bool,
    pub edited_slider: bool,
    /// Kept for the byte format of version 1 journals, including the
    /// value read from older snapshots. New edits only record CheckboxStyle.
    pub edited_checkbox: bool,
    pub dynamic: DynamicColor,
}

// JSON numbers cannot encode the opacity of an undefined numeric argument.
mod saved_opacity {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum Opacity {
        Number(f64),
        Undefined(Undefined),
    }

    #[derive(Serialize, Deserialize)]
    enum Undefined {
        #[serde(rename = "NaN")]
        Value,
    }

    pub(super) fn serialize<S: Serializer>(value: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
        value
            .map(|alpha| {
                if alpha.is_nan() {
                    Opacity::Undefined(Undefined::Value)
                } else {
                    Opacity::Number(alpha)
                }
            })
            .serialize(s)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
        Ok(
            Option::<Opacity>::deserialize(d)?.map(|opacity| match opacity {
                Opacity::Number(value) => value,
                Opacity::Undefined(_) => f64::NAN,
            }),
        )
    }
}

impl Appearance {
    /// The pictures the object names: raster assets of the construction and
    /// paths of built-in ones.
    pub fn image_names(&self) -> impl Iterator<Item = &str> {
        let saved = self
            .saved_fill
            .as_ref()
            .and_then(|fill| fill.style.as_ref());
        let fills = self.fill.iter().chain(saved).map(|fill| &fill.image);
        let parts = self.parts.iter().flat_map(ChartParts::values);
        fills
            .chain(parts.map(|part| &part.image))
            .filter_map(Option::as_deref)
    }

    /// The names of [`Self::image_names`], for a document that has to give
    /// its assets other ones.
    pub fn image_names_mut(&mut self) -> impl Iterator<Item = &mut String> {
        let saved = self
            .saved_fill
            .as_mut()
            .and_then(|fill| fill.style.as_mut());
        let fills = self
            .fill
            .iter_mut()
            .chain(saved)
            .map(|fill| &mut fill.image);
        let parts = self.parts.iter_mut().flat_map(ChartParts::values_mut);
        fills.chain(parts.map(|part| &mut part.image)).flatten()
    }

    /// Archives use code 9. Older native snapshots stored the dialog index 4.
    pub fn label_mode(&self) -> Option<i32> {
        self.label_mode.map(|mode| if mode == 4 { 9 } else { mode })
    }

    /// GeoList.setAngleStyle leaves the original member styles alone until
    /// the first change from the list's initial anticlockwise interval.
    pub(crate) fn list_angle_override(&self) -> Option<AngleStyle> {
        let mut applied = None;
        if let Some(saved) = self.saved_tags.as_ref().filter(|tags| tags.class == "list") {
            for tag in &saved.tags {
                if self.file_tags.contains_key(&tag.name) {
                    continue;
                }
                let val = tag
                    .attributes
                    .iter()
                    .find(|[key, _]| key == "val")
                    .map(|attr| attr[1].as_str());
                let previous = applied.unwrap_or_default();
                let next = match tag.name.as_str() {
                    "angleStyle" => val
                        .and_then(|s| s.parse().ok())
                        .map_or(previous, AngleStyle::from_xml),
                    "allowReflexAngle" if val == Some("true") => AngleStyle::Anticlockwise,
                    "allowReflexAngle" => AngleStyle::NotReflex,
                    "forceReflexAngle" if val == Some("true") => AngleStyle::Reflex,
                    "forceReflexAngle" if previous == AngleStyle::Reflex => {
                        AngleStyle::Anticlockwise
                    }
                    _ => continue,
                };
                if next != previous {
                    applied = Some(next);
                }
            }
        }
        // The dialog writes a modern angleStyle after any legacy flags.
        self.file_tags
            .get("angleStyle")
            .and_then(|attrs| attrs.iter().find(|(key, _)| key == "val"))
            .and_then(|(_, value)| value.parse().ok())
            .map(AngleStyle::from_xml)
            .or(applied)
    }

    fn list_selection(&self) -> i32 {
        self.selected_index
            .or_else(|| {
                if let Some(attrs) = self.file_tags.get("selectedIndex") {
                    return attrs.iter().find(|(key, _)| key == "val")?.1.parse().ok();
                }
                let tags = self.saved_tags.as_ref()?.tags.iter();
                tags.rev()
                    .find(|tag| tag.name == "selectedIndex")?
                    .attributes
                    .iter()
                    .find(|[key, _]| key == "val")?[1]
                    .parse()
                    .ok()
            })
            .unwrap_or(0)
    }
}

/// The interior pattern of an object, as the fill attributes of `<objColor>`
/// save it (`fillType`, `hatchAngle`, `hatchDistance`, `fillSymbol`,
/// `inverseFill`, `image`). A dialog edit stores the whole record as it is in
/// effect.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FillStyle {
    /// 0 plain, 1 hatched, 2 cross-hatched, 3 chessboard, 4 dotted,
    /// 5 honeycomb, 6 brick, 7 weaving, 8 symbols, 9 image.
    pub pattern: u8,
    /// The angle in degrees and the distance in pixels of a hatch.
    pub hatch: Option<[i32; 2]>,
    pub symbol: Option<String>,
    pub inverse: Option<bool>,
    /// The raster asset a command gave the object (`graphicsadapter`'s file
    /// name), or the path of a built-in picture. `None` keeps the image the
    /// file saved. It stays on the object whatever the pattern is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

impl FillStyle {
    /// The index of the image fill (`FillType.IMAGE`).
    pub const IMAGE: u8 = 9;

    /// `FillType.isHatch`: every pattern but the plain fill and the image.
    pub fn is_hatch(&self) -> bool {
        self.pattern != 0 && self.pattern != Self::IMAGE
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedFill {
    #[serde(with = "saved_opacity")]
    pub opacity: Option<f64>,
    pub style: Option<FillStyle>,
}

/// The colour a template or a default style left a number or an angle, and
/// whether the view drew it then. While both stay, no colour was chosen for the
/// object (`GeoElement.isColorSet`) and a file does not name it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TemplateColor {
    pub color: [u8; 3],
    pub drawn: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DynamicColor {
    pub edited: bool,
    pub space: u8,
    pub channels: [Option<String>; 4],
}

/// The tags of `saved_tags`, for the `type` of element they were read for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTags {
    pub class: String,
    pub tags: Vec<SavedTag>,
}

/// One saved tag with its attributes in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTag {
    pub name: String,
    pub attributes: Vec<[String; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<SavedTag>,
}

/// Removing an input leaves the last value on the slider. Its
/// unnamed GeoNumeric still prints a definition until the next XML
/// read. A snapshot of the journal retains the distinction.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetachedSlider {
    pub bounds: [Option<String>; 2],
    pub step: Option<String>,
    pub speed: Option<String>,
    pub step_label: Option<String>,
}

impl DetachedSlider {
    pub fn sources_mut(&mut self) -> impl Iterator<Item = &mut String> {
        self.bounds
            .iter_mut()
            .chain([&mut self.step, &mut self.speed, &mut self.step_label])
            .flatten()
    }
}

/// The attributes of `<animation step= speed= type= playing=>` as written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedAnimation {
    pub step: Option<String>,
    pub speed: Option<String>,
    pub mode: u8,
    pub playing: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Playback {
    pub speed: f64,
    pub mode: u8,
    pub playing: bool,
}

// An unchanged dialog with an undefined speed must not replay its
// old settings over an animation that now has another speed object.
impl PartialEq for Playback {
    fn eq(&self, other: &Self) -> bool {
        self.playing == other.playing
            && self.mode == other.mode
            && (self.speed == other.speed || self.speed.is_nan() && other.speed.is_nan())
    }
}

/// Only literal finite bounds can be checked without evaluating a draw.
/// The file reader normalizes the command brackets before validation.
pub fn random_color_bounds(source: &str) -> Option<[f64; 2]> {
    let (name, args) = crate::script::split_call(source)?;
    let ("Random" | "RandomBetween", [lo, hi]) = (name, args.as_slice()) else {
        return None;
    };
    let bounds = [
        lo.trim().parse::<f64>().ok()?,
        hi.trim().parse::<f64>().ok()?,
    ];
    bounds.iter().all(|n| n.is_finite()).then_some(bounds)
}

pub(super) enum Channel {
    Random([f64; 2], i32),
    Literal(f64),
    Object(Id),
    Expression(Box<expr::Entry>),
}

impl DynamicColor {
    /// The object's static color in the selected coordinate system.
    pub fn components(&self, rgb: [u8; 3]) -> [f64; 3] {
        let [r, g, b] = rgb.map(|v| f64::from(v) / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let chroma = max - min;
        let light = (max + min) * 0.5;
        let hue = if chroma == 0.0 {
            0.0
        } else if max == r {
            ((g - b) / chroma).rem_euclid(6.0) / 6.0
        } else if max == g {
            ((b - r) / chroma + 2.0) / 6.0
        } else {
            ((r - g) / chroma + 4.0) / 6.0
        };
        match self.space {
            1 => [hue, if max == 0.0 { 0.0 } else { chroma / max }, max],
            2 => [
                hue,
                if chroma == 0.0 {
                    0.0
                } else {
                    chroma / (1.0 - (2.0 * light - 1.0).abs())
                },
                light,
            ],
            _ => [r, g, b],
        }
    }
}

static DEFAULT: Appearance = Appearance {
    caption: None,
    label_mode: None,
    fixed: None,
    auxiliary: None,
    selection_allowed: None,
    tooltip: None,
    point_size: None,
    point_style: None,
    line_type: None,
    line_opacity: None,
    hidden_line_type: None,
    fill_opacity: None,
    fill: None,
    saved_fill: None,
    template_color: None,
    off_drawing: false,
    text_background: None,
    saved_foreground: None,
    angle_radius: None,
    right_angle: None,
    label_offset: [None; 2],
    segment_ends: [None; 2],
    vector_arrow: None,
    decoration: None,
    slider_track_color: None,
    image_background: None,
    image_interpolate: None,
    playback: None,
    trace: None,
    input_rounding: None,
    default_rounding: false,
    selected_index: None,
    ordering: None,
    saved_tags: None,
    parts: None,
    algebra_label: None,
    slider_show_algebra: None,
    fixed_size: None,
    saved_animation: None,
    detached_slider: None,
    show_trimmed: None,
    draw_arrows: None,
    file_tags: BTreeMap::new(),
    start_point_revision: None,
    edited_layer: false,
    edited_thickness: false,
    edited_slider: false,
    edited_checkbox: false,
    dynamic: DynamicColor {
        edited: false,
        space: 0,
        channels: [None, None, None, None],
    },
};

pub const FREE_POINT_SIZE: i32 = 5;
pub const DEPENDENT_POINT_SIZE: i32 = 4;
pub const DEFAULT_LINE_OPACITY: i32 = 178;

/// The size assigned when a point or list has no saved style.
pub fn default_point_size(c: &Construction, id: Id) -> i32 {
    use crate::algo::path::PathDef;
    let def = c.def(id);
    if c.kind(id) == Kind::List
        || def.is_free()
        || matches!(
            def,
            Def::Path(PathDef::On { .. } | PathDef::OnParam { .. } | PathDef::InRegion { .. })
        )
    {
        FREE_POINT_SIZE
    } else {
        DEPENDENT_POINT_SIZE
    }
}

/// The default opacity of the outline, in the native 0 to 255 range.
pub fn default_line_opacity(c: &Construction, id: Id) -> Option<i32> {
    match c.kind(id) {
        Kind::Point
        | Kind::Text
        | Kind::Boolean
        | Kind::FunctionNVar
        | Kind::List
        | Kind::PieChart => None,
        Kind::Function if c.is_boolean_function(id) || matches!(c.def(id), Def::Chart(_)) => None,
        Kind::Number | Kind::Angle if c.has_slider_bounds(id) => Some(100),
        Kind::Number => Some(204),
        _ => Some(DEFAULT_LINE_OPACITY),
    }
}

/// The class default for the native hidden-line style.
pub fn default_hidden_line_type(kind: Kind) -> i32 {
    if kind == Kind::Angle {
        2
    } else {
        1
    }
}

/// The native label mode before a file or a style edit selects one.
///
/// `GeoNumeric.setLabelModeDefault` gives a number or an angle its name and
/// value when the labeling style is not off (`LABEL_NAME_VALUE`); every other
/// class keeps `GeoElement`'s field default, and only `GeoPieChart`, which is
/// not a `GeoNumeric`, saves the default mode 4.
pub fn default_label_mode(c: &Construction, id: Id) -> i32 {
    match c.kind(id) {
        Kind::PieChart => 4,
        Kind::Number | Kind::Angle => 1,
        _ => 0,
    }
}

/// ConstructionDefaults fixes one-variable functions from the function style.
/// AlgebraProcessor.setEquationLabelAndVisualStyle also fixes implicit
/// equations entered by the user, including those with no coefficient matrix,
/// and the equation of a line or a conic: here only in a spreadsheet cell,
/// which survives Delete, a cut and an empty input until it is unlocked
/// (`spreadsheet-heldcells`).
/// AlgoBoxPlot locks its output when it installs the drawing.
pub fn default_fixed(c: &Construction, id: Id) -> bool {
    (matches!(c.def(id), Def::Chart(chart) if chart.is_box_plot()) && !c.number_off_drawing(id))
        || (c.kind(id) == Kind::Function && !c.is_boolean_function(id) && c.chart(id).is_none())
        || (c.kind(id) == Kind::ImplicitCurve && c.is_expression_implicit(id))
        || (matches!(c.def(id), Def::Equation(_) | Def::ImplicitCurve(_))
            && Address::parse(c.label(id)).is_some()
            && c.is_equation_copy(id))
}

/// The default background set on interactive controls by ConstructionDefaults.
pub fn default_control_background(kind: Kind) -> Option<[u8; 4]> {
    match kind {
        Kind::Button => Some([101, 87, 210, 255]),
        Kind::InputBox => Some([255, 255, 255, 255]),
        _ => None,
    }
}

impl Construction {
    pub fn angle_radius(&self, id: Id, angle: super::angle::AngleGeometry, scale: f64) -> f64 {
        self.appearance(id).angle_radius.map_or_else(
            || angle.radius(scale),
            |cap| angle.radius_with_cap(scale, f64::from(cap.clamp(10, 100))),
        )
    }

    /// The colour the object has now, for [`Appearance::template_color`].
    pub fn as_template_color(&self, id: Id) -> Option<TemplateColor> {
        Some(TemplateColor {
            color: self.drawing_style(id).color?,
            drawn: self.has_slider_bounds(id)
                || self.is_drawn_number(id)
                || self.number_off_drawing(id),
        })
    }

    /// Whether the number or angle still has the colour a template
    /// gave it. Dynamic channels are separate from isColorSet.
    /// A change of kind or drawing status can set a new colour.
    pub fn keeps_template_color(&self, id: Id) -> bool {
        let look = self.appearance(id);
        matches!(self.kind(id), Kind::Number | Kind::Angle)
            && look.template_color.is_some()
            && look.template_color == self.as_template_color(id)
    }

    /// The fallback colour of a plain number in the algebra view
    /// does not count as an explicit foreground in GeoNumeric.
    pub fn has_default_number_color(&self, id: Id) -> bool {
        self.kind(id) == Kind::Number
            && !self.has_slider_bounds(id)
            && !self.is_drawn_number(id)
            && self.drawing_style(id).color.is_none()
            && self.appearance(id).saved_foreground.is_none()
    }

    /// A chart, an area or a slope: a number the view draws that is no slider
    /// (`GeoNumeric.isFillable`, a drawn number with a drawing algorithm).
    pub fn is_drawn_number(&self, id: Id) -> bool {
        use crate::algo::measure::MeasureDef;
        self.kind(id) == Kind::Number
            && (self.is_function_area(id)
                || matches!(
                    self.def(id),
                    Def::Measure(MeasureDef::Slope(_)) | Def::Chart(_)
                ))
    }

    /// Formula results without their own drawing algorithm lose the
    /// temporary track set by CmdSlider on the first XML read. From
    /// then on, GeoNumeric leaves the show tag out of the file.
    pub fn is_undrawn_scalar_formula(&self, id: Id) -> bool {
        let formula = match self.def(id) {
            Def::Expr(_) => self.kind(id).is_number(),
            Def::Distance(..) => self.kind(id) == Kind::Number,
            _ => false,
        };
        formula
            && !self.has_slider_track(id)
            && self.inherited_scalar_drawing(id) != Some(true)
            && !self.is_drawn_number(id)
    }

    /// Whether the number or angle copies a drawable one: an angle of the
    /// `Angle` command, or a slider that is `shown`. Such a copy has no
    /// track, but unlike other formulas it keeps its show tag in the file.
    pub fn copies_drawable_scalar(&self, id: Id, shown: impl Fn(Id) -> bool) -> bool {
        expr::scalar_copy::copies_drawable(self, id, &|source| {
            self.has_slider_bounds(source) && shown(source)
        })
    }

    pub fn number_off_drawing(&self, id: Id) -> bool {
        self.kind(id) == Kind::Number
            && self.appearance(id).off_drawing
            && !self.has_slider_bounds(id)
    }

    pub fn appearance(&self, id: Id) -> &Appearance {
        self.appearances.get(&id).unwrap_or(&DEFAULT)
    }

    pub fn appearances(&self) -> impl Iterator<Item = (Id, &Appearance)> {
        self.appearances.iter().map(|(&id, style)| (id, style))
    }

    /// The selected element of a list, from zero.
    pub(crate) fn list_selected_index(&self, id: Id) -> usize {
        let count = match self.value(id) {
            super::Value::List { len } => len as usize,
            _ => 0,
        };
        usize::try_from(self.appearance(id).list_selection())
            .ok()
            .filter(|&index| index < count)
            .unwrap_or(0)
    }

    pub(super) fn clamp_list_selection(&mut self, id: Id) {
        let super::Value::List { len } = self.value(id) else {
            return;
        };
        if let Some(style) = self.appearances.get_mut(&id) {
            let index = style.list_selection();
            if index != 0 && (index < 0 || index as u32 >= len) {
                style.selected_index = Some(0);
                self.last_update_requires_replay = true;
            }
        }
    }

    pub fn set_appearance(&mut self, id: Id, style: Appearance) -> Result<(), String> {
        let start = self.given_vector_start(id);
        self.set_appearance_inner(id, style, false)?;
        // the points on a vector and what else reads where it starts
        if start != self.given_vector_start(id) {
            self.propagate(id);
        }
        Ok(())
    }

    /// `setAuxiliaryObject(true)`, which leaves the rest of the look as it is.
    pub(crate) fn set_auxiliary(&mut self, id: Id) {
        self.appearances.entry(id).or_default().auxiliary = Some(true);
    }

    /// When replaying after deletion, an invalid color source is discarded
    /// while the other presentation fields are retained.
    pub(crate) fn restore_appearance(&mut self, id: Id, style: Appearance) {
        let _ = self.set_appearance_inner(id, style, true);
    }

    pub(super) fn set_appearance_inner(
        &mut self,
        id: Id,
        mut style: Appearance,
        tolerate_missing: bool,
    ) -> Result<(), String> {
        if !self.exists(id) {
            return Err("object is missing".into());
        }
        style.parts = match self.checked_chart_parts(id, style.parts) {
            Err(_) if tolerate_missing => None,
            parts => parts?,
        };
        let mut changed = [const { None }; 4];
        for (i, update) in changed.iter_mut().enumerate() {
            if style.dynamic.channels[i] == self.appearance(id).dynamic.channels[i] {
                continue;
            }
            let Some(source) = style.dynamic.channels[i].as_deref() else {
                *update = Some(None);
                continue;
            };
            if let Some(bounds) = random_color_bounds(source) {
                // Don't advance the stream until the other channels validate.
                *update = Some(Some(Channel::Random(bounds, 0)));
            } else if let Some(channel) = self.prepare_color_channel(source) {
                *update = Some(Some(channel));
            } else if tolerate_missing {
                style.dynamic.channels[i] = None;
                *update = Some(None);
            } else {
                return Err("invalid numeric color channel".into());
            }
        }
        if style.dynamic != self.appearance(id).dynamic {
            self.edit_tool_color(id);
        }
        if changed.iter().any(Option::is_some) {
            self.channel_words = None;
            let channels = self.appearance_channels.entry(id).or_default();
            for (channel, update) in channels.iter_mut().zip(changed) {
                if let Some(mut update) = update {
                    if let Some(Channel::Random([lo, hi], value)) = &mut update {
                        *value = expr::integer_between(&self.random, *lo, *hi);
                    }
                    *channel = update;
                }
            }
            if channels.iter().all(Option::is_none) {
                self.appearance_channels.remove(&id);
            }
        }
        if let Some(caption) = &style.caption {
            if let Ok(index) = self.controls.binary_search_by_key(&id, |(id, _)| *id) {
                self.controls[index].1.caption.clone_from(caption);
            }
        }
        if let Some(image) = self.images.instances.get_mut(&id) {
            image.style.background = style.image_background.unwrap_or(image.style.background);
            image.style.interpolate = style.image_interpolate.unwrap_or(image.style.interpolate);
            if let Some(alpha) = style.fill_opacity {
                image.style.alpha = alpha.clamp(0.0, 1.0) as f32;
            }
            // `setFillImage` of an image changes the picture it shows. Its
            // name stays the one of its line, unless that names no picture.
            if let Some(name) = style.fill.as_ref().and_then(|fill| fill.image.as_deref()) {
                if let Some((_, asset)) = self.images.assets.get(name) {
                    image.asset = asset.clone();
                    if image.name.is_empty() {
                        image.name = name.into();
                    }
                }
            }
        }
        if style.playback != self.appearance(id).playback {
            if let Some(playback) = style.playback {
                use super::animation::{Animation, AnimationMode};
                // the increment is the one of the slider, also when its
                // command gave it
                let step = match self.animations.get(&id) {
                    Some(&animation) => (!animation.auto_step).then_some(animation.step),
                    None => self.read_fresh_animation(id, |_, animation| {
                        (!animation.auto_step).then_some(animation.step)
                    }),
                };
                let mode = AnimationMode::from_code(i64::from(playback.mode));
                let mut animation = Animation::saved(step, playback.speed, mode, playback.playing);
                if let Some(previous) = self.animations.get(&id) {
                    animation.resume_from(previous);
                }
                // Replay may see the object's initial speed here and a
                // later frame's speed in playback. Keep the definition
                // through start/stop and mode edits. An actual speed
                // edit supplies a new saved source below.
                if let Some(old) = self.animations.get(&id) {
                    animation.speed_object = old.speed_object;
                } else if playback.speed == 1.0 {
                    // The dialog shows 1 until the object first animates;
                    // it starts with the speed of its command.
                    let fresh = self.fresh_animation(id);
                    animation.speed = fresh.speed;
                    animation.speed_object = fresh.speed_object;
                }
                self.restore_animation(id, animation, playback.playing);
                if !self.has_animations() {
                    self.set_animation_running(false);
                }
            }
        }
        let previous_speed = self
            .appearance(id)
            .saved_animation
            .as_ref()
            .and_then(|animation| animation.speed.as_deref());
        if let Some(saved) = &style.saved_animation {
            if let Some(source) = saved
                .speed
                .as_deref()
                .filter(|&source| Some(source) != previous_speed)
            {
                if style.playback.is_some() {
                    self.set_playback_speed(id, source)?;
                } else if !saved.playing
                    // A missing numeric value at one end prevents
                    // playback, but the XML reader still links the speed.
                    && (self.is_animatable(id) || self.has_slider_track(id))
                    && self.set_playback_speed(id, source).is_ok()
                {
                    self.set_animation_mode(id, saved.mode);
                }
            }
        }
        let rounding_changed = style.input_rounding != self.appearance(id).input_rounding
            || style.default_rounding != self.appearance(id).default_rounding;
        let point_size_changed = style.point_size != self.appearance(id).point_size;
        let angle_changed = self.kind(id) == Kind::List
            && style.list_angle_override() != self.appearance(id).list_angle_override();
        let selection_changed = self.kind(id) == super::Kind::List
            && style.list_selection() != self.appearance(id).list_selection();
        let background_changed = style.text_background != self.appearance(id).text_background;
        let dynamic_color_changed = style.dynamic != self.appearance(id).dynamic;
        let animation = style.saved_animation.iter();
        let animation = animation.flat_map(|saved| [&saved.step, &saved.speed]);
        let texts = style.dynamic.channels.iter().chain(animation).flatten();
        let anchor = style.file_tags.get("startPoint").into_iter().flatten();
        for text in texts.chain(anchor.map(|(_, text)| text)) {
            self.show_named_outputs(text);
        }
        if style.start_point_revision != self.appearance(id).start_point_revision {
            self.anchor_paths.assign(id, None);
        }
        self.undrawn_starts.remove(&id);
        self.appearances.insert(id, style);
        self.remember_anchor_paths(id);
        self.remember_start_point(id);
        let angles_updated =
            angle_changed && matches!(self.def(id), Def::Expr(def) if self.update_expr(id.0, def));
        if selection_changed {
            self.clamp_list_selection(id);
        }
        if selection_changed || angles_updated {
            self.propagate(id);
        }
        if background_changed || dynamic_color_changed {
            self.refresh_tables_for_style(id);
        }
        if rounding_changed && !angle_changed {
            self.refresh_text_rounding(id);
        }
        match self.def(id) {
            super::Def::Chart(def)
                if point_size_changed
                    && self
                        .chart(id)
                        .is_some_and(|chart| chart.dot_stack.is_some())
                    && self.update_chart(id, def)
                    && self
                        .chart(id)
                        .is_some_and(|chart| chart.dot_views.is_none()) =>
            {
                self.propagate(id);
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn prepare_color_channel(&self, source: &str) -> Option<Channel> {
        if let Ok(value) = source.parse::<f64>() {
            return value.is_finite().then_some(Channel::Literal(value));
        }
        if let Some(id) = self.id(source) {
            let kind = self.kind(id);
            return (kind.is_number() || kind == Kind::Boolean).then_some(Channel::Object(id));
        }
        expr::presentation_number(self, source).map(Channel::Expression)
    }

    /// The texts of the channels call the object with these `names` `to`.
    pub(super) fn rename_in_channels(&mut self, names: &[&str], to: &str) {
        let mut words = self.channel_words.take().unwrap_or_else(|| {
            let mut words: HashMap<String, Vec<_>> = HashMap::new();
            for &id in self.appearance_channels.keys() {
                let channels = &self.appearance(id).dynamic.channels;
                for (i, channel) in channels.iter().enumerate() {
                    for (_, word) in bound::words(channel.as_deref().unwrap_or_default()) {
                        words.entry(word.to_owned()).or_default().push((id, i));
                    }
                }
            }
            words
        });
        let readers = names.iter().filter_map(|&name| words.remove(name));
        let mut readers: Vec<_> = readers.flatten().collect();
        readers.sort_unstable();
        readers.dedup();
        for (id, i) in &readers {
            let style = self.appearances.get_mut(id).expect("style with channels");
            if let Some(channel) = &mut style.dynamic.channels[*i] {
                *channel =
                    bound::rename_words(channel, &|name| names.contains(&name).then_some(to));
            }
        }
        words.entry(to.to_owned()).or_default().extend(readers);
        self.channel_words = Some(words);
    }

    pub(super) fn channel_value(&self, channel: &Channel) -> Option<f64> {
        match channel {
            Channel::Literal(value) => Some(*value),
            Channel::Random(_, value) => Some(f64::from(*value)),
            Channel::Object(id) => match self.value(*id) {
                Value::Number(value) => Some(value),
                Value::Bool(value) => Some(f64::from(u8::from(value))),
                _ => None,
            },
            Channel::Expression(entry) => expr::presentation_value(self, entry),
        }
    }

    fn color_channel(value: f64) -> Option<f64> {
        value.is_finite().then(|| {
            let x = value.rem_euclid(2.0);
            x.min(2.0 - x)
        })
    }

    /// The channels that colour `id` and their colour space.
    fn color_channels(&self, id: Id) -> Option<([Option<f64>; 4], u8)> {
        self.tool_color_values(id).or_else(|| {
            let channels = self.appearance_channels.get(&id)?;
            Some((
                std::array::from_fn(|i| {
                    let value = self.channel_value(channels[i].as_ref()?);
                    // GeoElement.getRGBFromList starts each supplied component
                    // at zero. An omitted channel keeps the base colour, and
                    // an undefined alpha still falls back to the saved opacity.
                    if i < 3 {
                        Some(value.filter(|v| v.is_finite()).unwrap_or(0.0))
                    } else {
                        value
                    }
                }),
                self.appearance(id).dynamic.space,
            ))
        })
    }

    pub fn dynamic_fill_opacity(&self, id: Id) -> Option<f64> {
        self.color_channels(id)?.0[3].and_then(Self::color_channel)
    }

    /// Whether the colour of `id` comes from numbers in the HSV or HSL space,
    /// where `GeoElement.getRGBFromList` gives it no opacity.
    pub fn has_opaque_dynamic_color(&self, id: Id) -> bool {
        self.color_channels(id)
            .is_some_and(|(_, space)| matches!(space, 1 | 2))
    }

    pub fn dynamic_color(&self, id: Id, rgb: [u8; 3]) -> Option<[u8; 3]> {
        let (channels, space) = self.color_channels(id)?;
        if channels[..3].iter().all(Option::is_none) {
            return None;
        }
        let dynamic = DynamicColor {
            space,
            ..DynamicColor::default()
        };
        let base = dynamic.components(rgb);
        let [x, y, z] =
            std::array::from_fn(|i| channels[i].and_then(Self::color_channel).unwrap_or(base[i]));
        let rgb = match space {
            1 | 2 => {
                let chroma = if space == 1 {
                    z * y
                } else {
                    (1.0 - (2.0 * z - 1.0).abs()) * y
                };
                let hue = (x * 6.0).rem_euclid(6.0);
                let mid = chroma * (1.0 - (hue.rem_euclid(2.0) - 1.0).abs());
                let rgb = match hue as u8 {
                    0 => [chroma, mid, 0.0],
                    1 => [mid, chroma, 0.0],
                    2 => [0.0, chroma, mid],
                    3 => [0.0, mid, chroma],
                    4 => [mid, 0.0, chroma],
                    _ => [chroma, 0.0, mid],
                };
                let offset = if space == 1 {
                    z - chroma
                } else {
                    z - chroma * 0.5
                };
                rgb.map(|c| c + offset)
            }
            _ => [x, y, z],
        };
        // `GeoElement.getObjectColor` cuts an RGB channel off,
        // `GColor.newColorHSB` rounds it in floats and `newColorHSL` takes
        // 256 steps.
        Some(rgb.map(|v| match space {
            1 => (v as f32 * 255.0 + 0.5) as u8,
            2 => (256.0 * v).min(255.0) as u8,
            _ => (255.0 * v) as u8,
        }))
    }
}
