// Translated from GeoGebra (https://github.com/geogebra/geogebra), commit
// 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoElement.java
//   (setBasicVisualStyle, setColorVisualStyle, setAdvancedVisualStyle) and the
//   overrides of GeoPoint, GeoAngle, GeoText, GeoNumeric, GeoFunction,
//   GeoLocus, GeoImage, GeoSegment, GeoRay, GeoConicPart and GeoList.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The Copy Visual Style tool: `setAdvancedVisualStyle` copies the style of
//! one object to another, field by field of the properties window.

use super::*;
use crate::properties::Field;
use geo_kernel::kernel::appearance::default_hidden_line_type;

/// What `setAdvancedVisualStyle` copies, in an order where a field that
/// enables another (the fill type for the hatching) comes first. The tool
/// copies the fields of [`FILL`] as a whole (`copy_fill`), and the numbers of
/// the line as they are (`copy_line`).
pub(super) const COPIED: &[Field] = &[
    Field::ShowLabel,
    Field::LabelMode,
    Field::Tooltip,
    Field::Color,
    Field::FillType,
    Field::HatchAngle,
    Field::HatchDistance,
    Field::FillSymbol,
    Field::FillOpacity,
    Field::TextBackground,
    Field::Thickness,
    Field::LineType,
    Field::SegmentDecoration,
    Field::AngleDecoration,
    Field::LineOpacity,
    Field::AnimationStep,
    Field::AnimationMode,
    Field::Layer,
    Field::PointSize,
    Field::PointStyle,
    Field::OutlyingIntersections,
    Field::DrawArrows,
    Field::SlopeTriangleSize,
    Field::Symbolic,
    Field::SliderFixed,
    Field::ShowOnAxis,
    Field::TextSerif,
    Field::TextBold,
    Field::TextItalic,
    Field::TextSize,
    Field::DecimalPlaces,
    Field::SignificantFigures,
    Field::TextLatex,
    Field::ImageBackground,
    Field::AngleRadius,
    Field::AngleInterval,
    Field::RightAngle,
    Field::LineEquation,
    Field::ConicEquation,
    Field::CoordStyle,
    Field::Fixed,
    Field::Selectable,
    Field::DynamicSpace,
    Field::DynamicRed,
    Field::DynamicGreen,
    Field::DynamicBlue,
    Field::DynamicAlpha,
    Field::Condition,
    Field::Auxiliary,
];

/// The fill of an object without its opacity.
const FILL: &[Field] = &[
    Field::FillType,
    Field::HatchAngle,
    Field::HatchDistance,
    Field::FillSymbol,
];

impl Workbench {
    /// `setAdvancedVisualStyle(source)` on `target`. The changes of one use
    /// of the tool are one undo step, stored when the source is let go
    /// (`finish_style_edits`).
    pub(crate) fn copy_visual_style(&mut self, source: Id, target: Id) {
        let c = &self.construction;
        if source == target || !c.exists(source) || !c.exists(target) {
            return;
        }
        let (from, to) = (c.kind(source), c.kind(target));
        let saved = self.saved_style(c.label(source));
        let mut changes = Vec::new();
        // GeoElement copies the colour function even for numbers
        // without a drawing, where the dialog has no channel editors.
        let hidden_channels = |field| {
            from.is_number()
                && to.is_number()
                && matches!(
                    field,
                    Field::DynamicRed
                        | Field::DynamicGreen
                        | Field::DynamicBlue
                        | Field::DynamicAlpha
                        | Field::DynamicSpace
                )
        };
        for &field in COPIED {
            let apart = [Field::Thickness, Field::LineOpacity].contains(&field);
            if apart
                || FILL.contains(&field)
                || (!hidden_channels(field) && !self.copies(field, source, target, from, to))
            {
                continue;
            }
            let own = field == Field::FillOpacity
                && (!field.supports_with(c, saved, source)
                    || c.line_inequality(target).is_some()
                    || c.is_plane_inequality(target));
            let value = if own {
                // `setColorVisualStyle`: an inequality, and the target of an
                // object that cannot be filled, has the default opacity of
                // its type
                (100.0 * crate::style::default_fill_opacity(c, target))
                    .round()
                    .to_string()
            } else {
                self.property_value(source, field)
            };
            changes.push((field, value));
        }
        self.copy_fill(source, target);
        for (field, value) in changes {
            if self.property_value(target, field) == value && field != Field::Color {
                continue;
            }
            self.begin_style_edits();
            if field == Field::Color
                || (hidden_channels(field)
                    && !field.supports_with(
                        &self.construction,
                        self.saved_style(self.construction.label(target)),
                        target,
                    ))
            {
                self.set_style(target, field, &value);
            } else {
                self.style_property(target, field, &value);
            }
        }
        // `isColorSet` goes along
        let c = &self.construction;
        if (c.keeps_template_color(source)
            || c.has_default_number_color(source)
            || self.has_uncoloured_slider(source))
            && matches!(to, Kind::Number | Kind::Angle)
            && self.palette().static_color(source) == self.palette().static_color(target)
        {
            self.begin_style_edits();
            self.mark_template_color(target);
        }
        if let Some(style) = self.with_chart_colors(source, target) {
            self.begin_style_edits();
            let label = self.construction.label(target).to_owned();
            let property = Property::Appearance { label, style };
            if property.apply(&mut self.construction).is_ok() {
                self.log.record_saved_property(property);
            }
        }
        self.copy_line(source, target);
        if self.style_before.is_some() {
            self.version += 1;
        }
    }

