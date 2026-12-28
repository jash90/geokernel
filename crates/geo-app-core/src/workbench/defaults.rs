//! The default styles of the document: what new objects take from them,
//! and how the options change them.

use super::*;
use crate::defaults::{self, Labeling};
use crate::properties::{EditError, Field, MAX_EDIT_TARGETS};
use geo_import::defaults::{Defaults, Style};
use geo_import::options::Section;

impl Workbench {
    pub fn defaults(&self) -> &Defaults {
        &self.defaults
    }

    /// Bounds of the default number or angle slider. Angle bounds are in radians.
    pub fn default_slider_bounds(&self, angle: bool) -> [f64; 2] {
        let kind = if angle {
            defaults::ANGLE
        } else {
            defaults::NUMBER
        };
        let fallback = if angle {
            [0.0, std::f64::consts::TAU]
        } else {
            [-5.0, 5.0]
        };
        let bounds = ["min", "max"].map(|key| {
            self.defaults
                .style(kind)?
                .get("slider", key)?
                .parse::<f64>()
                .ok()
        });
        match bounds {
            [Some(min), Some(max)] if min.is_finite() && max.is_finite() && min < max => [min, max],
            _ => fallback,
        }
    }

    /// Which labels of new objects are shown. Automatic labels follow the
    /// algebra view: without it no new object has its label shown
    /// (`App.getCurrentLabelingStyle`).
    pub fn labeling(&self) -> Labeling {
        let labeling = Labeling::from_code(
            self.options
                .get(Section::Gui, "labelingStyle", None, "val")
                .and_then(|val| val.parse().ok())
                .unwrap_or(0),
        );
        if labeling == Labeling::Automatic && self.algebra_hidden {
            Labeling::Off
        } else {
            labeling
        }
    }

    /// Tells whether the window shows the algebra view, which automatic
    /// labels follow. A workbench without a window has it shown.
    pub fn set_algebra_shown(&mut self, shown: bool) {
        self.algebra_hidden = !shown;
    }

    /// Gives the objects from `from` on their default style
    /// (`ConstructionDefaults.setDefaultVisualStyles`). Only what differs
    /// from the program's own style is written to the journal, so that a
    /// document made with the factory styles has none of it.
    pub(super) fn style_new_objects(&mut self, from: usize) {
        let ids = self.construction.ids().skip(from).collect();
        self.style_as_new(ids);
    }

    /// The topmost layer in use (`GeoElement.setMaxLayerUsed`).
    pub(super) fn layer_of_new_objects(&self) -> i32 {
        let used = i32::from(self.construction.drawing_layers().last().unwrap_or(0));
        used.max(defaults::top_layer(&self.defaults)).min(8)
    }

