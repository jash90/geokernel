use super::*;
use crate::geom::Rgba;
use crate::properties::{
    EditError, Field, Input, DECIMAL_PLACES, MAX_EDIT_TARGETS, SIGNIFICANT_FIGURES,
};
use crate::views::ViewId;
use geo_import::export::ObjectStyle;
use geo_kernel::algo::point::CoordMode;
use geo_kernel::kernel::angle::AngleStyle;
use geo_kernel::kernel::animation::slider_degrees;
use geo_kernel::kernel::appearance::{Appearance, FillStyle, Playback};
use geo_kernel::kernel::control::{resolve_label_mode, NumberRounding};
use geo_kernel::kernel::text::TextFont;
use geo_kernel::kernel::EquationForm;

const MAX_INPUT: usize = 2048;
use crate::style::DYNAMIC_CAPTION;
const MAX_PROPAGATION: usize = 8192;
const LINE_TYPES: [i32; 5] = [0, 10, 15, 20, 30];

mod chart_parts;

/// The fill in effect as the record a dialog edit keeps
/// (`GeoElement.appendObjectColorXML` decides what is written): the angle
/// and the distance of a pattern only. Inverse filling is kept when it is
/// off too, so that it wins over the value the file saved. The symbol stays on the object whatever the pattern is, as
/// `fillSymbol` does in the reference, and is written with symbols only.
pub(super) fn fill_record(fill: &crate::fill::Fill) -> FillStyle {
    FillStyle {
        pattern: fill.pattern.code(),
        hatch: fill
            .pattern
            .is_hatch()
            .then_some([fill.angle, fill.distance]),
        symbol: fill.symbol.clone(),
        inverse: Some(fill.inverse),
        image: fill.image_name.clone(),
    }
}

