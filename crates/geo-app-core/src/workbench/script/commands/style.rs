// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetLineThickness.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetLineStyle.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetLineOpacity.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetPointSize.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetPointStyle.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetFilling.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetDecoration.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetLabelMode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetCaption.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetFixed.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetTrace.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetTooltipMode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdShowLabel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetLayer.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The commands that change how one object looks and reacts.

use super::{argument_error, count_error, Command};
use crate::hatching::Pattern;
use crate::workbench::properties::fill_record;
use crate::workbench::script::args::{number_of, Arg};
use crate::workbench::Workbench;
use geo_kernel::kernel::appearance::Appearance;
use geo_kernel::kernel::DrawingStyle;
use geo_kernel::script::saved::Property;
use geo_kernel::{Def, Id, Kind, Value};

/// `EuclidianStyleConstants.MAX_LAYERS`.
pub(super) const MAX_LAYER: i32 = 9;
/// `EuclidianStyleConstants.MAX_POINT_STYLE`.
const MAX_POINT_STYLE: i32 = 10;
/// The number of `SegmentStyle` values.
const SEGMENT_ENDS: i32 = 12;
/// `EuclidianView.getLineType`.
const LINE_TYPES: [i32; 6] = [0, 15, 10, 20, 30, -1];
/// `FillType.SYMBOLS`: it and the image fill need an asset.
const FILL_SYMBOLS: u8 = 8;
/// `GeoElementND.LABEL_CAPTION`.
const LABEL_CAPTION: i32 = 3;

macro_rules! command {
    ($constant:ident, $name:literal, $run:ident) => {
        pub(crate) const $constant: Command = Command {
            name: $name,
            run: $run,
        };
    };
}

command!(SET_LINE_THICKNESS, "SetLineThickness", set_line_thickness);
command!(SET_LINE_STYLE, "SetLineStyle", set_line_style);
command!(SET_LINE_OPACITY, "SetLineOpacity", set_line_opacity);
command!(SET_POINT_SIZE, "SetPointSize", set_point_size);
command!(SET_POINT_STYLE, "SetPointStyle", set_point_style);
command!(SET_FILLING, "SetFilling", set_filling);
command!(SET_DECORATION, "SetDecoration", set_decoration);
command!(SET_LABEL_MODE, "SetLabelMode", set_label_mode);
command!(SET_CAPTION, "SetCaption", set_caption);
command!(SHOW_LABEL, "ShowLabel", show_label);
command!(SET_LAYER, "SetLayer", set_layer);
command!(SET_FIXED, "SetFixed", set_fixed);
command!(SET_TRACE, "SetTrace", set_trace);
command!(SET_TOOLTIP_MODE, "SetTooltipMode", set_tooltip_mode);

/// The target of a command of two arguments and its number, Java's `(int)`.
fn target_and_number(
    w: &mut Workbench,
    command: &str,
    args: &[&str],
) -> Result<(Option<Id>, f64), String> {
    let [target, value] = args else {
        return Err(count_error(command, "2"));
    };
    let target = w.target(target)?;
    Ok((target, w.number_argument(value)?))
}

/// The same with a number object or a number (`isGeoNumeric`).
fn target_and_numeric(
    w: &mut Workbench,
    command: &str,
    args: &[&str],
) -> Result<(Option<Id>, f64), String> {
    let [target, value] = args else {
        return Err(count_error(command, "2"));
    };
    let target = w.target(target)?;
    let number = w.read(value)?.number(&w.construction);
    Ok((target, number.ok_or_else(|| argument_error(value))?))
}

fn target_and_boolean(
    w: &mut Workbench,
    command: &str,
    args: &[&str],
) -> Result<(Option<Id>, bool), String> {
    let [target, value] = args else {
        return Err(count_error(command, "2"));
    };
    let target = w.target(target)?;
    Ok((target, w.boolean_argument(value)?))
}

fn set_line_thickness(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, value) = target_and_number(w, "SetLineThickness", args)?;
    let Some(id) = target else {
        return Ok(());
    };
    let thickness = value as i32;
    // `isRegion`: the boundary of a region can be 0, anything else is hidden.
    let region = matches!(
        w.construction.kind(id),
        Kind::Polygon | Kind::Circle | Kind::Conic | Kind::Arc | Kind::Sector
    );
    if !region {
        w.show_without_condition(id, thickness > 0);
        if thickness <= 0 {
            return Ok(());
        }
    }
    w.edit_drawing(id, |style| {
        style.line_thickness = thickness.max(0);
    })?;
    w.edit_appearance(id, |style| style.edited_thickness = true)?;
    // The visibility setter precedes the width change. It is the
    // repaint afterwards that can give a new track its initial width.
    w.initialise_slider_drawing(id);
    Ok(())
}