    pub(super) fn style_as_new(&mut self, mut ids: Vec<Id>) {
        ids.retain(|&id| !self.construction.label(id).starts_with('\0'));
        let labeling = self.labeling();
        let factory = self.defaults.is_factory();
        let used = i32::from(self.construction.drawing_layers().last().unwrap_or(0));
        let layer = self.layer_of_new_objects();
        self.objects_changed();
        let plain = factory && layer == 0 && labeling.shows_everything();
        let styles = self.defaults.clone();
        let polygon = ids
            .iter()
            .map(|&id| self.construction.output_owner(id).unwrap_or(id))
            .any(|id| self.construction.kind(id) == Kind::Polygon)
            .then(|| styles.style(defaults::POLYGON))
            .flatten();
        let polygons = styles
            .style(defaults::POLYGON)
            .zip(Defaults::factory().style(defaults::POLYGON));
        // `blackWhiteMode`: black and not filled, whatever the style says
        let black_white = if self.black_white {
            ids.clone()
        } else {
            Vec::new()
        };
        for id in ids {
            if self.style_tool_output(id, used.max(layer)) {
                continue;
            }
            let button = self.construction.kind(id) == Kind::Button;
            if button {
                self.apply_button_default_colors(id);
            }
            if self.construction.equation_form(id).is_none() {
                use geo_kernel::kernel::EquationForm;
                let form = match (self.construction.kind(id), self.construction.def(id)) {
                    (Kind::Ray, _) | (Kind::Conic, Def::Conic(_) | Def::GeneralConic(_)) => {
                        Some(EquationForm::Implicit)
                    }
                    (
                        Kind::Circle,
                        Def::CircleThrough { .. }
                        | Def::CircleRadius { .. }
                        | Def::Conic(_)
                        | Def::GeneralConic(_),
                    ) => Some(EquationForm::Specific),
                    _ => None,
                };
                if let Some(form) = form {
                    let property = Property::EquationForm {
                        label: self.construction.label(id).to_owned(),
                        form,
                    };
                    if property.apply(&mut self.construction).is_ok() {
                        self.log.record_saved_property(property);
                    }
                }
            }
            if factory
                && labeling == Labeling::Automatic
                && matches!(
                    self.construction.kind(id),
                    Kind::Ray | Kind::Vector | Kind::Circle | Kind::Conic
                )
            {
                self.style_property(id, Field::ShowLabel, "false");
            }
            if plain && self.construction.kind(id) != Kind::Function {
                continue;
            }
            let kind = defaults::kind_of(&self.construction, id);
            let (Some(style), Some(program)) =
                (styles.style(kind), Defaults::factory().style(kind))
            else {
                continue;
            };
            // a chart or an area gets the colour of polygons with its drawing
            // (`EuclidianDraw.newDrawable`), whatever the style of numbers says
            let drawn = self.construction.is_drawn_number(id);
            let turn = defaults::auto_color(style) && !button;
            let input = self.construction.kind(id) == Kind::InputBox;
            // a pie chart takes nothing from the default line
            let takes = !factory && self.construction.kind(id) != Kind::PieChart;
            if turn {
                let color = self.next_default_color(kind);
                if !drawn {
                    self.style_property(id, Field::Color, color);
                }
            }
            // the sides of a polygon look like the polygon
            let side = polygon.filter(|_| kind == defaults::SEGMENT);
            let named = defaults::label_mode(style).is_some();
            for field in defaults::fields(kind) {
                // `setAllVisualProperties` leaves these out
                let stays = matches!(
                    field,
                    Field::SliderMin
                        | Field::SliderMax
                        | Field::SliderWidth
                        | Field::SliderHorizontal
                        | Field::AnimationSpeed
                        | Field::SegmentStart
                        | Field::SegmentEnd
                        | Field::VectorArrow
                );
                if stays || (turn && !drawn || button || input) && field == Field::Color {
                    continue;
                }
                // the lines of a chart are as thick as the file says, the one of
                // a slider half as thick
                let own = |style: &Style, field| match field {
                    Field::Thickness if drawn => {
                        style.get("lineStyle", "thickness").map(str::to_owned)
                    }
                    _ => defaults::value(style, field),
                };
                let (style, program) = match polygons {
                    Some(polygons) if drawn && field == Field::Color => polygons,
                    _ => (style, program),
                };
                let value = match side {
                    Some(polygon)
                        if matches!(field, Field::Color | Field::Thickness | Field::LineType) =>
                    {
                        defaults::value(polygon, field)
                    }
                    _ => own(style, field),
                };
                if field == Field::LabelMode
                    && labeling == Labeling::Off
                    && !named
                    && matches!(kind, defaults::NUMBER | defaults::ANGLE)
                {
                    self.default_property(id, field, "2");
                    continue;
                }
                if field == Field::ShowLabel {
                    // `GeoPolygon` hides it, whatever the default says
                    if kind == defaults::POLYGON {
                        continue;
                    }
                    if let Some(shows) = labeling.shows(&self.construction, id).filter(|_| !named) {
                        self.default_property(id, field, &shows.to_string());
                        continue;
                    }
                }
                if let Some(value) =
                    value.filter(|v| takes && own(program, field).as_ref() != Some(v))
                {
                    self.default_property(id, field, &value);
                }
            }
            if takes {
                self.take_changed_style(id, kind, &styles, side.is_some());
            }
            if layer > 0 {
                self.default_property(id, Field::Layer, &layer.to_string());
            }
        }
        for id in black_white {
            self.style_property(id, Field::Color, "#000000");
            self.style_property(id, Field::FillOpacity, "0");
        }
    }

    /// The reference saves no layer of a number that shows nothing, and a label
    /// only of one that was typed as such (`GeoNumeric.isDrawable`).
    fn default_property(&mut self, id: Id, field: Field, raw: &str) {
        let c = &self.construction;
        if c.kind(id) == Kind::Number && !Field::Condition.supports(c, id) {
            let typed = self
                .definition(c.label(id))
                .is_some_and(|text| text.trim().parse::<f64>().is_ok());
            let label = matches!(field, Field::ShowLabel | Field::LabelMode);
            if field == Field::Layer || label && !typed {
                return;
            }
        }
        self.style_property(id, field, raw);
    }

    /// ConstructionDefaults gives buttons the line style and then supplies
    /// the accent background and white caption.
    pub(super) fn apply_button_default_colors(&mut self, id: Id) {
        self.style_property(id, Field::Color, "#FFFFFF");
        self.style_property(id, Field::TextBackground, "#6557D2");
    }