    /// The part of `setColorVisualStyle` for the fill between two objects that
    /// can have one: the type, the hatching whatever its angle and distance
    /// are, the symbol and the picture. The target keeps its inverse filling.
    fn copy_fill(&mut self, source: Id, target: Id) {
        let c = &self.construction;
        let fill = |id| crate::fill::fill(c, self.saved_style(c.label(id)), id);
        let (Some(mut fill), Some(old)) = (fill(source), fill(target)) else {
            return;
        };
        fill.inverse = old.inverse;
        if fill == old {
            return;
        }
        let mut record = super::properties::fill_record(&fill);
        record.image = match fill.image {
            // no name: not the picture that the file of the target has either
            None => old.image.map(|_| String::new()),
            Some(crate::fill::FillImage::Internal(path)) => Some(path),
            Some(crate::fill::FillImage::Raster(_)) => fill.image_name,
        };
        self.begin_style_edits();
        self.set_look(target, |look| look.fill = Some(record));
    }

    /// `setLineThickness`, `setLineTypeHidden` and `setLineOpacity`: the
    /// numbers themselves, where the window shows half the thickness of a
    /// slider and the opacity in percent, and the thickness also where it
    /// offers none.
    fn copy_line(&mut self, source: Id, target: Id) {
        let c = &self.construction;
        let mut style = c.drawing_style(target);
        style.line_thickness = c.drawing_style(source).line_thickness;
        let mut look = c.appearance(target).clone();
        if Field::Thickness.supports(c, target) {
            look.edited_thickness |= style != c.drawing_style(target);
            let hidden = self.hidden_line_type(source);
            if self.hidden_line_type(target) != hidden {
                look.hidden_line_type = Some(hidden);
            }
            let opacity = self.line_opacity(source);
            let has = |id| Field::LineOpacity.supports(c, id);
            if has(source) && has(target) && self.line_opacity(target) != opacity {
                look.line_opacity = Some(opacity);
            }
        }
        self.edit_drawing_style(target, style);
        if look != *self.construction.appearance(target) {
            self.begin_style_edits();
            self.set_look(target, |own| *own = look);
        }
    }

    fn hidden_line_type(&self, id: Id) -> i32 {
        let c = &self.construction;
        let own = c.appearance(id).hidden_line_type;
        own.or_else(|| self.saved_style(c.label(id))?.line?.hidden_kind)
            .unwrap_or_else(|| default_hidden_line_type(c.kind(id)))
    }

    fn copies(&self, field: Field, source: Id, target: Id, from: Kind, to: Kind) -> bool {
        let c = &self.construction;
        // a number that is not drawn has a colour too, which the window
        // does not offer
        if field == Field::Color && (from.is_number() || to.is_number()) {
            return ![from, to].contains(&Kind::Image);
        }
        if !field.supports(c, target) || !self.offers_to(field, target) {
            return false;
        }
        let same = from == to;
        let number = |kind: Kind| kind.is_number();
        match field {
            Field::FillOpacity => true,
            // `applyToStringModeFrom` only between objects of one class
            Field::LineEquation | Field::ConicEquation | Field::CoordStyle => {
                same && field.supports(c, source)
            }
            // the subclasses copy their own fields from their own kind
            Field::OutlyingIntersections
            | Field::DrawArrows
            | Field::ShowOnAxis
            | Field::ImageBackground
            | Field::AngleRadius
            | Field::RightAngle
            | Field::TextSerif
            | Field::TextBold
            | Field::TextItalic
            | Field::TextSize
            | Field::TextLatex
            | Field::DecimalPlaces
            | Field::SignificantFigures => same && field.supports(c, source),
            Field::SlopeTriangleSize | Field::Symbolic | Field::SliderFixed => {
                number(from) && field.supports(c, source)
            }
            // an independent angle keeps its interval
            Field::AngleInterval => same && field.supports(c, source) && !c.def(source).is_free(),
            _ => field.supports_with(c, self.saved_style(c.label(source)), source),
        }
    }
}
