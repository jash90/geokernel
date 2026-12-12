// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoMacro.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/MacroProcessor.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The commands of custom tools. Each call runs in its own construction.

use super::{check_label, exec, is_output_label, saved_argument, split_call, Property};
use crate::expr::lex::{tokens, Tok};
use crate::kernel::tools::{InputTest, Tool};
use crate::kernel::{Construction, Id, Kind};
use crate::spreadsheet::Address;
use std::sync::Arc;

/// Tools run by tools run by tools ...
const MAX_DEPTH: usize = 16;

/// Calls of tools in one definition.
const MAX_CALLS: usize = 256;

/// Length of a definition with the bodies of its calls written out.
const MAX_INLINED_BYTES: usize = 1 << 16;

/// The tool call `rhs` is, with its arguments.
fn call<'a>(c: &Construction, rhs: &'a str) -> Option<(Arc<Tool>, Vec<&'a str>)> {
    if !c.has_tools() {
        return None;
    }
    let (command, args) = split_call(rhs)?;
    Some((c.tool(command)?, args))
}

/// Whether a definition is a call of a tool.
pub fn is_call(c: &Construction, rhs: &str) -> bool {
    call(c, rhs.trim()).is_some()
}

/// The number of objects the call `rhs` of a tool makes.
pub fn output_count(c: &Construction, rhs: &str) -> Option<usize> {
    call(c, rhs.trim()).map(|(tool, _)| tool.outputs.len())
}

/// Whether `line` has a call of the tool `command`.
pub fn calls_tool(line: &str, command: &str) -> bool {
    let command = command.to_lowercase();
    line.to_lowercase().contains(&command)
        && tokens(line).is_ok_and(|tokens| {
            tokens.iter().any(
            |t| matches!(&t.tok, Tok::Name { text, call: true } if text.to_lowercase() == command),
        )
        })
}

/// `line` with its calls of the tool `from` made calls of `to`.
pub fn with_calls_renamed(line: &str, from: &str, to: &str) -> Option<String> {
    with_calls_renamed_all(line, &[(from, to)])
}

/// `line` with its calls of each tool `from` made calls of its `to`, in one
/// pass: a name written by one rename is never matched by another, so swaps
/// (A and B) and chains (B to C, then A to B) keep every call on its tool.
pub fn with_calls_renamed_all<F: AsRef<str>, T: AsRef<str>>(
    line: &str,
    renames: &[(F, T)],
) -> Option<String> {
    let lower = line.to_lowercase();
    let renames: Vec<(String, &str)> = renames
        .iter()
        .map(|(from, to)| (from.as_ref().to_lowercase(), to.as_ref()))
        .filter(|(from, _)| lower.contains(from.as_str()))
        .collect();
    if renames.is_empty() {
        return None;
    }
    let mut out = String::new();
    let mut end = 0;
    for token in tokens(line).ok()? {
        let Tok::Name { text, call: true } = &token.tok else {
            continue;
        };
        let text = text.to_lowercase();
        if let Some((_, to)) = renames.iter().find(|(from, _)| *from == text) {
            out.push_str(&line[end..token.start]);
            out.push_str(to);
            end = token.start + token_name_len(line, token.start);
        }
    }
    out.push_str(&line[end..]);
    Some(out)
}

fn token_name_len(line: &str, start: usize) -> usize {
    line[start..]
        .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .unwrap_or(line.len() - start)
}

/// The calls of tools a definition contains, each outside the others.
struct Calls {
    /// Byte ranges of the calls.
    ranges: Vec<(usize, usize)>,
    /// The commands whose arguments hold a call.
    inside: Vec<Option<String>>,
}

fn calls(c: &Construction, rhs: &str) -> Option<Calls> {
    if !c.has_tools() {
        return None;
    }
    let tokens = tokens(rhs).ok()?;
    let mut found = Calls {
        ranges: Vec::new(),
        inside: Vec::new(),
    };
    // the names of the calls around the token
    let mut open: Vec<Option<(usize, String, bool)>> = Vec::new();
    let mut name: Option<(usize, String)> = None;
    let mut within = 0usize;
    for token in &tokens {
        match &token.tok {
            Tok::Name { text, call: true } => name = Some((token.start, text.clone())),
            Tok::LParen => {
                let entry = name.take().map(|(start, text)| {
                    let tool = within == 0 && c.id(&text).is_none() && c.tool(&text).is_some();
                    (start, text, tool)
                });
                within += usize::from(entry.as_ref().is_some_and(|e| e.2));
                open.push(entry);
            }
            Tok::RParen => {
                if let Some((start, _, true)) = open.pop()? {
                    within -= 1;
                    found.ranges.push((start, token.end));
                    found.inside.push(
                        open.iter()
                            .rev()
                            .flatten()
                            .next()
                            .map(|(_, text, _)| text.clone()),
                    );
                    if found.ranges.len() > MAX_CALLS {
                        return None;
                    }
                }
            }
            _ => name = None,
        }
    }
    (!found.ranges.is_empty()).then_some(found)
}