    /// The reference creates file objects before applying their saved colours.
    /// Functions advance the palette even when their element supplies a colour.
    pub(super) fn restore_imported_auto_colors(&mut self) {
        let ids: Vec<_> = self
            .construction
            .ids()
            .filter(|&id| {
                !self.construction.label(id).starts_with('\0')
                    && self.construction.kind(id) == Kind::Function
            })
            .collect();
        for id in ids {
            let kind = defaults::kind_of(&self.construction, id);
            if !self.defaults.style(kind).is_some_and(defaults::auto_color) {
                continue;
            }
            let color = self.next_default_color(kind);
            let label = self.construction.label(id);
            let saved = self
                .file_object_styles
                .get(label)
                .and_then(|style| style.color);
            if saved.is_none() && self.construction.drawing_style(id).color.is_none() {
                self.style_property(id, Field::Color, color);
            }
        }
    }

    /// Changes one property of a default style. As in the reference this is
    /// no undo step: the undo states do not hold the default styles.
    pub fn set_default(&mut self, kind: i32, field: Field, raw: &str) -> Result<(), EditError> {
        let mut styles = (*self.defaults).clone();
        if !defaults::set(&mut styles, kind, field, raw) {
            return Err(EditError::InvalidValue);
        }
        self.defaults = Arc::new(styles);
        self.version += 1;
        Ok(())
    }

    pub(super) fn next_default_color(&mut self, kind: i32) -> &'static str {
        let (colors, index): (&[&str], _) = if kind == defaults::FUNCTION_NVAR {
            (&defaults::SURFACE_COLORS, &mut self.auto_surface_color)
        } else {
            (&defaults::AUTO_COLORS, &mut self.auto_color)
        };
        let color = colors[*index];
        *index = (*index + 1) % colors.len();
        color
    }

    /// Whether new objects of this default type take the next colour in turn.
    pub fn default_auto_color(&self, kind: i32) -> Option<bool> {
        self.defaults.style(kind).map(defaults::auto_color)
    }

    pub fn set_default_auto_color(&mut self, kind: i32, on: bool) {
        if self.default_auto_color(kind).is_some_and(|now| now != on) {
            let mut styles = (*self.defaults).clone();
            styles.set(kind, "autocolor", "val", on.to_string());
            self.defaults = Arc::new(styles);
            self.version += 1;
        }
    }

    /// Takes every default style back to the program's own.
    pub fn restore_defaults(&mut self) {
        self.defaults = Arc::default();
        self.version += 1;
    }

    /// Gives existing objects the default style of their kind, as one undo
    /// step ("Apply to selected objects").
    pub fn apply_defaults(&mut self, labels: &[String]) -> Result<(), EditError> {
        if labels.len() > MAX_EDIT_TARGETS {
            return Err(EditError::SelectionTooLarge);
        }
        let mut ids = Vec::new();
        for label in labels {
            ids.push(
                self.construction
                    .id(label)
                    .ok_or(EditError::MissingTarget)?,
            );
        }
        if self.tool_use.is_some() {
            self.cancel_tool_use();
        }
        let before = self.state(self.copy(&self.log));
        self.apply_default_styles(ids);
        self.version += 1;
        self.record_undo(before);
        Ok(())
    }

    /// Applies a document's defaults to the current selection or to every
    /// labelled object, as `TemplateHelper.applyTemplate` does.
    pub fn apply_template(&mut self, template: &Workbench, selection: &[String]) {
        self.cancel_tool_use();
        let state = |w: &Self| {
            let mut before = w.state(w.copy(&w.log));
            before.defaults = Some(w.defaults.clone());
            before
        };
        let before = state(self);
        let group = self.begin_event_group_with(state);
        let c = &self.construction;
        let ids = if selection.is_empty() {
            c.ids()
                .filter(|&id| !c.label(id).starts_with('\0') && !c.is_blank_cell(id))
                .collect()
        } else {
            selection.iter().filter_map(|label| c.id(label)).collect()
        };
        let mut styles = (*self.defaults).clone();
        styles.take_visual_styles(&template.defaults);
        // the default curve and the default function take a colour in turn
        for style in self.defaults.clone().styles() {
            if template.default_auto_color(style.kind) == Some(true) {
                let color = self.next_default_color(style.kind);
                defaults::set(&mut styles, style.kind, Field::Color, color);
            }
        }
        self.defaults = Arc::new(styles);
        let mut options = (*self.options).clone();
        let key = "labelingStyle";
        let labeling = template
            .options
            .get(Section::Gui, key, None, "val")
            .map(str::to_owned);
        options.set(Section::Gui, key, None, "val", labeling);
        self.take_options(Arc::new(options));
        self.take_template_styles(ids);
        self.row_order_at = None;
        self.version += 1;
        self.record_undo(before);
        self.update_every_object();
        self.end_group(group);
    }

    fn apply_default_styles(&mut self, ids: Vec<Id>) {
        let styles = self.defaults.clone();
        for id in ids {
            let kind = defaults::kind_of(&self.construction, id);
            let button = self.construction.kind(id) == Kind::Button;
            let Some(style) = styles.style(kind) else {
                continue;
            };
            let turn = defaults::auto_color(style) && !button;
            // The reference takes a chart or an area off the drawing here
            // (`GeoNumeric.setAllVisualPropertiesExceptEuclidianVisible`). It
            // stays drawn, as it looks.
            let drawn = self.construction.is_drawn_number(id);
            if turn {
                let color = self.next_default_color(kind);
                if !drawn {
                    self.style_property(id, Field::Color, color);
                }
            }
            for field in defaults::fields(kind) {
                // Applying a visual style keeps the slider's interval.
                if matches!(field, Field::SliderMin | Field::SliderMax)
                    || (turn || button) && field == Field::Color
                    || drawn && field != Field::Auxiliary
                {
                    continue;
                }
                if let Some(value) = defaults::value(style, field) {
                    self.default_property(id, field, &value);
                }
            }
            if button {
                self.apply_button_default_colors(id);
            }
        }
    }
}

