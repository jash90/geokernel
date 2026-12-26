// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdButton.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdCheckbox.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdTextfield.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSlider.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The construction lines that make a control: `Button`, `Checkbox`,
//! `Textfield` (`InputBox`) and the longer forms of `Slider`.

use super::{argument_error, count_error};
use crate::labels::{next_label, next_numbered};
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;
use geo_kernel::kernel::control::encode_text;
use geo_kernel::script::saved::Property;
use geo_kernel::{Id, Kind};

/// `GeoElementND.LABEL_NAME_VALUE`.
const LABEL_NAME_VALUE: i32 = 1;

/// The control of the line `label = name(args)`, or of the line without a
/// label. `None` for any other command.
pub(super) fn construct(
    w: &mut Workbench,
    label: Option<&str>,
    name: &str,
    args: &[&str],
) -> Option<Result<(), String>> {
    let is = |other: &str| name.eq_ignore_ascii_case(other);
    if is("Button") {
        Some(button(w, label, args))
    } else if is("Checkbox") {
        Some(checkbox(w, label, args))
    } else if is("Textfield") || is("InputBox") {
        Some(input_box(w, label, name, args))
    } else if is("Slider") && args.len() > 4 {
        Some(slider(w, label, args))
    } else if is("Slider") {
        Some(short_slider(w, label, args))
    } else {
        None
    }
}

fn text_argument(w: &mut Workbench, text: &str) -> Result<String, String> {
    let value = w.read(text)?;
    value
        .text(&w.construction)
        .ok_or_else(|| argument_error(text))
}

/// The given label, else the next free one of this kind.
fn label_or_next(w: &Workbench, label: Option<&str>, kind: Kind) -> String {
    let taken = |label: &str| w.construction.id(label).is_some();
    match label {
        Some(label) => label.to_owned(),
        None if kind == Kind::Button => next_numbered("button", taken),
        None => next_label(kind, taken),
    }
}

fn button(w: &mut Workbench, label: Option<&str>, args: &[&str]) -> Result<(), String> {
    let caption = match args {
        [] => String::new(),
        [text] => text_argument(w, text)?,
        _ => return Err(count_error("Button", "0 or 1")),
    };
    let label = label_or_next(w, label, Kind::Button);
    w.define(&format!("{label} = $button({})", encode_text(&caption)))?;
    w.show_label_of(&label)
}

fn checkbox(w: &mut Workbench, label: Option<&str>, args: &[&str]) -> Result<(), String> {
    let (caption, list) = match args {
        [] => (None, None),
        [only] => {
            let value = w.read(only)?;
            if let Some(text) = value.text(&w.construction) {
                (Some(text), None)
            } else {
                let list = value.list(&w.construction);
                (None, Some(list.ok_or_else(|| argument_error(only))?))
            }
        }
        [text, objects] => {
            let caption = text_argument(w, text)?;
            let list = w.read(objects)?.list(&w.construction);
            (
                Some(caption),
                Some(list.ok_or_else(|| argument_error(objects))?),
            )
        }
        _ => return Err(count_error("Checkbox", "0, 1 or 2")),
    };
    let hidden: Vec<String> = list
        .into_iter()
        .flatten()
        .filter_map(|arg| match arg {
            Arg::Object(id) => Some(w.construction.label(id).to_owned()),
            _ => None,
        })
        .filter(|label| !label.starts_with('\0'))
        .collect();
    let label = label_or_next(w, label, Kind::Boolean);
    // A boolean of that name is reused.
    match w.construction.id(&label) {
        None => {
            let caption = encode_text(caption.as_deref().unwrap_or_default());
            w.define(&format!("{label} = $checkBox(true, {caption})"))?;
            if let Some(id) = w.construction.id(&label) {
                w.give_checkbox_position(id);
            }
            w.show_label_of(&label)?;
        }
        Some(id) if w.construction.kind(id) == Kind::Boolean => {
            if let Some(caption) = caption {
                w.edit_appearance(id, |style| style.caption = Some(caption))?;
                w.show_label_of(&label)?;
                w.fire_update(&[id]);
            }
        }
        Some(_) => return Err(format!("`{label}` is not a boolean")),
    }
    for owner in hidden {
        if owner == label {
            return Err(format!("`{label}` would decide about itself"));
        }
        w.show_under_condition(&owner, &label)?;
    }
    Ok(())
}

fn input_box(
    w: &mut Workbench,
    label: Option<&str>,
    name: &str,
    args: &[&str],
) -> Result<(), String> {
    let linked = match args {
        [] => String::new(),
        [text] => match w.read(text)? {
            Arg::Object(id) if !w.construction.label(id).starts_with('\0') => {
                w.construction.label(id).to_owned()
            }
            _ => return Err(argument_error(text)),
        },
        _ => return Err(count_error(name, "0 or 1")),
    };
    let label = label_or_next(w, label, Kind::InputBox);
    w.define(&format!("{label} = $inputBox({linked}, _)"))?;
    // `CmdInputBox`: a new box has the symbolic editor
    let id = w.construction.id(&label).ok_or("missing input box")?;
    w.construction
        .set_symbolic_mode(id, true)
        .map_err(|e| e.to_string())?;
    w.log
        .record_style(&label, crate::scriptlog::Setting::Symbolic(true));
    Ok(())
}