/// Runs a definition that calls tools; `None` when it calls none.
pub(super) fn define(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    again: impl FnOnce(&mut Construction, &str) -> Result<Option<Id>, String>,
) -> Option<Result<Option<Id>, String>> {
    if !c.has_tools() {
        return None;
    }
    let rhs = rhs.trim();
    if let Some((tool, args)) = call(c, rhs) {
        return Some(run(c, &[name], &tool, &args, rhs));
    }
    let found = calls(c, rhs)?;
    let from = c.len();
    let start = c.checkpoint();
    let result = (|| {
        let lifted = lift(c, rhs, &found)?;
        again(c, &lifted)
    })();
    if result.is_err() {
        c.discard_since(start);
        return Some(result);
    }
    for id in (from..c.len()).map(Id) {
        if !c.label(id).starts_with('\0') {
            c.remember_construction_source(id, rhs);
        }
    }
    if let Ok(Some(id)) = result {
        if id.index() < from {
            c.remember_construction_source(id, rhs);
        }
    }
    Some(result)
}

/// `{a, b} = Tool(...)`.
pub(super) fn define_slots(
    c: &mut Construction,
    slots: &[&str],
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    let (tool, args) = call(c, rhs)?;
    Some(run(c, slots, &tool, &args, rhs))
}

/// `rhs` with every call replaced by the object it makes, or by the
/// definition of that object where the arguments are bound variables.
fn lift(c: &mut Construction, rhs: &str, found: &Calls) -> Result<String, String> {
    let mut lifted = String::with_capacity(rhs.len());
    let mut end = 0;
    for (&(start, stop), inside) in found.ranges.iter().zip(&found.inside) {
        lifted.push_str(&rhs[end..start]);
        let source = &rhs[start..stop];
        let binds = inside.as_deref().is_some_and(binds_variables);
        if inside.as_deref().is_some_and(is_iteration) {
            return Err("an iteration can not run a custom tool".into());
        }
        let object = if binds {
            None
        } else {
            saved_argument(c, source, 0).ok()
        };
        match object {
            Some(label) => lifted.push_str(&label),
            None => {
                let whole = is_argument(rhs, start, stop);
                push_operand(&mut lifted, &inlined(c, source, 0)?, whole);
            }
        }
        end = stop;
        if lifted.len() > MAX_INLINED_BYTES {
            return Err("the definition is too long".into());
        }
    }
    lifted.push_str(&rhs[end..]);
    Ok(lifted)
}

/// Commands that take the call of a tool as a function, which the
/// reference does not make.
fn is_iteration(command: &str) -> bool {
    matches!(
        command.to_lowercase().as_str(),
        "iteration" | "iterationlist"
    )
}

/// Whether the range is a whole argument of a command or of a tuple.
fn is_argument(text: &str, start: usize, stop: usize) -> bool {
    let before = text[..start].trim_end();
    let after = text[stop..].trim_start();
    before.ends_with(['(', ',', '{']) && after.starts_with([')', ',', '}'])
}

/// Appends a definition, in parentheses where it could bind differently.
fn push_operand(out: &mut String, text: &str, whole: bool) {
    let atom = text.chars().all(|ch| ch.is_alphanumeric() || ch == '_');
    if whole || atom {
        out.push_str(text);
    } else {
        out.push('(');
        out.push_str(text);
        out.push(')');
    }
}

/// Commands with variables of their own, so a call in their arguments has
/// no one value.
fn binds_variables(command: &str) -> bool {
    matches!(
        command.to_lowercase().as_str(),
        "sequence"
            | "zip"
            | "iteration"
            | "iterationlist"
            | "keepif"
            | "countif"
            | "sum"
            | "product"
            | "curve"
            | "solveode"
    )
}