fn set_line_style(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, value) = target_and_number(w, "SetLineStyle", args)?;
    let style = usize::try_from(value as i32)
        .ok()
        .and_then(|index| LINE_TYPES.get(index))
        .unwrap_or(&LINE_TYPES[0]);
    w.edit_target(target, |appearance| appearance.line_type = Some(*style))
}

fn set_line_opacity(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, value) = target_and_number(w, "SetLineOpacity", args)?;
    let percentage = (value.clamp(0.0, 1.0) * 100.0) as i32;
    let opacity = (percentage as f32 / 100.0 * 255.0).round() as i32;
    w.edit_target(target, |appearance| appearance.line_opacity = Some(opacity))
}

fn set_point_size(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, value) = target_and_number(w, "SetPointSize", args)?;
    let Some(id) = target else {
        return Ok(());
    };
    match w.construction.kind(id) {
        Kind::Point | Kind::List => {
            w.show_without_condition(id, value > 0.0);
            if value > 0.0 {
                w.edit_appearance(id, |style| style.point_size = Some(value as i32))?;
            }
            Ok(())
        }
        // The vertices take the size, and the update event of each is delivered.
        Kind::Polygon => {
            let size = value as i32;
            let mut vertices: Vec<Id> = Vec::new();
            for input in w.construction.inputs(id) {
                if w.construction.kind(input) == Kind::Point && !vertices.contains(&input) {
                    vertices.push(input);
                }
            }
            for &point in &vertices {
                w.show_without_condition(point, size > 0);
                if size > 0 {
                    w.edit_appearance(point, |style| style.point_size = Some(size))?;
                }
            }
            w.fire_update(&vertices);
            Ok(())
        }
        kind if kind.is_number() => {
            if matches!(w.construction.def(id), Def::Number(_)) {
                let mut style = w.construction.slider_style(id).clone();
                style.knob_size = Some(value);
                let label = w.construction.label(id).to_owned();
                w.save_property(Property::SliderStyle { label, style })?;
                w.edit_appearance(id, |style| style.edited_slider = true)?;
            }
            Ok(())
        }
        _ => Err(argument_error(args[0])),
    }
}

fn set_point_style(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target, value] = args else {
        return Err(count_error("SetPointStyle", "2"));
    };
    let (point, value) = (w.read(target)?, w.read(value)?);
    let id = match point {
        Arg::Object(id) if matches!(w.construction.kind(id), Kind::Point | Kind::List) => id,
        Arg::Point(..) | Arg::List(_) => return Ok(()),
        _ => return Err(argument_error(target)),
    };
    let style = w
        .number_value(&value)
        .ok_or_else(|| argument_error(args[1]))? as i32;
    let style = if (0..=MAX_POINT_STYLE).contains(&style) {
        style
    } else {
        -1
    };
    w.edit_appearance(id, |appearance| appearance.point_style = Some(style))?;
    w.update_repaint(id);
    Ok(())
}

fn set_filling(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, value) = target_and_number(w, "SetFilling", args)?;
    if !value.is_nan() && !(0.0..=1.0).contains(&value) {
        return Ok(());
    }
    w.edit_target(target, |style| style.fill_opacity = Some(value))
}

fn set_decoration(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    match args {
        [_, _] => {
            let (target, value) = target_and_number(w, "SetDecoration", args)?;
            let Some(id) = target else {
                return Ok(());
            };
            let style = (value as i32).max(0);
            match w.construction.kind(id) {
                Kind::Angle | Kind::Segment => w.edit_appearance(id, |appearance| {
                    appearance.decoration = Some(u8::try_from(style).unwrap_or(u8::MAX));
                }),
                _ => set_fill_pattern(w, id, style),
            }
        }
        [target, start, end] => {
            let target = w.target(target)?;
            let ends = [w.number_argument(start)?, w.number_argument(end)?].map(|value| {
                let style = value as i32;
                Some(if (0..SEGMENT_ENDS).contains(&style) {
                    style as u8
                } else {
                    0
                })
            });
            match target {
                Some(id) if w.construction.kind(id) == Kind::Segment => {
                    w.edit_appearance(id, |appearance| appearance.segment_ends = ends)
                }
                _ => Ok(()),
            }
        }
        _ => Err(count_error("SetDecoration", "2 or 3")),
    }
}

/// `setFillType`: an object that cannot be filled shows nothing of it.
fn set_fill_pattern(w: &mut Workbench, id: Id, style: i32) -> Result<(), String> {
    let saved = w.saved_style(w.construction.label(id));
    let Some(mut fill) = crate::fill::fill(&w.construction, saved, id) else {
        return Ok(());
    };
    fill.pattern = u8::try_from(style)
        .ok()
        .filter(|&code| code < FILL_SYMBOLS)
        .and_then(Pattern::from_code)
        .unwrap_or(Pattern::Standard);
    let record = fill_record(&fill);
    w.edit_appearance(id, |appearance| appearance.fill = Some(record))
}

