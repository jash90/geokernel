// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/LabelManager.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Construction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/AlgebraProcessor.java
//   source/shared/common/src/main/java/org/geogebra/common/util/StringUtil.java
//   source/shared/editor-base/src/main/java/org/geogebra/editor/share/input/Character.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! A small input-bar style language, one definition per line:
//!
//! ```text
//! A = (0, 0)              # free point
//! v = (1, 2)              # free vector (the label starts with a lower-case letter)
//! r = 3                   # free number
//! l = Line(A, B)
//! m = Line(P, l)          # GeoGebra form: parallel to l (a line or segment) through P
//! n = PerpendicularLine(P, l)  # GeoGebra name for `Perpendicular`
//! k = Circle(A, B)        # centre A, through B
//! m = Circle(A, r)        # centre A, radius r
//! P = Intersect(l, k, 2)  # second intersection (1 is the default)
//! t = Tangent(P, k)       # two tangents t_{1} and t_{2} when both are defined at creation
//! c = a + 2*b             # arithmetic (see `crate::expr`) where no form above applies
//! f(x) = x^2 - a          # a function of x
//! a: 2x + 3y = 6          # a line, a conic or a function as an equation in x and y
//! g: y = m x + b          # the input bar's equation form; see `crate::expr::equation`
//! {t_{1}, t_{2}} = Tangent(P, k)   # the same, with the output labels stated
//! {, g} = AngularBisector(l, m)    # only the second output is created, as `g`
//! t_{1} = (1, 2)         # a label may have the indexed form `prefix_{letters, digits}`
//! a = $point(1, 2)        # a free point whose label starts with a lower-case letter
//! B = $vector(1, 2)       # a free vector whose label starts with an upper-case letter
//! ```
//!
//! `{label, label, ...} = Command(...)` names every output of a command that
//! creates several objects, in GeoGebra's output order; an empty slot is an
//! output that is not created. Which outputs are created follows the labels,
//! not which outputs are defined when the line runs. It is what a saved
//! construction needs, because GeoGebra writes the label of every output it
//! created. When both tangents from a point are the same line at creation (the
//! point is on the conic) a label for the second one creates it undefined, as
//! `AlgoTangentPointND` keeps it, and a missing or empty slot creates nothing.
//!
//! `$vector(x, y)` is GeoGebra's own parser form and gives a free vector for
//! any label. `$point(x, y)` gives a free point for any label; GeoGebra's
//! parser also has a `$point` but it follows the label rule, so this is a
//! deliberate difference (see `DIFFERENCES.md`).
//! Both forms can also enclose a coordinate expression to preserve the
//! kind of a renamed point or vector when loading a construction.

use crate::algo::arc::ArcDef;
use crate::algo::conic::ConicDef;
use crate::algo::conic_parts::ConicPartDef;
use crate::algo::general_conic::GeneralConicDef;
use crate::algo::intersect;
use crate::algo::lines::{CommonTangentDef, LineDef};
use crate::algo::measure::MeasureDef;
use crate::algo::optimize::OptimizeDef;
use crate::algo::path::PathState;
use crate::algo::point::PointDef;
use crate::algo::polygon::PolygonDef;
use crate::algo::predicate::PredicateDef;
use crate::algo::transform::TransformDef;
use crate::algo::vector::VectorDef;
use crate::algo::Group;
use crate::kernel::angle::{self, AngleDef, AngleSource, AngleStyle};
use crate::kernel::locus::LocusDef;
use crate::kernel::output_labels::LateLabel;
use crate::kernel::{Construction, Def, Id, Kind, Value};
use std::fmt;

use saved::Property;

pub use intersect::growth::{
    boundary_slot_owner, can_grow, first_slot_owner, free_label_for, growth_owner, is_root_command,
    restore_boundary_labels, slot_outputs, BoundaryOutputs, SlotChange, SlotState,
};

