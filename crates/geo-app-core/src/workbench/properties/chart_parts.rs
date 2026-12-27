//! Edits of the single bars and slices of a chart: the Color and the Style tab
//! with one of them selected (`ColorPanel.updateBarsColorAndAlpha`,
//! `FillingModel.updateBarsFillType`). Part 0 stands for all of them.

use super::{hatch_angle_max, hex, rgb, Change};
use crate::chart_parts::{replacement, Parts};
use crate::hatching::Pattern;
use crate::properties::{EditError, Field, MAX_EDIT_TARGETS};
use crate::workbench::Workbench;
use geo_import::export::element_class;
use geo_kernel::algo::charts::Pie;
use geo_kernel::kernel::appearance::Appearance;
use geo_kernel::kernel::chart_parts::{ChartParts, PartStyle};
use geo_kernel::script::saved::Property;
use geo_kernel::Id;
use EditError::{InvalidValue, MissingTarget, SelectionTooLarge};

/// The part with the colour and the opacity alone.
pub(super) fn without_fill(style: &PartStyle) -> PartStyle {
    PartStyle {
        color: style.color,
        alpha: style.alpha,
        ..PartStyle::default()
    }
}

fn number(part: usize) -> u32 {
    u32::try_from(part).unwrap_or(u32::MAX)
}

impl Workbench {
    /// What the window shows for a bar or slice, counted from 1: what the part
    /// does not set follows the object.
    pub fn chart_part_value(&self, id: Id, field: Field, part: usize) -> String {
        let c = &self.construction;
        let parts = Parts::of(c, self.saved_style(c.label(id)), id);
        let style = parts.get(part).map(|part| part.style.clone());
        let style = style.unwrap_or_default();
        let own = match field {
            _ if part == 0 => None,
            Field::Color => {
                let pie = c.chart(id).and_then(|chart| chart.pie.as_ref());
                let slice = pie.map(|_| Pie::slice_color(part - 1));
                style.color.or(slice).map(hex)
            }
            Field::FillOpacity => style.alpha.map(|a| (100.0 * a).round().to_string()),
            Field::FillType => Some(style.fill.unwrap_or_default().to_string()),
            Field::HatchAngle => style.angle.map(|angle| angle.to_string()),
            Field::HatchDistance => style.distance.map(|distance| distance.to_string()),
            Field::FillSymbol => Some(style.symbol.unwrap_or_default()),
            _ => None,
        };
        own.unwrap_or_else(|| self.property_value(id, field))
    }

    /// Edits one part of every chart in `labels`, or the charts themselves and
    /// all their parts, which then follow them again. One undo step.
    pub fn edit_chart_part(
        &mut self,
        labels: &[String],
        field: Field,
        raw: &str,
        part: usize,
    ) -> Result<(), EditError> {
        if labels.len() > MAX_EDIT_TARGETS {
            return Err(SelectionTooLarge);
        }
        if !field.is_of_chart_parts() {
            return Err(InvalidValue);
        }
        if self.tool_use.is_some() {
            self.cancel_tool_use();
        }
        let raw = raw.trim();
        let c = &self.construction;
        let mut changes = Vec::new();
        for label in labels {
            let id = c.id(label).ok_or(MissingTarget)?;
            if !c.has_chart_parts(id) {
                return Err(InvalidValue);
            }
            let mut style = Box::new(c.appearance(id).clone());
            if part == 0 {
                if !field.supports_with(c, self.saved_style(label), id) {
                    return Err(InvalidValue);
                }
                if self.property_value(id, field) != raw {
                    match self.prepare_property(id, label, field, raw, None)? {
                        Change::Saved(Property::Appearance { style: new, .. }) => style = new,
                        change => changes.push((id, label.as_str(), change)),
                    }
                }
            }
            self.edit_parts(id, &mut style, part, |style| match field {
                Field::Color | Field::FillOpacity if part == 0 => {
                    (style.color, style.alpha) = (None, None);
                    Ok(())
                }
                _ if part == 0 => {
                    *style = without_fill(style);
                    Ok(())
                }
                _ => self.edit_part(id, field, raw, part, style),
            })?;
            if *style != *c.appearance(id) {
                let label_owned = label.clone();
                let change = Change::Saved(Property::Appearance {
                    label: label_owned,
                    style,
                });
                changes.push((id, label.as_str(), change));
            }
        }
        if changes.is_empty() {
            return Ok(());
        }
        let before = self.state(self.copy(&self.log));
        self.apply_changes(before, field, changes)
    }

    /// Writes `change` of one part, or of every part the chart `id` has now,
    /// into `style`, which is to become the one of the chart.
    pub(super) fn edit_parts(
        &self,
        id: Id,
        style: &mut Appearance,
        part: usize,
        change: impl Fn(&mut PartStyle) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let c = &self.construction;
        let chart = c.chart(id).filter(|_| c.has_chart_parts(id));
        let count = chart.map_or(0, |chart| chart.parts());
        if part > count {
            return Err(InvalidValue);
        }
        let mut parts = Parts::of(c, self.saved_style(c.label(id)), id).record();
        if part == 0 {
            for (_, style) in parts.range_mut(..=number(count)) {
                change(style)?;
            }
        } else {
            change(parts.entry(number(part)).or_default())?;
        }
        self.set_parts(id, style, parts)
    }

