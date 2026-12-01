// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/ScriptingCommandProcessorFactory.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The scripting commands a script line can start with. A later slice adds
//! one with a module and a line in [`COMMANDS`].

mod copy_free_object;
mod delete;
mod execute;
mod parse;
mod rename;
mod repeat;
mod run_script;
mod set_coords;
mod set_value;
mod update_construction;

use super::Workbench;

/// A scripting command: its English name and what it does to the document.
pub(crate) struct Command {
    pub name: &'static str,
    pub run: fn(&mut Workbench, &[&str]) -> Result<(), String>,
}

/// The commands of this slice (`ScriptingCommandProcessorFactory`).
pub(crate) const COMMANDS: &[Command] = &[
    copy_free_object::COMMAND,
    delete::COMMAND,
    execute::COMMAND,
    parse::PARSE_TO_FUNCTION,
    parse::PARSE_TO_NUMBER,
    rename::COMMAND,
    repeat::COMMAND,
    run_script::RUN_CLICK_SCRIPT,
    run_script::RUN_UPDATE_SCRIPT,
    set_coords::COMMAND,
    set_value::COMMAND,
    update_construction::COMMAND,
];

/// The command of this English name, whatever its case
/// (`CommandLookupStrategy.SCRIPT`).
pub(crate) fn lookup(name: &str) -> Option<&'static Command> {
    COMMANDS
        .iter()
        .find(|command| command.name.eq_ignore_ascii_case(name))
}

/// A construction line a command builds itself: `label = CopyFreeObject(...)`.
pub(crate) fn construct(w: &mut Workbench, line: &str) -> Option<Result<(), String>> {
    copy_free_object::construct(w, line)
}

/// `argErr`: the message of an argument that does not fit.
pub(crate) fn argument_error(argument: &str) -> String {
    format!("illegal argument `{argument}`")
}

/// `argNumErr` for a command that takes `expected` arguments.
pub(crate) fn count_error(command: &str, expected: &str) -> String {
    format!("`{command}` takes {expected} argument(s)")
}