#[derive(Clone, Debug, PartialEq)]
pub struct ScriptError {
    /// 1-based line number.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ScriptError {}

/// Builds a construction from a whole script.
pub fn load(src: &str) -> Result<Construction, ScriptError> {
    load_with_assets(src, &[])
}

/// Replay imported definitions with the already decoded sources.
pub fn load_with_assets(
    src: &str,
    assets: &[saved::Property],
) -> Result<Construction, ScriptError> {
    let mut c = Construction::new();
    for asset in assets {
        asset
            .apply(&mut c)
            .map_err(|message| ScriptError { line: 1, message })?;
    }
    let mut groups = BoundaryOutputs::for_script(src);
    for (i, raw) in src.lines().enumerate() {
        let slider = slider_assignment_target(&c, raw);
        let before = c.len();
        let step_before = c.step();
        let first = exec_line(&mut c, raw, exec_in_journal).map_err(|message| ScriptError {
            line: i + 1,
            message,
        })?;
        if let Some(first) = first.filter(|_| c.len() > before) {
            groups.record(&c, raw, first, c.len() - before);
        }
        if c.step() != step_before {
            groups.grow_after_step(&mut c, |_, _, _| {});
        }
        if let Some(id) = slider {
            groups.grow(&mut c, id, |_, _, _| {});
        }
    }
    c.prune_image_assets();
    Ok(c)
}

mod analysis;
pub(crate) use analysis::is_analysis as is_function_analysis_command;
pub mod equation;
mod free_variables;
pub mod image;
mod named_operands;
pub(crate) mod parametric;
pub use parametric::parametric_definition;
mod same_line;
pub mod saved;
mod single_image;
pub mod text;
pub mod tools;
mod unlabelled;

pub use same_line::{reads_again, writes_again, writes_other_constants};
pub use unlabelled::{
    find_equals, is_unlabelled_comparison, unlabelled_equation, EquationNames, Unlabelled,
};

/// A journal equation that came from assigning a value with `SetValue`.
pub const EQUATION_VALUE: &str = "# equation value";

thread_local! {
    /// Set while a line of a construction read from a file runs.
    static FILE_LABELS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Restores the flag of [`FILE_LABELS`] when the line is done.
struct FileLabels(bool);

impl Drop for FileLabels {
    fn drop(&mut self) {
        FILE_LABELS.set(self.0);
    }
}

/// Runs one line. An assignment returns its first output and a bare label
/// returns the existing object. Directives with no output return `Ok(None)`.
/// Internal arguments and dependent endpoints can precede the first
/// command output in construction order.
pub fn exec(c: &mut Construction, raw: &str) -> Result<Option<Id>, String> {
    exec_line(c, raw, |c, raw| exec_new(c, |c| exec_in_journal(c, raw)))
}

fn exec_line(
    c: &mut Construction,
    raw: &str,
    run: impl FnOnce(&mut Construction, &str) -> Result<Option<Id>, String>,
) -> Result<Option<Id>, String> {
    // A standalone script can replace an object too. A redefinition with
    // readers rebuilds the document even when the pair is unrelated.
    let target = c
        .has_tangents()
        .then(|| assignment_target(c, raw))
        .flatten();
    let tangents = target
        .filter(|&id| {
            let previous = c.construction_source(id).or_else(|| c.command_source(id));
            !previous.is_some_and(|rhs| {
                writes_other_constants(c, &format!("{} = {rhs}", c.label(id)), raw)
            })
        })
        .and_then(|id| c.tangents_before(id));
    let result = run(c, raw)?;
    if let Some(before) = tangents.filter(|_| result == target) {
        c.read_tangents_from(&before, false);
    }
    Ok(result)
}

/// Runs `make`, a line that is new and not replayed. Its commands are refused
/// where the reference's are for the values of that moment: `Spline` with a
/// degree that its list has no points for, and `Locus` when a spline throws
/// in the copy of the construction it samples (see [`crate::SplineFault`]).
/// A replay makes both, as their inputs changed after they were made.
pub fn exec_new(
    c: &mut Construction,
    make: impl FnOnce(&mut Construction) -> Result<Option<Id>, String>,
) -> Result<Option<Id>, String> {
    let checkpoint = c.has_splines().then(|| c.checkpoint());
    let before = c.len();
    let outer = std::mem::replace(&mut c.new_line, true);
    c.refused_locus = None;
    let made = make(c);
    c.new_line = outer;
    let Some(refusal) = c.refused_locus.take() else {
        return made;
    };
    // Without a new object the line was refused, and its locus discarded.
    if let (Ok(_), Some(checkpoint)) = (&made, checkpoint) {
        if c.len() == before || c.rollback(checkpoint).is_err() {
            return made;
        }
    }
    Err(refusal)
}

/// Executes one definition when the caller owns the journal and restores
/// tangent order itself from the previous definition and the tool context.
pub fn exec_in_journal(c: &mut Construction, raw: &str) -> Result<Option<Id>, String> {
    if let Some(made) = intersect::growth::exec_hidden_slot(c, raw.trim()) {
        return made;
    }
    let before = c.len();
    let id = exec_inner(c, raw)?;
    c.refresh_cell_lookups(before);
    Ok(id)
}

/// The geometry reader already stops after 32 nested command inputs, and
/// expression trees at MAX_DEPTH. Reject deeper command chains in one pass
/// before trying to parse each of their suffixes as a separate argument.
fn check_command_depth(line: &str) -> Result<(), String> {
    let limit = crate::expr::parse::MAX_DEPTH as usize;
    if line.len() < 3 * limit
        || line.bytes().filter(|&b| b == b'(').take(limit + 1).count() <= limit
    {
        return Ok(());
    }
    let mut stack = Vec::new();
    let mut calls = 0;
    let mut start = None;
    for (at, ch) in unquoted(line) {
        if ch.is_ascii_alphabetic() {
            start.get_or_insert(at);
            continue;
        }
        let name = start.take().map(|from| &line[from..at]);
        match ch {
            '(' => {
                let command = name.is_some_and(|s| {
                    s.starts_with(|c: char| c.is_ascii_uppercase())
                        && !crate::expr::names::is_builtin(s)
                });
                stack.push(command);
                calls += usize::from(command);
                if calls > limit {
                    return Err("nested command inputs are too deep".into());
                }
            }
            ')' => calls -= usize::from(stack.pop().unwrap_or(false)),
            _ => {}
        }
    }
    Ok(())
}

fn exec_inner(c: &mut Construction, raw: &str) -> Result<Option<Id>, String> {
    let _file_labels = FileLabels(FILE_LABELS.replace(c.file_labels() || FILE_LABELS.get()));
    if let Some(asset) = saved::load_image_asset(c, raw) {
        return asset.map(|_| None);
    }
    let (line, comment) = split_comment(raw);
    let line = line.trim();
    let lowered = comment
        .and_then(saved::inline_argument_positions)
        .map(|positions| saved::lower_marked_arguments(line, positions))
        .transpose()?;
    let line = lowered.as_deref().unwrap_or(line);
    if line.is_empty() {
        return Ok(None);
    }
    check_command_depth(line)?;
    let normalized = normalize_calls(c, line);
    let line = normalized.as_deref().unwrap_or(line);
    if let Some(id) = c.id(line) {
        return Ok(Some(id));
    }
    if let Some(property) = saved::parse(line) {
        return property?.apply(c).map(|()| None);
    }
    if let Some(result) = text::apply(c, line) {
        return result.map(|_| None);
    }
    if let Some(result) = equation::coefficients(c, line) {
        return result.map(Some);
    }
    if let Some(style) = equation::parse_style(line) {
        return style?.apply(c).map(|_| None);
    }
    // `SetConstructionStep(n)` is a scripting command: it changes the
    // construction's own state and returns its argument, so a script line
    // of it creates no object (`CmdSetConstructionStep`).
    if let Some(arg) = construction_step_argument(line) {
        return set_construction_step(c, arg).map(|()| None);
    }
    if line.starts_with('{') {
        return exec_labelled(c, line);
    }
    if let Some(args) = line
        .strip_prefix("$angleStyle(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (label, style) = args
            .split_once(',')
            .ok_or("expected an angle and a style")?;
        let style = style.trim().parse().map_err(|_| "invalid angle style")?;
        c.set_angle_style(object(c, label.trim())?, AngleStyle::from_xml(style))
            .map_err(|e| e.to_string())?;
        return Ok(None);
    }
    // the symbolic mode a saved file or the input bar gives an object
    if let Some(args) = line
        .strip_prefix("$symbolic(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (label, on) = args
            .split_once(',')
            .ok_or("expected an object and true or false")?;
        let on = on.trim().parse().map_err(|_| "expected true or false")?;
        c.set_symbolic_mode(object(c, label.trim())?, on)
            .map_err(|e| e.to_string())?;
        return Ok(None);
    }
    // the coordinate style a saved file gives a point or a vector
    if let Some(args) = line
        .strip_prefix("$coordStyle(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (label, style) = args
            .split_once(',')
            .ok_or("expected a point or a vector and a style")?;
        let style = crate::algo::point::CoordMode::from_xml_name(style.trim())
            .ok_or("invalid coordinate style")?;
        c.set_coordinate_style(object(c, label.trim())?, style)
            .map_err(|e| e.to_string())?;
        return Ok(None);
    }
    if let Some((command, args)) =
        split_call(line).filter(|(command, _)| crate::spreadsheet::is_fill(command))
    {
        return crate::spreadsheet::fill(c, command, &args, None);
    }
    let (name, rhs, colon) = assignment(line).ok_or("expected `name = definition`")?;
    if colon && comment.is_some_and(|comment| comment.starts_with(EQUATION_VALUE)) {
        let id = object(c, name)?;
        let name = c.label(id).to_owned();
        return c.redefine(id, true, |c| {
            define_assignment(c, &name, rhs, true, Some(id))
        });
    }
    if !colon && (is_constant_word(name) || crate::expr::equation::is_range_side(name)) {
        // Constant words and integer ranges are not labels: the line is an
        // equation, labelled `eq1`, `eq2`, ... (`LabelManager`)
        let label = (1..)
            .map(|k| format!("eq{k}"))
            .find(|label| c.resolve_label(label).is_none())
            .expect("a free label");
        return exec(c, &format!("{label}: {line}"));
    }
    if let Some(result) = crate::spreadsheet::stored_edit(c, name, rhs) {
        return result;
    }
    if let Some((command, args)) =
        split_call(rhs).filter(|(command, _)| crate::spreadsheet::is_fill(command))
    {
        check_label(name)?;
        return crate::spreadsheet::fill(c, command, &args, Some(name));
    }
    if let Some((id, args)) = slider_edit(c, name, rhs) {
        if !c.is_free_scalar(id) {
            let automatic = check_slider_options(c, name, &args)?;
            c.attach_formula_slider(id, [args[0], args[1]])?;
            c.set_slider_animation_options(id, &args[2..args.len().min(4)], automatic);
            return Ok(None);
        }
        // CmdSlider builds an anonymous slider of the requested kind.
        // processReplace treats free numbers and angles as compatible:
        // only its initial value is assigned to the existing object.
        let at = c.checkpoint();
        let temporary = format!("\0slider{}", c.len());
        let value = slider(c, &temporary, &args).map(|new| c.number(new).unwrap_or(f64::NAN));
        c.discard_since(at);
        c.assign_slider_number(id, value?)
            .map_err(|e| e.to_string())?;
        c.note_slider_copy(id);
        return Ok(None);
    }
    if let Some((id, value)) = slider_assignment_value(c, name, rhs) {
        let source = saved_definition(rhs).unwrap_or(rhs);
        c.type_slider_number(id, value, source, saved_definition(rhs).is_some())
            .map_err(|e| e.to_string())?;
        return Ok(None);
    }
    if !colon && crate::spreadsheet::needs_preparation(name, rhs) {
        let before = c.checkpoint();
        let cell = crate::spreadsheet::Address::parse(name).is_some();
        let result = crate::spreadsheet::prepare(c, rhs, Some(name)).and_then(|()| {
            if cell {
                define_prepared_cell(c, name, rhs)
            } else {
                let result = execute_assignment(c, name, rhs, false)?;
                if let Some(id) = result {
                    c.remember_construction_source(id, rhs);
                }
                Ok(result)
            }
        });
        if result.is_err() {
            c.discard_since(before);
        }
        return result;
    }
    // `Construction.lookupLabel` with `autoCreate`: an equation makes the
    // empty cells it reads, as the formula of the `=` form above does. The
    // copy `A3: x^2 + y^2 = B2` that a fill wrote is read again this way
    // while `B2` is missing. A refused line leaves none of those cells.
    let mut created = None;
    if colon {
        let before = c.checkpoint();
        let cells = c.len();
        let prepared = crate::spreadsheet::prepare_equation(c, name, rhs);
        if c.len() > cells {
            created = Some(before);
        }
        if let Err(error) = prepared {
            if let Some(before) = created {
                c.discard_since(before);
            }
            return Err(error);
        }
    }
    let result = execute_assignment(c, name, rhs, colon);
    if result.is_err() {
        if let Some(before) = created {
            c.discard_since(before);
        }
    }
    let result = result?;
    if colon && comment.is_none() {
        // The conic or line of a cell keeps its line: a fill copies the equation
        // with the `$` of its references, which the tree does not hold. A
        // line with a comment is kept by the journal that wrote it.
        crate::spreadsheet::retain_cell_equation(c, result, rhs);
    }
    Ok(result)
}

/// The cell `name` as the line `name: rhs` of an equation defines it, for a
/// fill that copies a conic (`RelativeCopy.prepareAddingValueToTable...`
/// evaluates the copied definition and names the result after the cell).
pub(crate) fn define_cell_equation(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Result<Option<Id>, String> {
    c.reserve_definition_sources(rhs.len())?;
    let result =
        c.write_spreadsheet_cell(name, false, |c| define_assignment(c, name, rhs, true, None));
    c.release_definition_sources(rhs.len());
    let result = result?;
    crate::spreadsheet::retain_cell_equation(c, result, rhs);
    Ok(result)
}

/// The equation `rhs` under a hidden name, as the colon form of a line
/// reads it: what a fill stages before it changes a cell.
pub(crate) fn define_equation(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Result<Option<Id>, String> {
    if !crate::expr::equation::has_equation_separator(rhs) {
        return Err("expected an equation `lhs = rhs`".into());
    }
    let equation = |c: &mut Construction, rhs: &str| crate::expr::equation::define(c, name, rhs);
    define_body(c, rhs, &[], equation)
}

pub(crate) fn define_prepared_cell(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Result<Option<Id>, String> {
    c.reserve_definition_sources(rhs.len())?;
    let result = c.write_spreadsheet_cell(name, false, |c| {
        define_assignment(c, name, rhs, false, None)
    });
    c.release_definition_sources(rhs.len());
    let result = result?;
    // A bare XML value has no formula for the cell editor.
    // In particular, do not expose the internal replay instruction.
    if let Some(id) = result.filter(|_| !rhs.starts_with("$double(")) {
        c.remember_construction_source(id, saved_definition(rhs).unwrap_or(rhs));
    }
    Ok(result)
}

fn execute_assignment(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    colon: bool,
) -> Result<Option<Id>, String> {
    if intersect::growth::reclaims_slot(c, rhs) {
        return define_assignment(c, name, rhs, colon, None);
    }
    // The slot line of a returned root, replayed where the point of that
    // slot never lost the label: no new definition of the object that has
    // it (see `labelled_slot`). A label of another object is refused below.
    if let Some(id) = intersect::growth::labelled_slot(c, name, rhs) {
        return Ok(Some(id));
    }
    if let Some(label) = definition_label(name) {
        if let Some(id) = c.definition_owner(label) {
            // CmdSegment returns no outputs for a polygon side. Validate
            // its arguments without staging a replacement for the label.
            if !colon
                && label == name
                && split_call(rhs).is_some_and(|(command, args)| {
                    command == "Segment" && args.len() == 3 && !tools::is_call(c, rhs)
                })
            {
                return define_assignment(c, name, rhs, false, None);
            }
            let original = c.label(id);
            if label != original {
                let name = format!("{original}{}", &name[label.len()..]);
                return c.redefine(id, false, |c| {
                    define_assignment(c, &name, rhs, colon, Some(id))
                });
            }
            c.sets_constants = c.has_splines()
                && c.file_definition(id).is_some_and(|old| {
                    writes_other_constants(c, old, &format!("{original} = {rhs}"))
                });
            return c
                .redefine(id, false, |c| {
                    define_assignment(c, name, rhs, colon, Some(id))
                })
                .inspect(|id| remember_command(c, *id, rhs));
        }
    }
    define_assignment(c, name, rhs, colon, None).inspect(|id| remember_command(c, *id, rhs))
}

/// Runs a line as the input bar does with `EvalInfo.withSymbolic(true)`
/// (see [`init_symbolic_outputs`]); the objects that went in symbolic mode.
pub fn exec_symbolic(c: &mut Construction, raw: &str) -> Result<(Option<Id>, Vec<Id>), String> {
    let first_new = c.len();
    let result = exec(c, raw)?;
    let (line, _) = split_comment(raw);
    Ok((result, init_symbolic_outputs(c, line, first_new)))
}

/// Puts the numbers and lists that the expression `line` made, the objects
/// from `first_new` on, in symbolic mode when they read as a fraction
/// (`AlgebraProcessor.processNumber`, `processList`); a command's results
/// stay as they are. The objects that went in.
pub fn init_symbolic_outputs(c: &mut Construction, line: &str, first_new: usize) -> Vec<Id> {
    let line = line.trim();
    let rhs = assignment(line).map_or(line, |(_, rhs, _)| rhs);
    if is_command_call(rhs) {
        return Vec::new();
    }
    let mut symbolic = Vec::new();
    for i in first_new..c.len() {
        let id = Id(i);
        if !c.exists(id) || c.label(id).starts_with('\0') {
            continue;
        }
        let expression = matches!(c.def(id), Def::Expr(_) | Def::Number(_) | Def::Angle(_));
        if expression && c.init_symbolic_mode(id) {
            symbolic.push(id);
        }
    }
    symbolic
}

/// Whether a definition is a call of a command, not of a built-in function.
pub fn is_command_call(rhs: &str) -> bool {
    split_call(rhs.trim()).is_some_and(|(name, _)| {
        name.starts_with(|ch: char| ch.is_ascii_uppercase())
            && !crate::expr::names::is_builtin(name)
    })
}

/// Keeps the call of a command whose object prints its definition as the
/// call (see [`Construction::command_source`]).
fn remember_command(c: &mut Construction, id: Option<Id>, rhs: &str) {
    let Some(id) = id.filter(|&id| !c.label(id).starts_with('\0')) else {
        return;
    };
    // a function prints its expression, which the reference expands
    if matches!(c.def(id), Def::Equation(_))
        || matches!(
            c.kind(id),
            Kind::Function | Kind::FunctionNVar | Kind::Curve | Kind::Text
        )
    {
        return;
    }
    match split_call(rhs) {
        // a built-in function (`Heaviside`, `NCR`, `NRoot`) is an operation
        // that prints its own form
        Some((name, _))
            if name.starts_with(|ch: char| ch.is_ascii_uppercase())
                && !crate::expr::names::is_builtin(name) =>
        {
            c.remember_command_source(id, rhs);
        }
        // `gamma(a, b, x)` is the command `Gamma` (`CmdGamma`)
        Some(("gamma", args)) if args.len() == 3 => {
            c.remember_command_source(id, &format!("Gamma({})", args.join(", ")));
        }
        _ => {}
    }
}

/// The visible label assigned by a single-output definition.
pub fn assignment_label(line: &str) -> Option<&str> {
    assignment(split_comment(line).0).and_then(|(name, _, _)| definition_label(name))
}

/// The existing object a single assignment would replace, including numeric
/// subscript aliases.
pub fn assignment_target(c: &Construction, line: &str) -> Option<Id> {
    c.definition_owner(assignment_label(line)?)
}

/// The first cell of the range that a typed equation opens where a label
/// was meant: `A1` of `A1:B1*x^2 + 4*y^2 = 36`.
///
/// The reference's parser reads a cell name, a colon and another cell name
/// as one spreadsheet range before it considers `label: equation`, so the
/// line is the equation `(A1:B1)*x^2 + 4*y^2 = 36` without a label and makes
/// no object `A1` (probes of Desktop at pin 112919f, also with a space after
/// the colon or implicit products). The second name may be absolute or
/// mixed (`$B$1`, `B$1`, `$B1`), and what follows it does not matter:
/// `A1:B1 = 3`, `A1:B1[1] = y` and `A1:B1 (x) = y` make no `A1` either.
///
/// The colon stays the label separator when the right side does not start
/// with a whole cell name, or when that name opens a call with no space
/// before the parenthesis: `A1:(B1)*x^2 + y^2 = 36`, `A1:B1x^2 + y^2 = 36`,
/// `A1:4*y^2 + B1*x^2 = 36`, `A1:B1(x) = y`, `A1:B1(x+1) + y^2 = 9`.
///
/// This is a rule of typed equations only. The journal and saved documents
/// write `A1: B1*x^2 + 4*y^2 = 36` for the labelled conic, and their
/// readers, cell edits and fills must not ask this function. A line without
/// an equals sign (`A1:B1`, the list of a cell range) is not its concern.
pub fn typed_cell_range_start(line: &str) -> Option<&str> {
    use crate::spreadsheet::Address;
    let line = split_comment(line).0;
    let colon = find_top_level(line, ':')?;
    if find_top_level(line, '=')? < colon {
        return None;
    }
    let first = line[..colon].trim();
    let rest = line[colon + 1..].trim_start();
    // The whole name after the colon: `B1x` or `B1_2` is not a cell.
    let end = rest
        .find(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '_' | '$' | '\'')))
        .unwrap_or(rest.len());
    let (last, tail) = rest.split_at(end);
    let range = Address::parse(first).is_some_and(|cell| cell.label() == first)
        // `Address::parse` also reads the `$` of absolute and mixed names.
        && Address::parse(last).is_some()
        && !tail.starts_with('(');
    range.then_some(first)
}

fn definition_label(name: &str) -> Option<&str> {
    let label = split_call(name).map_or(name, |(label, _)| label);
    (is_output_label(label) && !label.starts_with('\0')).then_some(label)
}

/// Finds the assignment delimiter before the definition.
fn assignment(line: &str) -> Option<(&str, &str, bool)> {
    let i = line.find([':', '='])?;
    let rhs = &line[i + 1..];
    let colon = line.as_bytes()[i] == b':';
    let (rhs, colon) = if let (true, Some(rhs)) = (colon, rhs.strip_prefix('=')) {
        (rhs, false)
    } else {
        (rhs, colon)
    };
    Some((line[..i].trim(), rhs.trim(), colon))
}

/// The line with the calls written in square brackets (`Min[1, 2]`,
/// `sin[x]`) in round ones, as the reference's parser reads a command or a
/// built-in function. The English command spelling `circle` is also
/// accepted. The left side of definitions, texts and object names keep
/// their spelling.
pub(crate) fn normalize_calls(c: &Construction, line: &str) -> Option<String> {
    if !line.contains('[') && !line.contains("circle") {
        return None;
    }
    let start = match assignment(line) {
        Some((name, _, _)) if name.contains('[') => return None,
        Some((name, _, _)) if !name.contains('"') => line.find([':', '='])? + 1,
        _ => 0,
    };
    normalize_calls_from(c, line, start)
}

/// A saved expression has no left-hand side. An equals sign inside a
/// nested equation must not hide the brackets before it.
pub(crate) fn normalize_expression_calls(c: &Construction, line: &str) -> Option<String> {
    (line.contains('[') || line.contains("circle")).then(|| normalize_calls_from(c, line, 0))?
}

fn normalize_calls_from(c: &Construction, line: &str, start: usize) -> Option<String> {
    let bytes = line.as_bytes();
    let mut out = line.as_bytes().to_vec();
    let mut open = Vec::new();
    let mut quoted = false;
    let mut changed = false;
    for i in start..bytes.len() {
        match bytes[i] {
            b'"' => quoted = !quoted,
            b'[' | b'(' if !quoted => {
                let before_name = &line[..i];
                if bytes[i] == b'(' && !before_name.ends_with("circle") {
                    continue;
                }
                let name_start = before_name
                    .rfind(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
                    .map_or(0, |at| {
                        at + before_name[at..].chars().next().map_or(1, char::len_utf8)
                    })
                    .max(start);
                let name = before_name.get(name_start..).unwrap_or_default();
                let call = name.starts_with(char::is_alphabetic) && c.id(name).is_none();
                if call && name == "circle" {
                    out[name_start] = b'C';
                    changed = true;
                }
                if bytes[i] == b'[' {
                    if call {
                        out[i] = b'(';
                        changed = true;
                    }
                    open.push(call);
                }
            }
            // the bracket a call opened closes it
            b']' if !quoted && open.pop() == Some(true) => out[i] = b')',
            _ => {}
        }
    }
    changed.then(|| String::from_utf8(out).expect("ASCII call syntax replaced"))
}

/// The label and the variable of the left side `f(t)` of a function of one
/// variable.
fn function_head(name: &str) -> Option<(&str, &str)> {
    let (f, variable) = name.strip_suffix(')')?.split_once('(')?;
    let variable = variable.trim();
    is_variable(variable).then_some((f.trim_end(), variable))
}

/// Retry an XML function whose heading no longer agrees with a command
/// in its body. The command must supply a variable or a function sum.
/// Keep the journal form to give later rebuilds the same binding context.
pub fn read_command_parameter(
    c: &mut Construction,
    label: &str,
    line: &str,
) -> Option<(Id, String)> {
    use crate::expr::lex::{tokens, Tok};
    let (head, body) = line.split_once('=')?;
    let (name, variable) = function_head(head.trim())?;
    if name != label || c.id(label).is_some() {
        return None;
    }
    let tokens = tokens(body).ok()?;
    if !tokens.iter().any(|token| {
        matches!(&token.tok,Tok::Name{text,call:true}
        if text.starts_with(|ch:char|ch.is_ascii_uppercase()) && c.id(text).is_none())
    }) {
        return None;
    }
    let extra_x = variable != "x"
        && c.id("x").is_none()
        && tokens
            .iter()
            .any(|token| matches!(&token.tok,Tok::Name{text,call:false} if text=="x"));
    for formal in std::iter::once(variable).chain(extra_x.then_some("x")) {
        let start = c.checkpoint();
        let saved = format!("{label}({formal}) = $commandParameter({})", body.trim());
        if let Ok(Some(id)) = exec(c, &saved) {
            return Some((id, saved));
        }
        c.discard_since(start);
    }
    None
}

/// Whether the parser reads `name` as a label where a function definition
/// names its variable (`Parser.functionExpressionnode`): not the spelling of
/// a constant.
pub(crate) fn is_variable(name: &str) -> bool {
    is_output_label(name)
        && !name.starts_with('_')
        && !matches!(
            name,
            "pi" | "Pi"
                | "\u{3c0}"
                | "\u{212f}"
                | "euler_gamma"
                | "deg"
                | "rad"
                | "true"
                | "True"
                | "false"
                | "False"
                | "inf"
                | "infinity"
                | "Infinity"
                | "NaN"
                | "Undefined"
        )
}

fn define_assignment(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    colon: bool,
    target: Option<Id>,
) -> Result<Option<Id>, String> {
    // ParametricProcessor treats a free X as equation notation. With
    // an existing X the input bar replaces that object instead. Run
    // inside redefine so self references and failed edits roll back.
    // A file can contain a literal point X. Once its last definition
    // has been read the journal retains the file's labels, but new
    // assignments must use input-bar semantics again.
    if !colon && name == "X" && !c.file_slots() {
        if let Some(result) = crate::expr::equation::parametric_line(c, target.map(|_| name), rhs) {
            return result.map(Some);
        }
    }
    let start = c.checkpoint();
    let made = crate::expr::derivative_helpers(c, rhs)?;
    let result = define_assignment_after_derivatives(c, name, rhs, colon, target);
    if let Ok(Some(id)) = result {
        if !FILE_LABELS.get() && crate::expr::invalid_embedded_fold(c, id) {
            c.discard_since(start);
            return Err("invalid term count in a function expression".into());
        }
    }
    if made && result.is_err() {
        c.discard_since(start);
    }
    result
}

fn define_assignment_after_derivatives(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    colon: bool,
    target: Option<Id>,
) -> Result<Option<Id>, String> {
    // `GeoElement.setLabel` takes the `$` out of a label: `B$1` is `B1`.
    let without_dollars;
    let name = if name.contains('$') {
        without_dollars = name.replace('$', "");
        if !without_dollars.starts_with(char::is_alphabetic) {
            return Err("illegal assignment".into());
        }
        without_dollars.as_str()
    } else {
        name
    };
    // `Construction.isFreeLabel`: outside file loading a function name is no
    // free label, and the label manager renames the object to `beta_{1}` so
    // that the function stays reachable. A coordinate variable is no label
    // either, but `x = 5` is an equation, not an object `x_{1}`.
    let renamed;
    let name = if !FILE_LABELS.get()
        && crate::expr::is_function_name(name)
        && !is_command_name(name)
        && !matches!(name, "x" | "y" | "z")
    {
        renamed = index_label(c, name);
        renamed.as_str()
    } else {
        name
    };
    if colon {
        if !is_output_label(name) {
            return Err(format!("`{name}` is not a valid object name"));
        }
        check_label(name)?;
        if crate::expr::equation::has_equation_separator(rhs) {
            let equation =
                |c: &mut Construction, rhs: &str| crate::expr::equation::define(c, name, rhs);
            return define_body(c, rhs, &[], equation);
        }
        return define_after_label(c, name, rhs);
    }
    // A function of `y` is an inequality, one of any other variable a graph.
    if let Some((f, variable)) = function_head(name) {
        let of_y = variable == "y";
        if !is_output_label(f) {
            return Err(format!("`{f}` is not a valid object name"));
        }
        check_label(f)?;
        if let Some(("$commandParameter", args)) = split_call(rhs) {
            let [body] = args.as_slice() else {
                return Err("invalid saved function".into());
            };
            let id = define_body(c, body, &[variable], |c, lowered| {
                crate::expr::saved_command_function(c, f, lowered, variable)
            })?;
            if let Some(id) = id {
                c.remember_construction_source(id, body);
            }
            return Ok(id);
        }
        if !of_y && (tools::is_call(c, rhs) || single_image::names_image(c, rhs)) {
            return define_after_label(c, f, rhs);
        }
        if let Some(id) = function_command(c, f, rhs, &[variable]) {
            return Ok(Some(id));
        }
        if let Some(result) = tools::define(c, f, rhs, |c, rhs| {
            define_assignment(c, name, rhs, colon, target)
        }) {
            return result;
        }
        // `g(x) = SlowPlot(f)` is a function of its own making
        if !of_y {
            if let Some(result) = single_image::define_function(c, f, rhs) {
                return result;
            }
            if let Some(("SlowPlot", args)) = split_call(rhs.trim()) {
                return slow_plot(c, f, &args);
            }
            if let Some(id) = analysis::data_function_expression(c, f, rhs, variable)? {
                return Ok(Some(id));
            }
            if let Some(result) =
                parametric::range_curves(c, target.map(|_| f), rhs.trim(), variable)
            {
                return result.map(Some);
            }
            if let Some(result) = parametric::coordinate_function(c, f, rhs.trim()) {
                return result.map(Some);
            }
        }
        return define_body(c, rhs.trim(), &[variable], |c, rhs| {
            crate::expr::define_function(c, f, rhs, variable)
        });
    }
    if let Some((label, arguments)) = split_call(name) {
        if (2..=17).contains(&arguments.len())
            && is_output_label(label)
            && arguments.iter().all(|arg| is_variable(arg))
        {
            check_label(label)?;
            let distinct = arguments
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>();
            if distinct.len() != arguments.len() {
                return Err("duplicate function parameter".into());
            }
            if let Some(id) = function_command(c, label, rhs, &arguments) {
                return Ok(Some(id));
            }
            return define_body(c, rhs.trim(), &arguments, |c, rhs| {
                crate::expr::define_system_function(c, label, rhs, &arguments)
            });
        }
    }
    if !is_output_label(name) {
        return Err(format!("`{name}` is not a valid object name"));
    }
    check_label(name)?;
    define_after_label(c, name, rhs.trim())
}

/// A complete command in a function definition keeps its own result
/// class (`AlgebraProcessor.initType`). For example `f(x) = Length(l)`
/// is a number but `f(x) = 1 + Length(l)` is a function. A call of a
/// user function or a built-in remains an expression in the parameters.
fn function_command(
    c: &mut Construction,
    label: &str,
    rhs: &str,
    variables: &[&str],
) -> Option<Id> {
    let rhs = rhs.trim();
    let (command, args) = split_call(rhs)?;
    let numeric_command = is_command_name(command);
    if !numeric_command
        && (!command.starts_with(|ch: char| ch.is_ascii_uppercase())
            || crate::expr::names::is_builtin(command))
    {
        return None;
    }
    if c.id(command).is_some() || variables.contains(&command) {
        return None;
    }
    if command == "Sum" {
        if let Some(id) = free_variables::function_sum(c, label, rhs, variables) {
            return Some(id);
        }
    }
    // Resolve named objects before considering free parameters of a
    // whole command. With a slider t, f(t) = Element(l, t) reads it.
    let reads_formal = if matches!(command, "Sum" | "Product") {
        crate::bound::Bound::of_saved_text(rhs, false)
            .free_tokens()
            .any(|name| variables.contains(&name) && c.id(name).is_none())
    } else {
        crate::expr::expression_names(rhs)
            .into_iter()
            .any(|name| variables.contains(&name) && c.id(name).is_none())
    };
    if reads_formal && numeric_command {
        return None;
    }
    // A calculus command binds its integrands, not its bounds.
    // Sequence likewise returns the list even when the loop variable
    // has the spelling of a formal parameter.
    let definite = is_integral(command) && args.len() >= 3;
    let start = c.checkpoint();
    let run = |c: &mut Construction| {
        let bound = match variables {
            [variable]
                if reads_formal
                    && *variable != "x"
                    && (is_integral(command)
                        || matches!(command, "Derivative" | "NDerivative")) =>
            {
                Some(calculus_operands(c, command, &args, variable)?)
            }
            _ => None,
        };
        let call = bound.as_ref().map_or(rhs, |(call, _)| call);
        let id = define_after_label(c, label, call).ok()??;
        let function = matches!(c.kind(id), Kind::Function | Kind::FunctionNVar);
        if reads_formal
            && !definite
            && !matches!(command, "Sequence" | "First" | "Last")
            && !function
        {
            return None;
        }
        if let Some((_, saved)) = bound {
            c.remember_construction_source(id, if function { rhs } else { &saved });
        }
        Some(id)
    };
    let id = run(c);
    if id.is_none() {
        c.discard_since(start);
    }
    id
}

/// In `f(t) = Integral(t², 0, 1)` the anonymous function of t belongs
/// to the integral. The numeric result loses its head when saved, so
/// spell its free variable x in the command used to reopen the file.
fn calculus_operands(
    c: &mut Construction,
    command: &str,
    args: &[&str],
    variable: &str,
) -> Option<(String, String)> {
    let count = if is_integral(command) && args.len() >= 4 {
        2
    } else {
        1
    };
    let mut operands: Vec<_> = args.iter().map(|arg| arg.to_string()).collect();
    let mut saved = operands.clone();
    for (index, &arg) in args.iter().take(count).enumerate() {
        if crate::expr::expression_names(arg).contains(&variable) {
            let hidden = format!("\0arg{}", c.len());
            crate::expr::define_function(c, &hidden, arg, variable).ok()?;
            operands[index] = hidden;
            saved[index] = rename_names(arg, &[variable], &["x".into()]).ok()?;
        }
    }
    Some((
        format!("{command}({})", operands.join(", ")),
        format!("{command}({})", saved.join(", ")),
    ))
}

/// A function of `variables`, or an equation without them. When the evaluator
/// does not take `rhs`, hidden objects take the place of the commands in it.
fn define_body(
    c: &mut Construction,
    rhs: &str,
    variables: &[&str],
    define: impl Fn(&mut Construction, &str) -> Result<Id, String>,
) -> Result<Option<Id>, String> {
    let work_start = crate::expr::work_done();
    let start = c.checkpoint();
    if let Some(id) = embedded_function_lists(c, rhs, variables, |c, call| define(c, call).ok()) {
        return Ok(Some(id));
    }
    let typed = define(c, rhs);
    if typed
        .as_ref()
        .is_ok_and(|&id| !crate::expr::body_reads_list(c, id))
    {
        return typed.map(Some);
    }
    c.discard_since(start);
    let start = c.checkpoint();
    let lowered = with_argument_work(work_start, || {
        let call = lower_calls(c, rhs, 0, variables)?;
        define(c, &call).ok()
    });
    if let Some(id) = lowered.flatten() {
        c.remember_construction_source(id, rhs);
        return Ok(Some(id));
    }
    c.discard_since(start);
    typed.and_then(|_| define(c, rhs)).map(Some)
}

/// `ParametricProcessor.checkParametricEquation`: a `Sum` or `Product` that
/// reads an undefined `t` is a function of `t` (`p = Sum(t^k, k, 1, n)`), as
/// the `foldvariables` cases record. Only the number form of those folds; a
/// point, another free name or another expression in `t` is still refused,
/// so a replay without `t` drops the objects that read it.
fn free_t_function(c: &mut Construction, name: &str, rhs: &str) -> Option<Id> {
    if c.id("t").is_some()
        || !split_call(rhs).is_some_and(|(command, _)| matches!(command, "Sum" | "Product"))
        || !rhs
            .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
            .any(|word| word == "t")
    {
        return None;
    }
    let start = c.checkpoint();
    if let Some(id) = free_variables::function_sum(c, name, rhs, &[]) {
        return Some(id);
    }
    match crate::expr::define_function(c, name, rhs, "t") {
        Ok(id) => Some(id),
        Err(_) => {
            c.discard_since(start);
            None
        }
    }
}

/// `SlowPlot(f[, repeat])`: the drawn-up-to-here view of the function `f`.
/// The slider starts at zero and controls how far across the view to plot.
fn slow_plot(c: &mut Construction, name: &str, args: &[&str]) -> Result<Option<Id>, String> {
    if args.is_empty() || args.len() > 2 {
        return Err(format!(
            "`SlowPlot` does not take {} argument(s)",
            args.len()
        ));
    }
    let start = c.checkpoint();
    let result = (|| {
        // the function itself may be written inline, as GeoGebra's argument
        // resolver wraps it
        let function = match c.id(args[0]).filter(|&id| match c.kind(id) {
            Kind::Line => true,
            Kind::Function => {
                !crate::expr::function_signature(c, id).is_some_and(|sig| sig.boolean)
            }
            _ => false,
        }) {
            Some(id) => id,
            None => {
                let label = format!("\u{0}spf{}", c.len());
                let resolved = resolve_geometry_arguments(c, args[0]);
                let line = parse_def(c, resolved.as_deref().unwrap_or(args[0]))
                    .ok()
                    .filter(|def| def.kind() == Kind::Line);
                if let Some(def) = line {
                    c.add(&label, def).map_err(|e| e.to_string())?
                } else {
                    crate::expr::argument_function(c, args[0], &label)
                        .ok_or("SlowPlot needs a real-valued function")?
                }
            }
        };
        // The repeat flag is read as a double and cut to an `int`: `true`
        // and 1 repeat, anything else plays once (`CmdSlowPlot`).
        let mut repeat = 1.0;
        if let Some(arg) = args.get(1) {
            repeat = match *arg {
                "true" => 1.0,
                "false" => 0.0,
                _ => match c.id(arg) {
                    Some(id) if c.kind(id).is_number() => match c.value(id) {
                        Value::Number(v) => v,
                        _ => f64::NAN,
                    },
                    Some(id) if c.kind(id) == Kind::Boolean => match c.value(id) {
                        Value::Bool(b) => f64::from(u8::from(b)),
                        _ => f64::NAN,
                    },
                    Some(_) => return Err(format!("`{arg}` is not a number")),
                    None => crate::expr::argument_number(c, arg)
                        .ok_or_else(|| format!("`{arg}` is not a number"))?,
                },
            };
        }
        // Java's `(int)` cast: NaN is 0, the rest truncates and saturates
        let repeats = repeat as i32 == 1;
        let label = (0..=c.len() / 23 + 1)
            .flat_map(|index| (b'a'..=b'w').map(move |letter| (index, char::from(letter))))
            .map(|(index, letter)| {
                if index == 0 {
                    letter.to_string()
                } else {
                    format!("{letter}_{{{index}}}")
                }
            })
            .find(|label| label != name && c.id(label).is_none() && check_label(label).is_ok())
            .ok_or("no label available for the SlowPlot slider")?;
        let slider = c.add_slider(&label, 0.0, 1.0).map_err(|e| e.to_string())?;
        let mut corner = |index| {
            let label = format!("\0sp{}", c.len());
            let def = crate::algo::point::parse_view_corner(c, &[index])
                .expect("corner of the view")
                .map_err(|e| e.to_string())?;
            c.add(&label, Def::Point(def)).map_err(|e| e.to_string())
        };
        let corners = [corner("1")?, corner("2")?];
        crate::expr::define_slow_plot(c, name, function, slider, corners)?;
        // the slider plays through its interval with the automatic
        // increment of a new number (0.001 for this interval while it plays;
        // 0.01 is only the stored step) and the source graph is hidden
        let mode = if repeats {
            crate::kernel::animation::AnimationMode::Increasing
        } else {
            crate::kernel::animation::AnimationMode::IncreasingOnce
        };
        c.start_animation(
            slider,
            crate::kernel::animation::Animation::playing(0.01, mode),
        );
        c.request_hidden(function);
        Ok(Some(slider))
    })();
    if result.is_err() {
        c.discard_since(start);
    }
    result
}

fn construction_step_argument(input: &str) -> Option<&str> {
    input
        .strip_prefix("SetConstructionStep(")?
        .strip_suffix(')')
        .map(str::trim)
}

/// Whether an accepted script line changes the construction protocol step
/// instead of defining an object. The app journals these lines for replay.
pub fn is_construction_step_command(line: &str) -> bool {
    let line = split_comment(line).0.trim();
    construction_step_argument(line).is_some()
        || line
            .split_once(['=', ':'])
            .is_some_and(|(_, rhs)| construction_step_argument(rhs.trim()).is_some())
}

fn set_construction_step(c: &mut Construction, arg: &str) -> Result<(), String> {
    let value =
        crate::expr::argument_number(c, arg).ok_or_else(|| format!("`{arg}` is not a number"))?;
    c.set_construction_step(value);
    Ok(())
}

/// The source argument of `ToComplex`/`ToPolar`/`ToPoint`: an existing
/// object, or an inline point or arithmetic expression as a hidden object.
fn convert_source(c: &mut Construction, arg: &str) -> Result<Id, String> {
    if let Some(id) = c.id(arg) {
        return Ok(id);
    }
    let label = format!("\u{0}conv{}", c.len());
    for kind in [Kind::Point, Kind::Vector, Kind::Number] {
        if crate::expr::argument_object(c, arg, &label, kind) {
            return Ok(c.id(&label).unwrap());
        }
    }
    Err(format!("cannot convert `{arg}`"))
}

/// The definition of a labelled line after its name has been read and
/// checked: the forms of the module documentation other than arithmetic.
pub(crate) fn define_after_label(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Result<Option<Id>, String> {
    if let Some(result) = tools::define(c, name, rhs, |c, rhs| define_after_label(c, name, rhs)) {
        return result;
    }
    if let Some(result) = parametric::coordinate_function(c, name, rhs) {
        return result.map(Some);
    }
    // An iteration the expression language cannot evaluate (a command of
    // the local variables, `IterationList(Rotate(a, 30°), a, {A}, 4)`)
    // walks its command expression instead.
    if let Some((command @ ("IterationList" | "Iteration"), args)) = split_call(rhs) {
        if args.len() >= 4 && split_call(args[0]).is_some() {
            let start = c.checkpoint();
            let expression = crate::expr::define(c, name, rhs, is_vector_label(name)).is_ok();
            c.discard_since(start);
            if !expression {
                let collect = command == "IterationList";
                if let Some(Ok(id)) = define_iteration_walk(c, Some(name), rhs, collect, &args, 0) {
                    return Ok(Some(id));
                }
            }
        }
    }
    if let Some((command, _)) = split_call(rhs) {
        if ConicPartDef::reader_name(command).is_some() && c.id(command).is_some() {
            return crate::expr::define(c, name, rhs, is_vector_label(name)).map(Some);
        }
    }
    // before the inline points become objects
    if let Some(("PolyLine", args)) = split_call(rhs) {
        if let Some(result) = polyline_pen_stroke(c, name, &args) {
            return result;
        }
    }
    let work_start = crate::expr::work_done();
    if let Some(result) = zip_with_curves(c, name, rhs, work_start) {
        return result.map(Some);
    }
    let inline = inline_arguments(c, rhs);
    let rhs = inline.as_deref().unwrap_or(rhs);
    if let Some(result) = with_saved_arguments(c, rhs, |c, call| define_after_label(c, name, call))
    {
        return result;
    }
    if let Some(result) =
        named_operands::define(c, rhs, |c, call| define_after_label(c, name, call))
    {
        return result;
    }
    if let Some(result) = single_image::define(c, name, rhs) {
        return result;
    }
    // `name = SetConstructionStep(n)` runs the script too: a scripting
    // command's returned argument is not labelable, so even the labelled
    // form creates no object (`CmdSetConstructionStep` via the algebra
    // processor).
    if let Some(arg) = construction_step_argument(rhs) {
        return set_construction_step(c, arg).map(|()| None);
    }
    // `name = ToComplex(g)`, `ToPolar(g)` and `ToPoint(g)`: a copy of the
    // value that only shows in another coordinate style; the argument may
    // be an inline point literal or arithmetic, which becomes a hidden
    // object (`AlgoToComplexPolar` accepts point, number, vector, list).
    if let Some((func @ ("ToComplex" | "ToPolar" | "ToPoint"), args)) = split_call(rhs) {
        if args.len() != 1 {
            return Err(format!("`{func}` does not take {} argument(s)", args.len()));
        }
        let mode = match func {
            "ToComplex" => crate::algo::point::CoordMode::Complex,
            "ToPolar" => crate::algo::point::CoordMode::Polar,
            _ => crate::algo::point::CoordMode::Cartesian,
        };
        let start = c.checkpoint();
        let result = convert_source(c, args[0]);
        let result = result.and_then(|source| match c.kind(source) {
            Kind::Vector => c
                .add(
                    name,
                    Def::Vector(crate::algo::vector::VectorDef::Convert { source, mode }),
                )
                .map(Some)
                .map_err(|e| e.to_string()),
            _ => c
                .add(
                    name,
                    Def::Point(crate::algo::point::PointDef::Convert { source, mode }),
                )
                .map(Some)
                .map_err(|e| e.to_string()),
        });
        if result.is_err() {
            c.discard_since(start);
        }
        return result;
    }
    // `name = DynamicCoordinates(P, x, y)`: the point `(x, y)`, an input of
    // the movable point `P` so that dragging it recomputes
    // (`AlgoDynamicCoordinates`); the 4-argument form is 3D.
    if let Some(("DynamicCoordinates", args)) = split_call(rhs) {
        if args.len() == 4 {
            return Err("`DynamicCoordinates` with four arguments needs 3D".into());
        }
        if args.len() != 3 {
            return Err(format!(
                "`DynamicCoordinates` does not take {} argument(s)",
                args.len()
            ));
        }
        let start = c.checkpoint();
        let result = (|| {
            let point = match c.id(args[0]).filter(|&id| c.kind(id) == Kind::Point) {
                Some(id) => id,
                None => {
                    let label = format!("\0dyn{}", c.len());
                    if !crate::expr::argument_object(c, args[0], &label, Kind::Point) {
                        return Err(format!("`{}` is not a point", args[0]));
                    }
                    c.id(&label).unwrap()
                }
            };
            let mut number = |arg: &str, slot: usize| -> Result<Id, String> {
                match c.id(arg).filter(|&id| c.kind(id).is_number()) {
                    Some(id) => Ok(id),
                    None => {
                        let label = format!("\0dyn{}_{slot}", c.len());
                        if crate::expr::argument_object(c, arg, &label, Kind::Number) {
                            Ok(c.id(&label).unwrap())
                        } else {
                            Err(format!("`{arg}` is not a number"))
                        }
                    }
                }
            };
            let def = crate::algo::point::PointDef::Dynamic {
                point,
                x: number(args[1], 1)?,
                y: number(args[2], 2)?,
            };
            c.add(name, Def::Point(def))
                .map(Some)
                .map_err(|e| e.to_string())
        })();
        if result.is_err() {
            c.discard_since(start);
        }
        return result;
    }
    // `name = SlowPlot(f[, repeat])` without a function label is the same
    // function under a plain name
    if let Some(("SlowPlot", args)) = split_call(rhs) {
        return slow_plot(c, name, &args);
    }
    // `name = PenStroke(...)`: literal points frozen into a smoothed stroke
    // (`CmdPenStroke` reads its arguments without resolving them)
    if let Some(("PenStroke", args)) = split_call(rhs) {
        return c.add_pen_stroke(name, &args).map(Some);
    }
    // `name = Turtle()` (`CmdTurtle`)
    if let Some(("Turtle", args)) = split_call(rhs) {
        return match args.as_slice() {
            [""] | [] => c.add_turtle(name).map(Some),
            _ => Err("`Turtle` takes no argument".into()),
        };
    }
    // `name = Button()`, `name = Button("caption")` (`CmdButton`)
    if let Some(("Button", args)) = split_call(rhs) {
        let caption = match args.as_slice() {
            [""] | [] => String::new(),
            [text] => text_now(c, text)?,
            _ => return Err(format!("`Button` does not take {} argument(s)", args.len())),
        };
        let caption = crate::kernel::control::encode_text(&caption);
        return crate::kernel::control::define(c, name, "$button", &[&caption]).map(Some);
    }
    // `name = Maximize(expr, independent)` and `Minimize`: the dependent value
    // may be an inline arithmetic expression, which becomes a hidden
    // expression object, as GeoGebra's argument resolver makes a temporary
    // number of it (`CmdMaximize`/`CmdMinimize`).
    if let Some((func @ ("Maximize" | "Minimize"), args)) = split_call(rhs) {
        if args.len() != 2 {
            return Err(format!("`{func}` does not take {} argument(s)", args.len()));
        }
        let start = c.checkpoint();
        let dependent = match c
            .id(args[0])
            .filter(|&id| matches!(c.kind(id), Kind::Number | Kind::Angle))
        {
            Some(id) => id,
            None => {
                let label = format!("\0dep{}", c.len());
                match crate::expr::define(c, &label, args[0], false) {
                    Ok(id) => id,
                    Err(e) => {
                        c.discard_since(start);
                        return Err(e.to_string());
                    }
                }
            }
        };
        let result = (|| {
            let independent = object(c, args[1])
                .or_else(|_| analysis::argument(c, args[1], Kind::Point))
                .or_else(|_| analysis::argument(c, args[1], Kind::Number))?;
            let def = OptimizeDef::new(c, dependent, independent, func == "Maximize");
            c.add(name, Def::Optimize(def))
                .map(Some)
                .map_err(|e| e.to_string())
        })();
        if result.is_err() {
            c.discard_since(start);
        }
        return result;
    }
    if let Some(id) = embedded_function_lists(c, rhs, &[], |c, call| {
        define_resolved(c, name, call).ok().flatten()
    }) {
        return Ok(Some(id));
    }
    let start = c.checkpoint();
    if let Some(result) = define_inline_region(c, name, rhs) {
        if result.is_err() {
            c.discard_since(start);
        }
        return result;
    }
    let call = match resolve_text_argument(c, rhs) {
        Ok(call) => call.or_else(|| resolve_geometry_arguments(c, rhs)),
        Err(error) => {
            c.discard_since(start);
            return Err(error);
        }
    };
    let resolved = call.as_deref().unwrap_or(rhs);
    let several = takes_several(c, rhs);
    if several {
        let retry = c.checkpoint();
        if let Some(id) = define_with_list_commands(c, name, rhs) {
            return Ok(id);
        }
        c.discard_since(retry);
    }
    let result = match define_resolved(c, name, resolved) {
        Err(error) => {
            c.discard_since(start);
            // The expression evaluator can use scalar and coordinate results
            // directly. Other command outputs need a real hidden object.
            let retry = c.checkpoint();
            if let Some(call) = resolve_nested_object_arguments(c, rhs, 0) {
                if let Ok(output) = define_resolved(c, name, &call) {
                    if let Some(id) = output {
                        c.remember_construction_source(id, rhs);
                    }
                    return Ok(output);
                }
            }
            c.discard_since(retry);
            let retry = c.checkpoint();
            if !several {
                if let Some(id) = define_with_list_commands(c, name, rhs) {
                    return Ok(id);
                }
            }
            c.discard_since(retry);
            if let Some(result) = define_walk(c, Some(name), rhs, 0) {
                return result.map(Some).or(Err(error));
            }
            // `CommandProcessor.resArgs`: an argument that names no object
            // is evaluated before the command checks its kind.
            if let Some(result) = define_from_arguments(c, name, rhs, work_start) {
                return result;
            }
            if let Some(id) = free_t_function(c, name, rhs) {
                return Ok(Some(id));
            }
            if let Some(id) = parametric::free_curve(c, name, rhs) {
                return Ok(Some(id));
            }
            let retry = c.checkpoint();
            if let Some(id) = free_variables::define(c, name, rhs) {
                return Ok(Some(id));
            }
            c.discard_since(retry);
            let retry = c.checkpoint();
            let lowered = with_argument_work(work_start, || {
                let call = lower_calls(c, rhs, 0, &[])?;
                define_resolved(c, name, &call).ok()?
            });
            if let Some(id) = lowered.flatten() {
                c.remember_construction_source(id, rhs);
                return Ok(Some(id));
            }
            c.discard_since(retry);
            return Err(error);
        }
        result => result,
    };
    if let Ok(Some(id)) = result.as_ref() {
        let numeric_expression = c.kind(*id).is_number()
            && crate::expr::plain_number(rhs).is_none()
            && !rhs.ends_with('°')
            && !rhs.starts_with('$')
            && split_call(rhs).is_none_or(|(name, _)| {
                !is_output_label(name)
                    || crate::expr::is_function_name(name)
                    || is_inverse_spelling(name)
            });
        let coordinate_expression = c.kind(*id) == Kind::Point
            && rhs
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .is_some_and(|parts| {
                    parts
                        .split(',')
                        .any(|arg| crate::expr::plain_number(arg.trim()).is_none())
                });
        // a complex number made by an expression (`sqrt(-64) + i`), typed
        // or saved with its exact value: the free point keeps the expression
        // as its definition, and so does a number (`1 / 2`)
        let saved = saved_definition(rhs).filter(|source| match c.kind(*id) {
            Kind::Point | Kind::Number => true,
            // A plain angle element supplies generated degree text. Only
            // an independent formula from an editor keeps its definition.
            Kind::Angle => {
                !matches!(source.trim(), "?" | "?°")
                    && !source
                        .strip_suffix('°')
                        .is_some_and(|s| s.trim().parse::<f64>().is_ok())
                    && c.input_box_number(source).is_some()
            }
            _ => false,
        });
        let complex_expression = c.kind(*id) == Kind::Point
            && !rhs.trim_start().starts_with(['(', '$'])
            && crate::expr::plain_number(rhs).is_none();
        // the image of an implicit curve keeps the line as typed: the
        // resolved line names the hidden objects of its literal arguments
        // (`Dilate(m, 2)`, not `Dilate(m, \0input9)`)
        if crate::expr::equation::implicit::is_image(c, *id) {
            c.remember_construction_source(*id, rhs);
        }
        if let Some(definition) = saved.filter(|_| c.def(*id).is_free()) {
            c.remember_construction_source(*id, definition);
        } else if c.def(*id).is_free()
            && (numeric_expression || coordinate_expression || complex_expression)
        {
            c.remember_construction_source(*id, rhs);
        }
    }
    if matches!(result, Ok(None)) && implicit_multi_output(c, resolved) {
        c.discard_since(start);
    }
    result
}

/// The number that a slider assignment such as `b = 10` or `b = 3 + 5` sets:
/// a growing command that depends on it can reveal more outputs.
pub fn slider_assignment_target(c: &Construction, line: &str) -> Option<Id> {
    let (name, rhs, _) = assignment(split_comment(line).0)?;
    slider_edit(c, name, rhs)
        .map(|(id, _)| id)
        .or_else(|| slider_assignment_value(c, name, rhs).map(|(id, _)| id))
}

/// Slider edits with no replacement definition. An independent object
/// of the other numeric class receives the new value. A dependent one
/// of the same class keeps its algorithm and gains temporary bounds.
fn slider_edit<'a>(c: &Construction, name: &str, rhs: &'a str) -> Option<(Id, Vec<&'a str>)> {
    let id = c.id(name).filter(|&id| c.kind(id).is_number())?;
    let ("Slider", args) = split_call(rhs)? else {
        return None;
    };
    let [min, max, ..] = args.as_slice() else {
        return None;
    };
    let angle = args.get(5) == Some(&"true")
        || [min, max].into_iter().any(|arg| {
            c.resolve_label(arg).map_or_else(
                || crate::expr::is_angle_expression(c, arg),
                |input| c.kind(input) == Kind::Angle,
            )
        });
    let same_kind = angle == (c.kind(id) == Kind::Angle);
    (same_kind != c.is_free_scalar(id)).then_some((id, args))
}

/// Whether the line assigns a scalar without replacing an object.
pub fn is_slider_assignment(c: &Construction, line: &str) -> bool {
    slider_assignment_target(c, line).is_some()
}

/// An assignment to a slider whose value reads no object: `AlgebraProcessor.
/// processReplace` copies the value of an independent number of the same type
/// into the slider (`GeoNumeric.set`) instead of redefining it.
pub(crate) fn slider_assignment_value(
    c: &Construction,
    name: &str,
    rhs: &str,
) -> Option<(Id, f64)> {
    let id = c.id(name).filter(|&id| c.is_free_scalar(id))?;
    let rhs = match split_call(rhs) {
        // An input box records both the value in the linked object's
        // class and the original definition. With no track the saved
        // object can be installed directly.
        Some(("$saved", _)) if !c.has_slider_bounds(id) => return None,
        Some(("$saved", args)) => *args.first()?,
        _ => rhs,
    };
    if !c.has_slider_bounds(id)
        && (c.kind(id) == Kind::Angle) == crate::expr::is_angle_expression(c, rhs)
    {
        return None;
    }
    Some((
        id,
        crate::expr::plain_number(rhs).or_else(|| crate::expr::independent_number(c, rhs))?,
    ))
}

fn implicit_multi_output(c: &Construction, rhs: &str) -> bool {
    split_call(rhs).is_some_and(|(command, args)| {
        matches!(command, "Intersect" | "Tangent")
            && args.len() == 2
            && args.iter().any(|arg| {
                c.id(arg)
                    .is_some_and(|id| c.kind(id) == Kind::ImplicitCurve)
            })
    })
}

fn define_with_list_commands(c: &mut Construction, name: &str, rhs: &str) -> Option<Option<Id>> {
    let call = resolve_list_commands(c, rhs)?;
    let output = define_resolved(c, name, &call).ok()?;
    if let Some(id) = output {
        c.remember_construction_source(id, rhs);
    }
    Some(output)
}

/// Bind a variable inside a list member as the parameter of its own
/// function. Fold members that are themselves commands need an object
/// before the outer list is parsed, just as a labelled member does.
fn embedded_fold_input(c: &mut Construction, input: &str, variables: &[&str]) -> Option<String> {
    let names = crate::expr::expression_names(input);
    if !names.iter().any(|name| {
        c.id(name).is_some_and(|id| match c.kind(id) {
            Kind::Function => true,
            Kind::List => crate::expr::foldable_functions(c, id),
            _ => false,
        })
    }) {
        return None;
    }
    if variables.contains(&"x") && names.contains(&"x") {
        // The surrounding parser already resolves calls such as g(x).
        return None;
    }
    let parameter = match variables {
        [v] if !matches!(*v, "x" | "y") && names.contains(v) => Some(*v),
        [] | [_] => ["t", "z"]
            .into_iter()
            .find(|&v| names.contains(&v) && c.id(v).is_none()),
        _ => return None,
    };
    let renamed;
    let input = if let Some(v) = parameter {
        renamed = rename_names(input, &[v], &["x".into()]).ok()?;
        &renamed
    } else {
        input
    };
    let mut lowered = parameter.is_some();
    let mut rewritten = String::new();
    if let Some(members) = split_list_literal(input) {
        let mut end = 0;
        for member in members {
            if let Some((command @ ("Sum" | "Product"), args)) = split_call(member) {
                if c.id(command).is_some() || !matches!(args.len(), 1 | 2) {
                    continue;
                }
                let at = member.as_ptr() as usize - input.as_ptr() as usize;
                rewritten.push_str(&input[end..at]);
                let label = format!("\0member{}", c.len());
                crate::expr::define_saved_argument(c, &label, member).ok()?;
                rewritten.push_str(&label);
                end = at + member.len();
            }
        }
        if end != 0 {
            rewritten.push_str(&input[end..]);
            lowered = true;
        }
    }
    let input = if rewritten.is_empty() {
        input
    } else {
        &rewritten
    };
    crate::expr::function_fold_list(c, input, lowered)
}

/// An embedded Sum or Product can accept a literal list syntactically
/// but cannot sample a mixed list as numbers. Give the list the same
/// lifetime as a labelled one, leaving the surrounding function intact.
fn embedded_function_lists(
    c: &mut Construction,
    source: &str,
    variables: &[&str],
    define: impl FnOnce(&mut Construction, &str) -> Option<Id>,
) -> Option<Id> {
    use crate::expr::lex::{tokens, Tok};
    if !(source.contains("Sum") || source.contains("Product")) {
        return None;
    }
    let tokens = tokens(source).ok()?;
    let closes = closing_brackets(&tokens)?;
    let bound = crate::bound::Bound::of_saved_text(source, false);
    let start = c.checkpoint();
    let result = with_argument_work(crate::expr::work_done(), || {
        let mut text = String::new();
        let mut end = 0;
        for (i, token) in tokens.iter().enumerate() {
            let Tok::Name {
                text: command,
                call: true,
            } = &token.tok
            else {
                continue;
            };
            if token.start < end
                || !matches!(command.as_str(), "Sum" | "Product")
                || c.id(command).is_some()
                || !matches!(tokens.get(i + 1).map(|t| &t.tok), Some(Tok::LParen))
            {
                continue;
            }
            let close = closes[i + 1];
            if close <= i + 1 || token.start == 0 && tokens[close].end == source.len() {
                continue;
            }
            if !crate::expr::reserve_work((close - i) as u64) {
                return None;
            }
            let (_, args) = split_call(&source[token.start..tokens[close].end])?;
            let ([input] | [input, _]) = args.as_slice() else {
                continue;
            };
            let input = *input;
            if !input.starts_with('{')
                && !matches!(
                    split_call(input),
                    Some(("Reverse" | "First" | "Last" | "If" | "Join" | "Take", _))
                )
            {
                continue;
            }
            let first = input.as_ptr() as usize - source.as_ptr() as usize;
            if reads_local(&bound, source, input) {
                continue;
            }
            let checkpoint = c.checkpoint();
            let Some(label) = embedded_fold_input(c, input, variables) else {
                c.discard_since(checkpoint);
                continue;
            };
            text.push_str(&source[end..first]);
            text.push_str(&label);
            end = first + input.len();
        }
        if end == 0 {
            return None;
        }
        text.push_str(&source[end..]);
        define(c, &text)
    })
    .flatten();
    if let Some(id) = result {
        c.remember_construction_source(id, source);
    } else {
        c.discard_since(start);
    }
    result
}

/// For each opening bracket the index of the one that closes it, 0 for every
/// other token. In one pass: a search from each call of `Line(Line(...))`
/// would take time with the square of the length. `None` with a bracket that
/// closes nothing.
fn closing_brackets(tokens: &[crate::expr::lex::Token]) -> Option<Vec<usize>> {
    use crate::expr::lex::Tok;
    let mut closes = vec![0; tokens.len()];
    let mut opens = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        match token.tok {
            Tok::LParen | Tok::LBrace => opens.push(index),
            Tok::RParen | Tok::RBrace => closes[opens.pop()?] = index,
            _ => (),
        }
    }
    Some(closes)
}

/// The tokens of the member of a list that is the call `at..=close` alone,
/// also as `(Focus(k))` or `+Focus(k)`: `AlgoDependentList` asks the unwrapped
/// element for the other results. `braces` tells of each bracket that is open
/// at the call whether it is a brace.
fn list_member_range(
    tokens: &[crate::expr::lex::Token],
    braces: &[bool],
    at: usize,
    close: usize,
) -> Option<(usize, usize)> {
    use crate::expr::lex::Tok;
    let (mut first, mut last, mut open) = (at, close, braces.len());
    loop {
        let before = &tokens[first.checked_sub(1)?].tok;
        match (before, &tokens.get(last + 1)?.tok) {
            (Tok::Plus, _) => first -= 1,
            (Tok::LParen, Tok::RParen) => {
                (first, last) = (first - 1, last + 1);
                open = open.checked_sub(1)?;
            }
            (Tok::LBrace | Tok::Comma, Tok::RBrace | Tok::Comma) => {
                return braces[open.checked_sub(1)?].then_some((first, last));
            }
            _ => return None,
        }
    }
}

/// Give a command written as an element of a list literal its own hidden
/// object when the expression evaluator cannot compute it in place
/// (`{s, Line(A, (0, 0))}` or `{ParseToFunction("3 * 1")}`).
fn resolve_list_commands(c: &mut Construction, rhs: &str) -> Option<String> {
    use crate::expr::lex::{tokens, Tok};
    // A single intersection in braces collects its output points.
    // Parse the equations before lexing the list as an arithmetic expression.
    let items = split_list_literal(rhs).unwrap_or_default();
    if let [item] = items.as_slice() {
        if let Some(("Intersect", args)) = split_call(item) {
            if let [left, right] = args.as_slice() {
                let mut operand = |source: &str| saved_argument(c, source, 0).ok();
                let (left, right) = (operand(left)?, operand(right)?);
                let defs = intersect::parse_multi(c, "Intersect", &[&left, &right])?;
                return analysis::hidden_points(c, defs).map(|points| format!("{{{points}}}"));
            }
        }
    }
    let inline = |item: &str| {
        item.starts_with("$functionInterval(")
            || !item.starts_with('"') && crate::expr::equation::split_equation(item).is_ok()
    };
    if items.iter().any(|&item| inline(item)) {
        let members = items
            .iter()
            .map(|&item| {
                if inline(item) {
                    saved_argument(c, item, 0).ok()
                } else {
                    Some(list_member(c, item, 0, true).unwrap_or_else(|| item.to_owned()))
                }
            })
            .collect::<Option<Vec<_>>>()?;
        return Some(format!("{{{}}}", members.join(", ")));
    }
    let tokens = tokens(rhs).ok()?;
    let closes = closing_brackets(&tokens)?;
    let bound = crate::bound::Bound::of_saved_text(rhs, false);
    let in_text = joins_text(&tokens);
    let mut result = String::new();
    let mut end = 0;
    let mut braces = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let token = &tokens[index];
        match &token.tok {
            Tok::LParen => braces.push(false),
            Tok::LBrace => braces.push(true),
            Tok::RParen | Tok::RBrace => {
                braces.pop()?;
            }
            Tok::Name { text, call: true }
                if c.id(text).is_none()
                    && index > 0
                    && matches!(
                        tokens[index - 1].tok,
                        Tok::LBrace | Tok::Comma | Tok::LParen | Tok::Plus
                    ) =>
            {
                let close = *closes.get(index + 1).filter(|&&close| close > index)?;
                let member = &rhs[token.start..tokens[close].end];
                let Some((first, last)) = list_member_range(&tokens, &braces, index, close) else {
                    // An operator after the command takes its first result only.
                    // Not deeper than `saved_argument` goes: each level tries
                    // the levels inside it.
                    let operand = braces.len() < 32
                        && braces.last() == Some(&true)
                        && matches!(tokens[index - 1].tok, Tok::LBrace | Tok::Comma)
                        && !matches!(tokens.get(close + 1)?.tok, Tok::LParen)
                        && !reads_local(&bound, rhs, member);
                    let first = operand.then(|| list_member(c, member, 0, false)).flatten();
                    if let Some(first) = first {
                        result.push_str(&rhs[end..token.start]);
                        result.push_str(&first);
                        end = tokens[close].end;
                        index = close;
                    }
                    index += 1;
                    continue;
                };
                let (from, to) = (tokens[first].start, tokens[last].end);
                let start = c.checkpoint();
                if matches!(tokens[first - 1].tok, Tok::LBrace)
                    && matches!(tokens[last + 1].tok, Tok::RBrace)
                {
                    if let Some(points) = analysis::live_inequality_vertices(c, member) {
                        result.push_str(&rhs[end..tokens[first - 1].start]);
                        result.push_str(&points);
                        end = tokens[last + 1].end;
                        index = close + 1;
                        continue;
                    }
                    c.discard_since(start.clone());
                }
                let mut results = analysis::list_points(c, member);
                if results.is_none() {
                    c.discard_since(start);
                    if !reads_local(&bound, rhs, member) {
                        results = list_member(c, member, 0, !in_text);
                    }
                }
                if let Some(results) = results {
                    result.push_str(&rhs[end..from]);
                    result.push_str(&results);
                    end = to;
                }
                index = close + 1;
                continue;
            }
            _ => (),
        }
        index += 1;
    }
    if end == 0 {
        return None;
    }
    result.push_str(&rhs[end..]);
    Some(result)
}

/// The hidden objects that stand in a list for its member `source`, a command.
/// `None` for one that the evaluator takes in place. `all`: every result of it.
fn list_member(c: &mut Construction, source: &str, depth: usize, all: bool) -> Option<String> {
    // The reference takes these too: `{Slider(1, 2)}` holds the slider.
    let refused = ["Slider", "Checkbox", "Button", "InputBox"];
    if split_call(source).is_some_and(|(command, _)| refused.contains(&command)) {
        return None;
    }
    let start = c.checkpoint();
    let results = first_result(c, source, all);
    if results.is_some() {
        return results;
    }
    let taken = crate::expr::parse_text(c, source).is_some_and(|parsed| {
        !matches!(
            parsed.tys[parsed.root as usize],
            crate::expr::Ty::Object | crate::expr::Ty::Function
        )
    });
    if taken {
        return None;
    }
    let results = lower_argument(c, source, depth, all).ok();
    if results.is_none() {
        c.discard_since(start);
    }
    results
}

/// Whether the evaluator can take `source`, a list or a command of one, with
/// only the first result of a member that has several. Read off the text: a
/// trial of each member would double the time with each list inside a list.
fn takes_several(c: &Construction, source: &str) -> bool {
    if !source.contains('{') {
        return false;
    }
    let Some(members) = split_list_literal(source) else {
        let Some((_, args)) = split_call(source) else {
            return false;
        };
        let bound = crate::bound::Bound::of_saved_text(source, false);
        return args
            .into_iter()
            .any(|arg| !reads_local(&bound, source, arg) && takes_several(c, arg));
    };
    let kind = |source: &str| c.id(source).map(|id| c.kind(id));
    members.into_iter().any(|member| {
        let member = ungroup(member.trim_start_matches(['+', ' ']));
        match split_call(member) {
            Some(("Intersect", args)) => {
                let line = |arg| matches!(kind(arg), Some(Kind::Line | Kind::Ray | Kind::Segment));
                !args.into_iter().all(line)
            }
            Some(("Angle" | "Vertex", args)) => {
                matches!(args.as_slice(), [arg] if kind(arg).is_none_or(|kind| {
                    !matches!(kind, Kind::Point | Kind::Vector | Kind::Number | Kind::Angle)
                }))
            }
            _ => false,
        }
    })
}

/// `AlgoDependentList.compute`: of several results of a member of a list the
/// first, also an undefined one, and the defined others.
/// Both lines of nested tangents stay in the expression. Its evaluation
/// decides each time whether to include the second line.
// shortcut: other results are counted once, when the list is made.
fn list_results(c: &Construction, labels: &str) -> String {
    let defined = |label: &str| {
        c.id(label)
            .is_some_and(|id| c.stored_value(id).is_defined() || c.is_nested_second_tangent(id))
    };
    let mut kept = Vec::new();
    for label in labels.split(", ") {
        if kept.is_empty() || defined(label) {
            kept.push(label);
        }
    }
    kept.join(", ")
}

/// Give nested commands their own hidden object when Defined or a
/// coordinate accessor needs a construction object.
fn resolve_nested_object_arguments(
    c: &mut Construction,
    rhs: &str,
    depth: usize,
) -> Option<String> {
    use crate::expr::lex::{tokens, Tok};
    let tokens = tokens(rhs).ok()?;
    let mut closes = vec![0; tokens.len()];
    let mut opens = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        match token.tok {
            Tok::LParen => opens.push(index),
            Tok::RParen => closes[opens.pop()?] = index,
            _ => (),
        }
    }
    let mut result = String::new();
    let mut end = 0;
    let scoped = split_call(rhs).is_some_and(|(command, _)| {
        matches!(command, "Sequence" | "Zip" | "Iteration" | "IterationList")
    });
    for (index, token) in tokens.iter().enumerate() {
        let Tok::Name { text, call: true } = &token.tok else {
            continue;
        };
        if token.start < end || c.id(text).is_some() {
            continue;
        }
        let close = *closes.get(index + 1)?;
        if close <= index + 1 {
            continue;
        }
        let start = tokens[index + 1].end;
        let stop = tokens[close].start;
        if is_integral(text) {
            if scoped {
                // The walk binds local variables before lowering the body.
                continue;
            }
            let stop = tokens[close].end;
            if token.start == 0 && stop == rhs.len() {
                continue;
            }
            let source = &rhs[token.start..stop];
            let (_, args) = split_call(source)?;
            if args.len() < 3 {
                continue;
            }
            let hidden = saved_argument(c, source, depth + 1).ok()?;
            if !c.id(&hidden).is_some_and(|id| c.kind(id).is_number()) {
                return None;
            }
            result.push_str(&rhs[end..token.start]);
            result.push_str(&hidden);
            end = stop;
            continue;
        }
        if !matches!(
            text.as_str(),
            "Defined" | "IsDefined" | "x" | "y" | "FormulaText" | "LaTeX"
        ) {
            continue;
        }
        let arg = ungroup(rhs[start..stop].trim());
        let Some((command, _)) = split_call(arg) else {
            continue;
        };
        if matches!(text.as_str(), "FormulaText" | "LaTeX") && command != "Simplify" {
            continue;
        }
        let hidden = if analysis::is_analysis(command) {
            // Command.evaluate returns the first object for a scalar
            // accessor, whereas a surrounding list takes all the slots.
            analysis::first_point(c, arg)?
        } else {
            if matches!(text.as_str(), "x" | "y") && !matches!(command, "Point" | "Intersect") {
                continue;
            }
            saved_argument(c, arg, depth + 1).ok()?
        };
        result.push_str(&rhs[end..start]);
        result.push_str(&hidden);
        end = stop;
    }
    if end == 0 {
        return None;
    }
    result.push_str(&rhs[end..]);
    Some(result)
}

/// Whether the tokens are a text that joins others (`"a" + {Focus(k)}`), which
/// writes a list with the first result of each member.
fn joins_text(tokens: &[crate::expr::lex::Token]) -> bool {
    use crate::expr::lex::Tok;
    let mut depth = 0;
    tokens.iter().any(|token| {
        match token.tok {
            Tok::LParen | Tok::LBrace => depth += 1,
            Tok::RParen | Tok::RBrace => depth -= 1,
            _ => (),
        }
        depth == 0 && matches!(token.tok, Tok::Text(_))
    })
}

/// `Command.evaluate`: puts hidden objects in the place of the calls in a
/// formula or a text that the evaluator of expressions does not take
/// (`Area(Polygon(A, B, C)) / 2`, `"d " + Line(A, B)`). `None` without one.
/// `variables` are those of the function whose body `source` is.
fn lower_calls(
    c: &mut Construction,
    source: &str,
    depth: usize,
    variables: &[&str],
) -> Option<String> {
    use crate::expr::lex::{tokens, Tok};
    let tokens = tokens(source).ok()?;
    let closes = closing_brackets(&tokens)?;
    let bound = crate::bound::Bound::of_saved_text(source, false);
    // The value of a function reads no lists.
    let names = |name: &str| {
        let mut toks = tokens.iter().map(|token| &token.tok);
        toks.any(|tok| matches!(tok, Tok::Name { text, call: false } if text == name))
    };
    let body = !variables.is_empty() || names("x") || names("y");
    // `f + Determinant(M)` is a function too.
    let reads_no_list = body
        || tokens.iter().any(|token| {
            matches!(&token.tok, Tok::Name { text, call: false }
                if c.id(text).is_some_and(|id| c.kind(id) == Kind::Function))
        });
    // A command has a function in the place of `x` (`Derivative(x^3) + 1`);
    // another variable has no meaning in it.
    let names_variable = |call: &str| {
        crate::bound::Bound::of_saved_text(call, false)
            .free_tokens()
            .any(|name| !matches!(name, "x" | "y") && variables.contains(&name))
    };
    let in_text = joins_text(&tokens);
    let mut result = String::new();
    let mut in_list = Vec::new();
    let (mut end, mut index, mut failed) = (0, 0, 0);
    while index < tokens.len() {
        let at = index;
        match tokens[at].tok {
            Tok::LParen => in_list.push(false),
            Tok::LBrace => in_list.push(true),
            Tok::RParen | Tok::RBrace => _ = in_list.pop(),
            _ => (),
        }
        index += 1;
        let Tok::Name { text, call: true } = &tokens[at].tok else {
            continue;
        };
        let object = c.id(text);
        if object.is_some_and(|id| !body || c.kind(id) != Kind::List)
            || crate::expr::is_function_name(text)
                && !(reads_no_list && is_command_name(text) || is_integral(text))
        {
            continue;
        }
        let close = *closes.get(at + 1).filter(|&&close| close > at)?;
        let start = tokens[at].start;
        let call = &source[start..tokens[close].end];
        if reads_local(&bound, source, call) || names_variable(call) || call == source {
            continue;
        }
        let before = at.checked_sub(1).map(|i| &tokens[i].tok);
        let after = tokens.get(close + 1).map(|token| &token.tok);
        // A list takes all results of a command.
        let member = list_member_range(&tokens, &in_list, at, close);
        if !crate::expr::reserve_work(tokens.len() as u64) {
            return None;
        }
        // The evaluator takes `Segment(A, B)` and `Midpoint(A, B)` alone, but
        // not in `Segment(A, B) / 2` and `Midpoint(A, B) ∈ g`.
        let taken = || {
            crate::expr::parse_text(c, call).is_some_and(|parsed| {
                !matches!(parsed.tys[parsed.root as usize], crate::expr::Ty::Object)
                    && !(reads_no_list && crate::expr::reads_other_list(&parsed))
            })
        };
        let tested = [before, after].contains(&Some(&Tok::Element));
        if let Some((first, last)) = member {
            if let Some(results) = list_member(c, call, depth + 1, !in_text) {
                result.push_str(&source[end..tokens[first].start]);
                result.push_str(&results);
                end = tokens[last].end;
            }
            index = close + 1;
            continue;
        }
        if !tested && taken() {
            index = close + 1;
            continue;
        }
        match saved_argument(c, call, depth + 1) {
            Ok(label) => {
                result.push_str(&source[end..start]);
                result.push_str(&label);
                if body && !in_text && c.id(&label).is_some_and(|id| c.kind(id) == Kind::Function) {
                    let variable = match variables {
                        [variable] => variable,
                        [] if !names("y") => "x",
                        _ => return None,
                    };
                    result.push_str(&format!("({variable})"));
                }
                // `Derivative(f)(2)` is a product.
                if matches!(after, Some(Tok::LParen)) {
                    result.push_str(" * ");
                }
                end = tokens[close].end;
                index = close + 1;
            }
            // Entered at the outer level only, or the time doubles with each
            // command inside a command.
            Err(_) if depth == 0 && failed < 32 => failed += 1,
            Err(_) => return None,
        }
    }
    if end == 0 {
        return None;
    }
    result.push_str(&source[end..]);
    Some(result)
}

/// Whether `part` of `source` names the variable of a command around it
/// (`Sequence(k + 1, k, 1, 3)`): no object of the construction then.
fn reads_local(bound: &crate::bound::Bound, source: &str, part: &str) -> bool {
    let at = part.as_ptr() as usize - source.as_ptr() as usize;
    !bound.is_empty()
        && crate::expr::expression_names(part)
            .into_iter()
            .any(|name| bound.binds(name, at))
}

fn is_integral(command: &str) -> bool {
    matches!(command, "Integral" | "NIntegral" | "IntegralBetween")
}

/// Whether `source` has a call of a command.
fn has_command(c: &Construction, source: &str) -> bool {
    use crate::expr::lex::{tokens, Tok};
    tokens(source).is_ok_and(|tokens| {
        tokens.iter().any(|token| {
            matches!(&token.tok, Tok::Name { text, call: true }
                if c.id(text).is_none() && !crate::expr::is_function_name(text))
        })
    })
}

/// `CommandProcessor.resArgs`: every operand that names no object is
/// evaluated to an anonymous object before the command checks the kinds
/// (`Segment(A + A, (2, 2))`, `Circle(A, a + b)`, `Polygon(A, B, n + 1)`).
/// A definition that failed as typed gets this second chance. `None` when
/// an operand is no expression: the caller's own error stands then. An
/// error of the command names the operands as written.
fn define_from_arguments(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    work_start: u64,
) -> Option<Result<Option<Id>, String>> {
    // This retry only replaces arguments with labels. It cannot turn a
    // unary Line into a two-argument command. Count top-level arguments
    // before retrying deeply nested inputs or reporting an inner comma.
    if rhs.starts_with("Line") && c.id("Line").is_none() {
        if let Some(("Line", args)) = split_call(rhs) {
            if args.len() != 2 {
                return Some(Err(format!(
                    "`Line` does not take {} argument(s)",
                    args.len()
                )));
            }
        }
    }
    let from = c.len();
    let before = c.checkpoint();
    let retried = with_argument_work(work_start, || {
        let (call, operands) = match evaluate_arguments(c, rhs, 0) {
            Ok(Some(evaluated)) => evaluated,
            failed => {
                c.discard_since(before);
                return nested_error(c, failed, rhs).map(Err);
            }
        };
        let defined = match define_geometry(c, name, &call) {
            Err(error) if split_call(&call).is_some_and(|(command, _)| is_integral(command)) => {
                crate::algo::calculus::exec(c, name, &call).unwrap_or(Err(error))
            }
            // `IndexOf(Circle(A, 2), {c, d})`: a command of the expressions
            // reads the anonymous objects
            Err(error)
                if transforms_list(c, &call)
                    || finds_object(&call)
                    || operands.iter().any(|(label, _)| {
                        c.id(label).is_some_and(|id| {
                            matches!(c.def(id), Def::Walk(_))
                                || crate::expr::is_function_list(c, id)
                        })
                    }) =>
            {
                crate::expr::define(c, name, &call, false).map_or(Err(error), |id| Ok(Some(id)))
            }
            defined => defined,
        };
        match defined {
            Ok(Some(id)) => {
                remember_outputs(c, from, rhs);
                Some(Ok(Some(id)))
            }
            Ok(None) => {
                c.discard_since(before);
                None
            }
            Err(error) => {
                c.discard_since(before);
                // The geometry parsers do not know the command: its verdict
                // says nothing about the operands, so the error as typed
                // stands.
                (!unknown_command(&error)).then_some(Err(name_operands(&error, &operands)))
            }
        }
    });
    retried.flatten()
}

/// Resolve whole curve commands in literal Zip sources before parsing the
/// local expression. The parameter belongs to the curve, not to the Zip.
/// One failed coordinate, source or application rolls back all helpers.
fn zip_with_curves(
    c: &mut Construction,
    name: &str,
    rhs: &str,
    work_start: u64,
) -> Option<Result<Id, String>> {
    if !rhs.contains("Curve") {
        return None;
    }
    let ("Zip", args) = split_call(rhs)? else {
        return None;
    };
    let mut replacements = Vec::new();
    for (index, arg) in args.iter().enumerate().skip(2).step_by(2) {
        let Some(items) = split_list_literal(arg) else {
            continue;
        };
        if items
            .iter()
            .any(|item| matches!(split_call(item), Some(("Curve" | "CurveCartesian", _))))
        {
            replacements.push((index, items));
        }
    }
    if replacements.is_empty() {
        return None;
    }
    let start = c.checkpoint();
    let end = crate::expr::deadline_from(work_start);
    let result = crate::expr::with_work_deadline(end, || {
        let mut sources: Vec<_> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let mut operands = Vec::new();
        for (index, items) in replacements {
            let mut list = Vec::with_capacity(items.len());
            for item in items {
                if matches!(split_call(item), Some(("Curve" | "CurveCartesian", _))) {
                    if !crate::expr::reserve_work(1) {
                        return Err("the expression is too large to evaluate".into());
                    }
                    let label = saved_argument(c, item, 0)?;
                    operands.push((label.clone(), item.to_owned()));
                    list.push(label);
                } else {
                    list.push(item.to_owned());
                }
            }
            sources[index] = format!("{{{}}}", list.join(", "));
        }
        let call = format!("Zip({})", sources.join(", "));
        crate::expr::define(c, name, &call, is_vector_label(name))
            .map_err(|error| name_operands(&error, &operands))
    });
    match &result {
        Ok(id) => c.remember_construction_source(*id, rhs),
        Err(_) => c.discard_since(start),
    }
    Some(result)
}

/// `Sequence(expression, k, from, to[, step])` and `Zip(expression, k,
/// list, ...)` of an expression that makes a geometric object by a command
/// (`AlgoSequence`, `AlgoZip`): every variable becomes a hidden free object
/// that the expression, a hidden object too, reads in its place (see
/// [`crate::algo::walk`]). `None` when `rhs` is no such call.
fn define_walk(
    c: &mut Construction,
    name: Option<&str>,
    rhs: &str,
    depth: usize,
) -> Option<Result<Id, String>> {
    let (command, args) = split_call(rhs)?;
    if matches!(command, "IterationList" | "Iteration") && args.len() >= 4 {
        return define_iteration_walk(c, name, rhs, command == "IterationList", &args, depth);
    }
    let zip = match command {
        "Sequence" if (4..=5).contains(&args.len()) => false,
        "Zip" if args.len() >= 3 && args.len() % 2 == 1 => true,
        _ => return None,
    };
    if split_call(args[0]).is_none() && !has_command(c, args[0]) {
        return None;
    }
    let names: Vec<&str> = args[1..].iter().step_by(2).copied().collect();
    let names = if zip { names } else { names[..1].to_vec() };
    let plain = |n: &str| {
        crate::expr::lex::tokens(n).is_ok_and(|t| {
            matches!(t.as_slice(), [token] if matches!(&token.tok,
                crate::expr::lex::Tok::Name { text, call: false } if text == n))
        })
    };
    if !names.iter().all(|n| plain(n)) {
        return None;
    }
    let start = c.checkpoint();
    let result = (|| {
        let label = |c: &Construction| format!("\0walk{}", c.len());
        let object = |c: &mut Construction, source: &str| -> Result<Id, String> {
            let label = saved_argument(c, source, depth + 1)?;
            c.id(&label)
                .ok_or_else(|| format!("unknown object `{source}`"))
        };
        let mut ids = vec![Id(0)];
        let mut hidden = Vec::new();
        if zip {
            for pair in args[1..].chunks(2) {
                let list = object(c, pair[1])?;
                let first = c.elements(list).and_then(|l| l.get(0));
                let def = match first {
                    Some(crate::expr::Element::Value(Kind::Point, Value::Point { x, y })) => {
                        Def::FreePoint { x, y }
                    }
                    Some(crate::expr::Element::Value(_, Value::Number(v))) => Def::Number(v),
                    _ => Def::Number(f64::NAN),
                };
                let var = c.add(&label(c), def).map_err(|e| e.to_string())?;
                hidden.push(c.label(var).to_owned());
                ids.extend([var, list]);
            }
        } else {
            let bounds: Vec<Id> = args[2..]
                .iter()
                .map(|&a| object(c, a))
                .collect::<Result<_, _>>()?;
            let from = c.number(bounds[0]).unwrap_or(f64::NAN);
            let var = c
                .add(&label(c), Def::Number(from))
                .map_err(|e| e.to_string())?;
            hidden.push(c.label(var).to_owned());
            ids.push(var);
            ids.extend(bounds);
        }
        let expression = rename_names(args[0], &names, &hidden)?;
        ids[0] = object(c, &expression)?;
        let list = c.store_list(&ids).map_err(|e| e.to_string())?;
        let def = Def::Walk(crate::algo::walk::WalkDef {
            zip,
            iteration: None,
            args: list,
        });
        let anonymous = format!("\0arg{}", c.len());
        let id = c
            .add(name.unwrap_or(&anonymous), def)
            .map_err(|e| e.to_string())?;
        c.remember_construction_source(id, rhs);
        Ok(id)
    })();
    if result.is_err() {
        c.discard_since(start);
    }
    Some(result)
}

/// `IterationList(expression, var, ..., seeds, n)` and `Iteration(...)` of
/// an expression that makes an object by a command (`AlgoIterationList`,
/// `AlgoIteration`): every local variable becomes a hidden copy of a seed
/// that the expression, a hidden object too, reads in its place. The
/// result of `Iteration` is the last value of such a walk.
fn define_iteration_walk(
    c: &mut Construction,
    name: Option<&str>,
    rhs: &str,
    collect: bool,
    args: &[&str],
    depth: usize,
) -> Option<Result<Id, String>> {
    if split_call(args[0]).is_none() && !has_command(c, args[0]) {
        return None;
    }
    let names = &args[1..args.len() - 2];
    let plain = |n: &str| {
        crate::expr::lex::tokens(n).is_ok_and(|t| {
            matches!(t.as_slice(), [token] if matches!(&token.tok,
                crate::expr::lex::Tok::Name { text, call: false } if text == n))
        })
    };
    if !names.iter().all(|n| plain(n)) || names.len() > crate::expr::parse::MAX_DEPTH as usize {
        return None;
    }
    let start = c.checkpoint();
    let result = (|| {
        let object = |c: &mut Construction, source: &str| -> Result<Id, String> {
            let label = saved_argument(c, source, depth + 1)?;
            c.id(&label)
                .ok_or_else(|| format!("unknown object `{source}`"))
        };
        // the seeds may be a list of objects written in place
        let seeds = match object(c, args[args.len() - 2]) {
            Ok(id) => id,
            Err(_) => {
                let label = format!("\0iteration{}", c.len());
                define_after_label(c, &label, args[args.len() - 2])?
                    .ok_or_else(|| format!("unknown object `{}`", args[args.len() - 2]))?
            }
        };
        let seeds_label = c.label(seeds).to_owned();
        let mut ids = vec![Id(0)];
        let mut hidden = Vec::new();
        for j in 0..names.len() {
            // the variable starts as a copy of a seed and takes its kind
            let start = c.checkpoint();
            let mut var = object(c, &format!("Element({seeds_label}, {})", j + 1))?;
            if c.kind(var) == Kind::Number {
                // An expression has its last result next to the value, which
                // the walk does not set.
                let value = c.number(var).unwrap_or(f64::NAN);
                c.discard_since(start);
                let label = format!("\0walk{}", c.len());
                var = c
                    .add(&label, Def::Number(value))
                    .map_err(|e| e.to_string())?;
            }
            hidden.push(c.label(var).to_owned());
            ids.push(var);
        }
        let expression = rename_names(args[0], names, &hidden)?;
        ids[0] = match object(c, &expression) {
            Ok(id) => id,
            // a second try of a formula would double the time with each
            // iteration inside an iteration
            Err(error) if !split_call(&expression).is_some_and(|(name, _)| is_identifier(name)) => {
                return Err(error);
            }
            // a hidden object of its own, as a typed command is; its label
            // must not be one the command gives its own hidden inputs
            Err(error) => {
                let label = format!("\0iteration{}", c.len());
                define_after_label(c, &label, &expression)
                    .ok()
                    .flatten()
                    .ok_or(error)?
            }
        };
        let count = object(c, args[args.len() - 1])?;
        ids.extend([seeds, count]);
        let list = c.store_list(&ids).map_err(|e| e.to_string())?;
        let iteration = if collect {
            crate::algo::walk::Iteration::List
        } else {
            crate::algo::walk::Iteration::Last
        };
        let def = Def::Walk(crate::algo::walk::WalkDef {
            zip: false,
            iteration: Some(iteration),
            args: list,
        });
        let anonymous = format!("\0arg{}", c.len());
        let walk_name = if collect { name } else { None };
        let walk = c
            .add(walk_name.unwrap_or(&anonymous), def)
            .map_err(|e| e.to_string())?;
        let id = if collect {
            walk
        } else {
            let walk_label = c.label(walk).to_owned();
            let last = format!("Element({walk_label}, Length({walk_label}))");
            match name {
                Some(name) => define_after_label(c, name, &last)?
                    .ok_or_else(|| format!("unknown object `{rhs}`"))?,
                None => object(c, &last)?,
            }
        };
        c.remember_construction_source(id, rhs);
        Ok(id)
    })();
    if result.is_err() {
        c.discard_since(start);
    }
    Some(result)
}

/// `source` with every name of `names` that is no call replaced by the
/// label in the same place of `labels`.
fn rename_names(source: &str, names: &[&str], labels: &[String]) -> Result<String, String> {
    use crate::expr::lex::{tokens, Tok};
    let mut out = String::new();
    let mut end = 0;
    for token in tokens(source)? {
        let Tok::Name { text, call: false } = &token.tok else {
            continue;
        };
        if let Some(k) = names.iter().position(|n| n == text) {
            out.push_str(&source[end..token.start]);
            out.push_str(&labels[k]);
            end = token.end;
        }
    }
    out.push_str(&source[end..]);
    Ok(out)
}

/// Whether `call` looks an object up in a list (`IndexOf`).
fn finds_object(call: &str) -> bool {
    split_call(call).is_some_and(|(command, _)| command == "IndexOf")
}

/// Whether `call` transforms a list: an expression, which the geometry
/// commands refuse.
fn transforms_list(c: &Construction, call: &str) -> bool {
    split_call(call).is_some_and(|(command, args)| {
        matches!(
            command,
            "Translate" | "Rotate" | "Mirror" | "Reflect" | "Shear" | "Stretch"
        ) && args
            .first()
            .and_then(|arg| c.id(arg))
            .is_some_and(|id| c.kind(id) == Kind::List)
    })
}

/// The error of operands that could not be evaluated, when a command nested
/// in one failed and the geometry commands parse `rhs`. Another failure says
/// only that the operand is no expression, and another command may read it
/// in its own way, so the error as typed stands.
fn nested_error<T>(c: &mut Construction, failed: Result<T, String>, rhs: &str) -> Option<String> {
    let error = failed.err()?;
    let (nested, _) = error.strip_prefix("nested `")?.split_once('`')?;
    if !is_identifier(nested) {
        return None;
    }
    let before = c.checkpoint();
    let typed = define_geometry(c, "\0nested", rhs);
    c.discard_since(before);
    typed
        .is_err_and(|typed| !unknown_command(&typed))
        .then_some(error)
}

/// Keeps `rhs` as the source of every labelled object made since `from`.
fn remember_outputs(c: &mut Construction, from: usize, rhs: &str) {
    // Anonymous operands normally belong to a single saved command. A
    // translated segment instead saves the two endpoint translations and
    // a new segment, exactly as with a named offset.
    if rhs.starts_with("Translate") {
        let last = c.ids_from(from).last();
        if let Some(images) = last.and_then(|id| translated_segment_sources(c, from, id, rhs)) {
            for (id, source) in images {
                c.remember_construction_source(id, &source);
            }
            return;
        }
    }
    for created in c.ids_from(from) {
        if !c.label(created).starts_with('\0') {
            c.remember_construction_source(created, rhs);
        }
    }
}

/// The three XML definitions of a translated segment. All three are
/// independently deletable. A literal offset appears in both translations
/// even when it contains a random draw (Desktop saves a second copy).
pub fn translated_segment_sources(
    c: &Construction,
    from: usize,
    segment: Id,
    rhs: &str,
) -> Option<[(Id, String); 3]> {
    use crate::algo::vector::VectorDef;
    let (a, b) = c.segment_endpoints(segment)?;
    if a.index() < from
        || b.index() < from
        || [a, b].iter().any(|&id| c.label(id).starts_with('\0'))
    {
        return None;
    }
    let translation = |id| match c.def(id) {
        Def::Vector(VectorDef::Translate {
            kind: Kind::Point,
            src,
            by,
        }) => Some((src, by)),
        _ => None,
    };
    let (p, by) = translation(a)?;
    let (q, other) = translation(b)?;
    if by != other {
        return None;
    }
    let offset = if c.label(by).starts_with('\0') {
        let ("Translate", args) = split_call(rhs)? else {
            return None;
        };
        *args.get(1)?
    } else {
        c.label(by)
    };
    Some([
        (a, format!("Translate({}, {offset})", c.label(p))),
        (b, format!("Translate({}, {offset})", c.label(q))),
        (segment, format!("Segment({}, {})", c.label(a), c.label(b))),
    ])
}

/// Runs the second chance of a definition that started when
/// [`crate::expr::work_done`] was `work_start` under the allowance of that
/// definition: an exhausted one leaves nothing to try.
fn with_argument_work<T>(work_start: u64, lower: impl FnOnce() -> Option<T>) -> Option<Option<T>> {
    let end = crate::expr::deadline_from(work_start);
    (crate::expr::work_done() < end).then(|| crate::expr::with_work_deadline(end, lower))
}

/// The labels of evaluated operands with the operands as written.
type Operands = Vec<(String, String)>;

/// The call `Command(...)`, or `None` when every operand names an object.
/// Only a plain command call qualifies: not an internal form (`$saved`,
/// `$clip`) and not an expression that merely contains a call.
fn evaluate_arguments(
    c: &mut Construction,
    rhs: &str,
    depth: usize,
) -> Result<Option<(String, Operands)>, String> {
    let (command, args) = split_call(rhs).ok_or_else(|| format!("cannot understand `{rhs}`"))?;
    if !is_identifier(command) || command.starts_with('$') {
        return Ok(None);
    }
    let bound = crate::bound::Bound::of_saved_text(rhs, false);
    let mut call = String::with_capacity(rhs.len() + 8);
    let mut operands = Vec::new();
    call.push_str(command);
    call.push('(');
    for (index, arg) in args.iter().enumerate() {
        if index > 0 {
            call.push_str(", ");
        }
        if c.id(arg).is_some() {
            call.push_str(arg);
            continue;
        }
        if reads_local(&bound, rhs, arg) {
            return Ok(None);
        }
        let label = saved_argument(c, arg, depth)?;
        operands.push((label.clone(), arg.to_string()));
        call.push_str(&label);
    }
    call.push(')');
    Ok((!operands.is_empty()).then_some((call, operands)))
}

/// The error of a command whose operands were evaluated, with the labels
/// of the anonymous objects replaced by the operands as written.
fn name_operands(error: &str, operands: &[(String, String)]) -> String {
    // the last one first: `arg1` is a prefix of `arg10`
    operands
        .iter()
        .rev()
        .filter(|(label, _)| label.starts_with('\0'))
        .fold(error.to_owned(), |error, (label, source)| {
            error.replace(label.as_str(), source)
        })
}

/// Whether the error is `parse_def`'s for a command no group handles.
fn unknown_command(error: &str) -> bool {
    error.strip_prefix("unknown command `").is_some_and(|rest| {
        rest.strip_suffix('`')
            .is_some_and(|name| !name.contains('`'))
    })
}

/// Marks inline geometry for the same lowering used by saved definitions.
fn inline_arguments(c: &Construction, rhs: &str) -> Option<String> {
    let (command, args) = split_call(rhs)?;
    let conic_reader = ConicPartDef::reader_name(command);
    if conic_reader.is_some() && c.id(command).is_some() {
        return None;
    }
    let line_pair = command == "Line" && args.len() == 2;
    let equations = line_pair
        || conic_reader.is_some()
        || matches!(
            command,
            "Coefficients"
                | "OsculatingCircle"
                | "Reflect"
                | "Intersect"
                | "IntersectPath"
                | "IntersectionPaths"
                | "AngularBisector"
                | "AngleBisector"
                | "Arc"
                | "Sector"
                | "Area"
                | "AreConcurrent"
                | "AreParallel"
                | "ArePerpendicular"
                | "Center"
                | "Circumference"
                | "ConjugateDiameter"
                | "Diameter"
                | "Direction"
                | "Defined"
                | "IsDefined"
                | "IsTangent"
                | "Point"
                | "Radius"
                | "Slope"
                | "OrthogonalVector"
                | "PerpendicularVector"
                | "UnitOrthogonalVector"
                | "UnitPerpendicularVector"
                | "UnitVector"
                | "Tangent"
        );
    let point_arguments = line_pair
        || matches!(
            command,
            "Circle"
                | "Segment"
                | "Polygon"
                | "PolyLine"
                | "Arc"
                | "Sector"
                | "CircleArc"
                | "CircularArc"
                | "CircleSector"
                | "CircularSector"
                | "Tangent"
        )
        || (command == "ClosestPoint"
            && args.len() == 2
            && args.iter().any(|arg| c.id(arg).is_some()));
    let constant_intersection = command == "Intersect"
        && args.len() >= 2
        && args[..2]
            .iter()
            .any(|arg| c.id(arg).is_some_and(|id| c.kind(id) == Kind::Function));
    let mut rewritten = false;
    let args = args
        .iter()
        .enumerate()
        .map(|(index, &arg)| {
            let distribution_segment = matches!(
                command,
                "Normal"
                    | "InverseNormal"
                    | "Exponential"
                    | "InverseExponential"
                    | "Cauchy"
                    | "InverseCauchy"
                    | "Logistic"
                    | "InverseLogistic"
                    | "LogNormal"
                    | "InverseLogNormal"
                    | "Weibull"
                    | "InverseWeibull"
                    | "Gamma"
                    | "InverseGamma"
                    | "ChiSquared"
                    | "InverseChiSquared"
                    | "Erlang"
                    | "TDistribution"
                    | "InverseTDistribution"
                    | "FDistribution"
                    | "InverseFDistribution"
            ) && split_call(arg).is_some_and(|(name, args)| {
                name == "Segment" && args.iter().any(|point| point.starts_with('('))
            });
            let inline = c.id(arg).is_none()
                && !arg.starts_with("$arg(")
                && (constant_intersection && index < 2 && crate::expr::plain_number(arg).is_some()
                    || equations && crate::expr::equation::split_equation(arg).is_ok()
                    || point_arguments && arg.starts_with('(')
                    || command == crate::algo::attach::NAME
                        // The stroke reader needs the raw triplets, including NaN breaks.
                        && !arg.starts_with("$penStroke(")
                        && !arg.starts_with("$penStrokeRaw(")
                        && (arg.starts_with('(') || split_call(arg).is_some())
                    || distribution_segment
                    || conic_reader.is_some() && split_call(arg).is_some()
                    || matches!(
                        (command, split_call(arg).map(|(name, _)| name)),
                        ("PathParameter", Some("Point"))
                            | ("Centroid", Some("Polygon"))
                            | ("Append" | "Insert", Some("Polygon"))
                            | ("Reflect" | "Mirror", Some("Polygon"))
                            | ("Intersect", Some("Line"))
                            // a polygon built inside a clip of two polygons
                            | (
                                "IntersectPath"
                                    | "IntersectionPaths"
                                    | "IntersectRegion"
                                    | "Difference"
                                    | "Union",
                                Some("Polygon")
                            )
                    ));
            if inline {
                rewritten = true;
                format!("$arg({arg})")
            } else {
                arg.to_owned()
            }
        })
        .collect::<Vec<_>>();
    rewritten.then(|| format!("{command}({})", args.join(", ")))
}

/// Lowers an imported argument within its owning definition. Each temporary
/// object is anonymous and shares the lifetime of that definition's replay.
fn with_saved_arguments(
    c: &mut Construction,
    rhs: &str,
    run: impl FnOnce(&mut Construction, &str) -> Result<Option<Id>, String>,
) -> Option<Result<Option<Id>, String>> {
    if !rhs.contains("$arg(") && !rhs.contains("Maximize") && !rhs.contains("Minimize") {
        return None;
    }
    let clip = saved_path_clip(rhs);
    let rhs = clip.unwrap_or(rhs);
    let (command, args) = split_call(rhs)?;
    let sources: Vec<_> = args
        .iter()
        .map(|&arg| {
            arg.strip_prefix("$arg(")
                .and_then(|s| s.strip_suffix(')'))
                .map(str::trim)
                .or_else(|| {
                    arg.split_once('(')
                        .is_some_and(|(name, _)| {
                            matches!(name.trim(), "Maximize" | "Minimize")
                                && call_closes_at_end(arg, name.len())
                        })
                        .then_some(arg)
                })
        })
        .collect();
    if sources.iter().all(Option::is_none) {
        return None;
    }
    let before = c.len();
    let start = c.checkpoint();
    let mut implicit = false;
    let result = (|| {
        let args = args
            .iter()
            .zip(sources)
            .map(|(&arg, source)| match source {
                Some(source) => saved_argument(c, source, 0),
                None => Ok(arg.to_owned()),
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut call = format!("{command}({})", args.join(", "));
        if clip.is_some() {
            call = format!("$clip({call})");
        }
        implicit = implicit_multi_output(c, &call);
        run(c, &call)
    })();
    if result.is_err() || (matches!(result, Ok(None)) && implicit) {
        c.discard_since(start);
    } else {
        let source = saved::command_with_inline_arguments(rhs).map(|(source, _)| source);
        for index in before..c.len() {
            let id = Id(index);
            if !c.label(id).starts_with('\0') {
                c.remember_construction_source(id, source.as_deref().unwrap_or(rhs));
            }
        }
    }
    Some(result)
}

/// The label of the anonymous object `source` evaluates to, or of the
/// object it names. Nothing stays behind when it cannot be evaluated.
pub(crate) fn saved_argument(
    c: &mut Construction,
    source: &str,
    depth: usize,
) -> Result<String, String> {
    if depth >= 32 {
        return Err("nested command inputs are too deep".into());
    }
    if let Some(id) = c.resolve_label(source) {
        return Ok(c.label(id).to_owned());
    }
    let start = c.checkpoint();
    let result = lower_argument(c, source, depth, false);
    if result.is_err() {
        c.discard_since(start);
    }
    result
}

/// `all`: the results that a list takes, not only the first.
fn lower_argument(
    c: &mut Construction,
    source: &str,
    depth: usize,
    all: bool,
) -> Result<String, String> {
    let start = c.checkpoint();
    crate::spreadsheet::prepare(c, source, None)?;
    let label = format!("\0arg{}", c.len());
    if let Some(items) = split_list_literal(source) {
        if let [member] = items.as_slice() {
            if let Some(list) = analysis::live_inequality_vertices(c, member) {
                return Ok(list);
            }
        }
    }
    // Split X=(...) as an inline equation before split_call can take
    // everything preceding the opening parenthesis as a command name.
    if source.starts_with('X')
        && crate::expr::equation::split_equation(source).is_ok_and(|(lhs, _)| lhs.trim() == "X")
    {
        return crate::expr::equation::define(c, &label, source).map(|_| label);
    }
    // `x^2 + y^2 = y(P)` is an equation that ends with a call.
    let call = split_call(source)
        .filter(|(command, _)| !crate::expr::equation::has_equation_separator(command));
    if frozen_command(source).is_some() {
        return define_frozen(c, &label, source).map(|_| label);
    }
    if let Some(("Curve" | "CurveCartesian", args)) = &call {
        // The parameter is local to the curve. Resolving each argument on
        // its own would read it as an object in the construction.
        let label = format!("\0curve{}", c.len());
        return define_cartesian_curve(c, &label, args).map(|_| label);
    }
    if matches!(call.as_ref(), Some(("Function" | "$functionInterval", _))) {
        // The command can make hidden objects with names of this kind itself.
        let label = format!("\0function{}", c.len());
        return analysis::exec(c, &label, source)
            .ok_or("invalid Function argument")?
            .map(|_| label);
    }
    if matches!(
        call.as_ref(),
        Some((command, args)) if is_integral(command) && args.len() >= 3
    ) {
        let integral = |c: &mut Construction, source: &str| -> Result<String, String> {
            let label = format!("\0arg{}", c.len());
            crate::algo::calculus::exec(c, &label, source)
                .ok_or("invalid integral arguments")?
                .and_then(|id| id.map(|_| label).ok_or("the integral has no output".into()))
        };
        let lowered = resolve_geometry_arguments(c, source);
        return integral(c, lowered.as_deref().unwrap_or(source)).or_else(|error| {
            c.discard_since(start);
            let Ok(Some((call, _))) = evaluate_arguments(c, source, depth + 1) else {
                return Err(error);
            };
            integral(c, &call)
        });
    }
    if let Some(("Polygon", args)) = &call {
        // An intersection at the first vertex may itself allocate argN
        // before the polygon is inserted.
        let label = format!("\0polygon{}", c.len());
        return inline_polygon(c, &label, args, depth).map(|_| label);
    }
    if let Some(("Vector", args)) = &call {
        if let [arg] = args.as_slice() {
            if c.id(arg).is_some_and(|id| c.kind(id) == Kind::Vector) {
                return Ok((*arg).to_owned());
            }
        }
    }
    if call.is_some() {
        if let Ok(def) = parse_def(c, source) {
            if c.add(&label, def).is_ok() {
                return Ok(label);
            }
        }
    }
    let optimize = matches!(call.as_ref(), Some(("Maximize" | "Minimize", _)));
    let vector = matches!(call.as_ref(), Some(("Vector", _)));
    if !optimize
        && !vector
        && !takes_several(c, source)
        && crate::expr::define_saved_argument(c, &label, source).is_ok()
    {
        return Ok(label);
    }
    // At the outer level only, or the time doubles with each integral inside
    // an integral.
    if depth == 0 && source.contains("Integral") {
        let retry = c.checkpoint();
        if let Some(lowered) = resolve_nested_object_arguments(c, source, depth) {
            let label = format!("\0arg{}", c.len());
            if crate::expr::define_saved_argument(c, &label, &lowered).is_ok() {
                c.remember_construction_source(c.id(&label).expect("just defined"), source);
                return Ok(label);
            }
        }
        c.discard_since(retry);
    }
    // the walk makes hidden objects first, so its label comes last
    if let Some(walk) = define_walk(c, None, source, depth) {
        // Its operands failed once; a second try of them would double the
        // time with each walk inside a walk.
        return walk.map(|id| c.label(id).to_owned());
    }
    // `k + Area(q)` is no call of a command `k + Area`.
    let call = call.filter(|(command, _)| is_identifier(command) || command.starts_with('$'));
    let Some((command, args)) = call else {
        let equation =
            !source.starts_with('"') && crate::expr::equation::split_equation(source).is_ok();
        let error = match equation.then(|| crate::expr::equation::define(c, &label, source)) {
            Some(Ok(_)) => return Ok(label),
            Some(Err(error)) => error,
            None => format!("cannot evaluate command input `{source}`"),
        };
        // A list with members that commands make (`{Segment(A, B), ...}`).
        if let Some(items) = split_list_literal(source) {
            let members = items
                .into_iter()
                .map(|item| {
                    if let Some(id) = c.resolve_label(item) {
                        return Ok(c.label(id).to_owned());
                    }
                    let item = ungroup(item.trim_start_matches(['+', ' ']));
                    match first_result(c, item, true) {
                        Some(results) => Ok(results),
                        None => lower_argument(c, item, depth + 1, true),
                    }
                })
                .collect::<Result<Vec<_>, _>>()?;
            let label = format!("\0arg{}", c.len());
            let list = format!("{{{}}}", members.join(", "));
            return crate::expr::define_saved_argument(c, &label, &list).map(|_| label);
        }
        c.discard_since(start);
        let lowered = lower_calls(c, source, depth.max(1), &[]).ok_or(error)?;
        let label = format!("\0arg{}", c.len());
        let id = if equation {
            crate::expr::equation::define(c, &label, &lowered)?
        } else {
            crate::expr::define_saved_argument(c, &label, &lowered)?
        };
        c.remember_construction_source(id, source);
        return Ok(label);
    };
    let bound = crate::bound::Bound::of_saved_text(source, false);
    let mut sources = Vec::new();
    let args = args
        .into_iter()
        .map(|arg| -> Result<String, String> {
            // `CmdPenStroke` reads its points as they are written
            if arg.is_empty()
                || command == "PenStroke"
                || !optimize && crate::expr::plain_number(arg).is_some()
            {
                Ok(arg.to_owned())
            } else {
                if c.id(arg).is_none() && reads_local(&bound, source, arg) {
                    return Err(format!("cannot evaluate command input `{arg}`"));
                }
                let label = saved_argument(c, arg, depth + 1)?;
                sources.push((label.clone(), arg.to_owned()));
                Ok(label)
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    if let ("Vector", [arg]) = (command, args.as_slice()) {
        if c.id(arg).is_some_and(|id| c.kind(id) == Kind::Vector) {
            return Ok(arg.clone());
        }
    }
    let call = format!("{command}({})", args.join(", "));
    if let Some(first) = first_result(c, &call, all) {
        return Ok(first);
    }
    let first_output = c.len();
    // The command can make hidden objects with names of the kind `\0arg` itself.
    let label = format!("\0nested{first_output}");
    let id = define_after_label(c, &label, &call)
        .map_err(|error| format!("nested `{command}`: {}", name_operands(&error, &sources)))?;
    // The reference makes its copies by name and fails without one, or
    // gives another polygon.
    let ties = command == "RigidPolygon";
    // A command that numbers its results gives no object the label.
    let Some(id) = c.id(&label).or(id).filter(|_| !ties) else {
        c.discard_since(start);
        return Err(format!("nested `{command}` must produce a single object"));
    };
    // `Construction.setSuppressLabelCreation`: the other objects of the command
    // (the endpoint of `Segment(A, 3)`, the vertices of `Translate(q, v)`)
    // have no labels, now or later.
    let kind = c.kind(id);
    let (mut outputs, mut labels) = (Vec::new(), Vec::new());
    for output in (first_output..c.len()).map(Id) {
        c.clear_output_label(output);
        if !c.label(output).starts_with('\0') {
            outputs.push(output);
            labels.push(format!("\0unnamed{}", output.index()));
        }
    }
    let labels: Vec<_> = labels.iter().map(String::as_str).collect();
    c.relabel_outputs(&outputs, &labels);
    if kind == Kind::Locus {
        // The value of a locus is its command.
        c.remember_construction_source(id, source);
    }
    // `AlgoElement.hasSingleOutputType`
    if all && outputs.contains(&id) && outputs.iter().all(|&id| c.kind(id) == kind) {
        return Ok(list_results(c, &labels.join(", ")));
    }
    Ok(c.label(id).to_owned())
}

/// `Command.evaluate`: the first of the results of a command with several, also
/// when it is undefined, takes the place of the nested command; `all` gives
/// what a list takes of them. Nothing stays behind when `call` is no such
/// command.
fn first_result(c: &mut Construction, call: &str, all: bool) -> Option<String> {
    let start = c.checkpoint();
    let (command, args) = split_call(call)?;
    if let Some((polygon, outputs)) =
        crate::algo::polygon::polygon_output_source(c, command, &args).filter(|_| all)
    {
        let count = outputs.count(c, polygon) as u32;
        let defs = (0..count).map(|k| outputs.slot(polygon, k)).collect();
        return analysis::hidden_points(c, defs).map(|results| list_results(c, &results));
    }
    if all && analysis::is_analysis(command) {
        if let Some(points) = analysis::list_points(c, call) {
            return Some(points);
        }
        c.discard_since(start.clone());
    }
    let first = if !all && analysis::is_analysis(command) {
        analysis::first_point(c, call)
    } else {
        let mut defs = with_second_tangent(parse_multi(c, call)?.ok()?);
        // `AlgoElement.hasSingleOutputType`
        let several = all && defs.iter().all(|def| def.kind() == defs[0].kind());
        // The lines of a pair of tangents keep their places while dragging.
        if !several && !defs.first().is_some_and(is_tangent) {
            defs.truncate(1);
        }
        let first = format!("\0arg{}", c.len());
        let results = analysis::hidden_points(c, defs);
        results.map(|results| {
            if all {
                list_results(c, &results)
            } else {
                first
            }
        })
    };
    if first.is_none() {
        c.discard_since(start);
    }
    first
}

fn is_tangent(def: &Def) -> bool {
    crate::algo::intersect::tangent_state::TangentDef::of(*def).is_some()
}

/// The value a text or a text expression has now.
fn text_now(c: &mut Construction, text: &str) -> Result<String, String> {
    let start = c.checkpoint();
    let id = match c.id(text) {
        Some(id) => Some(id),
        None => define_resolved(c, "\0text", text)?,
    };
    let value = id.and_then(|id| c.text(id)).map(str::to_owned);
    c.discard_since(start);
    value.ok_or_else(|| format!("`{text}` is not a text"))
}

fn define_resolved(c: &mut Construction, name: &str, rhs: &str) -> Result<Option<Id>, String> {
    if let Some(result) = crate::expr::equation::implicit::exec_transform(c, name, rhs) {
        return result;
    }
    if rhs.starts_with('$') {
        if let Some((form @ ("$checkBox" | "$button" | "$inputBox"), args)) = split_call(rhs) {
            return crate::kernel::control::define(c, name, form, &args).map(Some);
        }
    }
    if rhs.starts_with("$image(") {
        return image::define(c, name, rhs).map(Some);
    }
    if frozen_command(rhs).is_some() {
        return define_frozen(c, name, rhs).map(Some);
    }
    if let Some(result) = define_saved(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = analysis::exec(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(def) = intersect::growth::parse_slot(c, rhs) {
        let (def, owner) = def?;
        if let Some(id) = intersect::growth::existing_slot(c, owner, def) {
            if intersect::growth::reclaims_slot(c, rhs) {
                c.reclaim_output_label(id, name);
                return Ok(Some(id));
            }
            return c
                .relabel_output(id, name)
                .map(|()| Some(id))
                .map_err(|e| e.to_string());
        }
        return c
            .add_output(name, def, owner)
            .map(Some)
            .map_err(|e| e.to_string());
    }
    if let Some((form @ ("$point" | "$vector"), args)) = split_call(rhs) {
        match forced_coordinates(form, &args) {
            Ok(def) => return c.add(name, def).map(Some).map_err(|e| e.to_string()),
            Err(error) if args.len() > 2 => return Err(error),
            Err(_) => {}
        }
        let open = rhs.find('(').expect("forced forms have parentheses");
        if form == "$point" {
            if let Some(result) = crate::expr::define_complex_point(c, name, &rhs[open..]) {
                return result.map(Some);
            }
        }
        return crate::expr::define_coordinates(c, name, &rhs[open..], form == "$vector").map(Some);
    }
    if let Some(result) = define_vertex_corner(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::expr::define_relation(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = crate::algo::prover::define(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = crate::expr::define_geometry_if(c, name, rhs) {
        return result.map(Some);
    }
    #[cfg(feature = "giac")]
    if let Some(result) = crate::expr::rewrite_geometry(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = crate::expr::equation::implicit::asymptote_command(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = crate::expr::equation::implicit::command(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = crate::expr::equation::define_side(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = crate::expr::division_list(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = crate::algo::discrete::exec(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = exec_polyline_flag(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::algo::charts::exec(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = crate::algo::vector::matrix::exec(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::algo::attach::exec(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::algo::polygon::exec(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::algo::general_conic::exec(c, name, rhs) {
        return result;
    }
    if let Some(result) = ConicDef::exec_interval(c, name, rhs) {
        return result;
    }
    if let Some((command @ "Tangent", args)) = split_call(rhs) {
        if let Some(defs) = crate::algo::implicit::tangent::Tangent::multi(c, command, &args) {
            return if defs.is_empty() {
                Ok(None)
            } else {
                add_outputs(c, name, defs).map(Some)
            };
        }
    }
    if let Some(result) = intersect::exec_selected(c, name, rhs) {
        return result;
    }
    if let Some(result) = define_vector_call(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::algo::calculus::exec(c, name, rhs) {
        return result;
    }
    // GeoGebra returns an already labelled angle unchanged.
    if rhs.starts_with("Angle") {
        if let Some(("Angle", args)) = split_call(rhs) {
            if let [arg] = args.as_slice() {
                if c.id(arg).is_some_and(|id| c.kind(id) == Kind::Angle) {
                    return Ok(None);
                }
            }
        }
    }
    define_expression_or_command(c, name, rhs).map(Some)
}

/// `AlgoVertexIneq` keeps a first undefined output when there are no vertices.
fn inequality_vertex_outputs(c: &Construction, source: Id) -> Result<Vec<Def>, String> {
    if crate::expr::inequality::fails(c, source) {
        return Err(INEQUALITY_FAILURE.into());
    }
    let count = crate::expr::inequality::preview_vertices(c, source)
        .len()
        .max(1);
    Ok(PointDef::inequality_slots(c, source, count))
}

/// `Vertex` and `Corner` of the objects that are neither polygons nor conics.
fn define_vertex_corner(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    if !rhs.starts_with("Vertex") && !rhs.starts_with("Corner") {
        return None;
    }
    let (command, mut args) = split_call(rhs)?;
    let func @ ("Vertex" | "Corner") = command else {
        return None;
    };
    if let Some(source) = PointDef::inequality_source(c, func, &args) {
        return Some(
            inequality_vertex_outputs(c, source)
                .and_then(|defs| add_outputs(c, name, defs))
                .map(Some),
        );
    }
    // A boolean expression becomes an unlabeled helper, which has
    // no checkbox drawable.
    let helper;
    if let [source, _] = args[..] {
        if c.id(source).is_none() {
            let label = format!("\0arg{}", c.len());
            let checkpoint = c.checkpoint();
            if crate::expr::argument_object(c, source, &label, Kind::Boolean) {
                helper = label;
                args[0] = &helper;
            } else {
                c.discard_since(checkpoint);
            }
        }
    }
    let def = PointDef::parse_image_vertex(c, &args)
        .or_else(|| PointDef::parse_segment_vertex(c, func, &args))
        .or_else(|| PointDef::parse_drawable_corner(c, &args))
        .or_else(|| crate::algo::point::parse_view_corner(c, &args))?;
    let def = match def {
        Ok(def) => def,
        Err(error) => return Some(Err(error)),
    };
    Some(
        c.add(name, Def::Point(def))
            .map(Some)
            .map_err(|e| e.to_string()),
    )
}

/// The geometry commands: what the groups in `algo` parse themselves. The
/// other commands read scoped expressions or lazy branches (`Sum`, `If`, the
/// list, function and CAS commands), whose operands must not be evaluated
/// on their own, so they are not asked here.
fn define_geometry(c: &mut Construction, name: &str, rhs: &str) -> Result<Option<Id>, String> {
    if let Some(result) = define_vertex_corner(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::algo::discrete::exec(c, name, rhs) {
        return result.map(Some);
    }
    if let Some(result) = exec_polyline_flag(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::algo::vector::matrix::exec(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::algo::polygon::exec(c, name, rhs) {
        return result;
    }
    if let Some(result) = crate::algo::general_conic::exec(c, name, rhs) {
        return result;
    }
    if let Some(result) = ConicDef::exec_interval(c, name, rhs) {
        return result;
    }
    if let Some((command @ "Tangent", args)) = split_call(rhs) {
        if let Some(defs) = crate::algo::implicit::tangent::Tangent::multi(c, command, &args) {
            return if defs.is_empty() {
                Ok(None)
            } else {
                add_outputs(c, name, defs).map(Some)
            };
        }
    }
    if let Some(result) = intersect::exec_selected(c, name, rhs) {
        return result;
    }
    if let Some(("LocusEquation" | "Envelope", _)) = split_call(rhs) {
        if let Some(result) = crate::expr::equation::implicit::command(c, name, rhs) {
            return result.map(Some);
        }
    }
    if let Some(result) = define_vector_call(c, name, rhs) {
        return result;
    }
    define(c, name, rhs).map(Some)
}

/// Internal value definitions used by the scripting journal.
pub(crate) fn frozen_command(text: &str) -> Option<&'static str> {
    ["$frozenArc", "$frozenLocus"].into_iter().find(|name| {
        text.strip_prefix(name)
            .is_some_and(|tail| tail.starts_with('('))
    })
}

/// Whether a journal value contains a frozen object with no ordinary archive definition.
pub fn has_frozen_copy(text: &str) -> bool {
    unquoted(text).any(|(i, ch)| ch == '$' && frozen_command(&text[i..]).is_some())
}

fn define_frozen(c: &mut Construction, name: &str, rhs: &str) -> Result<Id, String> {
    let (form, args) = split_call(rhs).ok_or("invalid frozen object")?;
    let values = args
        .into_iter()
        .map(parse_saved_number)
        .collect::<Result<Vec<_>, _>>()?;
    if form == "$frozenArc" {
        let arc = crate::ArcData::from_frozen(&values).ok_or("invalid frozen conic part")?;
        c.add_frozen_arc(name, arc)
            .map_err(|error| error.to_string())
    } else {
        c.add_frozen_locus(name, &values)
    }
}

fn define_saved(c: &mut Construction, name: &str, rhs: &str) -> Option<Result<Id, String>> {
    if !rhs.starts_with("$saved(")
        && !rhs.starts_with("$double(")
        && !rhs.starts_with("$pointOnPath(")
        && !rhs.starts_with("$pointInRegion(")
        && !rhs.starts_with("$homogeneousPoint(")
        && !rhs.starts_with("$slider(")
        && !rhs.starts_with("$penStroke(")
        && !rhs.starts_with("$penStrokeRaw(")
    {
        return None;
    }
    let mut parse = || {
        let (form, args) = split_call(rhs).ok_or("invalid saved definition")?;
        match (form, args.as_slice()) {
            // The file has a value but no expression. In particular,
            // replaying 0.1 must not synthesize an exact decimal.
            ("$double", [literal]) => {
                let def = if let Some(radians) = literal.strip_suffix(" rad") {
                    Def::Angle(parse_number(radians)?)
                } else {
                    let value = parse_saved_number(literal)?;
                    if !value.is_finite() {
                        return c.add_bare_number(name, value).map_err(|e| e.to_string());
                    }
                    Def::Number(value)
                };
                c.add(name, def).map_err(|e| e.to_string())
            }
            ("$slider", [value, min, max]) => c
                .add_saved_slider(
                    name,
                    parse_saved_number(value)?,
                    parse_saved_number(min)?,
                    parse_saved_number(max)?,
                )
                .map_err(|e| e.to_string()),
            ("$saved", [literal, _definition])
                if literal.starts_with("$penStroke(") || literal.starts_with("$penStrokeRaw(") =>
            {
                match split_call(literal) {
                    Some(("$penStroke", coords)) => c.add_saved_stroke(name, &coords),
                    Some(("$penStrokeRaw", coords)) => c.add_raw_saved_stroke(name, &coords),
                    _ => Err("invalid saved stroke".into()),
                }
            }
            ("$saved", ["NaN rad", _]) => {
                let id = c.add(name, Def::Angle(0.0)).map_err(|e| e.to_string())?;
                c.set_free_number(id, f64::NAN);
                Ok(id)
            }
            ("$saved", [literal, definition]) => {
                let def = if let Some(def) = parse_forced(literal) {
                    def?
                } else if let Some(radians) = literal.strip_suffix(" rad") {
                    Def::Angle(parse_number(radians)?)
                } else {
                    Def::Number(parse_number(literal)?)
                };
                let id = c.add(name, def).map_err(|e| e.to_string())?;
                if matches!(def, Def::FreePoint { .. })
                    && crate::expr::needs_point_context(c, definition)
                {
                    c.set_complex_style(id);
                }
                // the number keeps its definition (`GeoNumeric.setDefinition`)
                crate::expr::record_saved_definition(c, id, definition);
                Ok(id)
            }
            ("$homogeneousPoint", [x, y, z]) => c
                .add_saved_homogeneous_point(
                    name,
                    [parse_number(x)?, parse_number(y)?, parse_number(z)?],
                )
                .map_err(|e| e.to_string()),
            ("$penStroke", coords) => c.add_saved_stroke(name, coords),
            // The live points of a stroke of the pen (`GeoLocusStroke
            // .addSegment` at 112919f ends a short gesture with no break):
            // read as they are, without the breaks of the file reader.
            ("$penStrokeRaw", coords) => c.add_raw_saved_stroke(name, coords),
            ("$pointInRegion", [region, values @ ..]) => {
                let region = object(c, region)?;
                let state = match values {
                    [x, y] => {
                        PathState::saved_region(c, region, parse_number(x)?, parse_number(y)?)
                    }
                    [second, third, u, v] => {
                        let index = |n: &str| {
                            n.parse::<usize>()
                                .map_err(|_| "invalid polygon vertex index")
                        };
                        PathState::saved_polygon_region(
                            c,
                            region,
                            (
                                index(second)?,
                                index(third)?,
                                parse_number(u)?,
                                parse_number(v)?,
                            ),
                        )
                        .ok_or("invalid polygon region parameters")?
                    }
                    _ => return Err("invalid saved region point".into()),
                };
                c.add_saved_region_point(name, region, state)
                    .map_err(|e| e.to_string())
            }
            ("$pointOnPath", [curve, parameter]) => c
                .add_saved_curve_point(name, object(c, curve)?, parse_number(parameter)?)
                .map_err(|e| e.to_string()),
            ("$pointOnPath", [path, x, y, bounds @ ..]) => {
                let id = object(c, path)?;
                // Point can also read a list of coordinate tuples. An
                // anonymous input is classified only after lowering it.
                if c.kind(id) == Kind::List && !crate::algo::path::list_is_path(c, id) {
                    return define_after_label(c, name, &format!("Point({path})"))?
                        .ok_or_else(|| "invalid saved coordinate list".into());
                }
                let x = parse_number(x)?;
                let y = if *y == "NaN" && c.conditional_graph(id) {
                    f64::NAN
                } else {
                    parse_number(y)?
                };
                let bounds = match bounds {
                    [] => None,
                    [min, max] => Some([parse_number(min)?, parse_number(max)?]),
                    _ => return Err("invalid function path bounds".into()),
                };
                c.add_saved_path_point(name, id, x, y, bounds)
                    .map_err(|e| e.to_string())
            }
            _ => Err("invalid saved definition".into()),
        }
    };
    Some(parse())
}

/// The journal line that keeps the points of the pen stroke `id` made by
/// `line`: `label = $saved($penStroke(...), definition)`, so that replaying
/// it restores the frozen points whatever the view, and the definition
/// stays as typed. A copy of a stroke that is typed in the command gets the
/// points in the place of that argument: `AlgoLocusStroke` smooths them once
/// too, and the file has them as `PenStrokeBezier`. `None` for any other
/// object or a line already saved.
pub fn frozen_stroke_line(c: &Construction, id: Id, line: &str) -> Option<String> {
    if split_comment(line).1.is_some() {
        return None;
    }
    if let Some(source) = c.attached_stroke_source(id) {
        let (_, rhs) = line.split_at(line.find([':', '='])? + 1);
        let (command, args) = split_call(rhs.trim())?;
        let typed = c.label(source).starts_with('\0')
            && c.def(source) == Def::PenStroke
            && command == crate::algo::attach::NAME
            && !args.first()?.starts_with('$');
        let stroke = c.stroke(source).filter(|stroke| typed && stroke.defined)?;
        return with_stroke(line, stroke);
    }
    if c.def(id) != Def::PenStroke {
        return None;
    }
    let separator = line.find([':', '='])?;
    let (lhs, rhs) = (line[..separator].trim(), line[separator + 1..].trim());
    if rhs.starts_with('$') {
        return None;
    }
    // an undefined stroke has no points that a view could change
    let stroke = c.stroke(id).filter(|stroke| stroke.defined)?;
    let saved = crate::algo::stroke::saved_definition(stroke);
    Some(format!("{lhs} = $saved({saved}, {rhs})"))
}

/// `line`, which defines a pen stroke or the copy of an unnamed one, with
/// the points of `stroke`. A line that was typed keeps its definition beside
/// them, as in [`frozen_stroke_line`].
pub fn with_stroke(line: &str, stroke: &crate::algo::stroke::StrokeData) -> Option<String> {
    let points = crate::algo::stroke::saved_definition(stroke);
    let saved = ["$penStroke(", "$penStrokeRaw("];
    if let Some(at) = saved.iter().find_map(|form| line.find(form)) {
        let end = at + line[at..].find(')')?;
        return Some(format!("{}{points}{}", &line[..at], &line[end + 1..]));
    }
    let (head, rhs) = line.split_at(line.find([':', '='])? + 1);
    let rhs = rhs.trim();
    match split_call(rhs) {
        Some((command, args)) if command == crate::algo::attach::NAME => {
            let args = [&[points.as_str()], args.get(1..)?].concat().join(", ");
            Some(format!("{head} {command}({args})"))
        }
        _ => Some(format!("{head} $saved({points}, {rhs})")),
    }
}

/// A line whose one-list statistics read a freehand function, with the
/// function replaced by the list of its sample points of this moment
/// (`CommandProcessor.wrapFreehandFunctionArgInList` makes free points, so
/// the reference keeps and saves those values).
pub fn frozen_freehand_line(c: &Construction, line: &str) -> Option<String> {
    if split_comment(line).1.is_some() || line.contains("$saved(") {
        return None;
    }
    let separator = line.find([':', '='])?;
    let rhs = crate::expr::wrap::freeze_freehand_calls(c, &line[separator + 1..])?;
    Some(format!("{}{rhs}", &line[..=separator]))
}

/// The definition text saved with an independent object's exact value.
pub fn saved_definition(rhs: &str) -> Option<&str> {
    if rhs.starts_with("$saved(") {
        let ("$saved", args) = split_call(rhs)? else {
            return None;
        };
        if let [_, definition] = args.as_slice() {
            return Some(definition);
        }
    }
    None
}

fn define_cartesian_curve(c: &mut Construction, name: &str, args: &[&str]) -> Result<Id, String> {
    let [x, y, parameter, start, end] = *args else {
        return Err("`Curve` needs two coordinates, a parameter and two bounds".into());
    };
    if !is_identifier(parameter) {
        return Err("`Curve` needs a parameter name".into());
    }
    let checkpoint = c.checkpoint();
    let result = (|| {
        let packed = |id: Id| u32::try_from(id.0).map_err(|_| "too many objects".to_owned());
        let mut coordinate = |text| {
            // The caller can already have reserved the next inline argument label.
            let label = format!("\0curveCoordinate{}", c.len());
            packed(crate::expr::define_parametric_coordinate(
                c, &label, text, parameter,
            )?)
        };
        let coordinates = [coordinate(x)?, coordinate(y)?];
        let mut bound = |text| {
            if let Some(id) = c.id(text) {
                return packed(id);
            }
            let label = format!("\0arg{}", c.len());
            if crate::expr::argument_object(c, text, &label, Kind::Number) {
                packed(object(c, &label)?)
            } else {
                Err(format!("`Curve` needs a numeric bound, got `{text}`"))
            }
        };
        let bounds = [bound(start)?, bound(end)?];
        c.add(
            name,
            Def::Measure(MeasureDef::CartesianCurve {
                coordinates,
                bounds,
            }),
        )
        .map_err(|e| e.to_string())
    })();
    if result.is_err() {
        c.discard_since(checkpoint);
    }
    result
}

/// `sin^-1(x)` and `sin⁻¹(x)`: a built-in function written with the power
/// that makes it its inverse is a function call, not a command.
fn is_inverse_spelling(name: &str) -> bool {
    ["^-1", "\u{207b}\u{b9}"].iter().any(|suffix| {
        name.strip_suffix(suffix)
            .is_some_and(crate::expr::is_function_name)
    })
}

fn define_expression_or_command(c: &mut Construction, name: &str, rhs: &str) -> Result<Id, String> {
    match define(c, name, rhs) {
        Ok(id) => {
            if matches!(c.def(id), Def::Number(_)) {
                // a decimal literal keeps its exact decimal
                crate::expr::record_literal(c, id, rhs);
            }
            Ok(id)
        }
        // A call of a command keeps the command's own error.
        Err(e) if is_single_call(c, rhs) => Err(e),
        Err(_) => {
            let vector = !sum_fold_point(c, rhs)
                && (is_vector_label(name)
                    || rhs.split_once('(').is_some_and(|(name, _)| {
                        VectorDef::vector_result(name.trim()) && call_closes_at_end(rhs, name.len())
                    }));
            crate::expr::define(c, name, rhs, vector)
        }
    }
}

/// `Sum` of three or more point arguments folds to a point, independently
/// of the output label.
fn sum_fold_point(c: &Construction, rhs: &str) -> bool {
    let Some(("Sum", args)) = split_call(rhs) else {
        return false;
    };
    args.len() >= 3
        && ({
            let first = args[0].trim();
            matches!(parse_def(c, first), Ok(Def::FreePoint { .. }))
                || c.id(first).is_some_and(|id| c.kind(id) == Kind::Point)
        })
}

/// `CmdVector` keeps a labelled vector and labels an anonymous one.
fn define_vector_call(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    let (command, rest) = rhs.split_once('(')?;
    if command.trim() != "Vector" || !call_closes_at_end(rhs, command.len()) {
        return None;
    }
    let arg = rest.strip_suffix(')')?.trim();
    if !arg.starts_with('\0') && c.id(arg).is_some_and(|id| c.kind(id) == Kind::Vector) {
        return Some(Ok(None));
    }
    match parse_forced(arg)? {
        Ok(def @ Def::Vector(_)) => Some(c.add(name, def).map(Some).map_err(|e| e.to_string())),
        _ => None,
    }
}

/// The forms of the module documentation other than arithmetic.
fn define(c: &mut Construction, name: &str, rhs: &str) -> Result<Id, String> {
    if let Some(("Slider", args)) = split_call(rhs) {
        return slider(c, name, &args);
    }
    if let Some(defs) = parse_multi(c, rhs) {
        return add_outputs(c, name, defs?);
    }
    let def = match parse_def(c, rhs)? {
        Def::FreePoint { x, y } if is_vector_label(name) => Def::Vector(VectorDef::Free { x, y }),
        def => def,
    };
    c.add(name, def).map_err(|e| e.to_string())
}

fn check_slider_options(c: &mut Construction, name: &str, args: &[&str]) -> Result<bool, String> {
    let [_, _, options @ ..] = args else {
        return Err(format!("`Slider` does not take {} argument(s)", args.len()));
    };
    // The window evaluates flags once and records the explicit class
    // with the width when neither endpoint indicates an angle.
    if args.len() > 6 || args.get(5).is_some_and(|s| !matches!(*s, "true" | "false")) {
        return Err(format!("`Slider` does not take {} argument(s)", args.len()));
    }
    let mut automatic = false;
    for (i, &arg) in options.iter().take(3).enumerate() {
        let value = c
            .slider_option_value(name, arg)
            .ok_or_else(|| format!("expected a number, got `{arg}`"))?;
        if i == 0 {
            automatic = !value.is_finite();
        }
    }
    Ok(automatic)
}

/// Numeric `Slider` overloads with optional animation increment and speed.
fn slider(c: &mut Construction, name: &str, args: &[&str]) -> Result<Id, String> {
    let number = |c: &Construction, arg| {
        if matches!(ungroup(arg), "?" | "NaN") {
            return Some(f64::NAN);
        }
        crate::expr::constant_number(c, arg)
            .filter(|&(_, angle)| !angle)
            .map(|(value, _)| value)
    };
    let automatic = check_slider_options(c, name, args)?;
    let (min, max, options) = (args[0], args[1], &args[2..args.len().min(4)]);
    let force_angle = args.get(5) == Some(&"true");
    let width = args.get(4).and_then(|arg| c.slider_option_value(name, arg));
    let id = if let (Some(min), Some(max), false) = (number(c, min), number(c, max), force_angle) {
        c.add_slider(name, min, max).map_err(|e| e.to_string())?
    } else {
        c.add_expression_slider(name, [min, max], force_angle)?
    };
    c.set_slider_animation_options(id, options, automatic);
    let angle = c.kind(id) == Kind::Angle;
    if angle || width.is_some() {
        // the track of an angle is 180 px long (`DEFAULT_SLIDER_WIDTH_PIXEL_ANGLE`)
        // and fixed, as the default angle is (`GeoNumeric.setDefaults`)
        c.set_slider_style(
            id,
            crate::kernel::control::SliderStyle {
                width: width.unwrap_or(180.0),
                fixed: angle,
                ..crate::kernel::control::SliderStyle::DEFAULT
            },
        );
    }
    Ok(id)
}

/// `PolyLine((x, y), ..., true)`: `CmdPolyLine.genericPolyline` makes a pen
/// stroke of the point literals, each coordinate evaluated, and fails on an
/// argument that is no literal. `None` leaves other forms to the polyline.
fn polyline_pen_stroke(
    c: &mut Construction,
    name: &str,
    args: &[&str],
) -> Option<Result<Option<Id>, String>> {
    let (flag, points) = args.split_last()?;
    let first = points.first()?;
    if !first.starts_with('(') || c.id(first).is_some() {
        return None;
    }
    let pen = match c.id(flag) {
        Some(id) => c.kind(id) == Kind::Boolean && c.value(id) == Value::Bool(true),
        None => *flag == "true",
    };
    if !pen {
        return None;
    }
    let mut input = Vec::with_capacity(points.len());
    for point in points {
        let pair = format!("P{point}");
        let coordinates = match split_call(&pair) {
            Some(("P", xy)) if point.ends_with(')') && xy.len() == 2 => xy,
            _ => return Some(Err(format!("`{point}` is no point literal"))),
        };
        let coordinate = |text: &str| crate::expr::argument_number(c, text).unwrap_or(f64::NAN);
        input.push((coordinate(coordinates[0]), coordinate(coordinates[1])));
    }
    Some(c.add_stroke_of_points(name, &input).map(Some))
}

/// `CmdPolyLine` reads its trailing flag at creation. A false flag leaves
/// the ordinary point-based polyline, including its live point dependencies.
fn exec_polyline_flag(
    c: &mut Construction,
    name: &str,
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    if !rhs.starts_with("PolyLine") {
        return None;
    }
    let ("PolyLine", args) = split_call(rhs)? else {
        return None;
    };
    let [first, _, .., flag] = args.as_slice() else {
        return None;
    };
    if !c.id(first).is_some_and(|id| c.kind(id) == Kind::Point) {
        return None;
    }
    let flag = match c.id(flag) {
        Some(id) if c.kind(id) == Kind::Boolean => match c.value(id) {
            Value::Bool(flag) => flag,
            _ => return Some(Err("`PolyLine` needs a defined boolean flag".into())),
        },
        Some(_) => return None,
        None => match *flag {
            "false" => false,
            "true" => true,
            _ => return None,
        },
    };
    if flag {
        return Some(Err(
            "the pen stroke form of `PolyLine` is unsupported".into()
        ));
    }
    let (points, _) = rhs.rsplit_once(',')?;
    crate::algo::polygon::exec(c, name, &format!("{points})"))
}

/// Whether `rhs` is exactly one call `Name(...)` of a command: the bracket
/// after the name closes at the end, and the name is neither a built-in
/// function nor an object.
fn is_single_call(c: &Construction, rhs: &str) -> bool {
    let Some(open) = rhs.find('(') else {
        return false;
    };
    let name = rhs[..open].trim();
    // `sin²(a)` is a power of a function, not a call of `sin²`
    if !is_identifier(name)
        || !name.chars().all(crate::expr::is_name_char)
        || crate::expr::is_function_name(name)
        || crate::expr::is_expression_command(name)
        || c.id(name).is_some()
        || crate::expr::splits_call(c, name)
    {
        return false;
    }
    call_closes_at_end(rhs, open)
}

/// Split off a script comment, including its leading `#`. A matched string
/// can contain a hash. An unterminated string leaves its first hash available
/// as the comment marker, as in scripts that predate string literals.
pub fn split_comment(line: &str) -> (&str, Option<&str>) {
    let Some(first_hash) = line.find('#') else {
        return (line, None);
    };
    if !line[..first_hash].contains('"') {
        return (&line[..first_hash], Some(&line[first_hash..]));
    }
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if escaped {
            escaped = false;
        } else {
            match ch {
                '\\' if quote.is_some() => escaped = true,
                '"' => quote = if quote.is_some() { None } else { Some(index) },
                '#' if quote.is_none() => return (&line[..index], Some(&line[index..])),
                _ => {}
            }
        }
    }
    if let Some(start) = quote {
        if let Some(hash) = line[start..].find('#') {
            let index = start + hash;
            return (&line[..index], Some(&line[index..]));
        }
    }
    (line, None)
}

/// The byte position of the first delimiter outside strings and argument groups.
pub fn find_top_level(text: &str, delimiter: char) -> Option<usize> {
    let mut depth = 0usize;
    for (index, ch) in unquoted(text) {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ch if ch == delimiter && depth == 0 => return Some(index),
            _ => {}
        }
    }
    None
}

/// The byte position of the first matching character outside a string literal.
pub fn find_unquoted(text: &str, ch: char) -> Option<usize> {
    unquoted(text).find_map(|(i, c)| (c == ch).then_some(i))
}

/// Characters outside double-quoted strings, with their source byte positions.
pub fn unquoted(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut quoted = false;
    let mut escaped = false;
    text.char_indices().filter(move |&(_, c)| {
        if escaped {
            escaped = false;
        } else if quoted && c == '\\' {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        } else {
            return !quoted;
        }
        false
    })
}

fn call_closes_at_end(rhs: &str, open: usize) -> bool {
    let mut depth = 0usize;
    for (i, ch) in unquoted(rhs).skip_while(|&(i, _)| i < open) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1 == rhs.len();
                }
            }
            _ => {}
        }
    }
    false
}

pub(crate) fn ungroup(source: &str) -> &str {
    if !source.starts_with('(') {
        return source;
    }
    let mut opens = Vec::new();
    let mut groups = Vec::new();
    for (i, ch) in unquoted(source) {
        match ch {
            '(' => opens.push(i),
            ')' => {
                let Some(open) = opens.pop() else {
                    return source;
                };
                groups.push((open, i));
            }
            _ => (),
        }
    }
    let mut start = 0;
    let mut end = source.len();
    for (open, close) in groups.into_iter().rev() {
        if start != open || close + 1 != end {
            break;
        }
        let inner = &source[open + 1..close];
        start = open + 1 + inner.len() - inner.trim_start().len();
        end = open + 1 + inner.trim_end().len();
        if start >= end {
            return "";
        }
    }
    &source[start..end]
}

/// `Name(args)` split into the name and the trimmed arguments; `None` for
/// anything else (a point literal, a number, a malformed line).
pub fn split_call(rhs: &str) -> Option<(&str, Vec<&str>)> {
    if rhs.starts_with('(') {
        return None;
    }
    let open = rhs.find('(')?;
    let inner = rhs[open + 1..].strip_suffix(')')?;
    Some((rhs[..open].trim(), split_arguments(inner)?))
}

/// Splits the top-level elements of a list literal without evaluating it.
pub fn split_list_literal(source: &str) -> Option<Vec<&str>> {
    let inner = source.strip_prefix('{')?.strip_suffix('}')?;
    if inner.trim().is_empty() {
        return Some(Vec::new());
    }
    split_arguments(inner)
}

pub(crate) fn split_arguments(inner: &str) -> Option<Vec<&str>> {
    let mut args = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    for (i, ch) in unquoted(inner) {
        match ch {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                args.push(inner[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    args.push(inner[start..].trim());
    Some(args)
}

/// Give unlabelled points and regions the same dependencies as named ones.
fn define_inline_region(
    c: &mut Construction,
    label: &str,
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    if !rhs.starts_with("IsInRegion") && !rhs.starts_with("ClosestPointRegion") {
        return None;
    }
    let (command @ ("IsInRegion" | "ClosestPointRegion"), args) = split_call(rhs)? else {
        return None;
    };
    let &[first, second] = args.as_slice() else {
        return Some(Err(format!("`{command}` takes two arguments")));
    };
    Some((|| {
        let a = relation_or_region_argument(c, first)?;
        let b = relation_or_region_argument(c, second)?;
        let def = if command == "IsInRegion" {
            Def::Predicate(PredicateDef::InRegion(a, b))
        } else {
            let (point, region) = if c.kind(a) == Kind::Point {
                (a, b)
            } else {
                (b, a)
            };
            Def::Point(crate::algo::point::PointDef::ClosestInRegion { region, point })
        };
        c.add(label, def).map(Some).map_err(|e| e.to_string())
    })())
}

pub(crate) fn relation_or_region_argument(c: &mut Construction, arg: &str) -> Result<Id, String> {
    if let Some(id) = c.id(arg) {
        return Ok(id);
    }
    let call = match split_call(arg) {
        Some(("Circle", args)) if args.len() == 2 => {
            let a = relation_or_region_argument(c, args[0])?;
            let radius = if crate::expr::plain_number(args[1]).is_some() {
                args[1]
            } else {
                let b = relation_or_region_argument(c, args[1])?;
                c.label(b)
            };
            format!("Circle({}, {radius})", c.label(a))
        }
        _ => arg.to_owned(),
    };
    let label = format!("\0region{}", c.len());
    if crate::expr::equation::split_equation(&call).is_ok() {
        return crate::expr::equation::define(c, &label, &call);
    }
    let before = c.checkpoint();
    define_expression_or_command(c, &label, &call).or_else(|error| {
        c.discard_since(before);
        // as in `define_from_arguments`; what the command makes besides its
        // output has no label either
        let evaluated = saved_argument(c, &call, 0).map_err(|_| error)?;
        Ok(c.id(&evaluated).expect("the argument was just evaluated"))
    })
}

/// A formatting command can read an inline function or geometry object.
fn resolve_text_argument(c: &mut Construction, rhs: &str) -> Result<Option<String>, String> {
    let Some((name @ ("Text" | "FormulaText" | "LaTeX" | "Name"), args)) = split_call(rhs) else {
        return Ok(None);
    };
    let Some((first, rest)) = args.split_first() else {
        return Ok(None);
    };
    let first = ungroup(first);
    if c.id(first).is_some() {
        return Ok(None);
    }
    // Resolve the inline construction before Name reads its definition.
    if name == "Name" && (!rest.is_empty() || !matches!(split_call(first), Some(("Polygon", _)))) {
        return Ok(None);
    }
    let label = format!("\0textarg{}", c.len());
    let id = if let Some(function) = crate::expr::argument_function(c, first, &label) {
        function
    } else {
        let Some((command, args)) = split_call(first) else {
            return Ok(None);
        };
        if crate::expr::is_function_name(command)
            || crate::expr::is_expression_command(command)
            || command != "Segment" && crate::expr::accepts_text_argument(c, first)
        {
            return Ok(None);
        }
        if command == "Polygon" && args.len() >= 2 {
            inline_polygon(c, &label, &args, 0)?
        } else {
            define_after_label(c, &label, first)?.ok_or("the text argument has no value")?
        }
    };
    c.remember_construction_source(id, first);
    Ok(Some(format!(
        "{name}({})",
        std::iter::once(label.as_str())
            .chain(rest.iter().copied())
            .collect::<Vec<_>>()
            .join(", ")
    )))
}

/// Builds the polygon value of a nested command without publishing its sides.
fn inline_polygon(
    c: &mut Construction,
    label: &str,
    args: &[&str],
    depth: usize,
) -> Result<Id, String> {
    const EXPECTED: &str = "expected points or two points and a vertex count";
    if let [list] = args {
        let list = saved_argument(c, list, depth + 1)?;
        let list = c.id(&list).filter(|&id| c.kind(id) == Kind::List);
        let polygon = crate::algo::polygon::PolygonDef::PolygonFromList(list.ok_or(EXPECTED)?);
        return c
            .add(label, Def::Polygon(polygon))
            .map_err(|err| err.to_string());
    }
    let mut points = Vec::with_capacity(args.len());
    let mut count = None;
    for token in args {
        let point = format!("\0polypoint{}", c.len());
        if let Some(id) = c.id(token).filter(|&id| c.kind(id) == Kind::Point) {
            points.push(id);
        } else if !matches!(split_call(token), Some(("Intersect", _)))
            && crate::expr::argument_object(c, token, &point, Kind::Point)
        {
            points.push(c.id(&point).unwrap());
        } else {
            let last = points.len() == 2 && args.len() == 3;
            let number = last.then(|| crate::algo::polygon::count_arg(c, token));
            if let Some(Ok(number)) = number {
                count = Some(number);
                continue;
            }
            // Nested commands contribute their first output as a vertex.
            let operand = saved_argument(c, token, depth + 1).ok();
            match operand.and_then(|operand| c.id(&operand)) {
                Some(id) if c.kind(id) == Kind::Point => points.push(id),
                Some(id) if last && c.kind(id).is_number() => {
                    count = Some(crate::algo::polygon::Count::Object(id));
                }
                _ => {
                    return Err(match number {
                        Some(Err(error)) => error,
                        _ => EXPECTED.into(),
                    });
                }
            }
        }
    }
    let polygon = if let Some(n) = count {
        c.add(
            label,
            Def::Polygon(crate::algo::polygon::PolygonDef::Regular {
                a: points[0],
                b: points[1],
                n,
            }),
        )
    } else if points.len() == args.len() && points.len() >= 3 {
        c.add_with_list(label, &points, |list| {
            Def::Polygon(crate::algo::polygon::PolygonDef::Polygon(list))
        })
    } else {
        return Err(EXPECTED.into());
    };
    polygon.map_err(|err| err.to_string())
}

/// Give inline numeric and list inputs a live dependency, as for the
/// named inputs of these commands. Their normal dispatch reads the labels.
fn resolve_geometry_arguments(c: &mut Construction, rhs: &str) -> Option<String> {
    let (name, _) = rhs.split_once('(')?;
    if matches!(name.trim(), "FitLine" | "FitLineX" | "FitLineY") {
        let (func, args) = split_call(rhs)?;
        if let Some(wrapped) = crate::expr::wrap::wrap_fit_call(c, func, &args) {
            return Some(resolve_geometry_arguments(c, &wrapped).unwrap_or(wrapped));
        }
    }
    if matches!(name.trim(), "Corner" | "Vertex") {
        if let Some((func, args)) = split_call(rhs) {
            if let Some(id) = PointDef::inline_inequality_source(c, func, &args) {
                return Some(format!("{func}({})", c.label(id)));
            }
        }
    }
    if matches!(name.trim(), "Locus" | "SlopeField") {
        let (func, args) = split_call(rhs)?;
        let first = match (func, args.as_slice()) {
            ("Locus", [slope, point])
                if c.id(point).is_some_and(|id| c.kind(id) == Kind::Point) =>
            {
                *slope
            }
            ("SlopeField", [slope]) => *slope,
            _ => return None,
        };
        if c.id(first).is_none() {
            let label = format!("\0arg{}", c.len());
            crate::expr::define_slope(c, &label, first).ok()?;
            let suffix = if args.len() == 2 {
                format!(", {}", args[1])
            } else {
                String::new()
            };
            return Some(format!("{func}({label}{suffix})"));
        }
    }
    // `First(Locus(Q, slider), 1)`: the locus made in place becomes the
    // object `AlgoFirstLocus` reads.
    if matches!(name.trim(), "First" | "Last") {
        let (func, args) = split_call(rhs)?;
        if let [source, n] = args.as_slice() {
            if c.id(source).is_none() && source.starts_with("Locus(") {
                let label = format!("\0locus{}", c.len());
                if let Ok(def) = parse_def(c, source) {
                    if def.kind() == Kind::Locus && c.add(&label, def).is_ok() {
                        return Some(format!("{func}({label}, {n})"));
                    }
                }
            }
        }
    }
    if !matches!(
        name.trim(),
        "Tangent"
            | "Length"
            | "Line"
            | "Vertex"
            | "Corner"
            | "Point"
            | "Barycenter"
            | "FitLine"
            | "FitLineX"
            | "FitLineY"
            | "Polygon"
            | "PolyLine"
            | "Arc"
            | "Sector"
            | "Circle"
            | "LowerSum"
            | "UpperSum"
            | "LeftSum"
            | "TrapezoidalSum"
            | "RectangleSum"
            | "Integral"
            | "NIntegral"
            | "IntegralBetween"
            | "Dilate"
            | "Rotate"
            | "Derivative"
            | "NDerivative"
            | "First"
            | "Last"
            | "RandomPolynomial"
            | "RandomPointIn"
    ) {
        return None;
    }
    let (func, mut args) = split_call(rhs)?;
    // `RandomPointIn(A, B, C, ...)`: the points make a hidden list
    // (`AlgoRandomPointInPoints` with an array of points)
    if func == "RandomPointIn"
        && args.len() > 2
        && args.iter().all(|arg| match c.id(arg) {
            Some(id) => c.kind(id) == Kind::Point,
            None => crate::expr::is_point_argument(c, arg),
        })
    {
        let label = format!("\0points{}", c.len());
        let list = format!("{{{}}}", args.join(", "));
        return crate::expr::argument_object(c, &list, &label, Kind::List)
            .then(|| format!("RandomPointIn({label})"));
    }
    let mut inline_source = match (func, args.first().and_then(|arg| split_call(arg))) {
        ("Derivative" | "NDerivative", Some(("Curve" | "CurveCartesian", coords))) => {
            let label = format!("\0curve{}", c.len());
            define_cartesian_curve(c, &label, &coords)
                .ok()
                .map(|_| label)
        }
        ("Point", Some(("Segment", _))) => {
            let label = format!("\0path{}", c.len());
            let def = parse_def(c, args[0]).ok()?;
            c.add(&label, def).ok().map(|_| label)
        }
        _ => None,
    };
    // `Derivative((t^3, t^2))`: a tuple in the free parameter `t` is the
    // curve of the function before it is derived.
    if inline_source.is_none()
        && matches!(func, "Derivative" | "NDerivative")
        && c.id("t").is_none()
    {
        let tuple = args
            .first()
            .and_then(|arg| arg.strip_prefix('(')?.strip_suffix(')'))
            .and_then(split_arguments);
        if let Some([x, y]) = tuple.as_deref() {
            let has_t = |text: &str| {
                crate::expr::lex::tokens(text).is_ok_and(|tokens| {
                    tokens.into_iter().any(
                        |token| matches!(token.tok, crate::expr::lex::Tok::Name { ref text, call: false } if text == "t"),
                    )
                })
            };
            if has_t(x) || has_t(y) {
                let label = format!("\0curve{}", c.len());
                if define_cartesian_curve(c, &label, &[x, y, "t", "-10", "10"]).is_ok() {
                    inline_source = Some(label);
                }
            }
        }
    }
    if let Some(source) = &inline_source {
        args[0] = source;
    }
    // a function written in place in a calculus command becomes a hidden
    // function first, so that its numbers resolve as after a named one
    // (`CommandProcessor.resArgs` evaluates every argument)
    let mut hoisted = Vec::new();
    if (args.len() >= 3 || matches!(func, "Integral" | "NIntegral") && args.len() == 2)
        && matches!(
            func,
            "LowerSum"
                | "UpperSum"
                | "LeftSum"
                | "TrapezoidalSum"
                | "RectangleSum"
                | "Integral"
                | "NIntegral"
                | "IntegralBetween"
        )
    {
        let two = args.len() >= 4 && matches!(func, "Integral" | "NIntegral" | "IntegralBetween");
        for index in 0..if two { 2 } else { 1 } {
            if c.id(args[index]).is_none() {
                let label = format!("\0arg{}", c.len());
                if crate::expr::argument_function(c, args[index], &label).is_some()
                    || index == 0
                        && is_integral(func)
                        && crate::expr::constant_function(c, args[index], &label).is_some()
                {
                    hoisted.push((index, label));
                }
            }
        }
    }
    for (index, label) in &hoisted {
        args[*index] = label;
    }
    let is_kind = |arg, kind| c.id(arg).is_some_and(|id| c.kind(id) == kind);
    let inputs: &[(usize, Kind)] = match (func, args.as_slice()) {
        ("Point", [_]) if inline_source.is_some() => &[],
        ("Tangent", [f, _]) if is_kind(f, Kind::ImplicitCurve) => &[(1, Kind::Point)],
        ("Tangent", [_, f]) if is_kind(f, Kind::ImplicitCurve) => &[(0, Kind::Point)],
        ("Tangent", [f, _]) if is_kind(f, Kind::Function) => &[(1, Kind::Point)],
        ("Tangent", [_, f]) if is_kind(f, Kind::Curve) => &[(0, Kind::Point)],
        ("Tangent", [_, f]) if is_kind(f, Kind::Function) => &[(0, Kind::Number)],
        ("Length", [f, _, _]) if is_kind(f, Kind::Function) || is_kind(f, Kind::Curve) => {
            &[(1, Kind::Number), (2, Kind::Number)]
        }
        ("Vertex" | "Corner", [n]) if crate::expr::is_number_argument(c, n) => &[(0, Kind::Number)],
        ("Vertex" | "Corner", [s, _]) if is_kind(s, Kind::Segment) => &[(1, Kind::Number)],
        ("Vertex" | "Corner", [source, _])
            if [Kind::Image, Kind::Text, Kind::Boolean]
                .into_iter()
                .any(|kind| is_kind(source, kind)) =>
        {
            &[(1, Kind::Number)]
        }
        ("Point", [path, _])
            if c.id(path)
                .is_some_and(|id| crate::algo::path::PATH.contains(&c.kind(id))) =>
        {
            &[(1, Kind::Number)]
        }
        ("Arc" | "Sector", [path, _, _])
            if is_kind(path, Kind::Circle) || is_kind(path, Kind::Conic) =>
        {
            &[(1, Kind::Number), (2, Kind::Number)]
        }
        ("Point" | "Polygon" | "PolyLine" | "FitLine" | "FitLineX" | "FitLineY", [_])
        | ("PolyLine", [_, _]) => &[(0, Kind::List)],
        ("Barycenter", [_, _]) => &[(0, Kind::List), (1, Kind::List)],
        ("Circle", [_, radius]) if crate::expr::plain_number(radius).is_none() => {
            &[(0, Kind::Point), (1, Kind::Number), (1, Kind::Point)]
        }
        ("Circle", [_, _]) => &[(0, Kind::Point)],
        ("Rotate", [_, _] | [_, _, _]) => &[(1, Kind::Number)],
        ("Dilate", [src, _])
            if [Kind::Curve, Kind::Image, Kind::ImplicitCurve]
                .iter()
                .any(|&k| is_kind(src, k)) =>
        {
            &[(1, Kind::Number)]
        }
        ("Dilate", [src, _, _])
            if [Kind::Curve, Kind::Image, Kind::ImplicitCurve]
                .iter()
                .any(|&k| is_kind(src, k)) =>
        {
            &[(1, Kind::Number), (2, Kind::Point)]
        }
        // the calculus commands: their number and boolean positions, in
        // the order the commands check them
        ("LowerSum" | "UpperSum" | "LeftSum" | "TrapezoidalSum", [f, _, _, _])
            if is_kind(f, Kind::Function) =>
        {
            &[(1, Kind::Number), (2, Kind::Number), (3, Kind::Number)]
        }
        ("RectangleSum", [f, _, _, _, _]) if is_kind(f, Kind::Function) => &[
            (1, Kind::Number),
            (2, Kind::Number),
            (3, Kind::Number),
            (4, Kind::Number),
        ],
        ("Integral" | "NIntegral", [f, _, _]) if is_kind(f, Kind::Function) => {
            &[(1, Kind::Number), (2, Kind::Number)]
        }
        // the boolean fourth argument is tried as a number first, so an
        // inline `true` or `false` falls through to the boolean row
        ("Integral" | "NIntegral" | "IntegralBetween", [f, _, _, _])
            if is_kind(f, Kind::Function) =>
        {
            &[
                (1, Kind::Number),
                (2, Kind::Number),
                (3, Kind::Number),
                (3, Kind::Boolean),
            ]
        }
        ("Integral" | "NIntegral" | "IntegralBetween", [f, _, _, _, _])
            if is_kind(f, Kind::Function) =>
        {
            &[
                (1, Kind::Number),
                (2, Kind::Number),
                (3, Kind::Number),
                (3, Kind::Boolean),
                (4, Kind::Boolean),
            ]
        }
        ("IntegralBetween", [f, _, _]) if is_kind(f, Kind::Function) => {
            &[(1, Kind::Number), (2, Kind::Number)]
        }
        ("Derivative" | "NDerivative", [_]) => &[],
        ("Derivative" | "NDerivative", [_, _]) => &[(1, Kind::Number)],
        ("Derivative" | "NDerivative", [_, _, _]) => &[(2, Kind::Number)],
        ("RandomPolynomial", [_, _, _]) => {
            &[(0, Kind::Number), (1, Kind::Number), (2, Kind::Number)]
        }
        ("RandomPointIn", [_, _, _, _]) => &[
            (0, Kind::Number),
            (1, Kind::Number),
            (2, Kind::Number),
            (3, Kind::Number),
        ],
        // the hidden function alone
        _ if !hoisted.is_empty() => &[],
        _ => return None,
    };
    // the calculus commands keep their numbers as live objects; the
    // geometry commands parse a plain decimal into their own definition
    let live_numbers = matches!(
        func,
        "Dilate"
            | "Rotate"
            | "LowerSum"
            | "UpperSum"
            | "LeftSum"
            | "TrapezoidalSum"
            | "RectangleSum"
            | "Integral"
            | "NIntegral"
            | "IntegralBetween"
            | "Derivative"
            | "NDerivative"
            | "First"
            | "Last"
            | "RandomPolynomial"
            | "RandomPointIn"
    );
    let replacements: Vec<_> = inputs
        .iter()
        .filter_map(|&(index, kind)| {
            let arg = args[index];
            if c.id(arg).is_some()
                || (!(live_numbers || matches!(func, "Point" | "Arc" | "Sector" | "Circle"))
                    && crate::algo::polygon::decimal(arg).is_some())
            {
                return None;
            }
            let label = format!("\0input{}", c.len());
            let resolved = crate::expr::argument_object(c, arg, &label, kind)
                || (func == "Tangent"
                    && kind == Kind::Number
                    && crate::expr::argument_object(c, arg, &label, Kind::Point));
            resolved.then_some((index, label))
        })
        .collect();
    for (index, label) in &replacements {
        args[*index] = label;
    }
    (inline_source.is_some() || !hoisted.is_empty() || !replacements.is_empty())
        .then(|| format!("{func}({})", args.join(", ")))
}

/// Asks the groups for a command that creates several objects.
fn parse_multi(c: &Construction, rhs: &str) -> Option<Result<Vec<Def>, String>> {
    fn wrap<G: Group>(r: Result<Vec<G>, String>, f: fn(G) -> Def) -> Result<Vec<Def>, String> {
        r.map(|defs| defs.into_iter().map(f).collect())
    }
    let (func, args) = split_call(rhs)?;
    if let Some(defs) = analysis::existing_outputs(c, func, &args) {
        return Some(defs);
    }
    if let Some(defs) = crate::algo::implicit::tangent::Tangent::multi(c, func, &args) {
        return Some(Ok(defs));
    }
    if let Some(defs) = intersect::parse_multi(c, func, &args) {
        return Some(Ok(defs));
    }
    if let Some(source) = PointDef::inequality_source(c, func, &args) {
        if crate::expr::inequality::fails(c, source) {
            return Some(Err(INEQUALITY_FAILURE.into()));
        }
        let count = crate::expr::inequality::preview_vertices(c, source)
            .len()
            .max(1);
        return Some(Ok(PointDef::inequality_slots(c, source, count)));
    }
    if func == "Angle" {
        if let Some(defs) = angle::fixed(c, &args) {
            return Some(defs.map(|defs| defs.into_iter().map(Def::AngleObject).collect()));
        }
    }
    // asked first: `Tangent` of a conic is not a circle tangent
    if let Some(r) = ConicPartDef::parse_multi(c, func, &args) {
        return Some(wrap(r, Def::ConicPart));
    }
    if let Some(r) = LineDef::parse_multi(c, func, &args) {
        return Some(wrap(r, Def::Lines));
    }
    if let Some(r) = ConicDef::parse_multi(c, func, &args) {
        return Some(wrap(r, Def::Conic));
    }
    if let Some(r) = MeasureDef::parse_multi(c, func, &args) {
        return Some(wrap(r, Def::Measure));
    }
    if let Some(r) = PointDef::parse_multi(c, func, &args) {
        return Some(wrap(r, Def::Point));
    }
    if let Some(r) = TransformDef::parse_multi(c, func, &args) {
        return Some(wrap(r, Def::Transform));
    }
    None
}

/// Adds the outputs of one command `name = Command(...)`. The labels follow
/// what GeoGebra's `LabelManager.setLabels` and `Construction.getIndexLabel`
/// give at creation. The kernel's rule:
///
/// - two or more outputs defined at creation: every defined output is
///   created and gets the next free indexed label (`t_{1}`, `t_{2}`, ...);
///   `Vertex` of a hyperbola labels its two defined vertices only;
/// - exactly one defined: only that output is created, using an indexed
///   label for algorithms that assign slots through an output handler;
/// - none defined: only the first output is created, using the same rule.
/// - curve and line: create every indexed parameter slot, including those
///   whose parameters lie outside the curve.
///
/// The workbench can record additional curve or polygonal boundary outputs
/// after a move reveals more crossings.
/// Returns the id of the first object created.
pub(crate) fn add_outputs(c: &mut Construction, name: &str, defs: Vec<Def>) -> Result<Id, String> {
    if c.id(name).is_some() {
        return Err(format!("object `{name}` already exists"));
    }
    if !name.starts_with('\0')
        && defs
            .first()
            .is_some_and(|&def| retained_output_index(def).is_some())
    {
        return add_retained_outputs(c, name, with_second_tangent(defs));
    }
    if let [first @ Def::AngleObject(AngleDef {
        source: AngleSource::Fixed {
            from, point: false, ..
        },
        ..
    }), second] = defs[..]
    {
        let point = rotated_point_label(c, from, name);
        // The rotated point is made even when the angle is undefined.
        probe(c, &first)?;
        probe(c, &second)?;
        let at = c.checkpoint();
        let result = c
            .add(name, first)
            .and_then(|id| c.add_output(&point, second, id).map(|_| id));
        if result.is_err() {
            c.discard_since(at);
        }
        return result.map_err(|e| e.to_string());
    }
    let mut defined = Vec::with_capacity(defs.len());
    for def in &defs {
        defined.push(probe(c, def)?);
    }
    if let [first @ Def::ConicPart(ConicPartDef::Directrix { .. }), second] = defs[..] {
        // `AlgoDirectrix` gives both directrices the same label: with both
        // defined the first keeps `name` and the second gets the next free
        // indexed label (observed with the harness).
        return match (defined[0], defined[1]) {
            (true, true) => {
                let id = c.add(name, first).map_err(|e| e.to_string())?;
                let prefix = name
                    .split('_')
                    .next()
                    .filter(|p| !p.is_empty())
                    .unwrap_or("a");
                let label = spreadsheet_output_labels(c, name, 2)
                    .and_then(|mut labels| labels.pop())
                    .unwrap_or_else(|| index_label(c, prefix));
                c.add_output(&label, second, id)
                    .map_err(|e| e.to_string())?;
                Ok(id)
            }
            (false, true) => c.add(name, second).map_err(|e| e.to_string()),
            _ => c.add(name, first).map_err(|e| e.to_string()),
        };
    }
    let count = defined.iter().filter(|&&d| d).count();
    let indexed = matches!(defs.first(), Some(Def::IntersectBoundary(d)) if d.labels_indexed())
        || matches!(
            defs.first(),
            Some(
                Def::Point(PointDef::InequalityVertex { .. })
                    | Def::Lines(LineDef::ImplicitTangent(_))
            )
        );
    let all_indexed =
        matches!(defs.first(), Some(Def::IntersectBoundary(d)) if d.labels_all_indexed(c));
    // Construction.getIndexLabel: the prefix is the name up to the first `_`.
    let prefix = match name.split('_').next() {
        Some(p) if !p.is_empty() => p,
        _ => "a",
    };
    if count < 2 && !all_indexed {
        let k = defined.iter().position(|&d| d).unwrap_or(0);
        return if indexed {
            c.add(&index_label(c, prefix), defs[k])
        } else {
            c.add(name, defs[k])
        }
        .map_err(|e| e.to_string());
    }
    let mut cells =
        spreadsheet_output_labels(c, name, if all_indexed { defs.len() } else { count })
            .unwrap_or_default()
            .into_iter();
    let at = c.checkpoint();
    let mut first = None;
    for (def, _) in defs
        .into_iter()
        .zip(defined)
        .filter(|&(_, d)| all_indexed || d)
    {
        let label = cells.next().unwrap_or_else(|| index_label(c, prefix));
        // the indexed outputs of one intersection share the element of
        // the first (`AlgoIntersectConics` is one construction element)
        let added = match first {
            Some(owner) => c.add_output(&label, def, owner),
            None => c.add(&label, def),
        };
        match added {
            Ok(id) => {
                first.get_or_insert(id);
            }
            Err(e) => {
                c.discard_since(at);
                return Err(e.to_string());
            }
        }
    }
    first.ok_or_else(|| "the command creates no object".into())
}

/// `LabelManager.setLabels`: multi-output commands fill the cells to the right.
fn spreadsheet_output_labels(c: &Construction, name: &str, count: usize) -> Option<Vec<String>> {
    use crate::spreadsheet::Address;
    let first = Address::parse(name)?;
    (0..count)
        .map(|offset| {
            let column = first.column.checked_add(u16::try_from(offset).ok()?)?;
            let label = Address::new(column, first.row)?.label();
            Some(if c.resolve_label(&label).is_none() {
                label
            } else {
                index_label(c, &label)
            })
        })
        .collect()
}

/// The point made by the fixed-angle macro uses the rotation's usual
/// primed label, or a default point label for an indexed source.
fn rotated_point_label(c: &Construction, from: Id, angle: &str) -> String {
    let name = c.label(from);
    if !name.contains('_') && !name.ends_with("'''") {
        let candidate = format!("{name}'");
        if candidate != angle && c.id(&candidate).is_none() {
            return candidate;
        }
        if candidate != angle {
            return index_label(c, &candidate);
        }
    }
    for n in 0.. {
        for ch in 'A'..='Z' {
            let label = if n == 0 {
                ch.to_string()
            } else if n < 10 {
                format!("{ch}_{n}")
            } else {
                format!("{ch}_{{{n}}}")
            };
            if label != angle && c.id(&label).is_none() {
                return label;
            }
        }
    }
    unreachable!("the label sequence is infinite")
}

/// The error of a vertex command whose inequality cannot test its
/// candidates (see [`crate::expr::inequality::fails`]).
// ErrorHelper.handleException sends this message to the algebra input.
const INEQUALITY_FAILURE: &str = "Invalid input";

/// `Construction.buildIndexedLabel`: the first `p_{n}` that is free, where
/// for `n < 10` the short form `p_n` must be free too.
pub(crate) fn index_label(c: &Construction, prefix: &str) -> String {
    // Indexes below the hint are known to be taken (see `label_hint`).
    let family = format!("I:{prefix}");
    let mut n = c.label_hint(&family).max(1);
    loop {
        let long = format!("{prefix}_{{{n}}}");
        if c.id(&long).is_none() && (n >= 10 || c.id(&format!("{prefix}_{n}")).is_none()) {
            c.set_label_hint(&family, n);
            return long;
        }
        n += 1;
    }
}

/// Checks a definition of a group and tells whether it is defined now.
fn probe(c: &Construction, def: &Def) -> Result<bool, String> {
    fn run<G: Group>(c: &Construction, d: &G) -> Result<bool, String> {
        d.check(c).map_err(|e| e.to_string())?;
        Ok(d.compute(c).is_some_and(|v| is_finite(&v)))
    }
    match def {
        Def::Lines(LineDef::TangentPoint { .. } | LineDef::TangentLine { .. })
        | Def::ConicPart(ConicPartDef::TangentPoint { .. } | ConicPartDef::TangentLine { .. }) => c
            .evaluate(*def)
            .map(|v| is_finite(&v))
            .map_err(|e| e.to_string()),
        Def::Lines(d) => run(c, d),
        Def::Conic(d) => run(c, d),
        Def::Measure(d) => run(c, d),
        Def::Point(d) => run(c, d),
        Def::AngleObject(d) => run(c, d),
        Def::Transform(d) => run(c, d),
        Def::ConicPart(d) => run(c, d),
        Def::Path(d) => run(c, d),
        Def::Arc(d) => run(c, d),
        Def::IntersectLineCircle {
            line,
            circle,
            which,
        } => {
            c.check(def).map_err(|e| e.to_string())?;
            Ok(intersect::probe_line_circle(c, *line, *circle, *which))
        }
        Def::IntersectConics(_) | Def::IntersectLineConic(_) | Def::IntersectBoundary(_) => c
            .evaluate(*def)
            .map(|v| v != Value::Undefined)
            .map_err(|e| e.to_string()),
        _ => Ok(true),
    }
}

pub(crate) fn is_finite(v: &Value) -> bool {
    match *v {
        Value::Point { x, y } => x.is_finite() && y.is_finite(),
        Value::Line { a, b, c } => a.is_finite() && b.is_finite() && c.is_finite(),
        Value::Segment { x1, y1, x2, y2 } => {
            x1.is_finite() && y1.is_finite() && x2.is_finite() && y2.is_finite()
        }
        Value::Circle { cx, cy, r } => cx.is_finite() && cy.is_finite() && r.is_finite(),
        Value::Number(v) => v.is_finite(),
        Value::Vector { x, y } => x.is_finite() && y.is_finite(),
        Value::Ray { x, y, a, b, c } => [x, y, a, b, c].iter().all(|v| v.is_finite()),
        Value::Bool(_) => true,
        Value::Curve { start, end } => start.is_finite() && end.is_finite(),
        Value::Function | Value::FunctionNVar | Value::Text | Value::List { .. } => true,
        Value::Polygon { area } => area.is_finite(),
        Value::PolyLine { length } => length.is_finite(),
        Value::Conic { .. } => true,
        Value::Arc { length } => length.is_finite(),
        Value::Sector { area } => area.is_finite(),
        Value::Locus { .. } | Value::PenStroke { .. } => true,
        Value::HomogeneousPoint { .. }
        | Value::NormalizedPointAtInfinity { .. }
        | Value::UndefinedLine { .. }
        | Value::Button
        | Value::InputBox
        | Value::Image
        | Value::PieChart
        | Value::ImplicitCurve
        | Value::Undefined => false,
    }
}

/// GeoGebra's `AlgebraProcessor.isVectorLabel`: coordinates `(x, y)` make a
/// vector when the first UTF-16 code unit of the label is lower case by
/// `StringUtil.isLowerCase`, a point otherwise. A label that starts outside
/// the Basic Multilingual Plane starts with a surrogate, so it is a point.
pub fn is_vector_label(name: &str) -> bool {
    name.encode_utf16().next().is_some_and(is_lower_case)
}

/// `StringUtil.isLowerCase`: a letter by [`is_letter`] that Java's
/// `Character.toLowerCase(char)` leaves unchanged.
fn is_lower_case(unit: u16) -> bool {
    let Some(ch) = char::from_u32(u32::from(unit)) else {
        return false;
    };
    let mut lower = ch.to_lowercase();
    is_letter(unit) && lower.next() == Some(ch) && lower.next().is_none()
}

/// `Character.isLetter` of GeoGebra's editor (`org.geogebra.editor.share.input`),
/// a fixed list of ranges of UTF-16 code units.
pub fn is_letter(c: u16) -> bool {
    matches!(c,
        0x0041..=0x005a // upper case (A-Z)
        | 0x0061..=0x007a // lower case (a-z)
        | 0x00b7 // middle dot (for Catalan)
        | 0x00c0..=0x00d6 // accentuated letters
        | 0x00d8..=0x00f6
        | 0x00f8..=0x01bf
        | 0x01c4..=0x02a8
        | 0x038e..=0x03f5 // Greek
        | 0x0401..=0x0481 // Cyrillic
        | 0x0490..=0x04f9
        | 0x0531..=0x1ffc // Arabic, accentuated and others
        | 0x212f // Euler number
        | 0x3041..=0x3357 // Asian letters
        | 0x4e00..=0xd7a3
        | 0xf71d..=0xfa2d
        | 0xfb13..=0xfdfb // Armenian, Hebrew, Arabic
        | 0xfe80..=0xfefc // Arabic
        | 0xff66..=0xff9d // Katakana
        | 0xffa1..=0xffdc)
}

pub(crate) fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(ch) if ch.is_alphabetic() || ch == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '\'')
}

pub(crate) fn parse_def(c: &Construction, rhs: &str) -> Result<Def, String> {
    if let Ok(value) = rhs.parse::<bool>() {
        return Ok(Def::Boolean(value));
    }
    // (x, y)
    if let Some(inner) = rhs.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() != 2 {
            return Err("a point needs two coordinates: (x, y)".into());
        }
        return Ok(Def::FreePoint {
            x: parse_number(parts[0])?,
            y: parse_number(parts[1])?,
        });
    }

    // 3.5
    if let Some(v) = crate::expr::plain_number(rhs) {
        return Ok(Def::Number(v));
    }

    // Name(arg, arg, ...)
    let open = rhs
        .find('(')
        .ok_or_else(|| format!("cannot understand `{rhs}`"))?;
    let inner = rhs[open + 1..]
        .strip_suffix(')')
        .ok_or("missing closing `)`")?;
    let func = rhs[..open].trim();
    let mut args: Vec<&str> = inner.split(',').map(str::trim).collect();
    if matches!(
        func,
        "Perpendicular" | "PerpendicularLine" | "OrthogonalLine"
    ) {
        if let [_, _, orientation] = args.as_slice() {
            let orientation = ungroup(orientation);
            if matches!(orientation, "xOyPlane" | "space") && c.id(orientation).is_none() {
                args.pop();
            }
        }
    }
    let obj = |s: &str| object(c, s);

    if let Some(def) = intersect::parse_selected(c, func, &args) {
        return def;
    }
    // Groups are asked first, so that a group can add a new form of a
    // built-in command (for example `Circle` with three points). General
    // conics come first: they claim the transformations of conics.
    if let Some(def) = GeneralConicDef::parse(c, func, &args) {
        return def.map(Def::GeneralConic);
    }
    if let Some(def) = ArcDef::parse(c, func, &args) {
        return def.map(Def::Arc);
    }
    if let Some(def) = ConicPartDef::parse(c, func, &args) {
        return def.map(Def::ConicPart);
    }
    if let Some(def) = VectorDef::parse(c, func, &args) {
        return def.map(Def::Vector);
    }
    if let Some(def) = LineDef::parse(c, func, &args) {
        return def.map(Def::Lines);
    }
    if let Some(def) = ConicDef::parse(c, func, &args) {
        return def.map(Def::Conic);
    }
    if !(func == "Angle" && args.len() == 3) {
        if let Some(def) = AngleDef::parse(c, func, &args) {
            return def.map(Def::AngleObject);
        }
    }
    if let ("Circumference", [polygon]) = (func, args.as_slice()) {
        if let Some(id) = c.id(polygon).filter(|&id| c.kind(id) == Kind::Polygon) {
            return Ok(Def::Polygon(PolygonDef::Perimeter(id)));
        }
    }
    if let Some(def) = MeasureDef::parse(c, func, &args) {
        return def.map(Def::Measure);
    }
    if let Some(def) = TransformDef::parse(c, func, &args) {
        return def.map(Def::Transform);
    }
    if let Some(def) = PredicateDef::parse(c, func, &args) {
        return def.map(Def::Predicate);
    }
    if let Some(def) = PointDef::parse(c, func, &args) {
        return def.map(Def::Point);
    }
    if let Some(def) = crate::algo::path::PathDef::parse(c, func, &args) {
        return def.map(Def::Path);
    }
    if let Some(def) = LocusDef::parse(c, func, &args) {
        return def.map(Def::Locus);
    }
    if let Some(def) = OptimizeDef::parse(c, func, &args) {
        return def.map(Def::Optimize);
    }
    if let Some(def) = crate::algo::calculus::CalculusDef::parse(c, func, &args) {
        return def.map(Def::Calculus);
    }

    match (func, args.len()) {
        ("Line", 2) => {
            let first = obj(args[0])?;
            let second = obj(args[1])?;
            // GeoGebra: `Line(P, l)` is the parallel to `l` through `P`.
            Ok(
                if matches!(c.kind(second), Kind::Line | Kind::Segment | Kind::Function) {
                    Def::Parallel {
                        through: first,
                        to: second,
                    }
                } else {
                    Def::Line(first, second)
                },
            )
        }
        ("Segment", 2) => Ok(Def::Segment(obj(args[0])?, obj(args[1])?)),
        ("Midpoint" | "Center", 2) => Ok(Def::Midpoint(obj(args[0])?, obj(args[1])?)),
        ("Distance", 2) => Ok(Def::Distance(obj(args[0])?, obj(args[1])?)),
        ("Perpendicular" | "PerpendicularLine" | "OrthogonalLine", 2) => Ok(Def::Perpendicular {
            through: obj(args[0])?,
            to: obj(args[1])?,
        }),
        ("Parallel", 2) => Ok(Def::Parallel {
            through: obj(args[0])?,
            to: obj(args[1])?,
        }),
        ("Circle", 2) => {
            let center = obj(args[0])?;
            let second = obj(args[1])?;
            Ok(if c.kind(second).is_number() {
                Def::CircleRadius {
                    center,
                    radius: second,
                }
            } else {
                Def::CircleThrough {
                    center,
                    through: second,
                }
            })
        }
        ("Intersect", 2 | 3) => {
            let first = obj(args[0])?;
            let second = obj(args[1])?;
            if let Some(def) = intersect::parse_lines(c, first, second, args.get(2).copied()) {
                return def;
            }
            if !matches!(
                (c.kind(first), c.kind(second)),
                (Kind::Line, Kind::Circle)
                    | (Kind::Circle, Kind::Line)
                    | (Kind::Circle, Kind::Circle)
            ) {
                return Err(format!(
                    "cannot intersect a {} with a {}",
                    c.kind(first),
                    c.kind(second)
                ));
            }
            let which = match args.get(2) {
                None => 0,
                Some(&"1") => 0,
                Some(&"2") => 1,
                Some(other) => {
                    return Err(format!("intersection number must be 1 or 2, got `{other}`"))
                }
            };
            match (c.kind(first), c.kind(second)) {
                (Kind::Line, Kind::Circle) => Ok(Def::IntersectLineCircle {
                    line: first,
                    circle: second,
                    which,
                }),
                (Kind::Circle, Kind::Line) => Ok(Def::IntersectLineCircle {
                    line: second,
                    circle: first,
                    which,
                }),
                (Kind::Circle, Kind::Circle) => Ok(Def::IntersectCircles {
                    c1: first,
                    c2: second,
                    which,
                    special: None,
                }),
                (a, b) => Err(format!("cannot intersect a {a} with a {b}")),
            }
        }
        (
            "Line" | "Segment" | "Midpoint" | "Distance" | "Perpendicular" | "PerpendicularLine"
            | "OrthogonalLine" | "Parallel" | "Circle" | "Intersect",
            n,
        ) => Err(format!("`{func}` does not take {n} argument(s)")),
        _ => Err(format!("unknown command `{func}`")),
    }
}

/// Looks up an object by its label.
pub(crate) fn object(c: &Construction, label: &str) -> Result<Id, String> {
    c.id(label)
        .ok_or_else(|| format!("unknown object `{label}`"))
}

/// A number as the importer writes it, possibly infinite or undefined.
fn parse_saved_number(s: &str) -> Result<f64, String> {
    match s {
        "inf" => Ok(f64::INFINITY),
        "-inf" => Ok(f64::NEG_INFINITY),
        "NaN" => Ok(f64::NAN),
        _ => parse_number(s),
    }
}

fn parse_number(s: &str) -> Result<f64, String> {
    crate::expr::plain_number(s).ok_or_else(|| format!("`{s}` is not a number"))
}

/// Names GeoGebra never gives to an object of these forms: `x = 5` and
/// `pi = 3` are equations there. Command names such as `Mod`, `max` and `NCR`
/// and the letters `e` and `i` are ordinary labels. A function name is
/// renamed before this check outside file loading (`beta = 3` is
/// `beta_{1}`); a saved file may hold an object of that name, which hides
/// the function (`Construction.isFreeLabel`, `isFileLoading`). `inf = ...`,
/// `Infinity = ...`, `NaN = ...` and `Undefined = ...` are equations, as
/// `exec` reads them. The spellings of `∞` and `?` (`<INFINITY>`,
/// `<UNDEFINED>` in `Parser.jj`).
fn is_constant_word(name: &str) -> bool {
    matches!(name, "inf" | "infinity" | "Infinity" | "NaN" | "Undefined")
}

fn check_label(name: &str) -> Result<(), String> {
    const RESERVED: &[&str] = &[
        "x",
        "y",
        "z",
        "pi",
        "Pi",
        "\u{3c0}",
        "\u{212f}",
        "euler_gamma",
        "deg",
        "rad",
        "true",
        "True",
        "false",
        "False",
    ];
    // a file may hold the label `z` (`Construction.isFileLoading`)
    let file_label = name == "z" && FILE_LABELS.get();
    if RESERVED.contains(&name) && !file_label
        || crate::expr::is_function_name(name) && !is_command_name(name) && !FILE_LABELS.get()
    {
        return Err(format!("`{name}` is a reserved name"));
    }
    Ok(())
}

/// Whether an object can have this name only because a file gave it: `z` and
/// the names of functions (`Construction.isFreeLabel` with `isFileLoading`).
pub fn is_file_label(name: &str) -> bool {
    name == "z" || crate::expr::is_function_name(name) && !is_command_name(name)
}

/// Commands among the built-in names: a command of two numbers in any
/// case (`Mod`, `max`, `NCR`), but not `nCr` and `nPr`, which
/// `ParserFunctionsFactory` reserves as the names of `Operation.NCR` and
/// `NPR` (`Construction.isFreeLabel`).
fn is_command_name(name: &str) -> bool {
    crate::expr::two_number_command(name).is_some() && !matches!(name, "nCr" | "nPr")
}

/// `$point(x, y)` and `$vector(x, y)`: a free point or a free vector whatever
/// the label looks like. `None` for any other right-hand side.
fn parse_forced(rhs: &str) -> Option<Result<Def, String>> {
    let (func, args) = split_call(rhs)?;
    if func != "$point" && func != "$vector" {
        return None;
    }
    Some(forced_coordinates(func, &args))
}

fn forced_coordinates(func: &str, args: &[&str]) -> Result<Def, String> {
    let [x, y] = args else {
        return Err(format!("`{func}` needs two coordinates"));
    };
    let (x, y) = (parse_number(x)?, parse_number(y)?);
    Ok(if func == "$point" {
        Def::FreePoint { x, y }
    } else {
        Def::Vector(VectorDef::Free { x, y })
    })
}

/// Index of the `}` that closes the `{` at the start of `s`. Labels such as
/// `t_{1}` contain balanced braces of their own.
fn closing_brace(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Splits at the commas that are outside braces.
fn split_slots(s: &str) -> Vec<&str> {
    let mut slots = Vec::new();
    let (mut depth, mut start) = (0usize, 0);
    for (i, ch) in s.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                slots.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    slots.push(s[start..].trim());
    slots
}

/// The name that an output waits for, empty for a default name. The lines with
/// `{t, "t"} = AngularBisector(g, h)` leave it waiting to their end, whatever
/// they define in between; `~"t"` takes the name as soon as it can.
fn awaited_name(slot: &str) -> Option<(&str, bool)> {
    let (slot, held) = slot.strip_prefix('~').map_or((slot, true), |s| (s, false));
    Some((slot.strip_prefix('"')?.strip_suffix('"')?, held))
}

/// A label for an output slot or a plain line: an identifier, or the indexed
/// form `prefix_{inner}` where `inner` is one or more letters, digits, `_` or
/// `'` (`t_{1}`, `v_{max}`).
fn is_output_label(s: &str) -> bool {
    match s.strip_suffix('}').and_then(|t| t.split_once("_{")) {
        Some((prefix, inner)) => {
            is_identifier(prefix)
                && !inner.is_empty()
                && inner
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '\'')
        }
        None => is_identifier(s),
    }
}

/// Whether `rhs` (`Command(args)`) is a command that creates several objects
/// and, if so, how many of them the kernel makes now (or why it cannot). `None`
/// for a command that creates one object, and for anything that is not a call.
/// A saved file uses it to choose between `name = ...` and `{a, b} = ...`.
pub fn multi_output_count(c: &Construction, rhs: &str) -> Option<Result<usize, String>> {
    if let Some((command, args)) = split_call(rhs.trim()) {
        if let Some((poly, what)) = crate::algo::polygon::polygon_output_source(c, command, &args) {
            return Some(Ok(what.count(c, poly)));
        }
    }
    if let Some(def) = segment_clip(c, rhs.trim()).filter(|def| def.is_conic()) {
        return Some(Ok(def.segments(c).len().max(1)));
    }
    if let Some(def) = region_clip(c, rhs.trim()) {
        return Some(Ok(def.region_counts(c).into_iter().sum()));
    }
    if let Some(("Segment", args)) = split_call(rhs.trim()) {
        if let [_, length] = args.as_slice() {
            if crate::algo::polygon::is_fixed_segment_length(c, length) {
                return Some(Ok(2));
            }
        }
    }
    if let Some(("Intersect", args)) = split_call(rhs.trim()) {
        if intersect::curves::CurveIntersection::seed_pair(c, &args).is_some() {
            return Some(Ok(1));
        }
    }
    parse_multi(c, rhs.trim()).map(|r| r.map(|defs| defs.len()))
}

/// Whether the intersection `rhs` keeps a point for each of `count` names of a
/// file, also when it has fewer now.
pub fn keeps_named_points(c: &Construction, rhs: &str, count: usize) -> bool {
    split_call(rhs.trim())
        .is_some_and(|(name, args)| intersect::named_points(c, name, &args, count).is_some())
}

/// Which slots would receive a label in a multi-output command at creation.
/// When all outputs are undefined, the first slot still gets a label.
pub fn initial_output_slots(c: &Construction, rhs: &str) -> Option<Vec<bool>> {
    let defs = parse_multi(c, rhs.trim())?.ok()?;
    let mut slots = defs
        .iter()
        .map(|def| probe(c, def))
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if let Some((first, rest)) = slots.split_first_mut() {
        *first |= rest.iter().all(|defined| !defined);
    }
    Some(slots)
}

/// [`initial_output_slots`] of the command `rhs`, which made `id` from operands
/// that can have no name.
pub fn made_output_slots(c: &Construction, rhs: &str, id: Id) -> Option<Vec<bool>> {
    initial_output_slots(c, rhs).or_else(|| {
        let operands = c.def(id).parents();
        let operands: Vec<_> = operands.as_slice().iter().map(|&id| c.label(id)).collect();
        let command = split_call(rhs)?.0;
        initial_output_slots(c, &format!("{command}({})", operands.join(", ")))
    })
}

/// Whether `rhs` is a command of several lines of which none is defined: it is
/// not listed until an update defines one ([`Construction::awaits_first_label`]).
pub fn has_no_defined_line(c: &Construction, rhs: &str) -> bool {
    let Some(Ok(defs)) = parse_multi(c, rhs.trim()) else {
        return false;
    };
    let line = |def: &Def| def.kind() == Kind::Line && retained_output_index(*def).is_some();
    defs.len() > 1 && line(&defs[0]) && defs.iter().all(|def| probe(c, def) == Ok(false))
}

fn segment_clip(c: &Construction, rhs: &str) -> Option<crate::algo::polygon_clip::ClipDef> {
    let (func @ ("IntersectPath" | "IntersectionPaths" | "IntersectRegion"), args) =
        split_call(rhs)?
    else {
        return None;
    };
    crate::algo::polygon_clip::ClipDef::parse(c, func, &args)
        .ok()
        .filter(|def| def.kind() == Kind::Segment)
}

/// A clip of two polygons that gives polygons: `Union`, `Difference` and
/// `IntersectPath` of two polygons with its aliases (`AlgoPolygonOperation`).
fn region_clip(c: &Construction, rhs: &str) -> Option<crate::algo::polygon_clip::ClipDef> {
    let (func, args) = split_call(rhs)?;
    let def = crate::algo::polygon_clip::ClipDef::parse(c, func, &args).ok()?;
    (def.kind() == Kind::Polygon).then_some(def)
}

/// The command of `$clip(Union(p, q), 1, 8, 8)`: a clip of two polygons as
/// a saved file names it, with the numbers of its polygons, points and
/// edges, and `None` for any other definition. The file reader writes the
/// form when the file names outputs that the clip does not give now.
pub fn saved_clip(rhs: &str) -> Option<(&str, [usize; 3])> {
    // asked of every row of the algebra view: other definitions are not split
    if !rhs.starts_with("$clip(") {
        return None;
    }
    let ("$clip", mut args) = split_call(rhs)? else {
        return None;
    };
    let [call, polygons, points, edges] = args.as_mut_slice() else {
        return None;
    };
    let size = |n: &mut &str| n.trim().parse::<usize>().ok();
    let sizes = [size(polygons)?, size(points)?, size(edges)?];
    Some((*call, sizes))
}

/// The command of `{a, b} = $clip(IntersectPath(g, p))`: the parts of a
/// path as a saved file lists them, in their order. A part that has no value
/// now keeps its slot.
pub fn saved_path_clip(rhs: &str) -> Option<&str> {
    if !rhs.starts_with("$clip(") {
        return None;
    }
    match split_call(rhs)?.1.as_slice() {
        [call] => Some(*call),
        _ => None,
    }
}

/// The place of an object among the parts of its clipped path.
pub fn path_clip_slot(def: Def) -> Option<u32> {
    match def {
        Def::Polygon(crate::algo::polygon::PolygonDef::Clip(clip)) => clip.part(),
        _ => None,
    }
}

/// A typed macro assignment to a list of cells is parsed as an equation.
/// The cell references create undefined spreadsheet objects before the
/// algebra processor refuses the equation. XML supplies output labels
/// directly and goes through `exec_labelled` instead.
pub fn reserve_macro_cell_assignment(c: &mut Construction, line: &str) -> Result<bool, String> {
    if !line.starts_with('{') {
        return Ok(false);
    }
    let Some(close) = closing_brace(line) else {
        return Ok(false);
    };
    let Some(rhs) = line[close + 1..].trim_start().strip_prefix('=') else {
        return Ok(false);
    };
    let slots = split_slots(&line[1..close]);
    // Only the journal says in quotes what an output waits for.
    let quoted = slots.iter().find(|slot| slot.contains('"'));
    quoted.map_or(Ok(()), |s| Err(format!("`{s}` is not a valid object name")))?;
    let rhs = rhs.trim();
    let normalized = normalize_calls(c, rhs);
    if !tools::is_call(c, normalized.as_deref().unwrap_or(rhs)) {
        return Ok(false);
    }
    if !(2..=crate::spreadsheet::MAX_CELLS_PER_OPERATION).contains(&slots.len()) {
        return Ok(false);
    }
    let Some(cells) = slots
        .iter()
        .map(|slot| crate::spreadsheet::Address::parse(slot))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(false);
    };
    let checkpoint = c.checkpoint();
    for cell in cells {
        let label = cell.label();
        if c.id(&label).is_none() {
            if let Err(error) = c.add_blank_cell(&label) {
                c.discard_since(checkpoint);
                return Err(error);
            }
        }
    }
    Ok(true)
}

/// `{t_{1}, t_{2}} = Tangent(P, k)`: names the outputs of a command that
/// creates several objects. The slots follow GeoGebra's output order; an
/// empty slot is an output that is not created. Nothing is created when the
/// line fails. Returns the id of the first object created.
fn exec_labelled(c: &mut Construction, line: &str) -> Result<Option<Id>, String> {
    let close = closing_brace(line).ok_or("missing closing `}` after the output labels")?;
    let slots = split_slots(&line[1..close]);
    let rhs = line[close + 1..]
        .trim_start()
        .strip_prefix('=')
        .ok_or("expected `=` after the output labels")?
        .trim();
    if let Some(result) = tools::define_slots(c, &slots, rhs) {
        return result;
    }
    let made = define_labelled(c, &slots, rhs)?;
    // The first of several lines is the cell of the typed line: a copy of it
    // is that line, as after `define_prepared_cell`. Only lines: a copied row
    // of points would lose its first point after a reopening.
    let name = awaited_name(slots[0]).map_or(slots[0], |(name, _)| name);
    let first = made
        .filter(|_| crate::spreadsheet::Address::parse(name).is_some())
        .and_then(|id| c.output_slots(id)?.first().copied())
        // `with_saved_arguments` has kept the text with the saved arguments.
        .filter(|&id| c.kind(id) == Kind::Line && c.construction_source(id).is_none());
    if let Some(first) = first {
        c.remember_construction_source(first, rhs);
    }
    Ok(made)
}

fn define_labelled(c: &mut Construction, slots: &[&str], rhs: &str) -> Result<Option<Id>, String> {
    let inline = inline_arguments(c, rhs);
    let rhs = inline.as_deref().unwrap_or(rhs);
    with_saved_arguments(c, rhs, |c, call| define_outputs(c, slots, call))
        .or_else(|| {
            named_operands::define(c, rhs, |c, call| {
                let start = c.checkpoint();
                match (define_outputs(c, slots, call), slots) {
                    // a file lists the only output of a command too
                    (Err(_), [name]) => {
                        c.discard_since(start);
                        define_after_label(c, name, call)
                    }
                    (result, _) => result,
                }
            })
        })
        .unwrap_or_else(|| define_outputs(c, slots, rhs))
}

fn define_outputs(c: &mut Construction, slots: &[&str], rhs: &str) -> Result<Option<Id>, String> {
    let work_start = crate::expr::work_done();
    let result = exec_slots(c, slots, rhs);
    if result.is_err() {
        // as in `define_from_arguments`: the operands are evaluated first
        let from = c.len();
        let before = c.checkpoint();
        let retried = with_argument_work(work_start, || {
            let (call, operands) = match evaluate_arguments(c, rhs, 0) {
                Ok(Some(evaluated)) => evaluated,
                failed => return nested_error(c, failed, rhs).map(Err),
            };
            Some(match exec_geometry_slots(c, slots, &call) {
                Ok(output) => Ok(output),
                Err(error) if unknown_command(&error) => Ok(None),
                Err(error) => Err(name_operands(&error, &operands)),
            })
        });
        match retried.flatten() {
            Some(Ok(Some(id))) => {
                remember_outputs(c, from, rhs);
                return Ok(Some(id));
            }
            Some(Err(error)) => {
                c.discard_since(before);
                return Err(error);
            }
            _ => c.discard_since(before),
        }
    }
    result
}

fn exec_slots(c: &mut Construction, slots: &[&str], rhs: &str) -> Result<Option<Id>, String> {
    if let Some(result) = analysis::exec_slots(c, slots, rhs) {
        return result;
    }
    exec_geometry_slots(c, slots, rhs)
}

/// The commands with several outputs that the groups in `algo` parse
/// themselves (see [`define_geometry`]).
fn exec_geometry_slots(
    c: &mut Construction,
    slots: &[&str],
    rhs: &str,
) -> Result<Option<Id>, String> {
    if let Some(("$swappedLineConic", args)) = split_call(rhs) {
        let Some([Def::IntersectLineConic(first), second]) =
            intersect::parse_multi(c, "Intersect", &args)
                .and_then(|defs| <[Def; 2]>::try_from(defs).ok())
        else {
            return Err("expected two line/conic intersection slots".into());
        };
        return add_named_outputs(
            c,
            slots,
            vec![Def::IntersectLineConic(first.with_swapped_slots()), second],
        );
    }
    if let Some((command, args)) = split_call(rhs) {
        if let Some((poly, what)) = crate::algo::polygon::polygon_output_source(c, command, &args) {
            if slots.len() > crate::expr::MAX_ELEMENTS as usize {
                return Err("too many output labels for the polygon".into());
            }
            let count = slots.len().max(what.count(c, poly));
            let defs = (0..count as u32).map(|k| what.slot(poly, k)).collect();
            return add_named_outputs(c, slots, defs);
        }
    }
    let in_order = saved_path_clip(rhs);
    if let Some(clip) = segment_clip(c, in_order.unwrap_or(rhs)) {
        use crate::algo::polygon::PolygonDef;
        use crate::algo::polygon_clip::ClipOutput;
        let reversed = in_order.is_none() && clip.is_carrier();
        let carrier_count = reversed.then(|| clip.segments(c).len().max(1));
        if slots.len() > carrier_count.unwrap_or_else(|| clip.output_capacity(c)) {
            return Err("too many output labels for the clipped path".into());
        }
        let defs = (0..slots.len())
            .map(|i| {
                let index = carrier_count.map_or(i, |count| count - 1 - i);
                Def::Polygon(PolygonDef::Clip(clip.slot(ClipOutput::Segment, index)))
            })
            .collect();
        return add_named_outputs(c, slots, defs);
    }
    if let Some(clip) = region_clip(c, rhs) {
        let sizes = clip.region_counts(c);
        let defs = crate::algo::polygon::sized_region_outputs(clip, sizes);
        return add_clip_outputs(c, slots, defs, (sizes[2] == 0).then_some(clip));
    }
    if let Some((call, sizes)) = saved_clip(rhs) {
        // A saved clip names outputs that are undefined now; the saved
        // sizes keep them as slots of the clip.
        let Some(clip) = region_clip(c, call) else {
            return Err(format!(
                "`$clip` needs a clip of two polygons, got `{call}`"
            ));
        };
        // checked first: the outputs of a malformed line are never built
        let outputs = sizes
            .iter()
            .try_fold(0usize, |sum, &size| sum.checked_add(size));
        if sizes[0] == 0 || outputs.is_none_or(|outputs| outputs > slots.len()) {
            return Err(format!(
                "`$clip` needs a polygon and a label for each output, but {} labels are given",
                slots.len()
            ));
        }
        let empty_edge = (sizes == [1, 1, 1] && slots[2].is_empty()).then_some(clip);
        return add_clip_outputs(
            c,
            slots,
            crate::algo::polygon::sized_region_outputs(clip, sizes),
            empty_edge,
        );
    }
    if let Some((func, args)) = split_call(rhs) {
        if let ("Segment", [start, length]) = (func, args.as_slice()) {
            if crate::algo::polygon::is_fixed_segment_length(c, length) {
                let length = crate::algo::polygon::count_arg(c, length)?;
                let [segment, endpoint] = slots else {
                    return Err("a fixed segment needs the segment and endpoint labels".into());
                };
                for label in [segment, endpoint] {
                    if !is_output_label(label) {
                        return Err(format!("`{label}` is not a valid object name"));
                    }
                    check_label(label)?;
                }
                return crate::algo::polygon::fixed_segment(c, segment, endpoint, start, length)
                    .map(|(segment, _)| Some(segment));
            }
        }
        if let Some(source) = PointDef::inequality_source(c, func, &args) {
            if slots.len() > crate::expr::inequality::MAX_VERTICES {
                return Err("too many output labels for the inequality".into());
            }
            let defs = PointDef::inequality_slots(c, source, slots.len());
            return add_named_outputs(c, slots, defs);
        }
    }
    if let Some(("Point", args)) = split_call(rhs) {
        if let [arg] = args.as_slice() {
            if let Some(list) = c.id(arg).filter(|&id| c.kind(id) == Kind::List) {
                if slots.len() > crate::expr::MAX_ELEMENTS as usize {
                    return Err("too many output labels for the coordinate list".into());
                }
                let defs = (0..slots.len() as u32)
                    .map(|slot| Def::Point(PointDef::Coordinates { list, slot }))
                    .collect();
                return add_named_outputs(c, slots, defs);
            }
        }
    }
    if let Some((name @ "Intersect", args)) = split_call(rhs) {
        use intersect::curves::CurveIntersection;
        if let Some(curve) = CurveIntersection::unseeded_pair(c, name, &args) {
            if slots.len() > CurveIntersection::MAX_SAVED_SLOTS {
                return Err("too many output labels for the curve intersection".into());
            }
            return add_named_outputs(c, slots, curve.saved_slots(slots.len()));
        }
        if intersect::boundary::BoundaryDef::grows_on_polygon_boundary(c, &args) {
            if slots.len() > crate::expr::MAX_ELEMENTS as usize {
                return Err("too many output labels for the polygonal intersection".into());
            }
            let defs = intersect::boundary::BoundaryDef::saved_polygon_boundary_slots(
                c,
                &args,
                slots.len(),
            )
            .expect("validated polygonal intersection");
            return add_named_outputs(c, slots, defs);
        }
        if let Some(defs) = intersect::named_points(c, name, &args, slots.len()) {
            return add_named_outputs(c, slots, defs);
        }
        let checkpoint = c.checkpoint();
        if let Some(def) = intersect::saved_interval(c, &args) {
            let result = def.and_then(|def| {
                let current = def.grown_size(c).expect("interval output count");
                let slot = |index| def.grown_slot(index).map(Def::IntersectBoundary);
                add_saved_slots(c, slot, current, slots, true)
            });
            if result.is_err() {
                c.discard_since(checkpoint);
            }
            return result;
        }
        if let Some(def) = CurveIntersection::selected(c, &args) {
            let result = def.and_then(|def| add_named_outputs(c, slots, vec![def]));
            if result.is_err() {
                c.discard_since(checkpoint);
            }
            return result;
        }
    }
    // The command decides how many outputs it has; a longer list of labels is
    // refused before any label is looked at, so the work is bounded by the
    // command, not by the length of the line.
    let Some(defs) = parse_multi(c, rhs) else {
        if let Some(result) = crate::algo::polygon::exec_labelled(c, slots, rhs) {
            return result;
        }
        // An unknown command or a bad argument is the better message.
        return Err(match parse_def(c, rhs) {
            Err(e) => e,
            Ok(_) => "the command does not create several objects, write `name = ...`".into(),
        });
    };
    let defs = defs?;
    if defs
        .first()
        .is_some_and(|&def| retained_output_index(def).is_some())
    {
        // Two crossing circles have two of the four common tangents.
        // A file may name only those.
        let common = matches!(defs[0], Def::Lines(LineDef::CommonTangent(_)));
        if slots.len() < defs.len() && !(common && c.file_slots()) {
            return add_named_outputs(c, slots, defs);
        }
        let defs = with_second_tangent(defs);
        let mut slots = slots.to_vec();
        slots.resize(slots.len().max(defs.len()), "");
        return add_named_retained_outputs(c, &slots, defs);
    }
    add_named_outputs(c, slots, defs)
}

/// Makes the outputs of a command that keeps a point for each of its
/// `slots`, whose definitions `slot_def` gives, and returns the first one
/// with a label. An empty slot is a hidden object. With `default_names` each
/// of the `current` results without a name takes the next default label;
/// otherwise those behind the slots have no object before the next update.
fn add_saved_slots(
    c: &mut Construction,
    slot_def: impl Fn(usize) -> Option<Def>,
    current: usize,
    slots: &[&str],
    default_names: bool,
) -> Result<Option<Id>, String> {
    if slots.len() > crate::expr::MAX_ELEMENTS as usize {
        return Err("too many output labels for the command".into());
    }
    let mut names = std::collections::HashSet::new();
    for &slot in slots.iter().filter(|slot| !slot.is_empty()) {
        if !is_free_output_label(slot)
            || c.definition_owner(slot).is_some()
            || !names.insert(slot.to_owned())
        {
            return Err(format!("invalid or duplicate output label `{slot}`"));
        }
    }
    if names.is_empty() {
        return Err("no output is given a label".into());
    }
    let checkpoint = c.checkpoint();
    let mut owner = None;
    let mut visible = None;
    for index in 0..slots.len().max(current) {
        let def = slot_def(index).ok_or("too many outputs of the command")?;
        let wanted = slots.get(index).copied().unwrap_or_default();
        if index >= slots.len() && !default_names {
            break;
        }
        let named = !wanted.is_empty() || index < current && default_names;
        let added = if !named {
            c.add_empty_interval_slot(def, owner)
        } else {
            let generated;
            let label = if wanted.is_empty() {
                generated = crate::algo::polygon::default_point_label_avoiding(c, &names);
                &generated
            } else {
                wanted
            };
            visible.get_or_insert(Id(c.len()));
            match owner {
                Some(owner) => c.add_output(label, def, owner),
                None => c.add(label, def),
            }
        };
        match added {
            Ok(id) => {
                if wanted.is_empty() && index < current {
                    c.mark_labelled_saved_slot(id);
                }
                owner.get_or_insert(id);
            }
            Err(error) => {
                c.discard_since(checkpoint);
                return Err(error.to_string());
            }
        }
    }
    Ok(visible)
}

/// `AlgoTangentPointND` retains the second tangent at a point on the conic,
/// where both lines coincide. The second slot may acquire a label later.
fn with_second_tangent(mut defs: Vec<Def>) -> Vec<Def> {
    use crate::algo::lines::LineDef;
    if defs.len() != 1 {
        return defs;
    }
    let second = match defs[0] {
        Def::Lines(LineDef::TangentPoint {
            point,
            circle,
            which: 0,
        }) => Def::Lines(LineDef::TangentPoint {
            point,
            circle,
            which: 1,
        }),
        Def::ConicPart(ConicPartDef::TangentPoint {
            point,
            conic,
            which: 0,
        }) => Def::ConicPart(ConicPartDef::TangentPoint {
            point,
            conic,
            which: 1,
        }),
        _ => return defs,
    };
    defs.push(second);
    defs
}

/// The algorithm's position of a fixed line or conic result, for saved slots.
pub fn retained_output_index(def: Def) -> Option<u8> {
    match def {
        Def::Lines(
            LineDef::AngleBisectorLines { which, .. }
            | LineDef::TangentPoint { which, .. }
            | LineDef::TangentLine { which, .. }
            | LineDef::CommonTangent(CommonTangentDef { which, .. }),
        )
        | Def::ConicPart(
            ConicPartDef::Focus { which, .. }
            | ConicPartDef::Vertex { which, .. }
            | ConicPartDef::Axis { which, .. }
            | ConicPartDef::Directrix { which, .. }
            | ConicPartDef::Asymptote { which, .. }
            | ConicPartDef::TangentPoint { which, .. }
            | ConicPartDef::TangentLine { which, .. },
        ) => Some(which),
        _ => None,
    }
}

fn add_retained_outputs(c: &mut Construction, name: &str, defs: Vec<Def>) -> Result<Id, String> {
    let defined = defs
        .iter()
        .map(|def| probe(c, def))
        .collect::<Result<Vec<_>, _>>()?;
    let count = defined.iter().filter(|&&visible| visible).count();
    let directrix = matches!(defs[0], Def::ConicPart(ConicPartDef::Directrix { .. }));
    // `LabelManager.setLabels`: when none is defined, every output asks for
    // `name`. The first one has it here from the start and gives it up. A
    // cell keeps its one output.
    let undefined_lines = count == 0
        && defs[0].kind() == Kind::Line
        && crate::spreadsheet::Address::parse(name).is_none();
    let first = defined.iter().position(|&visible| visible).unwrap_or(0);
    let prefix = name
        .split('_')
        .next()
        .filter(|p| !p.is_empty())
        .unwrap_or("a");
    let cells = (count > 1)
        .then(|| spreadsheet_output_labels(c, name, defs.len()))
        .flatten();
    let start = c.checkpoint();
    let result = (|| {
        let mut owner = None;
        // A hidden slot may precede the first labelled object. Capture its
        // desired name in slot order before allocating the public labels.
        let mut deferred = Vec::new();
        for (index, (def, visible)) in defs.into_iter().zip(defined).enumerate() {
            let label = if count > 1 && (!directrix || index != first) {
                cells
                    .as_ref()
                    .map_or_else(|| index_label(c, prefix), |cells| cells[index].clone())
            } else {
                name.to_owned()
            };
            if visible || index == first {
                match owner {
                    Some(owner) => {
                        c.add_output(&label, def, owner)?;
                    }
                    None => owner = Some(c.add(&label, def)?),
                }
            } else {
                let pending = if count > 1 || directrix || undefined_lines {
                    LateLabel::Wanted(label)
                } else {
                    LateLabel::Dormant
                };
                deferred.push((def, pending));
            }
        }
        let owner = owner.expect("a primary output");
        for (def, label) in deferred {
            c.retain_output(owner, def, label)?;
        }
        if undefined_lines {
            c.await_first_label(owner);
        }
        Ok(owner)
    })();
    if result.is_err() {
        c.discard_since(start);
    }
    result.map_err(|error: crate::kernel::Error| error.to_string())
}

fn add_named_retained_outputs(
    c: &mut Construction,
    slots: &[&str],
    defs: Vec<Def>,
) -> Result<Option<Id>, String> {
    // Before the first name is given: it can displace the object that has it.
    for (name, _) in slots.iter().filter_map(|slot| awaited_name(slot)) {
        if !name.is_empty() && !is_free_output_label(name) {
            return Err(format!("`{name}` is not a valid object name"));
        }
    }
    let start = c.checkpoint();
    let mut labels: Vec<&str> = slots
        .iter()
        .map(|slot| awaited_name(slot).map_or(*slot, |_| ""))
        .collect();
    // All of them in quotes: the command has the first name, and it waits to
    // be listed.
    let unseen = c.unseen_names && slots.iter().all(|slot| awaited_name(slot).is_some());
    if unseen {
        labels[0] = awaited_name(slots[0]).map_or("", |(name, _)| name);
    }
    let Some(owner) = add_named_outputs(c, &labels, defs.clone())? else {
        return Ok(None);
    };
    if unseen {
        c.set_output_label(owner, LateLabel::Unseen);
        c.hold_output(owner);
        c.publish_output_label(owner);
    }
    let next = if !slots.contains(&"") || c.file_slots() {
        LateLabel::Default
    } else {
        label_after_slots(c, &labels)
    };
    let mut waiting = slots.iter().zip(defs).skip(usize::from(unseen));
    let result = waiting.try_for_each(|(&slot, def)| {
        let awaited = awaited_name(slot);
        let pending = match awaited {
            Some(("", _)) => LateLabel::Default,
            Some((name, _)) => LateLabel::Wanted(name.to_owned()),
            None if slot.is_empty() => next.clone(),
            None => return Ok(()),
        };
        let id = c
            .retain_output(owner, def, pending)
            .map_err(|error| error.to_string())?;
        if awaited.is_some_and(|(_, held)| held) {
            c.hold_output(id);
        }
        c.publish_output_label(id);
        Ok(())
    });
    if result.is_err() {
        c.discard_since(start);
    }
    result.map(|()| Some(owner))
}

/// The label the empty slots of a list wait for: with two outputs labelled at
/// creation `LabelManager.setLabels` asks for the next index for every other
/// one (see [`add_retained_outputs`]). The list does not have that label (the
/// journal has it in quotes for a line), it follows from the ones that are
/// there: the journal refuses a rename after which it would be another one.
/// Without an index there it is a default one, and so it is with a default
/// name (`f_1`): the index of a command has braces.
fn label_after_slots(c: &Construction, slots: &[&str]) -> LateLabel {
    let stated = slots.iter().filter(|slot| !slot.is_empty()).count();
    let index = |slot: &&str| {
        let (prefix, index) = slot.split_once("_{")?;
        let index = index.strip_suffix('}')?;
        Some((prefix.to_owned(), index.parse::<usize>().ok()?))
    };
    if stated < 2 || stated == slots.len() {
        return LateLabel::Dormant;
    }
    // A renamed output has no index, the others still tell the first one.
    let next = slots.iter().filter_map(index).max_by_key(|(_, n)| *n);
    let next = next.and_then(|(prefix, last)| {
        (last.max(stated).checked_add(1)?..)
            .find(|n| {
                c.id(&format!("{prefix}_{{{n}}}")).is_none()
                    && (*n >= 10 || c.id(&format!("{prefix}_{n}")).is_none())
            })
            .map(|n| format!("{prefix}_{{{n}}}"))
    });
    next.map_or(LateLabel::Default, LateLabel::Wanted)
}

/// Whether an output may be given the label in a list of output labels.
pub(crate) fn is_free_output_label(label: &str) -> bool {
    is_output_label(label) && check_label(label).is_ok()
}

fn add_clip_outputs(
    c: &mut Construction,
    slots: &[&str],
    defs: Vec<Def>,
    empty_edge: Option<crate::algo::polygon_clip::ClipDef>,
) -> Result<Option<Id>, String> {
    let start = c.checkpoint();
    let owner = add_named_outputs(c, slots, defs)?;
    if let Some((owner, clip)) = owner.zip(empty_edge) {
        let label = format!("\0clipEdge{}", c.len());
        if let Err(error) =
            c.add_output(&label, crate::algo::polygon::unnamed_clip_edge(clip), owner)
        {
            c.discard_since(start);
            return Err(error.to_string());
        }
    }
    Ok(owner)
}

pub(crate) fn add_named_outputs(
    c: &mut Construction,
    slots: &[&str],
    defs: Vec<Def>,
) -> Result<Option<Id>, String> {
    // A command can make fewer outputs than GeoGebra's algorithm has (the
    // second tangent from a point on a circle is undefined at creation and
    // created only for a label); slots for outputs not created may stay empty.
    if defs.len() > slots.len() || slots[defs.len()..].iter().any(|s| !s.is_empty()) {
        return Err(format!(
            "the command creates {} outputs, but {} labels are given",
            defs.len(),
            slots.len()
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for slot in slots {
        if slot.is_empty() {
            continue;
        }
        if !is_output_label(slot) {
            return Err(format!("`{slot}` is not a valid object name"));
        }
        check_label(slot)?;
        if !seen.insert(*slot) {
            return Err(format!("the label `{slot}` is used twice"));
        }
        if c.id(slot).is_some() {
            return Err(format!("object `{slot}` already exists"));
        }
    }
    if seen.is_empty() {
        return Err("no output is given a label".into());
    }
    for (slot, def) in slots.iter().zip(&defs) {
        if !slot.is_empty() {
            probe(c, def)?;
        }
    }
    // All or nothing: a failure after the first object removes it again.
    let at = c.checkpoint();
    let mut first = None;
    for (slot, def) in slots.iter().zip(defs) {
        if !slot.is_empty() {
            let added = match first {
                Some(owner) => c.add_output(slot, def, owner),
                None => c.add(slot, def),
            };
            match added {
                Ok(id) => {
                    first.get_or_insert(id);
                }
                Err(e) => {
                    c.discard_since(at);
                    return Err(e.to_string());
                }
            }
        }
    }
    Ok(first)
}

#[cfg(test)]
mod tests {

    #[test]
    fn retained_file_definitions_share_a_byte_budget_and_release_rolled_back_entries() {
        let mut c = Construction::new();
        let a = exec(&mut c, "a = 1").unwrap().unwrap();
        let before = c.checkpoint();
        let b = exec(&mut c, "b = 2").unwrap().unwrap();
        let source = " ".repeat(16 * 1024 * 1024);
        c.retain_file_definition(b, &source);
        assert_eq!(c.file_definition(b), Some(source.as_str()));
        c.retain_file_definition(a, "a = 1");
        assert_eq!(c.file_definition(a), None);
        let inline = exec(&mut c, "f = Line((1,1),x+y=17)").unwrap().unwrap();
        assert!(c.value(inline).is_defined());
        assert_eq!(c.construction_source(inline), None);
        assert!(exec(&mut c, "FillRow(1,{7})")
            .unwrap_err()
            .contains("source budget"));
        assert!(c.id("A1").is_none());
        c.rollback(before).unwrap();
        c.retain_file_definition(a, "a = 1");
        assert_eq!(c.file_definition(a), Some("a = 1"));
        assert_eq!(c.file_definition(b), None);
        let before = c.checkpoint();
        let b = exec(&mut c, "b = 2").unwrap().unwrap();
        let remaining = &source[..source.len() - "a = 1".len()];
        c.remember_construction_source(b, remaining);
        assert_eq!(c.construction_source(b), Some(remaining));
        c.retain_file_definition(b, "b = 2");
        assert_eq!(c.file_definition(b), None);
        c.rollback(before).unwrap();
        let b = exec(&mut c, "b = 2").unwrap().unwrap();
        c.retain_file_definition(b, "b = 2");
        assert_eq!(c.file_definition(b), Some("b = 2"));
    }

    #[test]
    fn a_parallel_line_accepts_an_inline_equation() {
        // CommandsTest.java:2600 supplies both the point and the equation inline.
        let c = load("f = Line((1,1), x+y=17)").unwrap();
        let f = c.id("f").unwrap();
        assert_eq!(
            c.value(f),
            Value::Line {
                a: 1.0,
                b: 1.0,
                c: -2.0
            }
        );
    }

    #[test]
    fn an_inline_curve_uses_distinct_labels_for_its_coordinates() {
        // CommandsTest.java:3167 creates the curve inside the derivative.
        let c = load("g = ParametricDerivative(Curve(t^2,sin(t),t,-7,7))").unwrap();
        let g = c.id("g").unwrap();
        assert_eq!(c.kind(g), Kind::Curve);
        assert!(c.value(g).is_defined());
        assert_eq!(
            c.ids().filter(|&id| !c.label(id).starts_with('\0')).count(),
            1
        );
    }

    #[test]
    fn length_resolves_inline_curves_with_local_parameters() {
        let script = "k = 3\nn = Length(Curve(k*z, 4*z, z, 0, 10), 2, 3)\n\
                      m = Length(CurveCartesian(3*z, 4*z, z, 0, 10), (3, 5), (6, 9))";
        let mut c = load(script).unwrap();
        let n = c.id("n").unwrap();
        let m = c.id("m").unwrap();
        for id in [n, m] {
            assert!((c.number(id).unwrap() - 5.0).abs() < 1e-8);
        }
        exec(&mut c, "k = 0").unwrap();
        assert!((c.number(n).unwrap() - 4.0).abs() < 1e-8);
    }

    #[test]
    fn tangent_resolves_inline_points_and_curves() {
        let c = load(
            "t = Tangent((0, 1), Curve(cos(z), sin(z), z, 0, π))\n\
                      s = Tangent(Point(Curve(k, k^2, k, 0, 4), 0.5), Curve(k, k^2, k, 0, 4))\n\
                      u = Tangent((1, 1), x^2+y^2=1)",
        )
        .unwrap();
        let line = |name| match c.value(c.id(name).unwrap()) {
            Value::Line { a, b, c } => (a, b, c),
            value => panic!("expected a line, got {value:?}"),
        };
        let (a, b, c0) = line("t");
        assert!((a / b).abs() < 1e-8);
        assert!((c0 / b + 1.0).abs() < 1e-8);
        let (a, b, c0) = line("s");
        assert!((a / b + 4.0).abs() < 1e-4, "slope = {}", -a / b);
        assert!((c0 / b - 4.0).abs() < 1e-4, "intercept = {}", -c0 / b);
        let (a1, b1, c1) = line("u_{1}");
        let (a2, b2, c2) = line("u_{2}");
        assert!((a1 + b1 + c1).abs() < 1e-8);
        assert!((a2 + b2 + c2).abs() < 1e-8);
    }

    #[test]
    fn an_empty_implicit_tangent_discards_inline_arguments() {
        let mut c = load("f(x,y) = x^2 + y^2 - 1\nc = ImplicitCurve(f)").unwrap();
        let before = c.len();
        for line in ["t = Tangent((0, 0), c)", "t = Tangent($arg((0, 0)), c)"] {
            assert_eq!(exec(&mut c, line), Ok(None));
            assert_eq!(c.len(), before);
        }
    }

    #[test]
    fn saved_curve_intersections_reject_overlong_output_lists() {
        let mut c = super::load("q = Curve(t, t^2, t, -2, 2)\ng: y = 100").unwrap();
        let labels = (1..=513).map(|i| format!("P_{{{i}}}")).collect::<Vec<_>>();
        let line = format!("{{{}}} = Intersect(g, q)", labels.join(","));
        let before = c.len();
        let error = super::exec(&mut c, &line).unwrap_err();
        assert_eq!(error, "too many output labels for the curve intersection");
        assert_eq!(c.len(), before);
    }

    use super::*;
    use crate::kernel::Value;

    #[test]
    fn comments_after_an_unmatched_quote_end_at_the_first_hash() {
        let mut c = Construction::new();
        let without_comment = exec(&mut c, "a\"").unwrap_err();
        let with_comment = exec(&mut c, "a\" # this is not a definition = 2").unwrap_err();
        assert_eq!(without_comment, with_comment);
        let id = exec(&mut c, r#"n = Length("a#b") # unmatched " in the comment"#)
            .unwrap()
            .unwrap();
        assert_eq!(c.number(id), Some(3.0));
    }

    #[test]
    fn inline_conic_coefficients_stay_within_the_evaluation_budget() {
        let mut c = Construction::new();
        let before = crate::expr::work_done();
        let id = exec(&mut c, "k = Conic({1, 0.5, -1, 0, 0, 0})")
            .unwrap()
            .unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c.kind(id), Kind::Conic);
        assert!(c.conic(id).is_some());
        assert!(crate::expr::work_done() - before < crate::expr::MAX_EVALUATION_WORK);
    }

    #[test]
    fn a_point_on_an_arc_axis_uses_the_carrier_midpoint() {
        let c = load(
            "O = (1, 2)\nA = (2, 2)\nB = (1, 3)\nr = CircleArc(O, A, B)\n\
             g = FirstAxis(r)\nP = Point(g, 0.5)",
        )
        .unwrap();
        assert_eq!(c.point(c.id("P").unwrap()), Some((1.0, 2.0)));
    }

    #[test]
    fn defined_line_checks_do_not_walk_conditional_ancestors() {
        let mut c = Construction::new();
        exec(&mut c, "A = (0, 0)").unwrap();
        exec(&mut c, "B = (1, 0)").unwrap();
        exec(&mut c, "g0 = Line(A, B)").unwrap();
        for i in 1..=64 {
            let prior = i - 1;
            exec(&mut c, &format!("g{i} = If(true, g{prior}, g{prior})")).unwrap();
        }
        let before = crate::expr::work_done();
        let result = exec(&mut c, "b = Defined(g64)").unwrap().unwrap();
        assert_eq!(c.value(result), Value::Bool(true));
        assert!(crate::expr::work_done() - before < 8);
    }

    #[test]
    fn vector_labels_follow_string_util_is_lower_case() {
        assert!(is_vector_label("a_1"));
        assert!(is_vector_label("\u{3b1}")); // Greek small alpha
        assert!(is_vector_label("\u{142}k")); // Latin small l with stroke
        assert!(is_vector_label("\u{b7}")); // a letter for GeoGebra, unchanged by lower case
        assert!(!is_vector_label("A_1"));
        assert!(!is_vector_label("_p"));
        assert!(!is_vector_label("\u{141}")); // Latin capital L with stroke
        assert!(!is_vector_label("\u{1d44e}")); // mathematical italic small a, outside the BMP
        assert!(!is_vector_label("\u{2170}")); // small roman numeral one, a letter number
        assert!(!is_vector_label(""));
    }

    #[test]
    fn a_colon_after_the_equals_sign_is_part_of_the_definition() {
        let mut c = Construction::new();
        exec(&mut c, "O = (0, 0)").unwrap();
        exec(&mut c, "A = (3, 4)").unwrap();
        c.add(
            "\0radius:k",
            Def::Distance(c.id("O").unwrap(), c.id("A").unwrap()),
        )
        .unwrap();
        let k = exec(&mut c, "k = Circle(O, \0radius:k)").unwrap().unwrap();
        assert_eq!(c.label(k), "k");
        assert_eq!(c.kind(k), crate::Kind::Circle);
        // the label form still reads a colon before the equation
        let a = exec(&mut c, "a: 2x + 3y = 6").unwrap().unwrap();
        assert_eq!(c.label(a), "a");
    }

    #[test]
    fn builds_a_construction_from_text() {
        let c = load(
            "# two circles\n\
             A = (0, 0)\n\
             B = (8, 0)\n\
             r = 5\n\
             k1 = Circle(A, r)\n\
             k2 = Circle(B, r)\n\
             P = Intersect(k1, k2, 1)   # first point\n\
             Q = Intersect(k1, k2, 2)\n\
             d = Distance(P, Q)\n",
        )
        .unwrap();

        assert_eq!(c.len(), 8);
        assert_eq!(c.value(c.id("P").unwrap()), Value::Point { x: 4.0, y: 3.0 });
        assert_eq!(c.value(c.id("d").unwrap()), Value::Number(6.0));
    }

    #[test]
    fn geogebra_parallel_and_perpendicular_forms() {
        let c = load(
            "A = (0, 0)\nB = (4, 0)\nP = (1, 3)\n\
             l = Line(A, B)\ns = Segment(A, B)\n\
             p = Line(P, l)\nq = Line(P, s)\n\
             n = PerpendicularLine(P, l)\nm = Line(A, P)\n",
        )
        .unwrap();
        let v = |n: &str| c.value(c.id(n).unwrap());
        // GeoGebra's raw coefficients: those of l, (0, 4, 0), moved through P.
        assert_eq!(
            v("p"),
            Value::Line {
                a: 0.0,
                b: 4.0,
                c: -12.0
            }
        );
        assert_eq!(v("q"), v("p"));
        assert_eq!(c.kind(c.id("n").unwrap()), Kind::Line);
        let old =
            load("A = (0, 0)\nB = (4, 0)\nP = (1, 3)\nl = Line(A, B)\nn = Perpendicular(P, l)\n")
                .unwrap();
        assert_eq!(old.value(old.id("n").unwrap()), v("n"));
        // Two points still make a plain line.
        assert!(matches!(c.def(c.id("m").unwrap()), Def::Line(..)));
        assert!(matches!(c.def(c.id("p").unwrap()), Def::Parallel { .. }));
    }

    #[test]
    fn a_colon_assignment_updates_an_existing_slider() {
        let mut c = load("a = Slider(0, 4)\nb = 2 a").unwrap();
        let slider = c.id("a").unwrap();
        assert!(is_slider_assignment(&c, "a: 3"));
        assert_eq!(slider_assignment_target(&c, "a: 3"), Some(slider));
        assert_eq!(slider_assignment_target(&c, "a := 3"), Some(slider));
        assert_eq!(exec(&mut c, "a: 3"), Ok(None));
        assert_eq!(c.id("a"), Some(slider));
        assert_eq!(c.value(c.id("b").unwrap()), Value::Number(6.0));
    }

    #[test]
    fn set_construction_step_script_and_labelled_forms() {
        // One object exists, so every set is clamped to step 0; the labelled
        // form also creates no object, exactly like GeoGebra's processor.
        let mut c = load("cs = ConstructionStep()\n").unwrap();
        assert_eq!(c.number(c.id("cs").unwrap()), Some(1.0));
        assert!(exec(&mut c, "SetConstructionStep(2)").unwrap().is_none());
        assert_eq!(c.number(c.id("cs").unwrap()), Some(1.0));
        assert!(exec(&mut c, "a = SetConstructionStep(9)")
            .unwrap()
            .is_none());
        assert!(c.id("a").is_none());
        assert_eq!(c.number(c.id("cs").unwrap()), Some(1.0));

        let err = load("SetConstructionStep(x)\n").err().unwrap();
        assert!(
            err.message.contains("`x` is not a number"),
            "{}",
            err.message
        );
    }

    #[test]
    fn line_arity_is_checked_before_retrying_anonymous_arguments() {
        let mut c = load("A = (0,0)\nB = (1,1)").unwrap();
        let before = c.len();
        let error = exec(&mut c, "l = Line(Line(A,B))").unwrap_err();
        assert!(error.contains("does not take 1"), "{error}");
        assert_eq!(c.len(), before);
        let error = exec(&mut c, "l = Line(Line(A))").unwrap_err();
        assert_eq!(error, "`Line` does not take 1 argument(s)");
        assert_eq!(c.len(), before);
        let id = exec(&mut c, "m = Line(A, B + B)").unwrap().unwrap();
        assert_eq!(c.kind(id), Kind::Line);
    }

    #[test]
    fn reports_the_failing_line() {
        let err = load("A = (0, 0)\nl = Line(A, Z)\n").err().unwrap();
        assert_eq!(err.line, 2);
        assert!(err.message.contains("unknown object `Z`"));

        let err = load("A = (0, 0)\nB = (1, 1)\nx = Intersect(A, B)\n")
            .err()
            .unwrap();
        assert_eq!(err.line, 3);

        let err = load("A = Foo(1)\n").err().unwrap();
        assert!(err.message.contains("unknown command"));

        let err = load("A = (0, 0)\nB = (1, 1)\nl = Line(A)\n").err().unwrap();
        assert!(err.message.contains("does not take 1"));
    }

    #[test]
    fn labels_several_outputs_like_geogebra() {
        let mut c = load(
            "A = (0, 0)\nr = 2\nk = Circle(A, r)\nP = (5, 1)\nB = (4, 0)\nC = (0, 1)\n\
             l = Line(A, B)\nm = Line(A, C)\n",
        )
        .unwrap();
        // two defined outputs: indexed labels, the plain name is not used
        let first = exec(&mut c, "t = Tangent(P, k)").unwrap().unwrap();
        assert_eq!(c.label(first), "t_{1}");
        assert!(c.id("t_{2}").is_some() && c.id("t").is_none());
        // the prefix is the name up to the first `_`
        exec(&mut c, "w_7 = AngularBisector(l, m)").unwrap();
        assert!(c.id("w_{1}").is_some() && c.id("w_{2}").is_some());
        // a short label `b_1` blocks the index 1
        exec(&mut c, "b_1 = (1, 1)").unwrap();
        exec(&mut c, "b = AngularBisector(l, m)").unwrap();
        assert!(c.id("b_{1}").is_none());
        assert!(c.id("b_{2}").is_some() && c.id("b_{3}").is_some());
        // an existing name is an error
        let e = exec(&mut c, "k = Tangent(P, k)").unwrap_err();
        assert!(e.contains("already exists"), "{e}");
    }

    #[test]
    fn a_single_defined_output_gets_the_plain_label() {
        let c = load(
            "A = (0, 0)\nr = 5\nk = Circle(A, r)\nP = (3, 4)\nt = Tangent(P, k)\n\
             B = (4, 0)\nC = (0, 2)\nD = (-4, 2)\nl = Line(A, B)\nm = Line(C, D)\n\
             b = AngularBisector(l, m)\n",
        )
        .unwrap();
        // P on the circle: GeoGebra labels only the first tangent
        assert!(c.id("t").is_some() && c.id("t_{1}").is_none() && c.id("t_{2}").is_none());
        // parallel lines with opposite directions: only the second bisector
        // is defined, and it gets the plain label
        let b = c.id("b").unwrap();
        assert!(matches!(
            c.def(b),
            Def::Lines(crate::algo::lines::LineDef::AngleBisectorLines { which: 1, .. })
        ));
        assert_eq!(
            c.value(b),
            Value::Line {
                a: 0.0,
                b: 1.0,
                c: -1.0
            }
        );
    }

    #[test]
    fn explicit_output_labels() {
        let mut c = load(
            "A = (0, 0)\nr = 2\nk = Circle(A, r)\nP = (5, 1)\nB = (4, 0)\nC = (0, 1)\n\
             l = Line(A, B)\nm = Line(A, C)\n",
        )
        .unwrap();
        let first = exec(&mut c, "{t_{1}, t_{2}} = Tangent(P, k)")
            .unwrap()
            .unwrap();
        assert_eq!(c.label(first), "t_{1}");
        assert!(c.id("t_{2}").is_some() && c.id("t").is_none());
        // An empty script slot is retained without a public label.
        exec(&mut c, "{u, } = Tangent(P, k)").unwrap();
        assert!(c.id("u").is_some() && c.len() == 12);
        exec(&mut c, "{, w} = Tangent(P, k)").unwrap();
        assert!(matches!(
            c.def(c.id("w").unwrap()),
            Def::Lines(crate::algo::lines::LineDef::TangentPoint { which: 1, .. })
        ));
        // the labels do not depend on how many outputs are defined
        exec(&mut c, "{b1, b2} = AngularBisector(l, m)").unwrap();
        assert!(c.id("b1").is_some() && c.id("b2").is_some());
        // The second tangent from a point on the circle starts undefined
        // even when a label is supplied (`equalLines`).
        exec(&mut c, "T = (2, 0)").unwrap();
        exec(&mut c, "{o, } = Tangent(T, k)").unwrap();
        exec(&mut c, "T2 = (0, 2)").unwrap();
        exec(&mut c, "{o2, , } = Tangent(T2, k)").unwrap();
        let n = c.len();
        exec(&mut c, "{o3, o4} = Tangent(T, k)").unwrap();
        assert_eq!(c.len(), n + 2);
        assert!(c.id("o").is_some() && c.id("o2").is_some());
        let (o3, o4) = (c.id("o3").unwrap(), c.id("o4").unwrap());
        assert!(matches!(c.value(o3), Value::Line { .. }));
        assert!(matches!(c.value(o4), Value::Undefined));
        let e = exec(&mut c, "{o5, o6, o7} = Tangent(T, k)").unwrap_err();
        assert!(e.contains("creates 2 outputs, but 3 labels"), "{e}");
        // still undefined while T stays on the circle, defined once it leaves
        let t = c.id("T").unwrap();
        c.move_point(t, 0.0, -2.0).unwrap();
        assert!(matches!(c.value(o4), Value::Undefined));
        c.move_point(t, 5.0, 0.0).unwrap();
        assert!(matches!(c.value(o4), Value::Line { .. }));
        // and from then on the polar again, as `equalLines` stays false
        c.move_point(t, 2.0, 0.0).unwrap();
        assert!(matches!(c.value(o4), Value::Line { .. }));
        // an output that is undefined at creation is still created when it has a label
        exec(&mut c, "Q = (4, 1)").unwrap();
        exec(&mut c, "{s1, s2} = Tangent(A, k)").unwrap();
        assert!(c.id("s1").is_some() && c.id("s2").is_some());
    }

    #[test]
    fn explicit_output_labels_fail_cleanly() {
        let mut c = load("A = (0, 0)\nr = 2\nk = Circle(A, r)\nP = (5, 1)\n").unwrap();
        let n = c.len();
        for line in [
            "{t_{1}, t_{2} = Tangent(P, k)",
            "{t_{1}, t_{2}} Tangent(P, k)",
            "{t_{1}} = Tangent(P, k)",
            "{t_{1}, t_{2}, t_{3}} = Tangent(P, k)",
            "{, , t} = Tangent(P, k)",
            "{a, a} = Tangent(P, k)",
            "{A, b} = Tangent(P, k)",
            "{, } = Tangent(P, k)",
            "{a, 1b} = Tangent(P, k)",
            "{a, b} = Circle(A, r)",
            "{a, b} = (1, 2)",
            "{a, b} = Tangent(P, Z)",
            "{a, b} = Foo(P)",
            "{a, b} = Polygon(A, A, A)",
            "{}",
            "{",
            "}{",
        ] {
            assert!(exec(&mut c, line).is_err(), "{line}");
            assert_eq!(c.len(), n, "{line}");
        }
        let e = exec(&mut c, "{a, b} = Foo(P)").unwrap_err();
        assert!(e.contains("unknown command `Foo`"), "{e}");
        let e = exec(&mut c, "{a, b} = Circle(A, r)").unwrap_err();
        assert!(e.contains("does not create several"), "{e}");
    }

    #[test]
    fn forced_point_and_vector_forms() {
        let mut c = Construction::new();
        exec(&mut c, "a = $point(1, 2)").unwrap();
        exec(&mut c, "B = $vector(3, 4)").unwrap();
        exec(&mut c, "c = (5, 6)").unwrap();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Point { x: 1.0, y: 2.0 });
        assert_eq!(
            c.value(c.id("B").unwrap()),
            Value::Vector { x: 3.0, y: 4.0 }
        );
        assert_eq!(c.kind(c.id("c").unwrap()), Kind::Vector);
        // a lower-case point can be moved like any free point
        c.move_point(c.id("a").unwrap(), 7.0, 8.0).unwrap();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Point { x: 7.0, y: 8.0 });
        assert!(exec(&mut c, "d = $point(1)").is_err());
        assert!(exec(&mut c, "d = $point(1, x)").is_err());
        let a = c.id("a").unwrap();
        assert_eq!(exec(&mut c, "a = $vector(1, 2)").unwrap(), Some(a));
        assert_eq!(c.value(a), Value::Vector { x: 1.0, y: 2.0 });
    }

    #[test]
    fn labelled_common_tangents_of_coincident_conics_are_undefined() {
        let c = load(
            "k = Conic({1, 1, -1, 0, 0, 0})\nh = Conic({1, 1, -1, 0, 0, 0})\n\
             {t_{1}, t_{2}, t_{3}, t_{4}} = Tangent(k, h)",
        )
        .unwrap();
        for label in ["t_{1}", "t_{2}", "t_{3}", "t_{4}"] {
            let id = c.id(label).unwrap();
            assert_eq!(c.kind(id), Kind::Line);
            assert_eq!(c.value(id), Value::Undefined);
        }
    }
}