fn set_label_mode(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, value) = target_and_numeric(w, "SetLabelMode", args)?;
    // `setLabelMode`; code 4 selects the default, the name.
    let mode = match value as i32 {
        1 | 6 => 1,
        2 | 7 => 2,
        LABEL_CAPTION | 8 => LABEL_CAPTION,
        9 => 9,
        _ => 0,
    };
    w.edit_target(target, |style| style.label_mode = Some(mode))
}

fn set_caption(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target, text] = args else {
        return Err(count_error("SetCaption", "2"));
    };
    let target = w.target(target)?;
    let value = w.read(text)?;
    let caption = value
        .text(&w.construction)
        .ok_or_else(|| argument_error(text))?;
    let Some(id) = target else {
        return Ok(());
    };
    // A caption equal to the label is none.
    let caption = match caption.trim() {
        own if own == w.construction.label(id) => String::new(),
        other => other.to_owned(),
    };
    w.edit_appearance(id, |style| {
        style.caption = Some(caption);
        style.label_mode = Some(LABEL_CAPTION);
    })
}

fn show_label(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, shown) = target_and_boolean(w, "ShowLabel", args)?;
    match target {
        Some(id) => w.edit_drawing(id, |style| {
            style.show_label = shown;
            style.label_edited = true;
        }),
        None => Ok(()),
    }
}

fn set_layer(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, value) = target_and_numeric(w, "SetLayer", args)?;
    let Some(id) = target else {
        return Ok(());
    };
    let layer = (value as i32).clamp(0, MAX_LAYER) as u8;
    w.edit_drawing(id, |style| style.layer = layer)?;
    w.edit_appearance(id, |style| style.edited_layer = true)
}

fn set_fixed(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let ([target, fixed] | [target, fixed, _]) = args else {
        return Err(count_error("SetFixed", "2 or 3"));
    };
    let target = w.target(target)?;
    let fixed_value = w.read(fixed)?;
    let selectable = match args.get(2) {
        Some(argument) => Some(w.boolean_argument(argument)?),
        None => None,
    };
    let fixed = fixed_value
        .boolean(&w.construction)
        .ok_or_else(|| argument_error(fixed))?;
    let Some(id) = target else {
        return Ok(());
    };
    let c = &w.construction;
    let label = c.label(id);
    let shown = !w.log.hidden.contains(label);
    let fixable = match c.kind(id) {
        Kind::Boolean => {
            c.reads(id).is_empty()
                && !(shown && c.checkbox_position(id).is_some())
                && w.log.condition_source(label).is_none()
        }
        Kind::Angle => !shown,
        Kind::Number => match c.def(id) {
            Def::Chart(chart) => !shown || chart.is_box_plot(),
            Def::Measure(geo_kernel::algo::measure::MeasureDef::Slope(_)) => !shown,
            _ => !(shown && c.has_slider_bounds(id)),
        },
        _ => true,
    };
    w.edit_appearance(id, |style| {
        if !fixed || fixable {
            style.fixed = Some(fixed);
        }
        if selectable.is_some() {
            style.selection_allowed = selectable;
        }
    })
}

fn set_trace(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, trace) = target_and_boolean(w, "SetTrace", args)?;
    let Some(id) = target else {
        return Ok(());
    };
    let traceable = matches!(
        w.construction.kind(id),
        Kind::Point
            | Kind::Line
            | Kind::Segment
            | Kind::Ray
            | Kind::Vector
            | Kind::Circle
            | Kind::Conic
            | Kind::Arc
            | Kind::Sector
            | Kind::Function
            | Kind::Curve
            | Kind::ImplicitCurve
            | Kind::Locus
            | Kind::Polygon
            | Kind::PolyLine
            | Kind::List
    );
    if traceable {
        w.edit_appearance(id, |style| style.trace = Some(trace))?;
        w.update_repaint(id);
    }
    Ok(())
}

fn set_tooltip_mode(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, value) = target_and_numeric(w, "SetTooltipMode", args)?;
    let mode = match value as i32 {
        mode @ 1..=4 => mode,
        _ => 0,
    };
    let Some(id) = target else {
        return Ok(());
    };
    w.edit_appearance(id, |style| style.tooltip = Some(mode))?;
    w.update_repaint(id);
    Ok(())
}