/// The most the angle slider of a pattern reaches (`FillingPanelD`): only
/// 0 and 45 where the tile has no mismatches but at those.
fn hatch_angle_max(pattern: crate::hatching::Pattern) -> i32 {
    use crate::hatching::Pattern;
    match pattern {
        Pattern::Crosshatched | Pattern::Chessboard | Pattern::Weaving => 45,
        _ => 180,
    }
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn rgb(raw: &str) -> Option<[u8; 3]> {
    let raw = raw.strip_prefix('#').unwrap_or(raw);
    if raw.len() != 6 {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(raw, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

pub(super) fn saved_number_rounding(
    rounding: geo_import::export::Rounding,
) -> Option<NumberRounding> {
    use geo_import::export::Rounding;
    match rounding {
        Rounding::Decimals(digits) => u32::try_from(digits).ok().map(NumberRounding::Decimals),
        Rounding::SignificantFigures(digits) => u32::try_from(digits)
            .ok()
            .filter(|&digits| digits > 0)
            .map(NumberRounding::SignificantFigures),
    }
}

fn coords(position: TextPosition) -> (f64, f64) {
    match position {
        TextPosition::Screen { x, y } | TextPosition::World { x, y } => (x, y),
        _ => (0.0, 0.0),
    }
}

/// The animation of `id`: the one the kernel runs, else the one a file
/// saved for an object that is no slider, else the one the file saved for
/// a slider that was not playing (the reader sets its speed and type all
/// the same), else a new one.
pub(super) fn playback(
    c: &Construction,
    id: Id,
    file: Option<&geo_import::export::SliderAnimation>,
) -> Playback {
    let saved = c.appearance(id).saved_animation.as_ref();
    let (speed, mode, playing) = match (saved, file) {
        (Some(a), _) => (a.speed.as_deref(), Some(a.mode), a.playing),
        // one saved as playing that the kernel does not run is not playing
        (None, Some(a)) => (a.speed.as_deref(), Some(a.mode), false),
        (None, None) => (None, None, false),
    };
    c.animation(id).map_or(
        Playback {
            speed: speed
                .and_then(|speed| speed.parse().ok())
                .filter(|speed: &f64| speed.is_finite())
                .unwrap_or(1.0),
            mode: mode.unwrap_or_else(|| c.default_animation_mode(id).code()),
            playing,
        },
        |a| Playback {
            speed: a.speed,
            mode: a.mode.code(),
            playing: a.playing,
        },
    )
}

fn dynamic_channel(field: Field) -> usize {
    match field {
        Field::DynamicRed => 0,
        Field::DynamicGreen => 1,
        Field::DynamicBlue => 2,
        _ => 3,
    }
}

impl Workbench {
    pub(super) fn fixed(&self, id: Id) -> bool {
        let c = &self.construction;
        c.appearance(id)
            .fixed
            .or_else(|| self.file_lock(id))
            .unwrap_or_else(|| {
                geo_kernel::kernel::appearance::default_fixed(c, id)
                    || c.text_presentation(id).is_some_and(|t| t.fixed)
            })
    }

    /// The lock that the opened file gives the object. A file has a tag for a
    /// locked object only, and the reader unlocks every function and every
    /// equation before it reads the tags (`ConsElementXMLHandler.init`).
    pub(super) fn file_lock(&self, id: Id) -> Option<bool> {
        let c = &self.construction;
        let style = self.file_object_styles.get(c.label(id))?;
        let unlocked = matches!(c.kind(id), Kind::Function | Kind::ImplicitCurve)
            || matches!(c.def(id), geo_kernel::Def::Equation(_));
        style.fixed.or(unlocked.then_some(false))
    }

    pub fn property_value(&self, id: Id, field: Field) -> String {
        use Field::*;
        let c = &self.construction;
        let a = c.appearance(id);
        if let Some(detached) = &a.detached_slider {
            let source = match field {
                SliderMin => detached.bounds[0].as_deref(),
                SliderMax => detached.bounds[1].as_deref(),
                SliderStep => detached.step.as_deref(),
                AnimationSpeed => detached.speed.as_deref(),
                _ => None,
            };
            if let Some(source) = source {
                if field == SliderStep {
                    if c.fixed_slider_step(id).is_some_and(f64::is_nan) {
                        return String::new();
                    }
                    if let Some(text) = &detached.step_label {
                        return text.clone();
                    }
                    if crate::properties::is_angle_slider(c, id)
                        && c.constant_numeric_argument(source)
                    {
                        return slider_degrees(c.slider_step_value(id));
                    }
                }
                return c
                    .slider_step_label(source)
                    .unwrap_or_else(|| source.to_owned());
            }
        }
        let label = c.label(id);
        let saved = self.file_object_styles.get(label);
        let saved_style = saved.map(AsRef::as_ref);
        let file_animation = self
            .label_presentation
            .slider_animation
            .get(label)
            .or(saved_style.and_then(|style| style.animation.as_deref()));
        let drawing = c.drawing_style(id);
        let slider = c.slider_style(id);
        let checkbox = c.checkbox_style(id);
        let text = c.text_presentation(id).unwrap_or_default();
        let image = c.image(id);
        if image.is_some() && super::image_placement::is_image_field(field) {
            return self.image_property_value(id, field);
        }
        let show = |value: f64| value.to_string();
        let position = || {
            if c.slider_default_slot(id).is_some() {
                c.slider_position(id, slider)
            } else if let Some(xy) = c.checkbox_position(id) {
                xy
            } else if matches!(c.kind(id), Kind::Button | Kind::InputBox) {
                crate::widget::placement(c, id).1
            } else {
                coords(text.position)
            }
        };
        match field {
            Name => label.to_owned(),
            Definition => self.shown_definition(label).unwrap_or_default(),
            TextContent => c.text(id).unwrap_or_default().to_owned(),
            ImageCorner1 | ImageCorner2 | ImageCorner4 | ImageCenter | CenterImage => String::new(),
            Caption => a
                .caption
                .as_deref()
                // the caption a file gives a control is part of its line
                .or_else(|| c.control(id).map(|s| s.caption.as_str()))
                .or_else(|| saved.map(|s| s.caption.as_str()))
                .unwrap_or_default()
                .to_owned(),
            UseDynamicCaption => crate::style::uses_dynamic_caption(c, saved_style, id).to_string(),
            DynamicCaption => self.dynamic_caption(id).unwrap_or_default().to_owned(),
            Visible => self.is_visible(id).to_string(),
            InFirstView => self.in_view(id, ViewId::First).to_string(),
            InSecondView => self.in_view(id, ViewId::Second).to_string(),
            ShowLabel => drawing.show_label.to_string(),
            LabelMode => {
                let default = geo_kernel::kernel::appearance::default_label_mode(c, id);
                let mode = a.label_mode().or_else(|| saved.and_then(|s| s.label_mode));
                match mode.map_or(default, |mode| resolve_label_mode(mode, default)) {
                    9 => 4,
                    mode => mode,
                }
                .to_string()
            }
            Animating => playback(c, id, file_animation).playing.to_string(),
            Trace => a
                .trace
                .or_else(|| saved.and_then(|s| s.trace))
                .unwrap_or(false)
                .to_string(),
            Fixed => self.fixed(id).to_string(),
            Auxiliary => a
                .auxiliary
                .or_else(|| saved.and_then(|s| s.auxiliary))
                .unwrap_or(false)
                .to_string(),
            CheckboxFixed => checkbox.fixed.to_string(),
            ImageBackground => image.is_some_and(|im| im.style.background).to_string(),
            CoordStyle => match c.coordinate_mode(id) {
                Some(CoordMode::Polar) => "1",
                Some(CoordMode::Complex) => "2",
                _ => "0",
            }
            .to_owned(),
            AngleInterval if c.kind(id) == Kind::List => {
                self.file_tags(id).list_angle_style().xml_code().to_string()
            }
            AngleInterval => c.angle_style(id).unwrap_or_default().xml_code().to_string(),
            RightAngle => a
                .right_angle
                .or_else(|| saved.and_then(|s| s.emphasize_right_angle))
                .unwrap_or(true)
                .to_string(),
            OutlyingIntersections => c.allow_outlying_intersections(id).to_string(),
            Color => {
                let Rgba { r, g, b, .. } = self.palette().static_color(id);
                hex([r, g, b])
            }
            FillOpacity => show(
                (100.0
                    * a.fill_opacity
                        .or_else(|| image.map(|im| f64::from(im.style.alpha)))
                        .or_else(|| saved.and_then(|s| s.alpha))
                        .unwrap_or_else(|| crate::style::fill_opacity(c, id)))
                .round(),
            ),
            TextBackground => a
                .text_background
                .or_else(|| saved.and_then(|s| s.background))
                .filter(|color| color[3] != 0)
                .map_or(String::new(), |[r, g, b, _]| hex([r, g, b])),
            SliderTrackColor => hex(a
                .slider_track_color
                .or_else(|| saved?.background.map(|[r, g, b, _]| [r, g, b]))
                .unwrap_or_default()),
            PointSize => a
                .point_size
                .or_else(|| saved.and_then(|s| s.point_size))
                .unwrap_or(crate::style::point_radius(c, None, id) as i32)
                .to_string(),
            PointStyle => a
                .point_style
                .or_else(|| saved.and_then(|s| s.point_style))
                .unwrap_or(0)
                .clamp(0, 10)
                .to_string(),
            Thickness if c.has_slider_bounds(id) => show(f64::from(drawing.line_thickness) / 2.0),
            Thickness => drawing.line_thickness.to_string(),
            LineType => {
                let code = a
                    .line_type
                    .or_else(|| saved.and_then(|s| s.line.map(|line| line.kind)))
                    .unwrap_or(0);
                LINE_TYPES
                    .iter()
                    .position(|&ty| ty == code)
                    .unwrap_or(0)
                    .to_string()
            }
            LineOpacity => show((f64::from(self.line_opacity(id)) * 100.0 / 255.0).round()),
            AngleRadius => a
                .angle_radius
                .or_else(|| saved.and_then(|s| s.arc_size))
                .unwrap_or(30)
                .to_string(),
            FillType if c.kind(id) == Kind::Button => FillStyle::IMAGE.to_string(),
            FillType => crate::fill::fill(c, saved_style, id)
                .map_or(0, |fill| u32::from(fill.pattern.code()))
                .to_string(),
            FillInverse => crate::fill::fill(c, saved_style, id)
                .is_some_and(|fill| fill.inverse)
                .to_string(),
            HatchAngle => crate::fill::fill(c, saved_style, id)
                .map_or(crate::fill::Fill::DEFAULT_ANGLE, |fill| fill.angle)
                .to_string(),
            HatchDistance => crate::fill::fill(c, saved_style, id)
                .map_or(crate::fill::Fill::DEFAULT_DISTANCE, |fill| fill.distance)
                .to_string(),
            FillSymbol => crate::fill::fill(c, saved_style, id)
                .and_then(|fill| fill.symbol)
                .unwrap_or_default(),
            AngleDecoration => a
                .decoration
                .or_else(|| saved.and_then(|s| u8::try_from(s.decoration?).ok()))
                .unwrap_or_default()
                .min(7)
                .to_string(),
            ImageInterpolate => image.is_some_and(|im| im.style.interpolate).to_string(),
            InputLength => c.input_box_style(id).length.to_string(),
            SegmentStart | SegmentEnd => {
                let i = usize::from(field == SegmentEnd);
                a.segment_ends[i]
                    .or_else(|| saved.and_then(|s| s.ends[i].map(|e| e as u8)))
                    .unwrap_or_default()
                    .min(11)
                    .to_string()
            }
            VectorArrow => {
                let arrow = a
                    .vector_arrow
                    .or_else(|| saved.and_then(|s| s.head_style.map(|h| h == 1)))
                    .unwrap_or(false);
                u8::from(arrow).to_string()
            }
            SegmentDecoration => a
                .decoration
                .or_else(|| saved.and_then(|s| u8::try_from(s.decoration?).ok()))
                .unwrap_or_default()
                .min(6)
                .to_string(),
            TextSize | TextBold | TextItalic | TextSerif if c.kind(id) != Kind::Text => {
                let (serif, size, style) = self.control_font(id);
                match field {
                    TextSize => show(size * 100.0),
                    TextBold => (style & 1 != 0).to_string(),
                    TextItalic => (style & 2 != 0).to_string(),
                    // an input box switches the font of its content
                    _ if c.kind(id) == Kind::InputBox => {
                        (self.file_tag(id, "contentSerif", "val") != Some("false")).to_string()
                    }
                    _ => serif.to_string(),
                }
            }
            TextSize => show(text.size * 100.0),
            TextBold => text.bold.to_string(),
            TextItalic => text.italic.to_string(),
            TextSerif => text.serif.to_string(),
            TextLatex => text.latex.to_string(),
            SliderKnob => show(slider.knob_size.unwrap_or(5.0)),
            Absolute if c.kind(id) == Kind::PenStroke => c.stroke_is_pinned(id).to_string(),
            Absolute if matches!(c.kind(id), Kind::Button | Kind::InputBox) => {
                crate::widget::placement(c, id).0.to_string()
            }
            Absolute => if c.slider_default_slot(id).is_some() {
                slider.absolute
            } else {
                matches!(
                    text.position,
                    TextPosition::Screen { .. } | TextPosition::ScreenPoint(_)
                )
            }
            .to_string(),
            Anchor => match text.position {
                TextPosition::Point(point) | TextPosition::ScreenPoint(point) => {
                    c.label(point).to_owned()
                }
                _ => String::new(),
            },
            PositionX => show(position().0),
            PositionY => show(position().1),
            LabelX | LabelY if c.kind(id) == Kind::Text => {
                text.offset[usize::from(field == LabelY)].to_string()
            }
            LabelX => show(self.label_offset(id).unwrap_or_default().0),
            LabelY => show(self.label_offset(id).unwrap_or_default().1),
            Condition => self
                .log
                .condition_source(label)
                .unwrap_or_default()
                .to_owned(),
            // Reading a file already puts the channels in Appearance.
            // These expressions follow renamed inputs, including the
            // fresh labels chosen by Insert File, and survive snapshots.
            DynamicSpace => a.dynamic.space.min(2).to_string(),
            DynamicRed | DynamicGreen | DynamicBlue | DynamicAlpha => a.dynamic.channels
                [dynamic_channel(field)]
            .clone()
            .unwrap_or_default(),
            Layer => drawing.layer.to_string(),
            Tooltip => a
                .tooltip
                .or_else(|| saved.and_then(|s| s.tooltip_mode))
                .unwrap_or(0)
                .clamp(0, 4)
                .to_string(),
            Selectable => a
                .selection_allowed
                .or_else(|| saved.and_then(|s| s.selection_allowed))
                .unwrap_or(true)
                .to_string(),
            LineEquation => match c.equation_form(id) {
                Some(EquationForm::Explicit) => "1",
                Some(EquationForm::Parametric(_)) => "2",
                Some(EquationForm::General) => "3",
                Some(EquationForm::User) => "4",
                _ => "0",
            }
            .to_owned(),
            ConicEquation => match c.equation_form(id) {
                Some(EquationForm::Specific) => "1",
                Some(EquationForm::Parametric(_)) => "2",
                Some(EquationForm::Explicit) => "3",
                Some(EquationForm::User) => "4",
                Some(EquationForm::Vertex) => "5",
                Some(EquationForm::Conic) => "6",
                _ => "0",
            }
            .to_owned(),
            TrimmedLines => a
                .show_trimmed
                .or_else(|| saved.and_then(|s| s.show_trimmed))
                .unwrap_or(false)
                .to_string(),
            DrawArrows => a
                .draw_arrows
                .or_else(|| saved.and_then(|s| s.line.as_ref()?.draw_arrow))
                .unwrap_or(false)
                .to_string(),
            ButtonFixedSize => self.button_fixed(id).to_string(),
            // Numbers and lists read the mode set by the file or input bar.
            Symbolic
                if matches!(
                    c.kind(id),
                    Kind::Number | Kind::Angle | Kind::List | Kind::InputBox | Kind::Text
                ) =>
            {
                c.symbolic_mode(id).to_string()
            }
            ListAsCombo | ShowOnAxis | Symbolic => {
                let name = match field {
                    ListAsCombo => "comboBox",
                    ShowOnAxis => "showOnAxis",
                    _ => "symbolic",
                };
                (self.file_tag(id, name, "val") == Some("true")).to_string()
            }
            // `GeoFunction` writes the flag every time, on by default
            SimplifyCoefficients => {
                (self.file_tag(id, "simplifyCoefficients", "val") != Some("false")).to_string()
            }
            SlopeTriangleSize => self
                .file_tag(id, "slopeTriangleSize", "val")
                .and_then(|size| size.parse::<i32>().ok())
                .unwrap_or(1)
                .to_string(),
            TextAlign => match self.file_tag(id, "textAlign", "val") {
                Some("center") => "1",
                Some("right") => "2",
                _ => "0",
            }
            .to_owned(),
            ButtonWidth | ButtonHeight => {
                self.button_size(id)[usize::from(field == ButtonHeight)].to_string()
            }
            SliderMin | SliderMax => {
                let end = usize::from(field == SliderMax);
                // an angle's constant endpoint in degrees (`SliderModel`)
                match c.slider_constant_bounds(id)[end] {
                    Some(value) if crate::properties::is_angle_slider(c, id) => {
                        slider_degrees(value)
                    }
                    _ => c.slider_bound_sources(id)[end].clone().unwrap_or_default(),
                }
            }
            Rounding | DecimalPlaces | SignificantFigures => {
                let rounding = if a.default_rounding {
                    None
                } else {
                    a.input_rounding
                        .or_else(|| c.text_rounding(id))
                        .or_else(|| saved_number_rounding(saved?.rounding?))
                };
                match (field, rounding) {
                    (Rounding, None) => "0".to_owned(),
                    (Rounding, Some(NumberRounding::Decimals(digits))) => DECIMAL_PLACES
                        .iter()
                        .position(|&n| n == digits)
                        .map_or_else(
                            || format!("{digits} miejsc po przecinku"),
                            |i| (1 + i).to_string(),
                        ),
                    (Rounding, Some(NumberRounding::SignificantFigures(digits))) => {
                        SIGNIFICANT_FIGURES
                            .iter()
                            .position(|&n| n == digits)
                            .map_or_else(
                                || format!("{digits} cyfr znaczących"),
                                |i| (DECIMAL_PLACES.len() + 1 + i).to_string(),
                            )
                    }
                    (DecimalPlaces, Some(NumberRounding::Decimals(digits)))
                    | (SignificantFigures, Some(NumberRounding::SignificantFigures(digits))) => {
                        digits.to_string()
                    }
                    _ => "–".to_owned(),
                }
            }
            SliderWidth => show(slider.width),
            SliderHorizontal => slider.horizontal.to_string(),
            SliderFixed => slider.fixed.to_string(),
            SliderRandom => c.is_random_slider(id).to_string(),
            SliderStep => {
                // AnimationStepModel shows the label of a named increment,
                // the angle of a literal and an empty automatic number.
                let angle = c.kind(id) == Kind::Angle;
                let source =
                    c.slider_animation_options(id)[0].or(slider.step_expression.as_deref());
                if c.detached_angle_step(id) || c.fixed_slider_step(id).is_some_and(f64::is_nan) {
                    String::new()
                } else if angle && source.is_none_or(|s| c.constant_numeric_argument(s)) {
                    slider_degrees(c.slider_step_value(id))
                } else if let Some(label) = c.slider_step_source(id) {
                    c.slider_step_label(label)
                        .unwrap_or_else(|| label.to_owned())
                } else {
                    c.fixed_slider_step(id)
                        .map(|step| {
                            // A file stores a plain increment as a
                            // number in the style too. Read its spelling
                            // for exponents and signed or padded integers.
                            let raw = a
                                .saved_animation
                                .as_ref()
                                .and_then(|saved| saved.step.as_deref())
                                .or_else(|| file_animation.and_then(|saved| saved.step.as_deref()))
                                .filter(|s| {
                                    geo_kernel::expr::plain_number(s)
                                        .is_some_and(|n| n.to_bits() == step.to_bits())
                                })
                                .map_or_else(|| show(step), str::to_owned);
                            c.slider_step_label(&raw).unwrap_or(raw)
                        })
                        .unwrap_or_default()
                }
            }
            AnimationSpeed => c
                .slider_speed_source(id)
                .map(|s| {
                    if s == "NaN" {
                        "?".to_owned()
                    } else {
                        c.slider_step_label(&s).unwrap_or(s)
                    }
                })
                .unwrap_or_else(|| show(playback(c, id, file_animation).speed)),
            // `GeoElement` starts every object with a step of 0.1
            AnimationStep => a
                .saved_animation
                .as_ref()
                .and_then(|saved| saved.step.clone())
                .or_else(|| {
                    c.animation(id)
                        .filter(|a| !a.auto_step)
                        .map(|a| a.step.to_string())
                })
                .unwrap_or_else(|| "0.1".to_owned()),
            VerticalIncrement => self
                .file_tag(id, "incrementY", "val")
                .unwrap_or_default()
                .to_owned(),
            StartPoint => self.start_point(id),
            AnimationMode => playback(c, id, file_animation).mode.to_string(),
        }
    }

    /// Whether the pointer and the selection commands may select the object
    /// (`GeoElement.isSelectionAllowed`).
    pub fn selection_allowed(&self, id: Id) -> bool {
        self.construction
            .appearance(id)
            .selection_allowed
            .or_else(|| {
                self.file_object_styles
                    .get(self.construction.label(id))?
                    .selection_allowed
            })
            .unwrap_or(true)
    }

    pub fn auxiliary_object(&self, id: Id) -> bool {
        self.construction
            .appearance(id)
            .auxiliary
            .or_else(|| {
                self.file_object_styles
                    .get(self.construction.label(id))?
                    .auxiliary
            })
            .unwrap_or(false)
    }

    /// What the dialog offers beside the kind of the object, which depends
    /// on the document: `isFixable` leaves out a visible checkbox, slider or
    /// drawing of a number, and a checkbox with a condition to show it.
    pub(crate) fn offers_to(&self, field: Field, id: Id) -> bool {
        let c = &self.construction;
        match (field, c.kind(id)) {
            (Field::Fixed, Kind::Boolean) => {
                let checkbox = matches!(c.def(id), geo_kernel::Def::Boolean(_));
                !(checkbox && self.show_flag(id))
                    && self.log.condition_source(c.label(id)).is_none()
            }
            // `GeoNumeric.isFixable`: a number drawn in the graphics view
            // (a slider, an area, a chart) is not fixable while its show flag
            // is on, a box plot always is. `isSetEuclidianVisible` is the
            // show flag, not the condition-aware visibility.
            (Field::Fixed, Kind::Number) => {
                let drawn =
                    c.has_slider_bounds(id) || c.is_function_area(id) || c.chart(id).is_some();
                matches!(c.def(id), geo_kernel::Def::Chart(chart) if chart.is_box_plot())
                    || !(drawn && self.show_flag(id))
            }
            (Field::Fixed, Kind::Angle) => !self.show_flag(id),
            (Field::ButtonWidth | Field::ButtonHeight, _) => self.button_fixed(id),
            _ => true,
        }
    }

    /// Gives the object `label` the name the name field of the properties
    /// holds (`ObjectNameModel.applyNameChange`), as one undo step.
    pub fn rename_object(&mut self, label: &str, name: &str) -> Result<(), String> {
        self.finish_style_edits();
        self.cancel_tool_use();
        let group = self.begin_group();
        let result = self.rename(label, name);
        self.end_group(group);
        result
    }

    /// The presentation the document's file saved for `label`, before any
    /// edit of the dialog.
    pub fn saved_style(&self, label: &str) -> Option<&ObjectStyle> {
        self.file_object_styles.get(label).map(AsRef::as_ref)
    }

    /// The attribute `key` of the element tag `name` the object keeps
    /// without a live field, edits of the window included.
    pub fn file_tag(&self, id: Id, name: &str, key: &str) -> Option<&str> {
        self.file_tags(id).attr(name, key)
    }

    /// Dismiss the saved unfinished edit when the linked object accepts new input.
    pub fn clear_input_box_draft(&mut self, label: &str) {
        use geo_kernel::script::saved::Property;
        let Some(id) = self.construction.id(label) else {
            return;
        };
        if self.file_tag(id, "tempUserInput", "eval").is_none() {
            return;
        }
        let mut style = self.construction.appearance(id).clone();
        style
            .file_tags
            .insert("tempUserInput".to_owned(), Vec::new());
        if self.fit_appearance(label, &mut style) {
            self.note_change();
            if self.construction.set_appearance(id, style.clone()).is_err() {
                return;
            }
            self.log.record_saved_property(Property::Appearance {
                label: label.to_owned(),
                style: Box::new(style),
            });
            self.version += 1;
        }
    }

    /// The start point of a vector or a list (`<startPoint>`): the point
    /// it names, or its saved coordinates.
    fn start_point(&self, id: Id) -> String {
        let tags = self.file_tags(id);
        let tag = |key| tags.attr("startPoint", key);
        if let Some(point) = tag("exp").or_else(|| tag("label")) {
            return point.to_owned();
        }
        match (tag("x"), tag("y")) {
            (Some(x), Some(y)) => format!("({x}, {y})"),
            _ => String::new(),
        }
    }

    fn file_tags(&self, id: Id) -> geo_import::FileTags<'_> {
        let label = self.construction.label(id);
        crate::properties::file_tags(&self.construction, self.saved_style(label), id)
    }

    /// The text whose content is the caption of `id` (`<dynamicCaption>`):
    /// an edit of the window, else what the file saved.
    pub fn dynamic_caption(&self, id: Id) -> Option<&str> {
        crate::style::dynamic_caption(
            &self.construction,
            self.saved_style(self.construction.label(id)),
            id,
        )
    }

    /// The `<font>` of a button, an input box or a list: whether it is
    /// serif, its size as a multiple of the default, and its style (1 bold,
    /// 2 italic).
    fn control_font(&self, id: Id) -> (bool, f64, i32) {
        let font = self.file_tags(id).widget_font();
        let size = font
            .map(|font| font.multiplier)
            .filter(|size| size.is_finite() && *size > 0.0)
            .unwrap_or(1.0);
        font.map_or((false, size, 0), |font| (font.serif, size, font.style))
    }

    /// Whether the button `id` has a fixed size (`handleDimensions`).
    fn button_fixed(&self, id: Id) -> bool {
        self.file_tags(id).button_fixed_size().0
    }

    /// `GeoText.appendFontTag`: no tag for the default font, and the size in
    /// points estimated from the font size of the interface.
    fn font_tag(&self, serif: bool, size: f64, style: i32) -> Vec<(String, String)> {
        if !serif && size == 1.0 && style == 0 {
            return Vec::new();
        }
        let base = f64::from(self.file_settings.gui_font_size.unwrap_or(12));
        let points = base * size - base;
        let points = if points > 0.0 {
            points.ceil()
        } else {
            points.floor()
        };
        vec![
            ("serif".to_owned(), serif.to_string()),
            ("sizeM".to_owned(), size.to_string()),
            ("size".to_owned(), (points as i64).to_string()),
            ("style".to_owned(), style.to_string()),
        ]
    }

    /// The width and height of a button: the fixed size it keeps, else the
    /// size that fits its picture and caption on the canvas.
    fn button_size(&self, id: Id) -> [i32; 2] {
        let c = self.construction();
        let look = crate::widget::Look::of(c, self.saved_style(c.label(id)), id);
        let [_, _, width, height] = look.button_rect(c, id);
        let fitted = [width.round() as i32, height.round() as i32];
        if !self.button_fixed(id) {
            return fitted;
        }
        let fixed = |key, at: usize| {
            self.file_tag(id, "dimensions", key)
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|value| value.is_finite())
                .map_or(fitted[at], |value| value.round() as i32)
        };
        [fixed("width", 0), fixed("height", 1)]
    }

    /// Brings the fields of an open dialog up to date with the document
    /// (what its objects are, and what their fills show).
    pub fn refresh_properties(&self, dialog: &mut crate::properties::Dialog) {
        dialog.refresh_with(&self.construction, &self.file_object_styles);
        let ids: Vec<_> = dialog
            .targets()
            .iter()
            .filter_map(|label| self.construction.id(label))
            .collect();
        dialog
            .fields
            .retain(|&field| ids.iter().all(|&id| self.offers_to(field, id)));
    }
}

enum Change<'a> {
    Saved(Property),
    Angle(AngleStyle),
    Coordinates(CoordMode),
    Text(TextOverrides),
    Visibility(bool),
    View(ViewId, bool),
    Condition(&'a str),
}

enum Picture<'a> {
    File(Vec<u8>),
    Preset(Option<&'a crate::fill::PresetImage>),
}

impl Workbench {
    /// FillingModel.applyImage sets the same picture and full opacity on
    /// the selection, or the picture alone on one bar or slice of its charts
    /// (`part`, from 1). Journal the asset before its users in one undo step.
    pub fn set_fill_image(
        &mut self,
        labels: &[String],
        part: usize,
        bytes: Vec<u8>,
    ) -> Result<(), EditError> {
        self.set_fill_picture(labels, part, Picture::File(bytes))
    }

    /// The empty entry in the preset menu clears the current picture.
    pub fn set_fill_preset(
        &mut self,
        labels: &[String],
        part: usize,
        icon: Option<&crate::fill::PresetImage>,
    ) -> Result<(), EditError> {
        self.set_fill_picture(labels, part, Picture::Preset(icon))
    }

    fn set_fill_picture(
        &mut self,
        labels: &[String],
        part: usize,
        picture: Picture<'_>,
    ) -> Result<(), EditError> {
        use EditError::*;
        if labels.len() > MAX_EDIT_TARGETS {
            return Err(SelectionTooLarge);
        }
        if labels.is_empty() {
            return Err(InvalidValue);
        }
        if self.tool_use.is_some() {
            self.cancel_tool_use();
        }
        let c = self.construction();
        let (name, new_asset) = match picture {
            Picture::Preset(icon) => (icon.map_or("", |icon| icon.path).to_owned(), None),
            Picture::File(bytes) => match c.image_asset_name_for_bytes(&bytes) {
                Some(name) => (name.to_owned(), None),
                None if c.image_asset_count() >= geo_import::export::MAX_INSERTED_IMAGE_ASSETS => {
                    return Err(SelectionTooLarge);
                }
                None => {
                    let name = crate::labels::next_numbered("fill", |key| {
                        c.has_image_asset(key) || c.id(key).is_some()
                    });
                    (name, Some(bytes))
                }
            },
        };
        let mut changes = Vec::with_capacity(labels.len());
        for label in labels {
            let id = c.id(label).ok_or(MissingTarget)?;
            let saved = self.saved_style(label);
            if !Field::FillType.supports_with(c, saved, id) || !self.offers_to(Field::FillType, id)
            {
                return Err(InvalidValue);
            }
            let mut style = Box::new(c.appearance(id).clone());
            self.edit_parts(id, &mut style, part, |style| {
                *style = chart_parts::without_fill(style);
                if part != 0 {
                    style.fill = Some(FillStyle::IMAGE);
                    style.image = Some(name.clone());
                }
                Ok(())
            })?;
            if part == 0 {
                style.fill = Some(if c.kind(id) == Kind::Button {
                    // FillingModel.setImage leaves the button's pattern alone.
                    FillStyle {
                        image: Some(name.clone()),
                        ..style.fill.clone().unwrap_or_default()
                    }
                } else {
                    let mut fill = crate::fill::fill(c, saved, id).ok_or(InvalidValue)?;
                    fill.pattern = crate::hatching::Pattern::Image;
                    fill.image_name = Some(name.clone());
                    fill_record(&fill)
                });
                style.fill_opacity = Some(if name.is_empty() { 0.0 } else { 1.0 });
            }
            if *style == *c.appearance(id) {
                continue;
            }
            let change = Change::Saved(Property::Appearance {
                label: label.clone(),
                style,
            });
            changes.push((id, label.as_str(), change));
        }
        if changes.is_empty() {
            return Ok(());
        }
        let before = self.state(self.copy(&self.log));
        if let Some(bytes) = new_asset {
            let name: std::sync::Arc<str> = name.into();
            self.construction
                .reserve_image_input(bytes.len() as u64)
                .map_err(|_| SelectionTooLarge)?;
            let asset = self
                .construction
                .decode_image_asset(name.clone(), bytes)
                .map_err(|_| InvalidValue)?
                .ok_or(InvalidValue)?;
            self.log
                .record_saved_property(Property::ImageAsset { name, asset });
        }
        self.apply_changes(before, Field::FillType, changes)
    }

    /// Applies all of `changes` or none, as one undo step back to `before`.
    fn apply_changes(
        &mut self,
        before: UndoState,
        field: Field,
        changes: Vec<(Id, &str, Change<'_>)>,
    ) -> Result<(), EditError> {
        for (id, label, change) in changes {
            if self.apply_property(id, label, field, change).is_err() {
                let _ = self.restore(before.log);
                return Err(EditError::InvalidValue);
            }
        }
        self.version += 1;
        self.record_undo(before);
        Ok(())
    }

    /// Validates every target before changing the document. Edits that can
    /// propagate through the construction are charged against both its size
    /// and the number of edited objects.
    pub fn edit_property(
        &mut self,
        labels: &[String],
        field: Field,
        raw: &str,
        view: Option<&crate::interact::ViewTransform>,
    ) -> Result<(), EditError> {
        if labels.len() > MAX_EDIT_TARGETS {
            return Err(EditError::SelectionTooLarge);
        }
        // the content of a text keeps its spaces
        let typed = raw;
        let raw = raw.trim();
        if raw.len() > MAX_INPUT || (field == Field::TextContent && typed.len() > MAX_INPUT) {
            return Err(EditError::InvalidValue);
        }
        use Field::*;
        if matches!(field, Name | Definition | TextContent) {
            let [label] = labels else {
                return Err(EditError::InvalidValue);
            };
            let id = self
                .construction
                .id(label)
                .ok_or(EditError::MissingTarget)?;
            if !field.supports(&self.construction, id) {
                return Err(EditError::InvalidValue);
            }
            let result = if field == Name {
                self.rename_object(label, raw)
            } else if field == TextContent {
                if typed == self.property_value(id, TextContent) {
                    Ok(())
                } else {
                    self.run_line(&format!(
                        "{label} = {}",
                        geo_kernel::script::text::literal(typed)
                    ))
                }
            } else if raw == self.property_value(id, Definition) {
                Ok(())
            } else if let Some(head) = self.function_head(label) {
                // a function keeps its variables (`f(t) = t^3`), which the
                // field, showing only the body, does not repeat
                let line = format!("{head} = {raw}");
                self.run_line(&line)
            } else if raw.contains('=') {
                // an equation (`y = 3x`) or a comparison is typed with the
                // label before a colon, as in the input bar (`f: y = 3x`)
                self.run_typed_line(&format!("{label}: {raw}"))
            } else {
                let line = format!("{label} = {raw}");
                let forced = self.point_redefinition(&line);
                self.run_line(forced.as_deref().unwrap_or(&line))
            };
            return result.map_err(|_| EditError::InvalidValue);
        }
        if field == Absolute
            && labels.iter().any(|label| {
                self.construction
                    .id(label)
                    .is_some_and(|id| self.construction.kind(id) == Kind::PenStroke)
            })
        {
            let pin = raw.parse::<bool>().map_err(|_| EditError::InvalidValue)?;
            return self.pin_strokes(labels, pin, view);
        }
        // a raw image is placed by its definition: every image of the
        // selection is redefined in one undo step
        let is_image = |w: &Self, label: &String| {
            w.construction
                .id(label)
                .is_some_and(|id| w.construction.image(id).is_some())
        };
        if super::image_placement::is_image_field(field)
            && labels.iter().any(|label| is_image(self, label))
        {
            // a redefinition revisits the construction, as a graph edit does
            if labels.len().saturating_mul(self.construction.len()) > MAX_PROPAGATION {
                return Err(EditError::SelectionTooLarge);
            }
            let mut lines = Vec::new();
            for label in labels {
                let id = self
                    .construction
                    .id(label)
                    .ok_or(EditError::MissingTarget)?;
                if !is_image(self, label) || !field.supports(&self.construction, id) {
                    return Err(EditError::InvalidValue);
                }
                if self.property_value(id, field) != raw {
                    lines.push(self.image_definition(label, field, raw, view)?);
                }
            }
            if lines.is_empty() {
                return Ok(());
            }
            return self.run_lines(&lines).map_err(|_| EditError::InvalidValue);
        }
        // the animation of a turtle is not saved, so it is no change to undo
        let mut others = Vec::new();
        let labels = if field == Animating && self.construction.turtles().next().is_some() {
            let playing = raw == "true";
            let mut turtles = false;
            for label in labels {
                let turtle = self.construction.id(label);
                if turtle.is_some_and(|id| self.set_turtle_animating(id, playing)) {
                    turtles = true;
                } else {
                    others.push(label.clone());
                }
            }
            // Ticking the box starts the timer (`AnimatingModel.applyChanges`).
            if turtles && playing {
                self.set_animation_running(true);
            }
            if others.is_empty() {
                return Ok(());
            }
            others.as_slice()
        } else {
            labels
        };
        // Graph edits, formula preparation and playback can revisit unrelated
        // objects. Keyed appearance records only need the target-count limit.
        let charged_targets = match field {
            AngleInterval
            | CoordStyle
            | LineEquation
            | ConicEquation
            | SliderMin
            | SliderMax
            | SliderStep
            | Condition
            | Animating
            | AnimationSpeed
            | AnimationMode
            | DynamicRed
            | DynamicGreen
            | DynamicBlue
            | DynamicAlpha
            | Anchor
            | Rounding
            | DecimalPlaces
            | SignificantFigures
            | TextSize
            | TextBold
            | TextItalic
            | TextSerif
            | TextLatex
            | OutlyingIntersections => labels.len(),
            Absolute | PositionX | PositionY => labels
                .iter()
                .filter(|label| {
                    self.construction
                        .id(label)
                        .is_some_and(|id| self.construction.kind(id) == Kind::Text)
                })
                .count(),
            _ => 0,
        };
        if charged_targets.saturating_mul(self.construction.len()) > MAX_PROPAGATION {
            return Err(EditError::SelectionTooLarge);
        }
        if self.tool_use.is_some() {
            self.cancel_tool_use();
        }
        if field == ConicEquation {
            let mut ids = Vec::with_capacity(labels.len());
            for label in labels {
                ids.push(
                    self.construction
                        .id(label)
                        .ok_or(EditError::MissingTarget)?,
                );
            }
            let choice = raw.parse::<usize>().map_err(|_| EditError::InvalidValue)?;
            if !crate::properties::ConicForms::for_selection(&self.construction, ids).allows(choice)
            {
                return Err(EditError::InvalidValue);
            }
        }
        let mut changes = Vec::new();
        for label in labels {
            let id = self
                .construction
                .id(label)
                .ok_or(EditError::MissingTarget)?;
            if !field.supports_with(&self.construction, self.saved_style(label), id)
                || !self.offers_to(field, id)
                || (field == Visible && self.log.condition_source(label).is_some())
            {
                return Err(EditError::InvalidValue);
            }
            let differs = if field == Symbolic && self.construction.kind(id) == Kind::List {
                self.construction.list_symbolic_setting(id).to_string() != raw
            } else {
                // the colour it has, chosen now, counts (`setObjColor`)
                self.property_value(id, field) != raw
                    // AnimationSpeedPanel applies the entered number,
                    // even if its rounded label still reads the same.
                    || (field == AnimationSpeed
                        && self.construction.slider_speed_source(id)
                            .is_some_and(|s| s != raw && s.parse::<f64>().is_ok()))
                    || (field == SliderStep && {
                        let c=&self.construction;
                        let source=c.slider_step_source(id).or_else(|| c.appearance(id)
                            .saved_animation.as_ref().and_then(|a| a.step.as_deref()));
                        // Committing a literal can replace an identically
                        // displayed default or a rounded decimal.
                        // TextPropertyModel ignores an empty edit if
                        // getText() is already empty (e.g. a lost root).
                        source.is_some_and(|s|!raw.is_empty() && s!=raw && s.parse::<f64>().is_ok())
                            || (source.is_none() && !raw.is_empty())
                    })
                    || (matches!(field, StartPoint | VerticalIncrement)
                        && self.construction.has_path_placement(id))
                    || (field == Color
                        && (self.construction.keeps_template_color(id)
                            || self.has_uncoloured_slider(id)))
            };
            if differs {
                changes.push((
                    id,
                    label.as_str(),
                    self.prepare_property(id, label, field, raw, view)?,
                ));
            }
        }
        if changes.is_empty() {
            return Ok(());
        }
        let before = self.state(self.copy(&self.log));
        let old_len = self.construction.len();
        self.row_order_at = None;
        for (id, label, change) in changes {
            let result = self.apply_property(id, label, field, change);
            if result.is_err() {
                let _ = self.restore(before.log);
                return Err(EditError::InvalidValue);
            }
        }
        self.settle_output_labels();
        if self.construction.len() != old_len {
            self.objects_changed();
        }
        self.version += 1;
        self.record_undo(before);
        Ok(())
    }

    /// EuclidianStyleBarStatic.applyFixPosition redefines the stroke
    /// and restores the original input of the attachment on unpin.
    fn pin_strokes(
        &mut self,
        labels: &[String],
        pin: bool,
        transform: Option<&crate::interact::ViewTransform>,
    ) -> Result<(), EditError> {
        let invalid = EditError::InvalidValue;
        let view = self.active_view().index() + 1;
        let c = &self.construction;
        let raw = if pin { "true" } else { "false" };
        let mut lines = std::collections::BTreeMap::new();
        let mut others = Vec::new();
        let mut left = geo_kernel::algo::stroke::MAX_STROKE_POINTS;
        for label in labels {
            let id = c.id(label).ok_or(EditError::MissingTarget)?;
            if !Field::Absolute.supports_with(c, self.saved_style(label), id)
                || !self.offers_to(Field::Absolute, id)
            {
                return Err(invalid);
            }
            if self.property_value(id, Field::Absolute) == raw {
                continue;
            }
            if c.image(id).is_some() {
                lines.insert(
                    label.clone(),
                    self.image_definition(label, Field::Absolute, raw, transform)?,
                );
                continue;
            }
            if c.kind(id) != Kind::PenStroke {
                others.push(label);
                continue;
            }
            let source = c.attached_stroke_source(id);
            let stroke = c.stroke(source.unwrap_or(id)).ok_or(invalid)?;
            left = left
                .checked_sub(stroke.points.len())
                .ok_or(EditError::SelectionTooLarge)?;
            let input = geo_kernel::algo::stroke::saved_definition(stroke);
            let line = if pin {
                let corners = geo_kernel::algo::attach::corners(c, view as f64)
                    .map_err(|_| invalid)?
                    .join(", ");
                format!("{label} = AttachCopyToView({input}, {view}, {corners})")
            } else {
                format!("{label} = {input}")
            };
            lines.insert(label.clone(), line);
        }
        if lines.is_empty() && others.is_empty() {
            return Ok(());
        }
        if c.len() > MAX_PROPAGATION {
            return Err(EditError::SelectionTooLarge);
        }
        let changed = lines.keys().cloned().collect::<Vec<_>>();
        let before = self.state(self.copy(&self.log));
        let next = self.log.repositioned(lines).ok_or(invalid)?;
        self.restore(next).map_err(|_| invalid)?;
        // Replay can renumber every object after the first stroke. Resolve
        // the other targets again and keep the whole selection atomic.
        let apply = || -> Result<(), EditError> {
            let c = &self.construction;
            for label in &changed {
                let id = c.id(label).ok_or(EditError::MissingTarget)?;
                if self.property_value(id, Field::Absolute) != raw {
                    return Err(invalid);
                }
            }
            let texts = others
                .iter()
                .filter(|label| c.id(label).is_some_and(|id| c.kind(id) == Kind::Text))
                .count();
            if c.len().saturating_mul(1 + texts) > MAX_PROPAGATION {
                return Err(EditError::SelectionTooLarge);
            }
            for label in others {
                let id = self
                    .construction
                    .id(label)
                    .ok_or(EditError::MissingTarget)?;
                let change = self.prepare_property(id, label, Field::Absolute, raw, transform)?;
                self.apply_property(id, label, Field::Absolute, change)
                    .map_err(|_| invalid)?;
            }
            Ok(())
        };
        if let Err(error) = apply() {
            let _ = self.restore(before.log);
            return Err(error);
        }
        self.note_change_with(|_| before);
        self.fire_update_labels(&changed);
        Ok(())
    }

    /// Gives every slider the look a new one has (`OptionsMenuD`); the answer
    /// is whether one changed. The undo step is the caller's.
    pub(super) fn restore_sliders(&mut self) -> bool {
        let sliders: Vec<_> = self
            .object_ids()
            .filter(|&id| self.construction.has_slider_bounds(id))
            .map(|id| (id, self.construction.label(id).to_owned()))
            .collect();
        let mut changed = false;
        for (id, label) in sliders {
            // A numeric slider has saved alpha even though its inspector
            // has no fill opacity control.
            if self.construction.kind(id) == Kind::Number
                && self
                    .construction
                    .appearance(id)
                    .fill_opacity
                    .or_else(|| self.saved_style(&label).and_then(|style| style.alpha))
                    != Some(0.1)
            {
                changed |= self
                    .edit_appearance(id, |style| style.fill_opacity = Some(0.1))
                    .is_ok();
            }
            // `OptionsMenuD`: `setAlphaValue(DEFAULT_NUMBER_ALPHA)` too
            for (field, raw) in [
                (Field::FillOpacity, "10"),
                (Field::Thickness, "10"),
                (Field::SliderWidth, "200"),
                (Field::SliderKnob, "5"),
            ] {
                if !field.supports_with(&self.construction, self.saved_style(&label), id)
                    || self.property_value(id, field) == raw
                {
                    continue;
                }
                if let Ok(change) = self.prepare_property(id, &label, field, raw, None) {
                    changed |= self.apply_property(id, &label, field, change).is_ok();
                }
            }
        }
        changed
    }

    /// Makes one prepared change and writes it to the journal.
    fn apply_property(
        &mut self,
        id: Id,
        label: &str,
        field: Field,
        change: Change<'_>,
    ) -> Result<(), String> {
        self.apply_property_change(id, label, field, change)?;
        if field == Field::TrimmedLines {
            let hidden = self.construction.appearance(id).show_trimmed == Some(true);
            for path in self
                .construction
                .inputs(id)
                .take(2)
                .filter(|path| path.index() < self.construction.len())
            {
                let path = self.construction.label(path);
                if hidden {
                    self.log.hidden.insert(path.to_owned());
                } else {
                    self.log.hidden.remove(path);
                }
            }
        }
        // `ListAsComboBoxProperty.initializeVisualProperties` shows the list
        // and gives a dropdown with the factory list colors its own colors.
        if field == Field::ListAsCombo && crate::widget::is_drop_down(&self.construction, id) {
            self.log.hidden.remove(label);
            let style = self.construction.drawing_style(id);
            let saved = self.saved_style(label);
            let rgb = style.color.or_else(|| saved.and_then(|s| s.color));
            let background = self
                .construction
                .appearance(id)
                .text_background
                .or_else(|| saved.and_then(|s| s.background));
            if rgb.is_none_or(|rgb| rgb == [0, 100, 0])
                && background.is_none_or(|rgba| rgba[3] == 0)
            {
                for (field, value) in [
                    (Field::Color, "#1C1C1F"),
                    (Field::TextBackground, "#FFFFFF"),
                ] {
                    let change = self
                        .prepare_property(id, label, field, value, None)
                        .map_err(|error| format!("{error:?}"))?;
                    self.apply_property_change(id, label, field, change)?;
                }
            }
        }
        // The kernel keeps the mode for the value string and the file.
        if field == Field::Symbolic
            && matches!(
                self.construction.kind(id),
                Kind::Number | Kind::Angle | Kind::List | Kind::InputBox | Kind::Text
            )
        {
            let on = self.file_tag(id, "symbolic", "val") == Some("true");
            let current = if self.construction.kind(id) == Kind::List {
                self.construction.list_symbolic_setting(id)
            } else {
                self.construction.symbolic_mode(id)
            };
            if current != on {
                self.construction
                    .set_symbolic_mode(id, on)
                    .map_err(|error| error.to_string())?;
                self.log
                    .record_style(label, crate::scriptlog::Setting::Symbolic(on));
            }
        }
        Ok(())
    }

    fn apply_property_change(
        &mut self,
        id: Id,
        label: &str,
        field: Field,
        change: Change<'_>,
    ) -> Result<(), String> {
        use Field::*;
        let change = match change {
            Change::Saved(Property::Appearance { label, mut style }) => {
                if !self.fit_appearance(&label, &mut style) {
                    return Err("object appearance is too large".to_owned());
                }
                Change::Saved(Property::Appearance { label, style })
            }
            change => change,
        };
        let keep_speed = field == AnimationSpeed && self.construction.speed_keeps_output(id);
        match change {
            Change::Saved(property) => property.apply(&mut self.construction).map(|_| {
                if field == VerticalIncrement {
                    self.detached_steps.remove(label);
                }
                let appearance = self.construction.appearance(id);
                let mark = match (&property, field) {
                    (Property::SliderBounds { .. }, SliderMin | SliderMax)
                        if appearance.detached_slider.as_ref().is_some_and(|d| {
                            d.bounds[usize::from(field == SliderMax)].is_some()
                        }) =>
                    {
                        Some(field)
                    }
                    (Property::DrawingStyle { .. }, Layer) if !appearance.edited_layer => {
                        Some(Layer)
                    }
                    (Property::DrawingStyle { .. }, Thickness) if !appearance.edited_thickness => {
                        Some(Thickness)
                    }
                    (Property::DrawingStyle { .. }, Color)
                        if appearance.template_color.is_some() =>
                    {
                        Some(Color)
                    }
                    (Property::SliderStyle { .. }, _) if !appearance.edited_slider => {
                        Some(SliderWidth)
                    }
                    _ => None,
                };
                if keep_speed {
                    self.log.record_speed_replacement(property);
                } else {
                    self.log.record_saved_property(property);
                }
                if let Some(mark) = mark {
                    let mut style = appearance.clone();
                    match mark {
                        Layer => style.edited_layer = true,
                        Thickness => style.edited_thickness = true,
                        Color => style.template_color = None,
                        SliderWidth => style.edited_slider = true,
                        SliderMin | SliderMax => {
                            // Even entering the current literal replaces
                            // the anonymous endpoint of a deleted input.
                            if let Some(inputs) = style.detached_slider.as_mut() {
                                inputs.bounds[usize::from(mark == SliderMax)] = None;
                            }
                        }
                        _ => unreachable!("only fields with a file override set a mark"),
                    }
                    self.construction
                        .set_appearance(id, style.clone())
                        .expect("the file projection does not change a color channel");
                    self.log.record_saved_property(Property::Appearance {
                        label: label.to_owned(),
                        style: Box::new(style),
                    });
                }
            }),
            Change::Angle(style) => self
                .construction
                .set_angle_style(id, style)
                .map(|_| {
                    self.log
                        .record_set(label, crate::scriptlog::Setting::AngleStyle(style))
                })
                .map_err(|error| error.to_string()),
            Change::Coordinates(mode) => self
                .construction
                .set_coordinate_style(id, mode)
                .map(|_| {
                    self.log
                        .record_set(label, crate::scriptlog::Setting::CoordStyle(mode))
                })
                .map_err(|error| error.to_string()),
            Change::Text(mut overrides) => {
                let anchor = match overrides.position {
                    Some(TextPosition::Point(point) | TextPosition::ScreenPoint(point)) => {
                        self.construction.label(point).to_owned()
                    }
                    _ => String::new(),
                };
                let position = overrides.position.take().map(|position| {
                    position
                        .try_map_point(|_| Ok::<_, std::convert::Infallible>(anchor.as_str()))
                        .unwrap()
                });
                let text = TextProperties {
                    label,
                    overrides: TextOverrides {
                        position,
                        latex: overrides.latex,
                        font: overrides.font,
                        offset: overrides.offset,
                        rounding: overrides.rounding,
                    },
                };
                text.apply(&mut self.construction)
                    .map(|_| self.log.record_text_properties(text))
            }
            Change::Visibility(shown) => {
                if shown {
                    self.log.hidden.remove(label);
                    self.initialise_slider_drawing(id);
                } else {
                    self.log.hidden.insert(label.to_owned());
                }
                Ok(())
            }
            Change::View(view, member) => {
                let fresh = self.fresh_in_first_view.remove(label);
                self.log.set_in_view(label, view, member, fresh);
                if member && self.shows_view(view) {
                    self.initialise_slider_drawing(id);
                }
                Ok(())
            }
            Change::Condition(source) => {
                self.log
                    .edit_condition(&mut self.construction, label, source)?;
                self.initialise_slider_drawing(id);
                Ok(())
            }
        }
    }

    /// The opacity of the line in effect, of 255.
    pub(super) fn line_opacity(&self, id: Id) -> i32 {
        let c = &self.construction;
        let own = c.appearance(id).line_opacity;
        own.or_else(|| self.saved_style(c.label(id))?.line?.opacity)
            .or_else(|| crate::style::line_opacity(c, id))
            .unwrap_or(255)
    }

    /// Gives one property of an object that was just made its default
    /// value. A value the object cannot have is left out.
    pub(super) fn style_property(&mut self, id: Id, field: Field, raw: &str) {
        let label = self.construction.label(id);
        if field.supports_with(&self.construction, self.saved_style(label), id) {
            self.set_style(id, field, raw);
        }
    }

    /// The same for a property the dialog does not offer for the object, but
    /// a file can have, as the condition of a number that is not drawn.
    pub(super) fn set_style(&mut self, id: Id, field: Field, raw: &str) {
        // the colour drawn now is not worth looking through the polygons
        if field != Field::Color && self.property_value(id, field) == raw {
            return;
        }
        let label = self.construction.label(id).to_owned();
        // A numeric default stores twice the slider width offered by
        // the dialog. A chart takes the full stored value, even when
        // it exceeds the range of its own line-width slider.
        if field == Field::Thickness && self.construction.is_drawn_number(id) {
            if let Ok(width) = raw.parse::<i32>() {
                if width > 0 {
                    let mut style = self.construction.drawing_style(id);
                    style.line_thickness = width;
                    let change = Change::Saved(Property::DrawingStyle {
                        label: label.clone(),
                        style,
                    });
                    let _ = self.apply_property(id, &label, field, change);
                    return;
                }
            }
        }
        if let Ok(change) = self.prepare_property(id, &label, field, raw, None) {
            let _ = self.apply_property(id, &label, field, change);
        }
    }

    /// Changes the look of an object without a check and without a step.
    pub(super) fn set_look(&mut self, id: Id, edit: impl FnOnce(&mut Appearance)) {
        let mut style = Box::new(self.construction.appearance(id).clone());
        edit(&mut style);
        if *style != *self.construction.appearance(id) {
            let label = self.construction.label(id).to_owned();
            let look = Property::Appearance {
                label: label.clone(),
                style,
            };
            let _ = self.apply_property(id, &label, Field::FillType, Change::Saved(look));
        }
    }

    fn prepare_property<'a>(
        &self,
        id: Id,
        label: &'a str,
        field: Field,
        raw: &'a str,
        view: Option<&crate::interact::ViewTransform>,
    ) -> Result<Change<'a>, EditError> {
        use Field::*;
        let c = &self.construction;
        let invalid = EditError::InvalidValue;
        let integer = |min, max| {
            raw.parse::<i32>()
                .ok()
                .filter(|v| (min..=max).contains(v))
                .ok_or(invalid)
        };
        let number = |min, max| {
            raw.replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| (min..=max).contains(v))
                .ok_or(invalid)
        };
        let mut numeric = 0.0;
        let mut integral = 0;
        let mut checked = false;
        match field.input_for(c, id) {
            Input::Integer(min, max) => integral = integer(min, max)?,
            Input::Number(min, max) => {
                numeric = if matches!(field, SliderWidth | SliderKnob | Thickness | AnimationSpeed)
                {
                    let value = c.numeric_value(raw).ok_or(invalid)?;
                    let value = if field == SliderKnob && value <= 0.0 {
                        1.0
                    } else {
                        value
                    };
                    if !(min..=max).contains(&value) {
                        return Err(invalid);
                    }
                    value
                } else if field == TextSize {
                    number(f64::MIN, f64::MAX)?.clamp(min, max)
                } else {
                    number(min, max)?
                };
            }
            Input::Choice(choices) => integral = integer(0, choices.len() as i32 - 1)?,
            Input::Check => checked = raw.parse().map_err(|_| invalid)?,
            Input::Text | Input::Multiline | Input::Color => {}
        }
        let saved = |p| Ok(Change::Saved(p));
        let file_animation = self.label_presentation.slider_animation.get(label).or(self
            .file_object_styles
            .get(label)
            .and_then(|style| style.animation.as_deref()));
        let label_owned = || label.to_owned();
        let mut drawing = c.drawing_style(id);
        let mut slider = c.slider_style(id).clone();
        let mut checkbox = c.checkbox_style(id);
        let mut input = c.input_box_style(id);
        let mut appearance = c.appearance(id).clone();
        if matches!(
            field,
            DynamicSpace | DynamicRed | DynamicGreen | DynamicBlue | DynamicAlpha
        ) {
            appearance.dynamic.edited = true;
        }
        let text = c.text_presentation(id);
        let mut text_changes = TextOverrides::default();
        let mut tags: Vec<(&str, Vec<(String, String)>)> = Vec::new();
        let mut set_tag = |name: &'static str, attributes: &[(&str, String)]| {
            let attributes = attributes
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone()))
                .collect();
            tags.push((name, attributes));
        };
        let on = |checked: bool| {
            if checked {
                vec![("val", "true".to_owned())]
            } else {
                Vec::new()
            }
        };
        match field {
            // `edit_property` renames and redefines by itself
            // a name, a definition and the place of an image are edited
            // through the kernel's script (`edit_property`)
            Name | Definition | TextContent | ImageCorner1 | ImageCorner2 | ImageCorner4
            | ImageCenter | CenterImage => return Err(invalid),
            Visible => return Ok(Change::Visibility(checked)),
            InFirstView => return Ok(Change::View(ViewId::First, checked)),
            InSecondView => return Ok(Change::View(ViewId::Second, checked)),
            Condition => return Ok(Change::Condition(raw)),
            AngleInterval if c.kind(id) == Kind::List => {
                set_tag("angleStyle", &[("val", integral.to_string())]);
            }
            AngleInterval => return Ok(Change::Angle(AngleStyle::from_xml(integral))),
            CoordStyle => {
                return Ok(Change::Coordinates(match integral {
                    1 => CoordMode::Polar,
                    2 => CoordMode::Complex,
                    _ => CoordMode::Cartesian,
                }))
            }
            OutlyingIntersections => {
                return saved(Property::OutlyingIntersections {
                    label: label_owned(),
                    allowed: checked,
                });
            }
            LineEquation | ConicEquation => {
                let form = match (field, integral) {
                    (LineEquation, 1) => EquationForm::Explicit,
                    (LineEquation, 3) => EquationForm::General,
                    (LineEquation, 4) => EquationForm::User,
                    (LineEquation | ConicEquation, 2) => EquationForm::Parametric("t".to_owned()),
                    (ConicEquation, 1) => EquationForm::Specific,
                    (ConicEquation, 3) => EquationForm::Explicit,
                    (ConicEquation, 4) => EquationForm::User,
                    (ConicEquation, 5) => EquationForm::Vertex,
                    (ConicEquation, 6) => EquationForm::Conic,
                    _ => EquationForm::Implicit,
                };
                return saved(Property::EquationForm {
                    label: label_owned(),
                    form,
                });
            }
            SliderRandom => {
                return saved(Property::SliderRandom {
                    label: label_owned(),
                    random: checked,
                });
            }
            SliderMin | SliderMax => {
                let mut bounds = c.slider_bound_sources(id);
                let i = usize::from(field == SliderMax);
                bounds[i] = (!raw.is_empty()).then(|| raw.to_owned());
                return saved(Property::SliderBounds {
                    label: label_owned(),
                    bounds,
                });
            }
            Color => {
                drawing.color = Some(rgb(raw).ok_or(invalid)?);
                // recorded with the look when the colour stays the same
                appearance.template_color = None;
            }
            ShowLabel => {
                drawing.show_label = checked;
                drawing.label_edited = true;
            }
            Thickness if c.has_slider_bounds(id) => {
                drawing.line_thickness = if numeric <= 0.0 {
                    2
                } else {
                    (numeric * 2.0).round() as i32
                };
            }
            Thickness => {
                if integral == 0
                    && !matches!(
                        c.kind(id),
                        Kind::Polygon | Kind::Sector | Kind::Angle | Kind::PieChart
                    )
                {
                    return Err(invalid);
                }
                drawing.line_thickness = integral;
            }
            Layer => drawing.layer = integral as u8,
            Caption => {
                appearance.caption = Some(if raw == label {
                    String::new()
                } else {
                    raw.to_owned()
                })
            }
            LabelMode => appearance.label_mode = Some(if integral == 4 { 9 } else { integral }),
            Fixed => appearance.fixed = Some(checked),
            Trace => appearance.trace = Some(checked),
            Auxiliary => appearance.auxiliary = Some(checked),
            Selectable => appearance.selection_allowed = Some(checked),
            RightAngle => appearance.right_angle = Some(checked),
            ImageBackground => appearance.image_background = Some(checked),
            ImageInterpolate => appearance.image_interpolate = Some(checked),
            FillOpacity => appearance.fill_opacity = Some(f64::from(integral) / 100.0),
            TextBackground => {
                appearance.text_background = Some(if raw.is_empty() {
                    [0; 4]
                } else {
                    let [r, g, b] = rgb(raw).ok_or(invalid)?;
                    [r, g, b, 255]
                });
            }
            SliderTrackColor => appearance.slider_track_color = Some(rgb(raw).ok_or(invalid)?),
            PointSize => appearance.point_size = Some(integral),
            PointStyle => appearance.point_style = Some(integral),
            LineType => appearance.line_type = Some(LINE_TYPES[integral as usize]),
            LineOpacity => {
                appearance.line_opacity = Some((f64::from(integral) * 255.0 / 100.0).round() as i32)
            }
            AngleRadius => appearance.angle_radius = Some(integral),
            // The fill in effect, changed, is kept as a whole record.
            FillType => {
                let mut fill = crate::fill::fill(c, self.saved_style(label), id).ok_or(invalid)?;
                fill.pattern =
                    crate::hatching::Pattern::from_code(integral as u8).ok_or(invalid)?;
                // A new picture is installed atomically by set_fill_image.
                if fill.pattern == crate::hatching::Pattern::Image && fill.image.is_none() {
                    return Err(invalid);
                }
                // `FillingModel.updateGeoFillType`: symbols start as a dollar.
                if fill.pattern == crate::hatching::Pattern::Symbols && fill.symbol.is_none() {
                    fill.symbol = Some("$".into());
                }
                appearance.fill = Some(fill_record(&fill));
            }
            FillInverse => {
                let mut fill = crate::fill::fill(c, self.saved_style(label), id).ok_or(invalid)?;
                fill.inverse = checked;
                appearance.fill = Some(fill_record(&fill));
            }
            HatchAngle => {
                let mut fill = crate::fill::fill(c, self.saved_style(label), id).ok_or(invalid)?;
                if integral > hatch_angle_max(fill.pattern) {
                    return Err(invalid);
                }
                fill.angle = integral;
                appearance.fill = Some(fill_record(&fill));
            }
            HatchDistance => {
                let mut fill = crate::fill::fill(c, self.saved_style(label), id).ok_or(invalid)?;
                // The distance slider starts at 10 for symbols.
                if integral
                    < if fill.pattern == crate::hatching::Pattern::Symbols {
                        10
                    } else {
                        5
                    }
                {
                    return Err(invalid);
                }
                fill.distance = integral;
                appearance.fill = Some(fill_record(&fill));
            }
            FillSymbol => {
                // One character, as the symbol chooser offers; an empty
                // one changes nothing there (`applyUnicode`).
                let mut symbol = raw.chars();
                if symbol.next().is_none() || symbol.next().is_some() {
                    return Err(invalid);
                }
                let mut fill = crate::fill::fill(c, self.saved_style(label), id).ok_or(invalid)?;
                fill.symbol = Some(raw.to_owned());
                appearance.fill = Some(fill_record(&fill));
            }
            AngleDecoration => {
                appearance.decoration = Some(integral as u8);
                // `DecoAngleModel.apply`: the arc grows until the marks can
                // be drawn (`AngleArcSizeModel.getMinSizeForDecoration`).
                let least = if matches!(integral, 1 | 2) { 20 } else { 10 };
                let arc = appearance
                    .angle_radius
                    .or_else(|| self.saved_style(label).and_then(|s| s.arc_size))
                    .unwrap_or(30);
                if arc < least {
                    appearance.angle_radius = Some(least);
                }
            }
            Tooltip => appearance.tooltip = Some(integral),
            LabelX | LabelY if text.is_some() => {
                let mut offset = text.map_or([0; 2], |text| text.offset);
                offset[usize::from(field == LabelY)] = integral;
                text_changes.offset = Some(offset);
            }
            LabelX | LabelY => {
                appearance.label_offset[usize::from(field == LabelY)] = Some(integral)
            }
            UseDynamicCaption => {
                if checked {
                    set_tag(DYNAMIC_CAPTION, &[("val", String::new())]);
                } else {
                    set_tag(DYNAMIC_CAPTION, &[]);
                }
            }
            DynamicCaption => {
                if !raw.is_empty() {
                    c.id(raw)
                        .filter(|&text| c.kind(text) == Kind::Text)
                        .ok_or(invalid)?;
                }
                set_tag(DYNAMIC_CAPTION, &[("val", raw.to_owned())]);
            }
            SegmentStart | SegmentEnd => {
                appearance.segment_ends[usize::from(field == SegmentEnd)] = Some(integral as u8)
            }
            SegmentDecoration => appearance.decoration = Some(integral as u8),
            VectorArrow => appearance.vector_arrow = Some(integral == 1),
            CheckboxFixed => checkbox.fixed = checked,
            InputLength => input.length = integral,
            DynamicSpace => appearance.dynamic.space = integral as u8,
            DynamicRed | DynamicGreen | DynamicBlue | DynamicAlpha => {
                appearance.dynamic.channels[dynamic_channel(field)] =
                    (!raw.is_empty()).then(|| raw.to_owned());
            }
            // a number; the text is kept as typed, as the reference keeps
            // the expression
            AnimationStep => {
                c.numeric_value(raw)
                    .filter(|step| step.is_finite() && *step > 0.0)
                    .ok_or(invalid)?;
                let value = playback(c, id, file_animation);
                let saved = appearance.saved_animation.get_or_insert_with(|| {
                    geo_kernel::kernel::appearance::SavedAnimation {
                        step: None,
                        speed: Some(value.speed.to_string()),
                        mode: value.mode,
                        playing: value.playing,
                    }
                });
                saved.step = Some(raw.to_owned());
            }
            // StartPointModel.applyChanges evaluates a point expression.
            // Keep its source so that edits of the inputs move the anchor.
            StartPoint => {
                if c.has_path_placement(id) {
                    let revision = appearance.start_point_revision.unwrap_or_default();
                    appearance.start_point_revision = Some(revision.wrapping_add(1));
                }
                if raw.is_empty() {
                    set_tag("startPoint", &[]);
                } else {
                    let source = if let Some(point) = c.id(raw) {
                        if c.kind(point) != Kind::Point {
                            return Err(invalid);
                        }
                        raw.to_owned()
                    } else {
                        let source =
                            geo_import::convert::expression_line(raw).map_err(|_| invalid)?;
                        geo_kernel::expr::arithmetic_point_inputs(c, &source).ok_or(invalid)?;
                        source
                    };
                    if c.kind(id) == Kind::List {
                        set_tag(
                            "startPoint",
                            &[("exp", source), ("absolute", "true".to_owned())],
                        );
                    } else {
                        set_tag("startPoint", &[("exp", source)]);
                    }
                }
            }
            // none moves by the increment
            VerticalIncrement => {
                if c.has_path_placement(id) {
                    let revision = appearance.start_point_revision.unwrap_or_default();
                    appearance.start_point_revision = Some(revision.wrapping_add(1));
                }
                if raw.is_empty() {
                    set_tag("incrementY", &[]);
                } else {
                    geo_kernel::expr::point_increment_value(c, raw)
                        .filter(|step| step.is_finite())
                        .ok_or(invalid)?;
                    set_tag("incrementY", &[("val", raw.to_owned())]);
                }
            }
            Animating | AnimationSpeed | AnimationMode => {
                let mut value = playback(c, id, file_animation);
                // An imported slider may have been given a new speed by
                // Slider before its first playback. Starting it must not
                // replace the command's expression with the dialog default.
                let mut speed_source = c.slider_speed_source(id);
                match field {
                    Animating => value.playing = checked,
                    AnimationSpeed => {
                        if let Some(inputs) = appearance.detached_slider.as_mut() {
                            inputs.speed = None;
                        }
                        value.speed = numeric;
                        speed_source = Some(raw.to_owned());
                    }
                    _ => value.mode = integral as u8,
                }
                appearance.playback = Some(value);
                // the animation a file saved for an object that is no slider
                if field == AnimationSpeed || appearance.saved_animation.is_some() {
                    let saved = appearance.saved_animation.get_or_insert(
                        geo_kernel::kernel::appearance::SavedAnimation {
                            step: None,
                            speed: None,
                            mode: value.mode,
                            playing: value.playing,
                        },
                    );
                    saved.speed = speed_source.or_else(|| Some(value.speed.to_string()));
                    saved.mode = value.mode;
                    saved.playing = value.playing;
                }
            }
            TextSerif if c.kind(id) == Kind::InputBox => {
                set_tag("contentSerif", &[("val", checked.to_string())]);
            }
            TextSize | TextBold | TextItalic | TextSerif if text.is_none() => {
                let (mut serif, mut size, mut style) = self.control_font(id);
                let bit = if field == TextBold { 1 } else { 2 };
                match field {
                    TextSize => size = numeric / 100.0,
                    TextSerif => serif = checked,
                    _ if checked => style |= bit,
                    _ => style &= !bit,
                }
                let tag = self.font_tag(serif, size, style);
                appearance.file_tags.insert("font".to_owned(), tag);
            }
            TextSize | TextBold | TextItalic | TextSerif => {
                let text = text.ok_or(invalid)?;
                let mut font = TextFont {
                    size: text.size,
                    serif: text.serif,
                    bold: text.bold,
                    italic: text.italic,
                };
                match field {
                    TextSize => font.size = numeric / 100.0,
                    TextBold => font.bold = checked,
                    TextItalic => font.italic = checked,
                    TextSerif => font.serif = checked,
                    _ => unreachable!("font properties only"),
                }
                text_changes.font = Some(font);
            }
            TrimmedLines => appearance.show_trimmed = Some(checked),
            DrawArrows => appearance.draw_arrows = Some(checked),
            // flags the reference writes only when they are on
            ListAsCombo | ShowOnAxis => {
                let name = if field == ListAsCombo {
                    "comboBox"
                } else {
                    "showOnAxis"
                };
                set_tag(name, &on(checked));
            }
            Symbolic => {
                if c.kind(id) == Kind::Text {
                    // Omitting false would re-enable inheritance on reload.
                    set_tag("symbolic", &[("val", checked.to_string())]);
                } else {
                    set_tag("symbolic", &on(checked));
                }
                // `GeoInputBox` writes the font of its content beside it
                if checked
                    && c.kind(id) == Kind::InputBox
                    && self.file_tag(id, "contentSerif", "val").is_none()
                {
                    set_tag("contentSerif", &[("val", "true".to_owned())]);
                }
            }
            SimplifyCoefficients => {
                set_tag("simplifyCoefficients", &[("val", checked.to_string())]);
            }
            // `slopeTriangleSize` only above 1
            SlopeTriangleSize => {
                let size = (integral > 1).then(|| ("val", integral.to_string()));
                set_tag("slopeTriangleSize", size.as_slice());
            }
            // `textAlign` only when it is not left
            TextAlign => {
                let align = ["center", "right"].get((integral - 1) as usize);
                let align = align.map(|align| ("val", (*align).to_owned()));
                set_tag("textAlign", align.as_slice());
            }
            // `GeoButton` writes `<dimensions>` with a fixed size only
            ButtonFixedSize | ButtonWidth | ButtonHeight => {
                let mut size = self.button_size(id);
                match field {
                    ButtonWidth => size[0] = integral,
                    ButtonHeight => size[1] = integral,
                    _ => {}
                }
                let fixed = field != ButtonFixedSize || checked;
                set_tag("fixedSize", &on(fixed));
                let dimensions = [
                    ("width", size[0].clamp(24, 500).to_string()),
                    ("height", size[1].clamp(24, 500).to_string()),
                ];
                set_tag("dimensions", if fixed { &dimensions[..] } else { &[] });
            }
            TextLatex => text_changes.latex = Some(checked),
            Anchor => {
                let placement = if raw.is_empty() {
                    TextPosition::Origin
                } else {
                    let point = c
                        .id(raw)
                        .filter(|&point| c.kind(point) == Kind::Point)
                        .ok_or(invalid)?;
                    if text.is_some_and(|text| text.position.is_screen()) {
                        TextPosition::ScreenPoint(point)
                    } else {
                        TextPosition::Point(point)
                    }
                };
                text_changes.position = Some(placement);
            }
            Absolute if matches!(c.kind(id), Kind::Button | Kind::InputBox) => {
                let (screen, (x, y)) = crate::widget::placement(c, id);
                if checked != screen {
                    let view = view.ok_or(invalid)?;
                    let point = if checked {
                        let (x, y) = view.world_to_screen(x, y);
                        ((x + 0.5).floor(), (y + 0.5).floor())
                    } else {
                        view.screen_to_world(x, y)
                    };
                    appearance.file_tags.insert(
                        "startPoint".into(),
                        crate::widget::anchor_attributes(checked, point),
                    );
                }
            }
            Absolute => {
                let convert = |(x, y)| {
                    view.map_or((x, y), |view| {
                        if checked {
                            view.world_to_screen(x, y)
                        } else {
                            view.screen_to_world(x, y)
                        }
                    })
                };
                if let Some(text) = text {
                    let placement = match text.position {
                        TextPosition::Point(point) | TextPosition::ScreenPoint(point)
                            if checked =>
                        {
                            TextPosition::ScreenPoint(point)
                        }
                        TextPosition::Point(point) | TextPosition::ScreenPoint(point) => {
                            TextPosition::Point(point)
                        }
                        position => {
                            let (x, y) = convert(coords(position));
                            if checked {
                                TextPosition::Screen { x, y }
                            } else {
                                TextPosition::World { x, y }
                            }
                        }
                    };
                    text_changes.position = Some(placement);
                } else {
                    let xy = c.slider_position(id, &slider);
                    slider.position = Some(convert(xy));
                    // `GeoNumeric.setAbsoluteScreenLocActive` puts the track
                    // back to its default length: 4 units in the world,
                    // 180 px for an angle and 200 px for a number on the screen
                    if checked != slider.absolute {
                        slider.width = match (checked, c.kind(id)) {
                            (false, _) => 4.0,
                            (true, Kind::Angle) => 180.0,
                            (true, _) => 200.0,
                        };
                    }
                    slider.absolute = checked;
                }
            }
            PositionX | PositionY => {
                let at = usize::from(field == PositionY);
                let replace = |(x, y)| if at == 0 { (numeric, y) } else { (x, numeric) };
                if let Some(text) = text {
                    if matches!(
                        text.position,
                        TextPosition::Point(_) | TextPosition::ScreenPoint(_)
                    ) {
                        return Err(invalid);
                    }
                    let (x, y) = replace(coords(text.position));
                    text_changes.position = Some(if text.position.is_screen() {
                        TextPosition::Screen { x, y }
                    } else {
                        TextPosition::World { x, y }
                    });
                } else if let Some(xy) = c.checkbox_position(id) {
                    let (x, y) = replace(xy);
                    checkbox.position = Some([x.round() as i32, y.round() as i32]);
                } else if matches!(c.kind(id), Kind::Button | Kind::InputBox)
                    && crate::start_point::tag(c, id).is_some()
                {
                    let (screen, xy) = crate::widget::placement(c, id);
                    let (x, y) = replace(xy);
                    let point = if screen {
                        (x.round(), y.round())
                    } else {
                        (x, y)
                    };
                    appearance.file_tags.insert(
                        "startPoint".into(),
                        crate::widget::anchor_attributes(screen, point),
                    );
                } else if c.kind(id) == Kind::InputBox {
                    input.position[at] = numeric.round() as i32;
                } else if c.kind(id) == Kind::Button {
                    // both axes: the kernel draws a button by its own offset
                    // only, the window shows the saved one too
                    let (x, y) = replace(self.label_offset(id).unwrap_or_default());
                    appearance.label_offset = [x, y].map(|v| Some(v.round() as i32));
                } else {
                    slider.position = Some(replace(c.slider_position(id, &slider)));
                }
            }
            Rounding | DecimalPlaces | SignificantFigures => {
                appearance.input_rounding = match field {
                    DecimalPlaces => Some(NumberRounding::Decimals(integral as u32)),
                    SignificantFigures => Some(NumberRounding::SignificantFigures(integral as u32)),
                    _ if integral == 0 => None,
                    _ => {
                        let index = integral as usize - 1;
                        Some(if let Some(&digits) = DECIMAL_PLACES.get(index) {
                            NumberRounding::Decimals(digits)
                        } else {
                            NumberRounding::SignificantFigures(
                                SIGNIFICANT_FIGURES[index - DECIMAL_PLACES.len()],
                            )
                        })
                    }
                };
                appearance.default_rounding = appearance.input_rounding.is_none();
            }
            SliderWidth => slider.width = numeric,
            SliderHorizontal => slider.horizontal = checked,
            SliderFixed => slider.fixed = checked,
            SliderKnob => slider.knob_size = Some(numeric),
            // AnimationStepModel keeps the NumberValue, including
            // zero and negative increments. A blank or undefined entry
            // selects automatic stepping without installing a new value.
            SliderStep => {
                if raw.is_empty() || c.numeric_value(raw).is_none_or(f64::is_nan) {
                    return saved(Property::SliderIncrement {
                        label: label_owned(),
                        step: None,
                    });
                }
                return saved(Property::SliderStepText {
                    label: label_owned(),
                    step: raw.to_owned(),
                });
            }
        }

        for (name, attributes) in tags {
            appearance.file_tags.insert(name.to_owned(), attributes);
        }
        if drawing != c.drawing_style(id) {
            return saved(Property::DrawingStyle {
                label: label_owned(),
                style: drawing,
            });
        }
        if &slider != c.slider_style(id) {
            return saved(Property::SliderStyle {
                label: label_owned(),
                style: slider,
            });
        }
        if checkbox != c.checkbox_style(id) {
            return saved(Property::CheckboxStyle {
                label: label_owned(),
                style: checkbox,
            });
        }
        if input != c.input_box_style(id) {
            return saved(Property::InputBoxStyle {
                label: label_owned(),
                style: input,
            });
        }
        if text_changes != TextOverrides::default() {
            return Ok(Change::Text(text_changes));
        }
        saved(Property::Appearance {
            label: label_owned(),
            style: Box::new(appearance),
        })
    }
}