/// `GeoNumeric.DEFAULT_SLIDER_THICKNESS` and `DEFAULT_SLIDER_LINE_OPACITY`,
/// which `CmdSlider` gives every slider it makes.
const SLIDER_THICKNESS: i32 = 10;
const SLIDER_LINE_OPACITY: i32 = 100;

/// The track `CmdSlider` draws.
fn slider_track(w: &mut Workbench, id: Id) -> Result<(), String> {
    w.edit_drawing(id, |style| style.line_thickness = SLIDER_THICKNESS)?;
    w.edit_appearance(id, |style| {
        style.edited_thickness = true;
        style.line_opacity = Some(SLIDER_LINE_OPACITY);
    })
}

/// The short forms of `Slider`, which the kernel makes.
fn short_slider(w: &mut Workbench, label: Option<&str>, args: &[&str]) -> Result<(), String> {
    let call = format!("Slider({})", args.join(", "));
    let line = match label {
        Some(label) => format!("{label} = {call}"),
        None => call,
    };
    let before = w.construction.len();
    w.run_definition(line.clone())?;
    let made = match label {
        Some(label) => w.construction.id(label),
        None => w.construction.ids_from(before).last(),
    };
    match made {
        Some(id) => slider_track(w, id),
        None => Err(format!("`{line}` made no slider")),
    }
}

/// The forms of `Slider` with a width and with flags. The interval, the
/// increment and the speed are those of the short form.
fn slider(w: &mut Workbench, label: Option<&str>, args: &[&str]) -> Result<(), String> {
    let mut read = Vec::with_capacity(args.len().min(10));
    for text in args.iter().take(10) {
        read.push(w.read(text)?);
    }
    if args.len() > 9 {
        return Err(count_error("Slider", "2 to 9"));
    }
    let mut numbers = [0.0; 5];
    for (number, (text, arg)) in numbers.iter_mut().zip(args.iter().zip(&read)) {
        *number = w.number_value(arg).ok_or_else(|| argument_error(text))?;
    }
    let mut flags = [false, true, false, false];
    for (flag, (text, arg)) in flags.iter_mut().zip(args.iter().zip(&read).skip(5)) {
        *flag = arg
            .boolean(&w.construction)
            .ok_or_else(|| argument_error(text))?;
    }
    let [angle, horizontal, animating, random] = flags;
    let angle = angle
        || args[..2]
            .iter()
            .any(|arg| geo_kernel::expr::is_angle_expression(&w.construction, arg));
    let kind = if angle { Kind::Angle } else { Kind::Number };
    let label = label_or_next(w, label, kind);
    if angle {
        let [min, max, ..] = numbers;
        let existing = w.construction.id(&label).filter(|&id| {
            w.construction.kind(id) == Kind::Angle && w.construction.def(id).is_free()
        });
        if existing.is_none() {
            let start = if min <= max {
                0.0_f64.clamp(min, max)
            } else {
                0.0
            };
            w.define(&format!(
                "{label} = $saved({start} rad, {}°)",
                start.to_degrees()
            ))?;
        }
        w.save_property(Property::SliderBounds {
            label: label.clone(),
            bounds: [Some(args[0].to_owned()), Some(args[1].to_owned())],
        })?;
        w.save_property(Property::SliderOptions {
            label: label.clone(),
            options: [args[2].to_owned(), args[3].to_owned()],
        })?;
    } else {
        w.define(&format!("{label} = Slider({})", args[..4].join(", ")))?;
    }
    let id = w.object(&label)?;
    if w.construction.def(id).free_scalar().is_some() {
        let mut style = w.construction.slider_style(id).clone();
        style.width = numbers[4];
        if args.len() > 6 {
            style.horizontal = horizontal;
        }
        w.save_property(Property::SliderStyle {
            label: label.clone(),
            style,
        })?;
    }
    let id = w.object(&label)?;
    w.edit_appearance(id, |style| style.label_mode = Some(LABEL_NAME_VALUE))?;
    slider_track(w, id)?;
    w.show_label_of(&label)?;
    if args.len() > 7 {
        w.set_animating_flag(&label, animating)?;
    }
    if args.len() > 8 {
        w.save_property(Property::SliderRandom { label, random })?;
    }
    Ok(())
}

impl Workbench {
    fn show_label_of(&mut self, label: &str) -> Result<(), String> {
        let id: Id = self.object(label)?;
        if self.construction.drawing_style(id).show_label {
            return Ok(());
        }
        self.edit_drawing(id, |style| {
            style.show_label = true;
            style.label_edited = true;
        })
    }

    /// `setAnimating`: the animation timer is left as it is.
    fn set_animating_flag(&mut self, label: &str, playing: bool) -> Result<(), String> {
        self.edit_property(
            &[label.to_owned()],
            crate::properties::Field::Animating,
            if playing { "true" } else { "false" },
            None,
        )
        .map_err(|_| argument_error(label))
    }
}