/// The definition of the one output of the call `source`, with the
/// definitions of the objects between written out.
fn inlined(c: &Construction, source: &str, depth: usize) -> Result<String, String> {
    let (tool, args) = call(c, source).ok_or("the call of the tool is not complete")?;
    let [output] = tool.outputs.as_slice() else {
        return Err(format!("the tool `{}` makes several objects", tool.command));
    };
    if depth >= MAX_DEPTH {
        return Err("the tools are nested too deeply".into());
    }
    check_count(&tool, &args)?;
    let mut known: Vec<(String, String)> = Vec::new();
    for (input, arg) in tool.inputs.iter().zip(&args) {
        let text = substituted(c, arg, &[], depth)?;
        known.push((input.label.clone(), text));
    }
    for line in &tool.body {
        let Some((label, definition)) = line.split_once('=') else {
            continue;
        };
        let label = label.trim();
        if label.starts_with(['$', '{']) || !is_output_label(label) {
            return Err(format!(
                "the tool `{}` has no definition that can be written out",
                tool.command
            ));
        }
        let text = substituted(c, definition.trim(), &known, depth)?;
        known.push((label.to_owned(), text));
    }
    known
        .into_iter()
        .rev()
        .find(|(label, _)| *label == output.label)
        .map(|(_, text)| text)
        .ok_or_else(|| format!("the tool `{}` makes no output", tool.command))
}

/// `text` with the names in `known` replaced by their definitions and the
/// calls of tools written out.
fn substituted(
    c: &Construction,
    text: &str,
    known: &[(String, String)],
    depth: usize,
) -> Result<String, String> {
    let mut out = String::new();
    let mut end = 0;
    let nested = calls(c, text);
    let mut ranges = nested.iter().flat_map(|found| found.ranges.iter().copied());
    let mut next = ranges.next();
    for token in tokens(text)? {
        if token.start < end {
            continue;
        }
        if let Some((start, stop)) = next.filter(|range| range.0 == token.start) {
            out.push_str(&text[end..start]);
            let call = substituted_arguments(c, &text[start..stop], known, depth)?;
            let whole = is_argument(text, start, stop);
            push_operand(&mut out, &inlined(c, &call, depth + 1)?, whole);
            end = stop;
            next = ranges.next();
            continue;
        }
        if let Tok::Name { text: name, .. } = &token.tok {
            if let Some((_, value)) = known.iter().rev().find(|(label, _)| label == name) {
                out.push_str(&text[end..token.start]);
                // the `(` after a called name belongs to the token
                let stop = token.start + name.len();
                push_operand(&mut out, value, is_argument(text, token.start, stop));
                end = stop;
            }
        }
        if out.len() > MAX_INLINED_BYTES {
            return Err("the definition is too long".into());
        }
    }
    out.push_str(&text[end..]);
    if out.len() > MAX_INLINED_BYTES {
        return Err("the definition is too long".into());
    }
    Ok(out)
}

fn substituted_arguments(
    c: &Construction,
    call: &str,
    known: &[(String, String)],
    depth: usize,
) -> Result<String, String> {
    let (command, args) = split_call(call).ok_or("the call of the tool is not complete")?;
    let args = args
        .iter()
        .map(|arg| substituted(c, arg, known, depth))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(format!("{command}({})", args.join(", ")))
}

fn check_count(tool: &Tool, args: &[&str]) -> Result<(), String> {
    if args.len() == tool.inputs.len() {
        return Ok(());
    }
    Err(format!(
        "the tool `{}` does not take {} argument(s), its syntax is `{}`",
        tool.command,
        args.len(),
        tool.syntax()
    ))
}

/// The objects the arguments name or make (`MacroProcessor.process`).
fn inputs(
    c: &mut Construction,
    tool: &Tool,
    args: &[&str],
) -> Result<(Vec<Id>, Option<String>), String> {
    let mut ids = Vec::with_capacity(args.len());
    let mut expanded_call = None;
    if args.len() > crate::kernel::tools::MAX_PORTS {
        check_count(tool, args)?;
    }
    for (index, arg) in args.iter().enumerate() {
        if arg.is_empty() && args.len() == 1 {
            break;
        }
        ids.push(argument(c, arg)?);
        // the points of a polygon stand for the polygon
        if index == 0 && args.len() != tool.inputs.len() {
            let polygon = ids[0];
            let count = match c.kind(polygon) {
                Kind::Polygon => c.vertices(polygon).count(),
                _ => 0,
            };
            if count != tool.inputs.len() {
                check_count(tool, args)?;
            }
            if let crate::kernel::Def::Polygon(crate::algo::polygon::PolygonDef::Polygon(points)) =
                c.def(polygon)
            {
                ids = c.list(points).to_vec();
            } else {
                let label = c.label(polygon).to_owned();
                ids = (1..=count)
                    .map(|n| hidden(c, &format!("Vertex({label}, {n})")))
                    .collect::<Result<_, _>>()?;
            }
            let arguments: Option<Vec<_>> = ids
                .iter()
                .map(|&id| {
                    let label = c.label(id);
                    if label.starts_with('\0') {
                        c.object_literal(id, false)
                    } else {
                        Some(label.to_owned())
                    }
                })
                .collect();
            expanded_call =
                arguments.map(|arguments| format!("{}({})", tool.command, arguments.join(", ")));
            break;
        }
    }
    if ids.len() != tool.inputs.len() {
        check_count(tool, &args[..ids.len()])?;
    }
    for (index, (input, id)) in tool.inputs.iter().zip(&ids).enumerate() {
        let kind = c.kind(*id);
        if !input.test.accepts(kind) {
            return Err(format!(
                "the tool `{}` needs {} as argument {}, its syntax is `{}`",
                tool.command,
                input.type_name,
                index + 1,
                tool.syntax()
            ));
        }
    }
    Ok((ids, expanded_call))
}