#[cfg(test)]
mod stroke_placement_tests {
    use super::*;
    use crate::interact::ViewTransform;
    use geo_kernel::svg::View;

    #[test]
    fn disabled_symbolic_formula_stays_decimal_after_reopening() {
        let mut wb =
            Workbench::from_script("n = 1/3\n$symbolic(n, true)\nf = FormulaText(n)").unwrap();
        let mode = |wb: &Workbench| {
            let c = wb.construction();
            let id = c.id("f").unwrap();
            (c.symbolic_mode(id), c.text(id).unwrap().to_string())
        };
        assert!(mode(&wb).0);
        wb.edit_property(&["f".into()], Field::Symbolic, "false", None)
            .unwrap();
        assert_eq!(mode(&wb), (false, "0.33".to_string()));
        let mut other = Workbench::default();
        other
            .load_bytes(&wb.export_ggb(None).unwrap(), "formula.ggb")
            .unwrap();
        assert_eq!(mode(&other), mode(&wb));
    }

    #[test]
    fn pinning_after_redefinition_keeps_the_active_stroke() {
        let mut wb = Workbench::from_script("p = PenStroke((1,1),(2,3))").unwrap();
        wb.run_line("p = PenStroke((4,5),(6,7))").unwrap();
        let check = |wb: &Workbench, pinned| {
            let c = wb.construction();
            let id = c.id("p").unwrap();
            assert_eq!(c.stroke_is_pinned(id), pinned);
            let source = c.attached_stroke_source(id).unwrap_or(id);
            assert_eq!(
                c.stroke(source).unwrap().defined_points().next().unwrap().x,
                4.
            );
        };
        check(&wb, false);
        wb.edit_property(&["p".into()], Field::Absolute, "true", None)
            .unwrap();
        check(&wb, true);
        assert!(wb.undo());
        check(&wb, false);
        assert!(wb.redo());
        check(&wb, true);
    }

