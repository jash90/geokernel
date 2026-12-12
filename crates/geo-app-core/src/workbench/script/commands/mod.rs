// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/ScriptingCommandProcessorFactory.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The scripting commands a script line can start with. A later slice adds
//! one with a module and a line in [`COMMANDS`].

pub(crate) mod attach_view;
mod color;
mod color_names;
mod controls;
mod copy_free_object;
mod delete;
mod execute;
pub(crate) mod export_image;
pub(super) mod if_action;
mod media;
mod parse;
mod relation;
mod rename;
mod repeat;
mod run_script;
mod select_objects;
mod set_coords;
mod set_image;
mod set_value;
mod start_animation;
mod style;
mod tool_image;
mod turtle;
mod update_construction;
mod view;
mod visibility;

use super::Workbench;
use geo_kernel::script::find_top_level;

/// A scripting command: its English name and what it does to the document.
pub(crate) struct Command {
    pub name: &'static str,
    pub run: fn(&mut Workbench, &[&str]) -> Result<(), String>,
}

/// The commands of this slice (`ScriptingCommandProcessorFactory`).
pub(crate) const COMMANDS: &[Command] = &[
    color::SET_BACKGROUND_COLOR,
    color::SET_COLOR,
    color::SET_DYNAMIC_COLOR,
    copy_free_object::COMMAND,
    delete::COMMAND,
    execute::COMMAND,
    export_image::COMMAND,
    media::PLAY_SOUND,
    media::READ_TEXT,
    media::SET_SEED,
    media::START_RECORD,
    parse::PARSE_TO_FUNCTION,
    parse::PARSE_TO_NUMBER,
    relation::COMMAND,
    rename::COMMAND,
    repeat::COMMAND,
    run_script::RUN_CLICK_SCRIPT,
    run_script::RUN_UPDATE_SCRIPT,
    select_objects::COMMAND,
    set_coords::COMMAND,
    set_image::COMMAND,
    set_value::COMMAND,
    start_animation::COMMAND,
    style::SET_CAPTION,
    style::SET_DECORATION,
    style::SET_FILLING,
    style::SET_FIXED,
    style::SET_LABEL_MODE,
    style::SET_LAYER,
    style::SET_LINE_OPACITY,
    style::SET_LINE_STYLE,
    style::SET_LINE_THICKNESS,
    style::SET_POINT_SIZE,
    style::SET_POINT_STYLE,
    style::SET_TOOLTIP_MODE,
    style::SET_TRACE,
    style::SHOW_LABEL,
    turtle::TURTLE_BACK,
    turtle::TURTLE_DOWN,
    turtle::TURTLE_FORWARD,
    turtle::TURTLE_LEFT,
    turtle::TURTLE_RIGHT,
    turtle::TURTLE_UP,
    update_construction::COMMAND,
    view::CENTER_VIEW,
    view::PAN,
    view::SET_ACTIVE_VIEW,
    view::SET_AXES_RATIO,
    view::SET_PERSPECTIVE,
    view::SHOW_AXES,
    view::SHOW_GRID,
    view::ZOOM_IN,
    view::ZOOM_OUT,
    visibility::HIDE_LAYER,
    visibility::SET_CONDITION,
    visibility::SET_VISIBLE_IN_VIEW,
    visibility::SHOW_LAYER,
];

/// The command of this English name, whatever its case
/// (`CommandLookupStrategy.SCRIPT`).
pub(crate) fn lookup(name: &str) -> Option<&'static Command> {
    COMMANDS
        .iter()
        .find(|command| command.name.eq_ignore_ascii_case(name))
}

/// A construction line a command builds itself: `label = CopyFreeObject(...)`,
/// a button, a checkbox, an input box or a slider with a width.
pub(crate) fn construct(w: &mut Workbench, line: &str) -> Option<Result<(), String>> {
    let (label, rhs) = match find_top_level(line, '=') {
        Some(at) => {
            let label = line[..at].trim();
            (Some(label), line[at + 1..].trim())
        }
        None => (None, line),
    };
    let (name, args) = super::call(rhs)?;
    if let Some(result) = controls::construct(w, label, name, &args) {
        return Some(result);
    }
    if let Some(result) = attach_view::construct(w, label, name, &args) {
        return Some(result);
    }
    if let Some(result) = turtle::construct(w, label, name, &args) {
        return Some(result);
    }
    if let Some(result) = tool_image::construct(w, label, name, &args) {
        return Some(result);
    }
    if let Some(result) = export_image::construct(w, label, name, &args) {
        return Some(result);
    }
    copy_free_object::construct(w, label?, name, &args)
}

/// Whether a call of a command of the table is an object the kernel
/// computes, as determined from the call syntax alone.
pub(crate) fn computed(name: &str, args: &[&str]) -> bool {
    match args {
        [_] => {
            name.eq_ignore_ascii_case("ParseToNumber")
                || name.eq_ignore_ascii_case("ParseToFunction")
        }
        [_, vars] => name.eq_ignore_ascii_case("ParseToFunction") && vars.starts_with('{'),
        _ => false,
    }
}

/// Whether a line typed in the input bar is one of these commands, or a
/// construction only this table makes (a control, a slider, a free copy).
pub(crate) fn typed(line: &str) -> bool {
    let (label, rhs) = match find_top_level(line, '=') {
        Some(at) => (Some(&line[..at]), line[at + 1..].trim()),
        None => (None, line),
    };
    let Some((name, args)) = super::call(rhs) else {
        return false;
    };
    let is = |other: &str| name.eq_ignore_ascii_case(other);
    if computed(name, &args) {
        return false;
    }
    (label.is_none() && (lookup(name).is_some() || is("If") && if_action::matches(&args, 0)))
        || [
            "CopyFreeObject",
            "Button",
            "Checkbox",
            "Textfield",
            "InputBox",
            "ToolImage",
            "ExportImage",
        ]
        .into_iter()
        .any(is)
        || is("Slider")
}

/// `argErr`: the message of an argument that does not fit.
pub(crate) fn argument_error(argument: &str) -> String {
    format!("illegal argument `{argument}`")
}

/// `argNumErr` for a command that takes `expected` arguments.
pub(crate) fn count_error(command: &str, expected: &str) -> String {
    format!("`{command}` takes {expected} argument(s)")
}