fn argument(c: &mut Construction, arg: &str) -> Result<Id, String> {
    if let Some(id) = c.id(arg) {
        return Ok(id);
    }
    // Resolving a spreadsheet argument creates an empty numeric cell before
    // MacroProcessor checks the input kind.
    if let Some(address) = Address::parse(arg).filter(|_| c.tool_depth() == 0) {
        let label = address.label();
        if c.id(&label).is_none() {
            c.add_blank_cell(&label)?;
        }
        return c
            .id(&label)
            .ok_or_else(|| format!("unknown cell `{label}`"));
    }
    let lifted = match calls(c, arg) {
        Some(found) if call(c, arg).is_none() => Some(lift(c, arg, &found)?),
        _ => None,
    };
    let label = saved_argument(c, lifted.as_deref().unwrap_or(arg), 0)?;
    c.id(&label)
        .ok_or_else(|| format!("cannot evaluate command input `{arg}`"))
}

/// The input of a tool has the type it was made with: a segment is the line
/// through it, an arc its conic and an angle its number (`GeoElement.set`
/// of the input).
pub(crate) fn converted(c: &mut Construction, test: InputTest, id: Id) -> Result<Id, String> {
    let source = c.label(id).to_owned();
    let definition = match (test, c.kind(id)) {
        (InputTest::Line, Kind::Segment | Kind::Ray) => {
            let start = hidden(c, &format!("Point({source}, 0)"))?;
            format!("Line({}, {source})", c.label(start))
        }
        (InputTest::Conic, Kind::Arc | Kind::Sector) => {
            let points = [0.0, 0.25, 0.5, 0.75, 1.0]
                .iter()
                .map(|t| hidden(c, &format!("Point({source}, {t})")))
                .collect::<Result<Vec<_>, _>>()?;
            let labels: Vec<&str> = points.iter().map(|&id| c.label(id)).collect();
            if c.arc(id)
                .is_some_and(|arc| arc.conic.ty == crate::algo::conic_nd::ConicType::Circle)
            {
                format!("Circle({}, {}, {})", labels[0], labels[2], labels[4])
            } else {
                format!("Conic({})", labels.join(", "))
            }
        }
        (InputTest::ConicPart, Kind::Arc | Kind::Sector) => {
            // GeoConicPartParameters.set copies the part and its value, but
            // leaves the separate arc length at its initial zero.
            c.copy_conic_part_for_tool(id);
            return Ok(id);
        }
        (InputTest::Number, Kind::Angle) => {
            let point = hidden(c, &format!("({source}, 0)"))?;
            format!("x({})", c.label(point))
        }
        _ => return Ok(id),
    };
    hidden(c, &definition)
}

fn hidden(c: &mut Construction, definition: &str) -> Result<Id, String> {
    let label = format!("\0ti{}", c.len());
    super::define_after_label(c, &label, definition)?
        .ok_or_else(|| format!("cannot evaluate `{definition}`"))
}

