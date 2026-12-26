// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetColor.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetBackgroundColor.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetDynamicColor.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `SetColor`, `SetBackgroundColor` and `SetDynamicColor`.

use super::color_names::named;
use super::{argument_error, count_error, Command};
use crate::options::Opt;
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;

pub(crate) const SET_COLOR: Command = Command {
    name: "SetColor",
    run: set_color,
};

pub(crate) const SET_BACKGROUND_COLOR: Command = Command {
    name: "SetBackgroundColor",
    run: set_background_color,
};

pub(crate) const SET_DYNAMIC_COLOR: Command = Command {
    name: "SetDynamicColor",
    run: set_dynamic_color,
};

fn set_color(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, color) = match args {
        [target, color] => (w.target(target)?, w.color_text(color)?),
        [target, rgb @ ..] if rgb.len() == 3 => {
            let target = w.target(target)?;
            let [r, g, b] = w.color_channels(rgb)?;
            (target, Some([r, g, b, 255]))
        }
        _ => return Err(count_error("SetColor", "2 or 4")),
    };
    let [r, g, b, alpha] = color.ok_or_else(|| argument_error(args[1]))?;
    let Some(id) = target else {
        return Ok(());
    };
    w.edit_drawing(id, |style| style.color = Some([r, g, b]))?;
    // `setObjColor`: chosen, also when it was the colour already
    w.edit_appearance(id, |style| style.template_color = None)?;
    if alpha > 0 && alpha < 255 {
        w.edit_appearance(id, |style| {
            style.fill_opacity = Some(f64::from(alpha) / 255.0);
        })?;
    }
    Ok(())
}

fn set_background_color(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (target, color) = match args {
        // One or three arguments colour the view itself, whose colour has no
        // opacity. The reference fails on a name it does not know.
        [color] => {
            let [r, g, b, _] = w.color_text(color)?.ok_or(crate::errors::INVALID_INPUT)?;
            w.script_option(Opt::Background, &format!("#{r:02X}{g:02X}{b:02X}"));
            return Ok(());
        }
        rgb @ [_, _, _] => {
            let [r, g, b] = w.color_channels(rgb)?;
            w.script_option(Opt::Background, &format!("#{r:02X}{g:02X}{b:02X}"));
            return Ok(());
        }
        [target, color] => (w.target(target)?, w.color_text(color)?),
        [target, rgb @ ..] if rgb.len() == 3 => {
            let target = w.target(target)?;
            let [r, g, b] = w.color_channels(rgb)?;
            (target, Some([r, g, b, 255]))
        }
        _ => return Err(count_error("SetBackgroundColor", "1 to 4")),
    };
    let Some(id) = target else {
        return Ok(());
    };
    // A name the reference does not know takes the background away.
    w.edit_appearance(id, |style| {
        style.text_background = Some(color.unwrap_or([0; 4]));
    })
}

fn set_dynamic_color(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target, channels @ ..] = args else {
        return Err(count_error("SetDynamicColor", "4 or 5"));
    };
    if !matches!(channels.len(), 3 | 4) {
        return Err(count_error("SetDynamicColor", "4 or 5"));
    }
    let target = w.target(target)?;
    for channel in channels {
        w.number_argument(channel)?;
    }
    let Some(id) = target else {
        return Ok(());
    };
    // The colour space stays the one the object has.
    let label = w.construction.label(id);
    let space = w
        .file_object_styles
        .get(label)
        .and_then(|style| style.dynamic_color.as_ref())
        .map_or(0, |saved| saved.space.clamp(0, 2) as u8);
    w.edit_appearance(id, |style| {
        if !style.dynamic.edited {
            style.dynamic.edited = true;
            style.dynamic.space = space;
        }
        style.dynamic.channels = [None, None, None, None];
        for (slot, source) in style.dynamic.channels.iter_mut().zip(channels) {
            *slot = Some((*source).to_owned());
        }
    })
}

impl Workbench {
    /// `fromText`: a name or `#RRGGBB` / `#AARRGGBB`. An argument that cannot
    /// be read is its own text; `None` is a name nobody knows.
    fn color_text(&mut self, argument: &str) -> Result<Option<[u8; 4]>, String> {
        let text = match self.read(argument) {
            Ok(value) => value
                .text(&self.construction)
                .ok_or_else(|| argument_error(argument))?,
            Err(_) => argument.to_owned(),
        };
        let text: String = text.chars().filter(|c| !matches!(c, '"' | ' ')).collect();
        let Some(digits) = text.strip_prefix('#') else {
            return Ok(named(&text).map(|[r, g, b]| [r, g, b, 255]));
        };
        if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(argument_error(argument));
        }
        let value = u32::from_str_radix(digits, 16).map_err(|_| argument_error(argument))?;
        let [alpha, r, g, b] = value.to_be_bytes();
        Ok(Some([r, g, b, if digits.len() == 8 { alpha } else { 255 }]))
    }

    /// `fromRGB`: three numbers from 0 to 1.
    fn color_channels(&mut self, args: &[&str]) -> Result<[u8; 3], String> {
        let mut values = [Arg::Number(0.0), Arg::Number(0.0), Arg::Number(0.0)];
        for (value, argument) in values.iter_mut().zip(args) {
            *value = self.read(argument)?;
        }
        let mut rgb = [0; 3];
        for ((channel, value), argument) in rgb.iter_mut().zip(&values).zip(args) {
            let number = self
                .number_value(value)
                .ok_or_else(|| argument_error(argument))?;
            *channel = ((number * 255.0) as i32).clamp(0, 255) as u8;
        }
        Ok(rgb)
    }
}