    /// `GeoElement.setColorVisualStyle` between charts: every part the source
    /// has gives its colour to the one of the target, or none, and nothing
    /// else. `None` when nothing changes or the journal has no room.
    pub(in crate::workbench) fn with_chart_colors(
        &self,
        source: Id,
        target: Id,
    ) -> Option<Box<Appearance>> {
        let c = &self.construction;
        let charts = c.has_chart_parts(source) && c.has_chart_parts(target);
        let last = number(c.chart(source).filter(|_| charts)?.parts());
        let class = element_class(c.kind(target));
        let copied = replacement(c, self.saved_style(c.label(source)), source, class);
        let mut copied = copied.unwrap_or_default();
        let mut parts = Parts::of(c, self.saved_style(c.label(target)), target).record();
        for (part, style) in parts.range_mut(..=last) {
            style.color = copied.remove(part).and_then(|part| part.color);
        }
        parts.extend(copied);
        let mut style = Box::new(c.appearance(target).clone());
        self.set_parts(target, &mut style, parts).ok()?;
        (*style != *c.appearance(target)).then_some(style)
    }

    /// Writes `parts` into `style`, which is to become the one of the chart
    /// `id`, unless they are the ones it has.
    fn set_parts(
        &self,
        id: Id,
        style: &mut Appearance,
        mut parts: ChartParts,
    ) -> Result<(), EditError> {
        let c = &self.construction;
        let label = c.label(id);
        parts.retain(|_, style| *style != PartStyle::default());
        if parts == Parts::of(c, self.saved_style(label), id).record() {
            return Ok(());
        }
        let lost = |style: &PartStyle| {
            style.image.as_deref() == Some(crate::chart_parts::UNRECORDED_IMAGE)
        };
        let fits = !parts.values().any(lost) && {
            style.parts = Some(parts);
            self.fit_appearance(label, style)
        };
        fits.then_some(()).ok_or(SelectionTooLarge)
    }

    /// `style` of the part `part` after an edit. The tabs write their other
    /// values with the edited one: the opacity with a colour, and the type, the
    /// distance and the angle together.
    fn edit_part(
        &self,
        id: Id,
        field: Field,
        raw: &str,
        part: usize,
        style: &mut PartStyle,
    ) -> Result<(), EditError> {
        let old = Pattern::from_code(style.fill.unwrap_or_default()).ok_or(InvalidValue)?;
        // What is typed has to fit, and a slider never shows more than it holds.
        let value = |of: Field, least: i32, most: i32| {
            if of == field {
                let typed = raw.parse().ok();
                typed.filter(|value| (least..=most).contains(value))
            } else {
                let shown = self.chart_part_value(id, of, part).parse().ok();
                shown.map(|value: i32| value.clamp(least, most))
            }
            .ok_or(InvalidValue)
        };
        match field {
            Field::Color | Field::FillOpacity => {
                if field == Field::Color {
                    style.color = Some(rgb(raw).ok_or(InvalidValue)?);
                }
                let percent = value(Field::FillOpacity, 0, 100)?;
                style.alpha = Some(f64::from(percent as f32 / 100.0));
            }
            Field::FillType | Field::HatchAngle | Field::HatchDistance => {
                let mut pattern = old;
                if field == Field::FillType {
                    pattern = raw
                        .parse()
                        .ok()
                        .and_then(Pattern::from_code)
                        .ok_or(InvalidValue)?;
                }
                let offered = match field {
                    Field::HatchAngle => pattern.has_angle(),
                    Field::HatchDistance => pattern.is_hatch(),
                    // A new picture comes through `set_fill_image`.
                    _ => pattern != Pattern::Image || old == pattern,
                };
                if !offered {
                    return Err(InvalidValue);
                }
                if pattern == Pattern::Image {
                    return Ok(());
                }
                // The sliders get the ranges of a new type only after it is set.
                let least = if old == Pattern::Symbols { 10 } else { 5 };
                let distance = value(Field::HatchDistance, least, 50)?;
                let angle = value(Field::HatchAngle, 0, hatch_angle_max(old))?;
                let symbols = pattern == Pattern::Symbols;
                *style = PartStyle {
                    fill: (pattern != Pattern::Standard).then(|| pattern.code()),
                    distance: Some(distance),
                    angle: (!symbols).then_some(angle),
                    symbol: symbols.then(|| "$".to_owned()),
                    ..without_fill(style)
                };
            }
            // The panel reads the symbol from a label that never gets a text,
            // so a symbol picked for one part takes away the one it has.
            Field::FillSymbol if old == Pattern::Symbols && raw.chars().count() == 1 => {
                style.symbol = None;
            }
            _ => return Err(InvalidValue),
        }
        Ok(())
    }
}