/// Runs a tool and names its outputs: `name` alone, or `name_{1}`, ... when
/// there are several, or the names of `slots`.
fn run(
    c: &mut Construction,
    slots: &[&str],
    tool: &Arc<Tool>,
    args: &[&str],
    rhs: &str,
) -> Result<Option<Id>, String> {
    let count = tool.outputs.len();
    if slots.len() > 1 && slots.len() != count {
        return Err(format!(
            "the tool `{}` makes {count} objects, not {}",
            tool.command,
            slots.len()
        ));
    }
    for label in slots.iter().filter(|label| !label.is_empty()) {
        if !label.starts_with('\0') {
            if !is_output_label(label) {
                return Err(format!("`{label}` is not a valid object name"));
            }
            check_label(label)?;
        }
    }
    // the definition shows the command as the tool has it
    let rhs = match rhs.trim().split_once('(') {
        Some((_, args)) => format!("{}({args}", tool.command),
        None => rhs.to_owned(),
    };
    let rhs = rhs.as_str();
    let start = c.checkpoint();
    let work_start = crate::expr::work_done();
    let end = crate::expr::deadline_from(work_start);
    let result = crate::expr::with_work_deadline(end, || {
        let (ids, expanded_call) = inputs(c, tool, args)?;
        let labels = labels(c, slots, count)?;
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let outputs = c.run_tool(tool, &ids)?;
        c.name_tool_outputs(&outputs, &labels)?;
        for (&id, output) in outputs.iter().zip(&tool.outputs) {
            if !c.label(id).starts_with('\0') {
                c.remember_construction_source(id, expanded_call.as_deref().unwrap_or(rhs));
                if output.hidden {
                    c.request_hidden(id);
                }
            }
        }
        Ok(outputs.first().copied())
    });
    if result.is_err() {
        c.discard_since(start);
    }
    result
}

/// `LabelManager.setLabels`.
fn labels(c: &Construction, slots: &[&str], count: usize) -> Result<Vec<String>, String> {
    let hidden = |index: usize| format!("\0mo{}_{index}", c.len());
    Ok(match slots {
        [name] if count == 1 => vec![(*name).to_owned()],
        [name] if name.starts_with('\0') => (0..count).map(hidden).collect(),
        [name] => {
            let mut labels = Vec::with_capacity(count);
            if let Some(cells) = super::spreadsheet_output_labels(c, name, count) {
                return Ok(cells);
            }
            let mut n = 1;
            while labels.len() < count {
                let label = format!("{name}_{{{n}}}");
                if c.resolve_label(&label).is_none() {
                    labels.push(label);
                }
                n += 1;
            }
            labels
        }
        slots => slots
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                if slot.is_empty() {
                    hidden(index)
                } else {
                    (*slot).to_owned()
                }
            })
            .collect(),
    })
}

/// An output keeps the type it had in the tool: another one is undefined.
fn typed(c: &mut Construction, type_name: &str, id: Id) -> Result<Id, String> {
    match (type_name, c.kind(id)) {
        ("Number", kind) if kind != Kind::Number => hidden(c, "?"),
        ("Point", kind) if kind != Kind::Point => hidden(c, "(?, ?)"),
        _ => Ok(id),
    }
}

/// The outputs of the body of a tool over `ids`.
pub(crate) fn expand(
    c: &mut Construction,
    tool: &Arc<Tool>,
    ids: &[Id],
) -> Result<Vec<Id>, String> {
    if c.tool_depth() >= MAX_DEPTH {
        return Err("the tools are nested too deeply".into());
    }
    c.reserve_tool_lines(tool.body.len() + 1)?;
    let layer = c.drawing_layers().max().unwrap_or(0);
    let first = c.len();
    c.enter_tool_scope(tool, ids);
    let outputs = {
        for line in &tool.body {
            crate::expr::charge(1);
            if let Some(property) = super::saved::parse(line) {
                let property = property?;
                let allowed = property
                    .label()
                    .is_some_and(|label| matches!(c.id(label), Some(id) if !c.outside_tool(id)));
                if !allowed || matches!(property, Property::ObjectScripts { .. }) {
                    continue;
                }
                property.apply(c)?;
                continue;
            }
            exec(c, line).map_err(|error| format!("the tool `{}`: {error}", tool.command))?;
            if crate::expr::work_done() >= crate::expr::work_deadline() {
                return Err(format!("the tool `{}` takes too long", tool.command));
            }
        }
        tool.outputs
            .iter()
            .map(|output| {
                let id = c.id(&output.label).filter(|id| id.index() >= first);
                let id = id.ok_or_else(|| {
                    let label = &output.label;
                    format!("the tool `{}` makes no object `{label}`", tool.command)
                })?;
                typed(c, &output.type_name, id)
            })
            .collect::<Result<Vec<_>, String>>()
    }?;
    for &id in &outputs {
        let style = c.drawing_style(id);
        if style.layer != layer {
            c.set_drawing_style(id, crate::kernel::DrawingStyle { layer, ..style });
        }
    }
    Ok(outputs)
}
