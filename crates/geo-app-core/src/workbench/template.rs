//! Apply Template: what the objects of a document lose and what they take
//! from the default styles (`TemplateHelper.applyTemplate`,
//! `GeoElement.setDefaultVisualStyles`).

use super::*;
use crate::defaults;
use crate::properties::{is_angle_slider, is_slider, Field};
use geo_import::defaults::{Defaults, Style};
use geo_kernel::expr::Element;
use geo_kernel::kernel::appearance::{DynamicColor, FillStyle};

/// Visual tags the opening defaults may not replace when rebuilding
/// a number without show and lineStyle tags.
#[derive(Default)]
struct NumberDrawingTags {
    colour: bool,
    label_mode: bool,
    tooltip: bool,
    selectable: bool,
}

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
    /// GeoNumeric.setAllVisualPropertiesExceptEuclidianVisible takes
    /// isDrawable from the plain number default. The algorithm keeps
    /// computing its value, independently of the raw show flag.
    fn remove_number_drawing(&mut self, id: Id, style: &Style) {
        let drawn = self.construction.is_drawn_number(id);
        if drawn {
            // This copies the stored value, not the percentage displayed
            // by the properties dialog.
            let alpha = style
                .get("objColor", "alpha")
                .and_then(|a| a.parse::<f64>().ok())
                .filter(|a| (0.0..=1.0).contains(a));
            self.set_look(id, |look| {
                look.off_drawing = true;
                look.fixed = Some(false);
                if alpha.is_some() {
                    look.fill_opacity = alpha;
                }
            });
        }
    }

    /// Resetting the selection keeps the layer and colour function.
    /// A template also replaces those advanced properties.
    pub(super) fn reset_number_drawing(&mut self, id: Id, style: &Style) {
        use Field::*;
        let kind = defaults::NUMBER;
        let colour = if defaults::auto_color(style) {
            Some(self.next_default_color(kind).to_owned())
        } else {
            defaults::value(style, Color)
        };
        if let Some(rgb) = colour {
            self.set_style(id, Color, &rgb);
        }
        let label = self
            .labeling()
            .shows(&self.construction, id)
            .filter(|_| defaults::label_mode(style).is_none());
        for field in [
            ShowLabel, LabelMode, Tooltip, Selectable, LineType, Auxiliary,
        ] {
            let value = if field == ShowLabel && label.is_some() {
                label.map(|show| show.to_string())
            } else {
                defaults::value(style, field)
            };
            if let Some(value) = value {
                self.set_style(id, field, &value);
            }
        }
        if let Some(width) = style.get("lineStyle", "thickness") {
            self.set_style(id, Thickness, width);
        }
        self.take_line_opacity_and_fill(id, kind, style, None, [true; 2]);
        self.mark_template_color(id);
        self.remove_number_drawing(id, style);
    }

    /// CopyPasteD reads a temporary GeoNumeric with no drawing. A
    /// source with no drawing omitted the show, layer and line tags
    /// too. The target supplies those settings, even for a hidden source.
    pub(super) fn read_pasted_number(&mut self, id: Id, layer: i32) {
        let locked = self.fixed(id);
        if self.construction.number_off_drawing(id) {
            self.log.hidden.remove(self.construction.label(id));
            self.set_style(id, Field::Layer, &layer.to_string());
            let opening = self.defaults.clone();
            if self.construction.keeps_template_color(id) {
                if let Some(style) = opening.style(defaults::NUMBER) {
                    // The selectionAllowed tag survives even when
                    // the default colour and line have no tags.
                    let selectable = self.selection_allowed(id);
                    self.reset_number_drawing(id, style);
                    if !selectable {
                        self.set_style(id, Field::Selectable, "false");
                    }
                }
            } else {
                let tags = NumberDrawingTags {
                    colour: true,
                    selectable: !self.selection_allowed(id),
                    ..Default::default()
                };
                self.rebuild_number_drawing(id, &opening, tags);
            }
        }
        let inherited = self.construction.keeps_template_color(id);
        self.set_look(id, |look| {
            look.off_drawing = true;
            if locked {
                look.fixed = Some(true);
            }
            if !inherited {
                look.fill_opacity = look.fill_opacity.map(|a| f64::from(a as f32));
            }
        });
    }

    /// The reference rebuilds the algorithm on undo and redo. There
    /// was no <show> tag to override its initial visibility.
    pub(super) fn restore_number_drawings(&mut self) {
        let ids: Vec<_> = self
            .construction
            .appearances()
            .filter_map(|(id, look)| look.off_drawing.then_some(id))
            .collect();
        if ids.is_empty() {
            return;
        }
        let opening = self.defaults.clone();
        let layer = self.layer_of_new_objects().to_string();
        for id in ids {
            let inherited = self.construction.keeps_template_color(id);
            self.set_look(id, |look| {
                look.off_drawing = false;
                // The colour tag in this checkpoint goes through the
                // same float conversion as a saved construction.
                if !inherited {
                    look.fill_opacity = look.fill_opacity.map(|a| f64::from(a as f32));
                }
            });
            if self.construction.is_drawn_number(id) {
                self.log.hidden.remove(self.construction.label(id));
                self.set_style(id, Field::Layer, &layer);
                // XMLBuilder writes selectionAllowed only when it is false.
                let tags = NumberDrawingTags {
                    colour: !inherited,
                    selectable: !self.selection_allowed(id),
                    ..Default::default()
                };
                self.rebuild_number_drawing(id, &opening, tags);
            } else if inherited {
                self.mark_template_color(id);
            }
        }
    }

    /// The construction is read before the archive's defaults. When
    /// the chart has no visual tags, the reader rebuilds its drawing
    /// using the settings of the session that opened it.
    pub(super) fn draw_imported_numbers(&mut self, opening: &Defaults) {
        let c = &self.construction;
        let ids: Vec<_> = self
            .file_object_styles
            .iter()
            .filter_map(|(name, style)| {
                if !style.untagged || style.line.is_some() {
                    return None;
                }
                let id = c.id(name)?;
                let tags = NumberDrawingTags {
                    colour: style.color.is_some(),
                    label_mode: style.label_mode.is_some(),
                    tooltip: style.tooltip_mode.is_some(),
                    selectable: style.selection_allowed.is_some(),
                };
                c.is_drawn_number(id).then_some((id, tags))
            })
            .collect();
        for (id, tags) in ids {
            let name = self.construction.label(id);
            if let Some(style) = Arc::make_mut(&mut self.file_object_styles).get_mut(name) {
                Arc::make_mut(style).untagged = false;
            }
            self.rebuild_number_drawing(id, opening, tags);
        }
    }

    fn rebuild_number_drawing(&mut self, id: Id, opening: &Defaults, tags: NumberDrawingTags) {
        use Field::*;
        let Some(style) = opening.style(defaults::NUMBER) else {
            return;
        };
        if !tags.colour {
            // The XML omitted the whole objColor tag, including channels.
            let colour = opening
                .style(defaults::POLYGON)
                .and_then(|s| defaults::value(s, Color));
            self.set_style(id, Color, colour.as_deref().unwrap_or("#993300"));
            self.set_look(id, |look| {
                look.dynamic = DynamicColor {
                    edited: true,
                    ..DynamicColor::default()
                };
                look.fill_opacity = style
                    .get("objColor", "alpha")
                    .and_then(|n| n.parse().ok())
                    .or(Some(f64::from(0.1_f32)));
            });
        }
        let visible = self
            .labeling()
            .shows(&self.construction, id)
            .filter(|_| defaults::label_mode(style).is_none());
        for field in [ShowLabel, LabelMode, Tooltip, Selectable, LineType] {
            if (field == LabelMode && tags.label_mode)
                || (field == Tooltip && tags.tooltip)
                || (field == Selectable && tags.selectable)
            {
                continue;
            }
            let value = if field == ShowLabel && visible.is_some() {
                visible.map(|v| v.to_string())
            } else {
                defaults::value(style, field)
            };
            if let Some(value) = value {
                self.set_style(id, field, &value);
            }
        }
        self.set_style(
            id,
            Thickness,
            style.get("lineStyle", "thickness").unwrap_or("4"),
        );
        // ConsElementXMLHandler begins every element with full opacity.
        let box_plot = matches!(self.construction.def(id), geo_kernel::Def::Chart(chart) if chart.is_box_plot())
            && !self.construction.number_off_drawing(id);
        self.set_look(id, |look| {
            look.line_opacity = Some(255);
            if box_plot {
                look.fixed = Some(true);
            }
        });
    }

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
            self.set_style(id, Field::Layer, &layer);
            if object == Kind::Button {
                self.apply_button_default_colors(id);
            } else if defaults::auto_color(style) {
                let color = self.next_default_color(kind);
                self.set_style(id, Field::Color, color);
            } else if object == Kind::InputBox {
                self.set_style(id, Field::Color, "#1C1C1F");
            } else if let Some(color) = defaults::value(style, Field::Color) {
                self.set_style(id, Field::Color, &color);
            }
            let lines = has_lines(object);
            for (field, value) in self.template_values(id, kind, &styles, lines) {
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
            if matches!(object, Kind::Number | Kind::Angle) {
                self.mark_template_color(id);
                self.remove_number_drawing(id, style);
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
            if c.is_drawn_number(id) {
                // A chart takes the full width, not the slider knob radius.
                thickness = style.get("lineStyle", "thickness").unwrap_or("4").into();
            } else if is_angle_slider(c, id) {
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