    #[test]
    fn svg_widget_anchors_override_offsets_and_follow_the_export_view() {
        let mut wb =
            Workbench::from_script("b = Button(\"Go\")\nn = 1\nfield = $inputBox(n, _)").unwrap();
        wb.set_scripts_allowed(true);
        let view = View {
            xmin: 0.,
            xmax: 10.,
            ymin: 0.,
            ymax: 10.,
        };
        let t = ViewTransform::new(view, 500., 500.);
        wb.set_view(t);
        wb.edit_property(&["b".into()], Field::Absolute, "false", Some(&t))
            .unwrap();
        wb.run_command("SetCoords(b, 2, 3)").unwrap();
        for flag in ["false", "true"] {
            wb.edit_property(&["field".into()], Field::Absolute, flag, Some(&t))
                .unwrap();
        }
        wb.run_command("SetCoords(field, 48, 64)").unwrap();
        let verify = |wb: &Workbench| {
            let c = wb.construction();
            for (width, x) in [(500, 100.), (700, 200.)] {
                let svg = geo_kernel::svg::render_visible_with_label_offsets(
                    c,
                    view,
                    width,
                    500,
                    |_| true,
                    |_| Some((17., 18.)),
                );
                assert!(
                    svg.contains(&format!(r#"<rect x="{x:.2}" y="350.00""#)),
                    "{svg}"
                );
                assert!(
                    svg.contains(r#"<text x="48.00" y="84.00">field</text>"#),
                    "{svg}"
                );
            }
        };
        verify(&wb);
        let mut reopened = Workbench::default();
        reopened
            .load_bytes(&wb.export_ggb(None).unwrap(), "widgets.ggb")
            .unwrap();
        verify(&reopened);
    }

    #[test]
    fn pinning_mixed_objects_is_one_edit() {
        let mut wb =
            Workbench::from_script("p = PenStroke((1,1),(2,3))\nb = Button(\"Go\")").unwrap();
        let view = ViewTransform::new(
            View {
                xmin: 0.,
                xmax: 10.,
                ymin: 0.,
                ymax: 10.,
            },
            500.,
            500.,
        );
        wb.set_view(view);
        let labels = ["p".to_string(), "b".to_string()];
        let flags = |wb: &Workbench| {
            labels
                .each_ref()
                .map(|l| wb.property_value(wb.construction().id(l).unwrap(), Field::Absolute))
        };
        let original = flags(&wb);
        wb.edit_property(&labels, Field::Absolute, "true", Some(&view))
            .unwrap();
        assert_eq!(flags(&wb), ["true", "true"]);
        wb.edit_property(&labels, Field::Absolute, "false", Some(&view))
            .unwrap();
        assert_eq!(flags(&wb), ["false", "false"]);
        assert!(wb.undo());
        assert_eq!(flags(&wb), ["true", "true"]);
        assert!(wb.undo());
        assert_eq!(flags(&wb), original);
    }

    #[test]
    fn pinning_a_batch_can_be_reversed_with_the_same_work_limit() {
        let labels: Vec<_> = (1..=23).map(|i| format!("s_{i}")).collect();
        let script = labels
            .iter()
            .map(|l| format!("{l} = PenStroke((1,1),(2,3))"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut wb = Workbench::from_script(&script).unwrap();
        for raw in ["true", "false"] {
            wb.edit_property(&labels, Field::Absolute, raw, None)
                .unwrap();
            for label in &labels {
                assert_eq!(
                    wb.property_value(wb.construction().id(label).unwrap(), Field::Absolute),
                    raw
                );
            }
        }
    }

    #[test]
    fn pinning_a_view_zero_copy_uses_the_active_view() {
        let mut wb =
            Workbench::from_script("s = PenStroke((1,1),(2,3))\np = AttachCopyToView(s,0)")
                .unwrap();
        let pinned = |wb: &Workbench| {
            wb.construction()
                .stroke_is_pinned(wb.construction().id("p").unwrap())
        };
        assert!(!pinned(&wb));
        wb.edit_property(&["p".into()], Field::Absolute, "true", None)
            .unwrap();
        assert!(pinned(&wb));
    }

    #[test]
    fn pinning_a_stroke_keeps_its_pixels_and_unpinning_restores_the_original() {
        let mut wb = Workbench::from_script("p = PenStroke((1,1),(2,3),(4,5))").unwrap();
        let labels = ["p".to_string()];
        let view = |left| {
            ViewTransform::new(
                View {
                    xmin: left,
                    xmax: left + 10.,
                    ymin: 0.,
                    ymax: 10.,
                },
                500.,
                500.,
            )
        };
        wb.set_view(view(0.));
        let first = |w: &Workbench| {
            let c = w.construction();
            let id = c.id("p").unwrap();
            let point = c.stroke(id).unwrap().defined_points().next().unwrap();
            (w.property_value(id, Field::Absolute), point.x)
        };
        assert_eq!(first(&wb), ("false".into(), 1.));
        wb.edit_property(&labels, Field::Absolute, "true", Some(&view(0.)))
            .unwrap();
        assert_eq!(first(&wb), ("true".into(), 1.));
        assert!(wb.undo());
        assert_eq!(first(&wb), ("false".into(), 1.));
        assert!(wb.redo());
        assert_eq!(first(&wb), ("true".into(), 1.));
        let mut other = Workbench::default();
        other
            .load_bytes(&wb.export_ggb(None).unwrap(), "pin.ggb")
            .unwrap();
        for mut doc in [wb, other] {
            doc.set_view(view(3.));
            let (pinned, x) = first(&doc);
            assert_eq!(pinned, "true");
            assert!((x - 4.).abs() < 1e-9, "{x}");
            doc.edit_property(&labels, Field::Absolute, "false", Some(&view(3.)))
                .unwrap();
            assert_eq!(first(&doc), ("false".into(), 1.));
        }
    }
}