impl Workbench {
    /// The object a command changes. An argument that is a value of its own
    /// has nothing to keep the change: the command does nothing then.
    pub(crate) fn target(&mut self, text: &str) -> Result<Option<Id>, String> {
        // `Construction.lookupLabel` makes a missing cell an empty cell
        // (`GeoElementSpreadsheet.autoCreate`), which the grid leaves empty.
        let name = text.trim();
        if geo_kernel::spreadsheet::Address::parse(name).is_some_and(|a| a.label() == name)
            && self.construction.id(name).is_none()
        {
            self.script_line(&format!("{name} = ?"))?;
            if let Some(id) = self.construction.id(name) {
                self.construction.set_hidden_cell(id, true);
            }
        }
        Ok(match self.read(text)? {
            Arg::Object(id) => Some(id),
            _ => None,
        })
    }

    /// `evaluateDouble` of a `NumberValue`; `NaN` for an undefined one.
    pub(crate) fn number_value(&self, value: &Arg) -> Option<f64> {
        match value {
            Arg::Boolean(b) => Some(f64::from(u8::from(*b))),
            Arg::Object(id) => match (self.construction.kind(*id), self.construction.value(*id)) {
                (Kind::Boolean, value) => Some(f64::from(u8::from(value == Value::Bool(true)))),
                (kind, _) if kind.is_number() => Some(number_of(&self.construction, *id)),
                (Kind::Segment, Value::Segment { x1, y1, x2, y2 }) => {
                    Some((x2 - x1).hypot(y2 - y1))
                }
                (_, Value::Polygon { area }) => Some(area.abs()),
                (_, Value::PolyLine { length }) => Some(length),
                (Kind::Segment | Kind::Polygon | Kind::PolyLine, _) => Some(f64::NAN),
                _ => None,
            },
            other => other.number(&self.construction),
        }
    }

    /// An argument that must be a number.
    pub(crate) fn number_argument(&mut self, text: &str) -> Result<f64, String> {
        let value = self.read(text)?;
        self.number_value(&value)
            .ok_or_else(|| argument_error(text))
    }

    /// An argument that must be a boolean.
    pub(crate) fn boolean_argument(&mut self, text: &str) -> Result<bool, String> {
        self.read(text)?
            .boolean(&self.construction)
            .ok_or_else(|| argument_error(text))
    }

    /// Journals a saved record unless it changes nothing.
    pub(crate) fn save_property(&mut self, property: Property) -> Result<(), String> {
        self.note_change();
        let before = self.construction.len();
        property.apply(&mut self.construction)?;
        self.log.record_saved_property(property);
        if before != self.construction.len() {
            // A saved slider bound can introduce a private expression.
            // Refresh the drawing cache before the next style edit.
            self.objects_changed();
        }
        self.settle_output_labels();
        self.version += 1;
        Ok(())
    }

    pub(crate) fn edit_target(
        &mut self,
        target: Option<Id>,
        edit: impl FnOnce(&mut Appearance),
    ) -> Result<(), String> {
        target.map_or(Ok(()), |id| self.edit_appearance(id, edit))
    }

    /// Changes the presentation of an object as the properties dialog does.
    pub(crate) fn edit_appearance(
        &mut self,
        id: Id,
        edit: impl FnOnce(&mut Appearance),
    ) -> Result<(), String> {
        let mut style = self.construction.appearance(id).clone();
        edit(&mut style);
        if style == *self.construction.appearance(id) {
            return Ok(());
        }
        self.save_property(Property::Appearance {
            label: self.construction.label(id).to_owned(),
            style: Box::new(style),
        })
    }

    pub(crate) fn edit_drawing(
        &mut self,
        id: Id,
        edit: impl FnOnce(&mut DrawingStyle),
    ) -> Result<(), String> {
        let mut style = self.construction.drawing_style(id);
        edit(&mut style);
        if style == self.construction.drawing_style(id) {
            return Ok(());
        }
        self.save_property(Property::DrawingStyle {
            label: self.construction.label(id).to_owned(),
            style,
        })
    }

    /// `setEuclidianVisible`: whether the object is drawn, its condition aside.
    pub(crate) fn set_shown(&mut self, id: Id, shown: bool) {
        let label = self.construction.label(id).to_owned();
        if self.log.hidden.contains(&label) != shown {
            return;
        }
        self.note_change();
        if shown {
            self.log.hidden.remove(&label);
            self.give_checkbox_position(id);
        } else {
            self.log.hidden.insert(label);
        }
        self.sync_density_plot_view(id);
        self.version += 1;
    }

    /// `setEuclidianVisibleIfNoConditionToShowObject`.
    pub(crate) fn show_without_condition(&mut self, id: Id, shown: bool) {
        if self
            .log
            .condition_source(self.construction.label(id))
            .is_none()
        {
            self.set_shown(id, shown);
        }
    }
}
