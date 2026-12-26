//! Apply Template: what the objects of a document lose and what they take
//! from the default styles (`TemplateHelper.applyTemplate`,
//! `GeoElement.setDefaultVisualStyles`).

use super::*;
use crate::defaults;
use crate::properties::{is_angle_slider, is_slider, Field};
use geo_import::defaults::{Defaults, Style};
use geo_kernel::expr::Element;
use geo_kernel::kernel::appearance::{DynamicColor, FillStyle};

/// What every object loses, because the default object it copies has none of
/// it (`GeoElement.setAllVisualPropertiesExceptEuclidianVisible`).
const CLEARED: [(Field, &str); 9] = [
    (Field::Condition, ""),
    (Field::Caption, ""),
    (Field::LabelX, "0"),
    (Field::LabelY, "0"),
    (Field::Trace, "false"),
    (Field::ListAsCombo, "false"),
    (Field::SlopeTriangleSize, "1"),
    (Field::DrawArrows, "false"),
    (Field::Symbolic, "false"),
];

/// The fields of an object without dynamic colors.
const NO_DYNAMIC_COLOR: [(Field, &str); 5] = [
    (Field::DynamicRed, ""),
    (Field::DynamicGreen, ""),
    (Field::DynamicBlue, ""),
    (Field::DynamicAlpha, ""),
    (Field::DynamicSpace, "0"),
];

/// Whether an object has a line style (`GeoElement.getLineStyleXML`).
fn has_lines(object: Kind) -> bool {
    !matches!(
        object,
        Kind::Point | Kind::Text | Kind::Image | Kind::Boolean | Kind::Button | Kind::InputBox
    )
}

impl Workbench {
    /// Gives the objects the default styles of the document. The visibility
    /// of an object and of its label, the auxiliary flag and what belongs to
    /// one kind alone (the interval of a slider, the ends of a segment)
    /// stay.
    pub(super) fn take_template_styles(&mut self, ids: Vec<Id>) {
        let styles = self.defaults.clone();
        let layer = self.layer_of_new_objects().to_string();
        for &id in &ids {
            let kind = defaults::kind_of(&self.construction, id);
            let object = self.construction.kind(id);
            let Some(style) = styles.style(kind) else {
                continue;
            };
            for (field, cleared) in CLEARED {
                // a text or an input box shows symbols by its own choice
                if field != Field::Symbolic || matches!(object, Kind::Number | Kind::Angle) {
                    self.set_style(id, field, cleared);
                }
            }
            // All at once: an edit of one channel reads the others from the
            // file, where they may name an object that has a new name.
            let mut channels = NO_DYNAMIC_COLOR.iter();
            if channels.any(|&(field, none)| self.property_value(id, field) != none) {
                self.set_look(id, |look| {
                    look.dynamic = DynamicColor {
                        edited: true,
                        ..DynamicColor::default()
                    }
                });
            }
            // A chart or an area leaves the drawing in the reference. It
            // stays drawn here, as it looks.
            let drawn = self.construction.is_drawn_number(id);
            if !drawn {
                self.set_style(id, Field::Layer, &layer);
            }
            if object == Kind::Button {
                self.apply_button_default_colors(id);
            } else if defaults::auto_color(style) {
                let color = self.next_default_color(kind);
                if !drawn {
                    self.set_style(id, Field::Color, color);
                }
            } else if object == Kind::InputBox {
                self.set_style(id, Field::Color, "#1C1C1F");
            } else if let Some(color) = defaults::value(style, Field::Color).filter(|_| !drawn) {
                self.set_style(id, Field::Color, &color);
            }
            let lines = !drawn && has_lines(object);
            for (field, value) in self.template_values(id, kind, &styles, lines) {
                let kept = matches!(
                    field,
                    Field::LabelMode | Field::Tooltip | Field::Selectable | Field::FillOpacity
                );
                if drawn && kept {
                    continue;
                }
                let offered = match field {
                    // a lock makes a number a slider in the file
                    Field::LineEquation | Field::ConicEquation | Field::SliderFixed => true,
                    Field::AngleInterval | Field::RightAngle => false,
                    Field::AnimationStep | Field::AnimationMode => {
                        let look = self.construction.appearance(id);
                        look.saved_animation.is_none()
                    }
                    _ => false,
                };
                self.take_style(id, field, &value, offered);
            }
            self.take_line_opacity_and_fill(id, kind, style, None, [lines; 2]);
            if matches!(object, Kind::Number | Kind::Angle) && !drawn {
                self.mark_template_color(id);
            }
        }
        // an image takes the picture of the default image, which has none
        // (`GeoElement.setColorVisualStyle`)
        let lost = self.construction.take_pictures(&ids);
        if !lost.is_empty() {
            let labels = lost.iter().map(|&id| self.construction.label(id));
            self.log.drop_pictures(&labels.collect());
        }
    }

