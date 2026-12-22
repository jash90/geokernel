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
use crate::workbench::script::args::Arg;
use geo_kernel::script::find_top_level;
use geo_kernel::{Construction, Id, Kind};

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

/// The object and the text of the two-argument forms; a single text is an
/// object the kernel computes (`commands::computed`).
fn arguments(
    w: &mut Workbench,
    command: &str,
    args: &[&str],
    kind: Kind,
) -> Result<Option<(Id, String)>, String> {
    let [target, text] = args else {
        return Err(match args {
            [text] => format!(
                "`{command}` of one text makes an object that follows the text, \
                 which is not supported; name the object to set: `{command}(name, {text})`"
            ),
            _ => count_error(command, "1 or 2"),
        });
    };
    let read_target = if kind == Kind::Function {
        function_target(&w.construction, target).unwrap_or(target)
    } else {
        target
    };
    let id = match w.read(read_target) {
        Ok(Arg::Object(id)) => id,
        // A number or a function written in the argument takes the value
        // and goes away with the command.
        Ok(value) => {
            let fits = match value {
                Arg::Number(_) => kind == Kind::Number,
                Arg::Unnamed(written) => written == kind,
                _ => false,
            };
            if !fits {
                return Err(argument_error(target));
            }
            w.read(text)?
                .text(&w.construction)
                .ok_or_else(|| argument_error(text))?;
            return Ok(None);
        }
        Err(_) => return Err(format!("undefined variable `{target}`")),
    };
    // A free function reads no object (`isIndependent`), also when the
    // kernel keeps its expression.
    if w.construction.kind(id) != kind || kind == Kind::Number && !w.construction.def(id).is_free()
    {
        return Err(argument_error(target));
    }
    let text = w
        .read(text)?
        .text(&w.construction)
        .ok_or_else(|| argument_error(text))?;
    if text.len() > MAX_PARSE_BYTES {
        return Err("the text to parse is too long".into());
    }
    Ok(Some((id, text)))
}

/// A function applied to a formal variable is an unlabelled copy of that
/// function. `CmdParseToFunction` writes back to the source of the copy.
fn function_target<'a>(c: &Construction, target: &'a str) -> Option<&'a str> {
    let (label, variable) = target.strip_suffix(')')?.split_once('(')?;
    let (label, variable) = (label.trim(), variable.trim());
    let id = c.id(label)?;
    (c.kind(id) == Kind::Function
        && c.id(variable).is_none()
        && (variable == "x" || c.function_variable(id) == Some(variable)))
    .then_some(label)
}

fn run_number(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let Some((id, text)) = arguments(w, "ParseToNumber", args, Kind::Number)? else {
        return Ok(());
    };
    let label = w.construction.label(id).to_owned();
    // A text that is no number makes the number undefined.
    match w.number(text.trim()) {
        Ok(value) => w.set_value(&label, &value.to_string()),
        Err(_) => w.define(&format!("{label} = ?")),
    }
}

fn run_function(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    if let [text, vars] = args {
        let is_text = match w.read(text) {
            Ok(Arg::Text(_)) => true,
            Ok(Arg::Object(id)) => w.construction.kind(id) == Kind::Text,
            _ => false,
        };
        if is_text {
            return w.define(&format!("ParseToFunction({text}, {vars})"));
        }
    }
    let Some((id, text)) = arguments(w, "ParseToFunction", args, Kind::Function)? else {
        return Ok(());
    };
    let label = w.construction.label(id).to_owned();
    // The free function takes the expression of the text
    // (`GeoFunction.set`); one that is no function makes it undefined.
    let (variable, body) = function_text(text.trim());
    if !w.construction.reads(id).is_empty() {
        let property = geo_kernel::script::saved::Property::FunctionValue {
            label,
            variable: variable.to_owned(),
            body: body.to_owned(),
        };
        w.note_change();
        property.apply(&mut w.construction)?;
        w.log.record_saved_property(property);
        w.version += 1;
        w.fire_update(&[id]);
        return Ok(());
    }
    match w.define(&format!("{label}({variable}) = {body}")) {
        Ok(()) => Ok(()),
        Err(_) => w.define(&format!("{label}({variable}) = ?")),
    }
}

/// The variable and the expression of a function as text: `f(t) = 3t`
/// and `y = 3x` define one as typed (`evaluateToFunction`).
fn function_text(text: &str) -> (&str, &str) {
    let Some(at) = find_top_level(text, '=') else {
        return ("x", text);
    };
    let (lhs, rhs) = (text[..at].trim(), text[at + 1..].trim());
    if lhs == "y" {
        return ("x", rhs);
    }
    let name_and_variable = lhs
        .strip_suffix(')')
        .and_then(|lhs| lhs.split_once('('))
        .filter(|(name, variable)| is_name(name.trim()) && is_name(variable.trim()));
    match name_and_variable {
        Some((_, variable)) => (variable.trim(), rhs),
        None => ("x", text),
    }
}

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(char::is_alphabetic) && chars.all(|c| c.is_alphanumeric() || c == '_')
}