impl Workbench {
    /// Copying an unset colour to a slider can leave its element
    /// without objColor. If it is hidden this lasts until its drawing
    /// is created or the user explicitly picks a colour.
    pub(super) fn has_uncoloured_slider(&self, id: Id) -> bool {
        let c = &self.construction;
        c.kind(id) == Kind::Number
            && c.has_slider_bounds(id)
            && c.drawing_style(id).color.is_none()
            && self
                .saved_style(c.label(id))
                .is_some_and(|style| style.color.is_none())
    }

    pub(super) fn needs_slider_drawing(&self, id: Id) -> bool {
        self.has_uncoloured_slider(id) && self.is_seen(id) && self.is_euclidian_showable(id)
    }

    pub(super) fn initialise_slider_drawing(&mut self, id: Id) {
        if !self.needs_slider_drawing(id) {
            return;
        }
        let color = Self::slider_drawing_colour(&self.defaults);
        self.set_style(id, Field::Color, &color);
        self.set_style(id, Field::Thickness, "5");
        self.set_look(id, |look| {
            look.line_opacity = Some(100);
            look.line_type = Some(0);
        });
    }

    /// GeoBoolean updates the objects whose visibility it controls
    /// even when the document has no update scripts.
    pub(super) fn draw_conditioned_sliders(&mut self) {
        if self.file_object_styles.is_empty() {
            return;
        }
        let ids: Vec<_> = self
            .log
            .condition_booleans()
            .filter_map(|(label, _)| self.construction.id(label))
            .filter(|&id| self.has_uncoloured_slider(id))
            .collect();
        for id in ids {
            self.initialise_slider_drawing(id);
        }
    }

    fn slider_drawing_colour(styles: &Defaults) -> String {
        styles
            .style(defaults::NUMBER)
            .and_then(|style| defaults::value(style, Field::Color))
            .unwrap_or_else(|| "#1C1C1F".into())
    }

    /// EuclidianDraw takes the colour and stroke when it creates the
    /// drawing. MyXMLioJre reads the construction before the archive's
    /// default styles. A slider first shown later sees the new defaults.
    pub(super) fn draw_imported_sliders(&mut self, opening: &Defaults) {
        if self.file_object_styles.is_empty() {
            return;
        }
        let ids: Vec<_> = self
            .construction
            .ids()
            .filter(|&id| self.needs_slider_drawing(id))
            .collect();
        if ids.is_empty() {
            return;
        }
        let rgb = defaults::hex(&Self::slider_drawing_colour(opening));
        for id in ids {
            // As with a literal objColor, this is the imported style.
            // DrawingStyle.color is reserved for an edit in this document.
            let label = self.construction.label(id);
            if let Some(style) = Arc::make_mut(&mut self.file_object_styles).get_mut(label) {
                let style = Arc::make_mut(style);
                style.color = rgb;
                style.alpha = Some(f64::from(0.1_f32));
                let line = style.line.get_or_insert_with(Default::default);
                line.kind = 0;
                line.thickness = Some(10);
                line.opacity = Some(100);
            }
            self.set_style(id, Field::Thickness, "5");
        }
    }
}