    /// Sets `field` of an object, with `offered` only where the properties
    /// window has it.
    fn take_style(&mut self, id: Id, field: Field, value: &str, offered: bool) {
        if offered {
            self.style_property(id, field, value);
        } else {
            self.set_style(id, field, value);
        }
    }

    /// Notes that nobody chose the colour the object has now.
    pub(super) fn mark_template_color(&mut self, id: Id) {
        let color = self.construction.as_template_color(id);
        self.set_look(id, |look| look.template_color = color);
    }

    /// Gives a new object what the properties window does not offer for it and
    /// what no default style shows, as far as it differs from the program's
    /// (`ConstructionDefaults.setDefaultVisualStyles`). `side` is one of a
    /// polygon, which has the lines of the polygon.
    pub(super) fn take_changed_style(&mut self, id: Id, kind: i32, styles: &Defaults, side: bool) {
        let factory = Defaults::factory();
        let (Some(style), Some(program)) = (styles.style(kind), factory.style(kind)) else {
            return;
        };
        let object = self.construction.kind(id);
        let slider = is_slider(&self.construction, id);
        let scalar = matches!(object, Kind::Number | Kind::Angle);
        let free = self.construction.def(id).is_free();
        let measured = self.construction.angle_geometry(id).is_some();
        let has_lines = has_lines(object);
        let lines = has_lines && !slider && !side;
        let usual = self.template_values(id, kind, factory, lines);
        for (field, value) in self.template_values(id, kind, styles, lines) {
            // the animation of what never moves is not saved
            // (`GeoNumeric.needsAnimationAttributes`), and only a measured
            // angle takes the interval (`GeoAngle.setBasicVisualStyle`)
            let not_its = match field {
                Field::AnimationMode | Field::AnimationStep => scalar && !free,
                Field::AngleInterval => !measured,
                _ => false,
            };
            // with the labels, by the equation, or in the file only a slider
            let left = not_its
                || matches!(
                    field,
                    Field::LabelMode
                        | Field::LineEquation
                        | Field::ConicEquation
                        | Field::SliderFixed
                        | Field::SliderStep
                );
            let drawn = field == Field::Thickness && self.construction.is_drawn_number(id);
            if !left && !drawn && !usual.contains(&(field, value.clone())) {
                self.set_style(id, field, &value);
            }
        }
        self.take_line_opacity_and_fill(id, kind, style, Some(program), [lines, has_lines]);
        // `isColorSet`: nobody chose the colour of a number that was typed
        // as such, and of an angle without a drawing
        let unset = match object {
            Kind::Number => !slider && !self.construction.is_drawn_number(id),
            Kind::Angle => !measured,
            _ => false,
        };
        if unset && style != program {
            if let Some(color) = defaults::value(style, Field::Color) {
                self.set_style(id, Field::Color, &color);
            }
            self.mark_template_color(id);
        }
    }

