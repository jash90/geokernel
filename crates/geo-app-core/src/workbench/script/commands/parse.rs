// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdParseToNumber.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdParseToFunction.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `ParseToNumber` and `ParseToFunction`: the text of the second argument
//! is evaluated as if it was typed, and the free number or function of the
//! first argument takes the result.

use super::super::Workbench;
use super::{argument_error, count_error, Command};
use geo_kernel::{Id, Kind};

pub(crate) const PARSE_TO_NUMBER: Command = Command {
    name: "ParseToNumber",
    run: run_number,
};

pub(crate) const PARSE_TO_FUNCTION: Command = Command {
    name: "ParseToFunction",
    run: run_function,
};

/// The longest text parsed as an expression.
const MAX_PARSE_BYTES: usize = 4096;

/// The object and the text of the two-argument forms; a single text makes an
/// object that follows the text, which the kernel cannot define yet.
fn arguments(
    w: &mut Workbench,
    command: &str,
    args: &[&str],
    kind: Kind,
) -> Result<(Id, String), String> {
    let [target, text] = args else {
        return Err(match args {
            [text] => format!(
                "`{command}` of one text makes an object that follows the text, \
                 which is not supported; name the object to set: `{command}(name, {text})`"
            ),
            _ => count_error(command, "1 or 2"),
        });
    };
    let id = w
        .object(target)
        .map_err(|_| format!("undefined variable `{target}`"))?;
    // A free function reads no object (`isIndependent`), also when the
    // kernel keeps its expression.
    let free = w.construction.def(id).is_free()
        || kind == Kind::Function && w.construction.reads(id).is_empty();
    if w.construction.kind(id) != kind || !free {
        return Err(argument_error(target));
    }
    let text = w
        .read(text)?
        .text(&w.construction)
        .ok_or_else(|| argument_error(text))?;
    if text.len() > MAX_PARSE_BYTES {
        return Err("the text to parse is too long".into());
    }
    Ok((id, text))
}

fn run_number(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (id, text) = arguments(w, "ParseToNumber", args, Kind::Number)?;
    let label = w.construction.label(id).to_owned();
    // A text that is no number makes the number undefined.
    match w.number(text.trim()) {
        Ok(value) => w.set_value(&label, &value.to_string()),
        Err(_) => w.define(&format!("{label} = ?")),
    }
}

fn run_function(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let (id, text) = arguments(w, "ParseToFunction", args, Kind::Function)?;
    let label = w.construction.label(id).to_owned();
    // The free function takes the expression of the text
    // (`GeoFunction.set`); one that is no function makes it undefined.
    match w.define(&format!("{label}(x) = {}", text.trim())) {
        Ok(()) => Ok(()),
        Err(_) => w.define(&format!("{label}(x) = ?")),
    }
}
