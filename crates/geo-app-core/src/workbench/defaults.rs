//! The default styles of the document: what new objects take from them,
//! and how the options change them.

use super::*;
use crate::defaults::{self, Labeling};
use crate::properties::{EditError, Field, MAX_EDIT_TARGETS};
use geo_import::defaults::Defaults;
use geo_import::options::Section;

impl Workbench {
    pub fn defaults(&self) -> &Defaults {
        &self.defaults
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
        let labeling = self.labeling();
        let factory = self.defaults.is_factory();
        let used = self.construction.drawing_layers().last().unwrap_or(0);
        let layer = i32::from(used)
            .max(defaults::top_layer(&self.defaults))
            .min(8);
        self.objects_changed();
        let plain = factory && layer == 0 && labeling.shows_everything();
        let styles = self.defaults.clone();
        let ids: Vec<Id> = self
            .construction
            .ids()
            .skip(from)
            .filter(|&id| !self.construction.label(id).starts_with('\0'))
            .collect();
        let polygon = ids
            .iter()
            .any(|&id| self.construction.kind(id) == Kind::Polygon)
            .then(|| styles.style(defaults::POLYGON))
            .flatten();
        for id in ids {
            if self.style_tool_output(id, layer) {
                continue;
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
            let turn = defaults::auto_color(style);
            if turn {
                let color = defaults::AUTO_COLORS[self.auto_color];
                self.auto_color = (self.auto_color + 1) % defaults::AUTO_COLORS.len();
                self.style_property(id, Field::Color, color);
            }
            // the sides of a polygon look like the polygon
            let side = polygon.filter(|_| kind == defaults::SEGMENT);
            let named = defaults::label_mode(style).is_some();
            for field in defaults::fields(kind) {
                if turn && field == Field::Color {
                    continue;
                }
                let value = match side {
                    Some(polygon)
                        if matches!(field, Field::Color | Field::Thickness | Field::LineType) =>
                    {
                        defaults::value(polygon, field)
                    }
                    _ => defaults::value(style, field),
                };
                if field == Field::LabelMode
                    && labeling == Labeling::Off
                    && !named
                    && matches!(kind, defaults::NUMBER | defaults::ANGLE)
                {
                    self.style_property(id, field, "2");
                    continue;
                }
                if field == Field::ShowLabel {
                    // `GeoPolygon` hides it, whatever the default says
                    if kind == defaults::POLYGON {
                        continue;
                    }
                    if let Some(shows) = labeling.shows(&self.construction, id).filter(|_| !named) {
                        self.style_property(id, field, &shows.to_string());
                        continue;
                    }
                }
                if let Some(value) = value
                    .filter(|v| !factory && defaults::value(program, field).as_ref() != Some(v))
                {
                    self.style_property(id, field, &value);
                }
            }
            if layer > 0 {
                self.style_property(id, Field::Layer, &layer.to_string());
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

    /// Whether new objects of `kind` take the next colour in turn, for the
    /// kinds whose colour can.
    pub fn default_auto_color(&self, kind: i32) -> Option<bool> {
        (kind == defaults::FUNCTION)
            .then(|| self.defaults.style(kind).is_some_and(defaults::auto_color))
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
        let styles = self.defaults.clone();
        for id in ids {
            let kind = defaults::kind_of(&self.construction, id);
            let Some(style) = styles.style(kind) else {
                continue;
            };
            for field in defaults::fields(kind) {
                if let Some(value) = defaults::value(style, field) {
                    self.style_property(id, field, &value);
                }
            }
        }
        self.version += 1;
        self.record_undo(before);
        Ok(())
    }
}