    /// The values an object takes from the default style of its kind, in the
    /// order they are set, besides its colour and its layer.
    fn template_values(
        &self,
        id: Id,
        kind: i32,
        styles: &Defaults,
        lines: bool,
    ) -> Vec<(Field, String)> {
        use Field::*;
        let Some(style) = styles.style(kind) else {
            return Vec::new();
        };
        let c = &self.construction;
        let object = c.kind(id);
        let own = |field| defaults::value(style, field);
        let mut values = Vec::new();
        let mut set = |field, value: &str| values.push((field, value.to_owned()));
        // before `Fixed`: a fixed point has no choice of its coordinates
        if matches!(object, Kind::Point | Kind::Vector) {
            set(
                CoordStyle,
                match style.get("coordStyle", "style") {
                    Some("polar") => "1",
                    Some("complex") => "2",
                    _ => "0",
                },
            );
        }
        for field in defaults::fields(kind) {
            let stays = match field {
                Visible | ShowLabel | Auxiliary | CheckboxFixed | SliderMin | SliderMax
                | SliderWidth | SliderHorizontal | AnimationSpeed | SegmentStart | SegmentEnd
                | VectorArrow => true,
                // set below, or with the colour
                Color | Fixed | Thickness | LineType | LineOpacity => true,
                // only for conics, not for their parts
                ConicEquation => object == Kind::Arc,
                FillType | FillInverse | HatchAngle | HatchDistance => true,
                TextBackground => object != Kind::Text,
                _ => false,
            };
            if let Some(value) = own(field).filter(|_| !stays) {
                set(field, &value);
            }
        }
        // These kinds cannot be fixed (`GeoElement.isFixable`).
        if matches!(kind, defaults::NUMBER | defaults::ANGLE | defaults::BOOLEAN) {
            set(Fixed, "false");
        } else if object != Kind::PieChart {
            set(Fixed, &own(Fixed).unwrap_or_default());
        }
        if lines {
            let mut thickness = own(Thickness).unwrap_or_else(|| "5".into());
            if is_angle_slider(c, id) {
                // like that of a number, half of the saved one
                thickness = thickness
                    .parse::<f64>()
                    .map_or(thickness, |v| (v / 2.0).to_string());
            }
            set(Thickness, &thickness);
            set(LineType, own(LineType).as_deref().unwrap_or("0"));
        }
        let step = style.get("animation", "step");
        if is_slider(c, id) {
            // without a step the increment is automatic
            set(SliderStep, step.unwrap_or(""));
            set(SliderFixed, &own(SliderFixed).unwrap_or_default());
        } else if let Some(step) = step {
            set(AnimationStep, step);
        }
        set(AnimationMode, own(AnimationMode).as_deref().unwrap_or("0"));
        match object {
            Kind::PieChart => {
                set(FillOpacity, "100");
                set(FillInverse, "false");
            }
            Kind::InputBox => set(TextBackground, "#FFFFFF"),
            Kind::Button if self.property_value(id, ButtonFixedSize) == "true" => {
                set(ButtonHeight, "36")
            }
            Kind::Text => set(Rounding, "0"),
            _ => {}
        }
        // the opacity that an object without a fill holds all the same
        if !matches!(kind, defaults::LINE | defaults::LIST)
            && !defaults::fields(kind).contains(&FillOpacity)
            && object != Kind::InputBox
        {
            set(FillOpacity, own(FillOpacity).as_deref().unwrap_or("0"));
        }
        // a list takes the one of its first element (`GeoList.getAlphaValue`)
        match c.elements(id).and_then(|list| list.get(0)) {
            Some(Element::Value(Kind::Point, _)) => set(FillOpacity, "0"),
            Some(Element::Value(Kind::Number, _)) => {
                let numbers = styles.style(defaults::NUMBER);
                if let Some(opacity) = numbers.and_then(|style| defaults::value(style, FillOpacity))
                {
                    set(FillOpacity, &opacity);
                }
            }
            _ => {}
        }
        // the offset of the label is the place of a check box, of a button or
        // an input box without a start point and of a text pinned to the
        // screen
        let placed = match object {
            Kind::Boolean => true,
            Kind::Button | Kind::InputBox => crate::start_point::tag(c, id).is_none(),
            Kind::Text => self.property_value(id, Absolute) == "true",
            _ => false,
        };
        if placed {
            set(PositionX, "0");
            set(PositionY, "0");
        }
        values
    }

    /// The opacity of the lines to the last digit, the type of their hidden
    /// parts, which only the 3D view draws, and the fill as a whole:
    /// also of a function that shows none now, as an inequality drawn on the
    /// x-axis or a function of two variables. With the style of the `program`
    /// only what differs from it.
    fn take_line_opacity_and_fill(
        &mut self,
        id: Id,
        kind: i32,
        style: &Style,
        program: Option<&Style>,
        [lines, hidden]: [bool; 2],
    ) {
        let differ = |tag, keys: &[&str]| {
            program.is_none_or(|program| {
                keys.iter()
                    .any(|&key| program.get(tag, key) != style.get(tag, key))
            })
        };
        let filled = defaults::fields(kind).contains(&Field::FillOpacity)
            && differ(
                "objColor",
                &[
                    "fillType",
                    "hatchAngle",
                    "hatchDistance",
                    "fillSymbol",
                    "inverseFill",
                ],
            );
        let hidden = hidden && differ("lineStyle", &["typeHidden"]);
        let lines = lines && differ("lineStyle", &["opacity"]);
        let number = |key| style.get("objColor", key)?.parse().ok();
        self.set_look(id, |look| {
            if lines {
                let opacity = style.get("lineStyle", "opacity");
                look.line_opacity = opacity.and_then(|v| v.parse().ok()).or(Some(255));
            }
            if hidden {
                let hidden = style.get("lineStyle", "typeHidden");
                look.hidden_line_type = hidden.and_then(|v| v.parse().ok()).or(Some(1));
            }
            if filled {
                look.fill = Some(FillStyle {
                    pattern: number("fillType").unwrap_or(0) as u8,
                    hatch: number("hatchAngle")
                        .zip(number("hatchDistance"))
                        .map(|(angle, distance)| [angle, distance]),
                    symbol: style.get("objColor", "fillSymbol").map(str::to_owned),
                    inverse: Some(style.get("objColor", "inverseFill") == Some("true")),
                    image: None,
                });
            }
        });
        if program.is_none() && !filled {
            self.set_style(id, Field::FillInverse, "false");
        }
    }
}
