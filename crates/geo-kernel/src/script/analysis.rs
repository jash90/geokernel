//! Input resolution for function-analysis commands with live construction outputs.

use super::{add_named_outputs, add_outputs, define_cartesian_curve, index_label, split_call};
use crate::algo::analysis::{AnalysisDef, CurvatureKind, Mode, SplineInput};
use crate::algo::calculus::CalculusDef;
use crate::expr;
use crate::kernel::locus::NumericLocus;
use crate::{Construction, Def, Id, Kind, LocusDef};

pub(super) fn exec(c: &mut Construction, label: &str, rhs: &str) -> Option<Result<Id, String>> {
    let (command, args) = split_call(rhs)?;
    match command {
        "SlopeField" if args.len() != 1 => return Some(add_ode(c, label, command, &args)),
        "SolveODE" | "NSolveODE" => return Some(add_ode(c, label, command, &args)),
        "Curve" | "CurveCartesian" => return Some(cartesian(c, label, &args)),
        "Curvature" | "CurvatureVector" | "OsculatingCircle" => {
            return Some(curvature(c, label, command, &args));
        }
        "ParametricDerivative" | "Spline" | "BezierCurve" => {
            return Some(derived_curve(c, label, command, &args));
        }
        "Asymptote"
            if matches!(&args[..], [a] if
            c.id(a).is_none_or(|id| c.kind(id) == Kind::Function)) =>
        {
            return Some((|| {
                let f = function(c, args[0])?;
                let source = format!("Asymptote({})", c.label(f));
                expr::define(c, label, &source, false)
            })());
        }
        "Function" if args.len() >= 3 => return Some(restrict(c, label, &args, false)),
        // `Function()`: the empty data function
        "Function" if args == [""] => {
            return Some(
                c.add(label, Def::Calculus(CalculusDef::EmptyData))
                    .map_err(|e| e.to_string()),
            );
        }
        "DataFunction" => return Some(data_function(c, label, &args)),
        // `Function(list)`: the freehand function of a list
        "Function" if args.len() == 1 => {
            return Some(argument(c, args[0], Kind::List).and_then(|list| {
                let list = packed(list)?;
                c.add(label, Def::Calculus(CalculusDef::Freehand { list }))
                    .map_err(|e| e.to_string())
            }));
        }
        "IsVertexForm" if matches!(&args[..], [arg] if arg.starts_with("Function(")) => {
            return Some((|| {
                let hidden = format!("\0arg{}", c.len());
                let id = exec(c, &hidden, args[0]).ok_or("IsVertexForm needs a function")??;
                let input = format!("IsVertexForm({})", c.label(id));
                expr::define(c, label, &input, false)
            })());
        }
        "$functionInterval" => return Some(restrict(c, label, &args, true)),
        "Root" if args.len() == 2 && args.iter().all(|arg| is_function(c, arg)) => {
            return Some(
                super::define_resolved(c, label, &format!("Intersect({})", args.join(", ")))
                    .and_then(|id| id.ok_or_else(|| "no intersection output".into())),
            );
        }
        _ => {}
    }
    Some(resolve_outputs(c, command, &args)?.and_then(|defs| add_analysis_outputs(c, label, defs)))
}

fn add_analysis_outputs(c: &mut Construction, label: &str, defs: Vec<Def>) -> Result<Id, String> {
    if defs.len() < 2 {
        return add_outputs(c, label, defs);
    }
    if c.id(label).is_some() {
        return Err(format!("object `{label}` already exists"));
    }
    // Conditional polynomial commands label slots before clearing those
    // outside the condition. ODE systems also have one slot per equation.
    let prefix = label
        .split('_')
        .next()
        .filter(|p| !p.is_empty())
        .unwrap_or("a");
    let start = c.checkpoint();
    let mut first = None;
    for def in defs {
        let label = index_label(c, prefix);
        let added = match first {
            Some(owner) if matches!(def, Def::Analysis(AnalysisDef::Root { .. })) => {
                c.add_output(&label, def, owner)
            }
            _ => c.add(&label, def),
        };
        match added {
            Ok(id) => {
                first.get_or_insert(id);
            }
            Err(err) => {
                c.discard_since(start);
                return Err(err.to_string());
            }
        }
    }
    first.ok_or_else(|| "missing analysis output".into())
}

pub(super) fn exec_slots(
    c: &mut Construction,
    slots: &[&str],
    rhs: &str,
) -> Option<Result<Option<Id>, String>> {
    let (command, args) = split_call(rhs)?;
    let start = c.checkpoint();
    let result = match (command, args.as_slice()) {
        ("Root", [a, b]) if is_function(c, a) && is_function(c, b) => {
            return Some(super::exec_slots(c, slots, &format!("Intersect({a}, {b})")));
        }
        ("NSolveODE", _) => resolve_system(c, &args),
        _ => resolve_outputs(c, command, &args)?,
    }
    .and_then(|mut defs| {
        let written = slots.len();
        let current = defs.len();
        let mut slots = slots.to_vec();
        if let Some(Def::Analysis(def)) = defs.first() {
            // Another view can show more roots than the line has names.
            if def.uses_view() {
                slots.resize(slots.len().max(defs.len()), "");
            }
        }
        if let Some(Def::Analysis(AnalysisDef::Root { input, .. })) = defs.first().copied() {
            if input.grows() {
                defs.extend((defs.len()..slots.len()).filter_map(|slot| input.slot(slot)));
            }
        }
        // AlgoRoots still writes its trailing vacant slots. Keep them
        // after a file read, so an undefined point with a reader does
        // not become the last slot of a shorter command. A leading or
        // interior hole has different growth rules in the reader.
        if c.file_slots()
            && matches!(defs.first(), Some(Def::Analysis(d)) if d.removable_slot().is_some())
        {
            let named = slots.iter().take_while(|slot| !slot.is_empty()).count();
            if named > 0
                && named >= current
                && named < written
                && written == defs.len()
                && slots[named..].iter().all(|slot| slot.is_empty())
            {
                let vacant = defs.split_off(named);
                let first = add_named_outputs(c, &slots[..named], defs)?;
                for def in vacant {
                    c.add_empty_interval_slot(def, first)
                        .map_err(|e| e.to_string())?;
                }
                return Ok(first);
            }
        }
        add_named_outputs(c, &slots, defs)
    });
    if result.is_err() {
        c.discard_since(start);
    }
    Some(result)
}

pub(crate) fn is_analysis(command: &str) -> bool {
    matches!(
        command,
        "Root"
            | "Roots"
            | "Extremum"
            | "TurningPoint"
            | "InflectionPoint"
            | "ComplexRoot"
            | "RemovableDiscontinuity"
    )
}

/// A coordinate accessor consumes only the first result of the command.
pub(super) fn first_point(c: &mut Construction, source: &str) -> Option<String> {
    let (command, args) = split_call(source)?;
    let first = resolve_outputs(c, command, &args)?
        .ok()?
        .into_iter()
        .next()?;
    let label = format!("\0arg{}", c.len());
    c.add(&label, first).ok()?;
    Some(label)
}

/// A point command used directly inside braces contributes all of its
/// current output slots, including undefined slots of a restricted polynomial.
pub(super) fn list_points(c: &mut Construction, source: &str) -> Option<String> {
    let (command, args) = split_call(source)?;
    // AlgoDependentList collects the homogeneous outputs of an anonymous
    // vertex command. Keep live point definitions as for a named command.
    if matches!(command, "Vertex" | "Corner") {
        let region = super::PointDef::inequality_source(c, command, &args)
            .or_else(|| super::PointDef::inline_inequality_source(c, command, &args))?;
        let defs = super::inequality_vertex_outputs(c, region).ok()?;
        return hidden_points(c, defs);
    }
    let defs = resolve_outputs(c, command, &args)?.ok()?;
    hidden_points(c, defs)
}

pub(super) fn live_inequality_vertices(c: &mut Construction, source: &str) -> Option<String> {
    let (command @ ("Vertex" | "Corner"), args) = split_call(source)? else {
        return None;
    };
    let region = super::PointDef::inequality_source(c, command, &args)
        .or_else(|| super::PointDef::inline_inequality_source(c, command, &args))?;
    let first = super::inequality_vertex_outputs(c, region)
        .ok()?
        .into_iter()
        .next()?;
    let anchor = c.add(&format!("\0arg{}", c.len()), first).ok()?;
    crate::expr::inequality_vertex_list(c, anchor)
}

pub(super) fn hidden_points(c: &mut Construction, defs: Vec<Def>) -> Option<String> {
    let mut labels = Vec::with_capacity(defs.len());
    let mut first = None;
    for def in defs {
        let label = format!("\0arg{}", c.len());
        let id = match first {
            Some(owner) => c.add_output(&label, def, owner),
            None => c.add(&label, def),
        }
        .ok()?;
        first.get_or_insert(id);
        labels.push(label);
    }
    Some(labels.join(", "))
}

pub(super) fn existing_outputs(
    c: &Construction,
    command: &str,
    args: &[&str],
) -> Option<Result<Vec<Def>, String>> {
    if command == "NSolveODE" {
        return Some((|| {
            let ids = args
                .iter()
                .map(|arg| super::object(c, arg).and_then(packed))
                .collect::<Result<Vec<_>, _>>()?;
            system_defs(
                c,
                ids.try_into().map_err(|_| "invalid NSolveODE arguments")?,
            )
        })());
    }
    if let ("Root", [a, b]) = (command, args) {
        if is_function(c, a) && is_function(c, b) {
            return crate::algo::intersect::parse_multi(c, "Intersect", args).map(Ok);
        }
    }
    if !is_analysis(command) {
        return None;
    }
    Some(outputs(c, command, args, |arg| c.id(arg)))
}

fn resolve_outputs(
    c: &mut Construction,
    command: &str,
    args: &[&str],
) -> Option<Result<Vec<Def>, String>> {
    if !is_analysis(command) {
        return None;
    }
    Some((|| {
        let [source, parameters @ ..] = args else {
            return Err(format!("{command} needs a function"));
        };
        if let Some(line) = c
            .id(source)
            .filter(|&id| linear_root(c, id, command, parameters))
        {
            return Ok(AnalysisDef::outputs(c, line, Mode::Polynomial));
        }
        let function = function(c, source)?;
        let params: Vec<_> = parameters
            .iter()
            .map(|param| argument(c, param, Kind::Number))
            .collect::<Result<_, _>>()?;
        let ids = std::iter::once(function).chain(params).collect::<Vec<_>>();
        let mut next = ids.into_iter();
        outputs(c, command, args, |_| next.next())
    })())
}

fn linear_root(c: &Construction, id: Id, command: &str, rest: &[&str]) -> bool {
    command == "Root"
        && rest.is_empty()
        && matches!(c.kind(id), Kind::Line | Kind::Segment | Kind::Ray)
}

fn outputs(
    c: &Construction,
    command: &str,
    args: &[&str],
    mut id: impl FnMut(&str) -> Option<Id>,
) -> Result<Vec<Def>, String> {
    let [source, rest @ ..] = args else {
        return Err(format!("{command} needs a function"));
    };
    let function = id(source)
        .filter(|&id| c.kind(id) == Kind::Function || linear_root(c, id, command, rest))
        .ok_or_else(|| format!("{command} needs a function"))?;
    let mode = Mode::parse(command, rest, |arg| {
        let id = id(arg)
            .filter(|&id| c.kind(id).is_number())
            .ok_or_else(|| format!("{command} needs numeric bounds or a seed"))?;
        packed(id)
    })?;
    Ok(AnalysisDef::outputs(c, function, mode))
}

fn is_function(c: &Construction, text: &str) -> bool {
    c.id(text).is_some_and(|id| c.kind(id) == Kind::Function)
}

pub(super) fn function(c: &mut Construction, text: &str) -> Result<Id, String> {
    if let Some(id) = c.id(text).filter(|&id| c.kind(id) == Kind::Function) {
        return Ok(id);
    }
    let label = format!("\0arg{}", c.len());
    expr::define_function(c, &label, text, "x")
}

pub(super) fn argument(c: &mut Construction, text: &str, kind: Kind) -> Result<Id, String> {
    if let Some(id) = c
        .id(text)
        .filter(|&id| c.kind(id) == kind || kind == Kind::Number && c.kind(id).is_number())
    {
        return Ok(id);
    }
    let label = format!("\0arg{}", c.len());
    if expr::argument_object(c, text, &label, kind) {
        return c
            .id(&label)
            .ok_or_else(|| format!("missing argument `{text}`"));
    }
    Err(format!("expected a {kind}, got `{text}`"))
}

/// `CmdDataFunction`: no argument, two lists, or two lists and the
/// expression that takes the place of `x`, which calls the function of the
/// lists.
pub(super) fn data_function(
    c: &mut Construction,
    label: &str,
    args: &[&str],
) -> Result<Id, String> {
    let (xs, ys, value) = match *args {
        [""] => {
            let def = Def::Calculus(CalculusDef::EmptyData);
            return c.add(label, def).map_err(|e| e.to_string());
        }
        [xs, ys] | [xs, ys, "x"] => (xs, ys, None),
        [xs, ys, value] => (xs, ys, Some(value)),
        _ => return Err("DataFunction needs two lists".into()),
    };
    let data = Def::Calculus(CalculusDef::Data {
        xs: packed(argument(c, xs, Kind::List)?)?,
        ys: packed(argument(c, ys, Kind::List)?)?,
    });
    let Some(value) = value else {
        return c.add(label, data).map_err(|e| e.to_string());
    };
    let hidden = format!("\0arg{}", c.len());
    let data = c.add(&hidden, data).map_err(|e| e.to_string())?;
    expr::define_function_at(c, label, data, value)
}

/// A saved definition can use a data function on its own or beside other
/// terms. Its anonymous arguments belong to the completed definition.
pub(super) fn data_function_expression(
    c: &mut Construction,
    label: &str,
    rhs: &str,
    variable: &str,
) -> Result<Option<Id>, String> {
    if !rhs.contains("DataFunction") {
        return Ok(None);
    }
    let before = c.checkpoint();
    let result = if let Some(("DataFunction", args)) = split_call(rhs.trim()) {
        data_function(c, label, &args).map(Some)
    } else {
        inline_data_functions(c, rhs, variable).and_then(|lowered| {
            lowered
                .map(|body| expr::define_function(c, label, &body, variable))
                .transpose()
        })
    };
    if result.is_err() {
        c.discard_since(before);
    }
    result
}

/// `CmdDataFunction.simplify`: each `DataFunction(xs, ys[, value])` of an
/// expression becomes a hidden data function applied to `value`, in which
/// `x` stands for the variable of the function defined (`replaceVariables`),
/// or to that variable. `None` when the expression names no such command.
fn inline_data_functions(
    c: &mut Construction,
    rhs: &str,
    variable: &str,
) -> Result<Option<String>, String> {
    const NAME: &str = "DataFunction";
    let mut out = String::with_capacity(rhs.len());
    let mut rest = rhs;
    let mut found = false;
    while let Some(at) = command_at(rest, NAME) {
        let open = at + NAME.len();
        let Some(close) = closing_bracket(&rest[open..])?.map(|i| open + i) else {
            break;
        };
        let call = format!("{NAME}({})", &rest[open + 1..close]);
        let Some((_, args)) = split_call(&call) else {
            break;
        };
        let (data, value) = match *args {
            [""] => (Def::Calculus(CalculusDef::EmptyData), None),
            [xs, ys] => (data_of(c, xs, ys)?, None),
            [xs, ys, value] => (data_of(c, xs, ys)?, Some(value)),
            _ => return Err("DataFunction needs two lists".into()),
        };
        let value = match value {
            Some(value) => {
                let value =
                    inline_data_functions(c, value, variable)?.unwrap_or_else(|| value.to_owned());
                if variable == "x" {
                    value
                } else {
                    expr::rename_x(&value, variable)
                }
            }
            None => variable.to_owned(),
        };
        let hidden = format!("\0arg{}", c.len());
        c.add(&hidden, data).map_err(|e| e.to_string())?;
        out.push_str(&rest[..at]);
        out.push_str(&format!("{hidden}({value})"));
        rest = &rest[close + 1..];
        found = true;
    }
    if !found {
        return Ok(None);
    }
    out.push_str(rest);
    Ok(Some(out))
}

fn data_of(c: &mut Construction, xs: &str, ys: &str) -> Result<Def, String> {
    Ok(Def::Calculus(CalculusDef::Data {
        xs: packed(argument(c, xs, Kind::List)?)?,
        ys: packed(argument(c, ys, Kind::List)?)?,
    }))
}

/// The byte offset of the first unquoted call of `name` followed by `(` or
/// `[` that is not the end of a longer name.
fn command_at(text: &str, name: &str) -> Option<usize> {
    super::unquoted(text).find_map(|(i, _)| {
        let tail = text[i..].strip_prefix(name)?;
        let before = text[..i].chars().next_back();
        // `2DataFunction[...]` is a product
        (before.is_none_or(|ch| !(ch.is_alphabetic() || ch == '_')) && tail.starts_with(['(', '[']))
            .then_some(i)
    })
}

/// The offset of the bracket that closes the one `text` starts with.
fn closing_bracket(text: &str) -> Result<Option<usize>, String> {
    let mut depth = 0;
    for (i, ch) in super::unquoted(text) {
        match ch {
            '(' | '{' | '[' => {
                depth += 1;
                if depth > expr::MAX_DEPTH {
                    return Err("data function argument is nested too deeply".into());
                }
            }
            ')' | '}' | ']' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(Some(i));
                }
            }
            _ => {}
        }
    }
    Ok(None)
}

fn restrict(c: &mut Construction, label: &str, args: &[&str], legacy: bool) -> Result<Id, String> {
    let (source, name, a, b) = match *args {
        [source, a, b] => (source, "x", a, b),
        [source, variable, a, b] if !variable.is_empty() => (source, variable, a, b),
        _ => {
            return Err("Function needs a function, optional local variable and two bounds".into())
        }
    };
    // CmdFunction names the variable with the printed argument. Only a
    // name that can be parsed as a variable binds occurrences in the input.
    let variable = if super::is_identifier(name) {
        name
    } else {
        "x"
    };
    let value = if is_function(c, source) {
        format!("{source}({variable})")
    } else {
        source.to_owned()
    };
    let body = format!("If(({a}) <= {variable} <= ({b}), {value})");
    let id = if legacy {
        let id = expr::define_function_interval(c, label, &body, variable)?;
        c.remember_construction_source(id, &format!("$functionInterval({})", args.join(", ")));
        id
    } else {
        expr::define_parametric_coordinate(c, label, &body, variable)?
    };
    if variable != name {
        let printed = expr::parameter_expression(c, name);
        expr::set_function_parameter_name(c, id, printed.as_deref().unwrap_or(name));
    }
    Ok(id)
}

fn packed(id: Id) -> Result<u32, String> {
    u32::try_from(id.0).map_err(|_| "argument index is too large".to_owned())
}

fn resolve_system(c: &mut Construction, args: &[&str]) -> Result<Vec<Def>, String> {
    let [functions, start, initial, end] = *args else {
        return Err("NSolveODE needs a function list, a start, initial values and an end".into());
    };
    let args = [
        packed(argument(c, functions, Kind::List)?)?,
        packed(argument(c, start, Kind::Number)?)?,
        packed(argument(c, initial, Kind::List)?)?,
        packed(argument(c, end, Kind::Number)?)?,
    ];
    system_defs(c, args)
}

fn system_defs(c: &Construction, args: [u32; 4]) -> Result<Vec<Def>, String> {
    let count = NumericLocus::system_size(c, args)
        .ok_or("NSolveODE needs equally sized nonempty lists of functions and numbers")?;
    Ok((0..count)
        .map(|slot| {
            Def::Locus(LocusDef::Numeric(NumericLocus::System {
                args,
                slot: slot as u8,
            }))
        })
        .collect())
}

fn add_ode(c: &mut Construction, label: &str, command: &str, args: &[&str]) -> Result<Id, String> {
    let slope = |c: &mut Construction, text| {
        if let Some(id) = c
            .id(text)
            .filter(|&id| matches!(c.kind(id), Kind::Function | Kind::FunctionNVar))
        {
            packed(id)
        } else {
            let label = format!("\0arg{}", c.len());
            packed(expr::define_slope(c, &label, text)?)
        }
    };
    if command == "NSolveODE" {
        let defs = resolve_system(c, args)?;
        return add_analysis_outputs(c, label, defs);
    }
    // the one- and two-argument symbolic forms (`AlgoSolveODECas`): a
    // function, a function of two variables or a curve, and a point. A
    // number is no function here (`CasEvaluableFunction`)
    if command == "SolveODE" && matches!(args.len(), 1 | 2) {
        let source = match c.id(args[0]) {
            Some(id)
                if matches!(
                    c.kind(id),
                    Kind::Function | Kind::FunctionNVar | Kind::Curve
                ) =>
            {
                packed(id)?
            }
            Some(_) => return Err("SolveODE needs a function or a curve".into()),
            None => match expr::slope_variables(c, args[0]) {
                Some((false, false)) => {
                    return Err("SolveODE needs a function or a curve".into());
                }
                // a slope in `x` alone is a function of one variable
                Some((true, false)) => {
                    let label = format!("\0arg{}", c.len());
                    match expr::argument_function(c, args[0], &label) {
                        Some(id) => packed(id)?,
                        None => slope(c, args[0])?,
                    }
                }
                _ => slope(c, args[0])?,
            },
        };
        let point = match args.get(1) {
            Some(point) => Some(packed(argument(c, point, Kind::Point)?)?),
            None => None,
        };
        // the arbitrary constant of the general solution is a free number
        // (`ArbitraryConstantRegistry`): one a saved file brought, else a
        // new `c_n` with its start value
        let checkpoint = c.checkpoint();
        let mut constant = None;
        if point.is_none() {
            if let Some(start) =
                crate::algo::calculus::symbolic_ode_constant(c, Id(source as usize))
            {
                constant = Some(c.arbitrary_constant(start)?);
            }
        }
        let added = c.add(
            label,
            Def::Calculus(CalculusDef::SymbolicOde {
                source,
                point,
                constant,
            }),
        );
        if added.is_err() {
            c.discard_since(checkpoint);
        }
        return added.map_err(|e| e.to_string());
    }
    let functions = match (command, args.len()) {
        ("SlopeField", 2 | 3 | 7) | ("SolveODE", 5) => 1,
        ("SolveODE", 6) => 2,
        ("SolveODE", 8) => 3,
        _ => return Err(format!("unsupported {command} arguments")),
    };
    let mut ids = [0; 8];
    for (i, &text) in args.iter().enumerate() {
        let of_y = |c: &Construction| expr::slope_variables(c, text) == Some((false, true));
        ids[i] = if functions == 3 && i < functions && of_y(c) {
            // The coefficients have one variable, whatever its name.
            let label = format!("\0arg{}", c.len());
            packed(expr::define_function_of_y(c, &label, text)?)?
        } else if i < functions {
            slope(c, text)?
        } else {
            packed(argument(c, text, Kind::Number)?)?
        };
    }
    let def = match command {
        "SlopeField" => NumericLocus::Slope {
            function: ids[0],
            options: ids[1..7].try_into().unwrap(),
            count: (args.len() - 1) as u8,
        },
        _ => match functions {
            1 => NumericLocus::First(ids[..5].try_into().unwrap()),
            2 => NumericLocus::Parametric(ids[..6].try_into().unwrap()),
            _ => NumericLocus::Second(ids),
        },
    };
    c.add(label, Def::Locus(LocusDef::Numeric(def)))
        .map_err(|e| e.to_string())
}

fn cartesian(c: &mut Construction, label: &str, args: &[&str]) -> Result<Id, String> {
    if let [coordinates, parameter, start, end] = *args {
        if let Some(("Vector", args)) = split_call(coordinates) {
            if let [point] = args.as_slice() {
                if !super::is_identifier(parameter) {
                    return Err("`Curve` needs a parameter name".into());
                }
                let x = format!("\0arg{}", c.len());
                expr::define_parametric_coordinate(c, &x, &format!("x({point})"), parameter)?;
                let y = format!("\0arg{}", c.len());
                expr::define_parametric_coordinate(c, &y, &format!("y({point})"), parameter)?;
                // A Vector command constructs a vector at the initial local
                // value. A point expression supplies live coordinates in t.
                return define_cartesian_curve(
                    c,
                    label,
                    &[
                        &format!("{x}({start})"),
                        &format!("{y}({start})"),
                        parameter,
                        start,
                        end,
                    ],
                );
            }
        }
        let x = format!("x({coordinates})");
        let y = format!("y({coordinates})");
        return define_cartesian_curve(c, label, &[&x, &y, parameter, start, end]);
    }
    define_cartesian_curve(c, label, args)
}

fn curvature(
    c: &mut Construction,
    label: &str,
    command: &str,
    args: &[&str],
) -> Result<Id, String> {
    let [point, source] = *args else {
        return Err(format!(
            "{command} needs a point and a function, curve or conic"
        ));
    };
    let point = argument(c, point, Kind::Point)?;
    let source = if let Some(id) = c.id(source) {
        id
    } else if split_call(source).is_some_and(|(cmd, _)| {
        matches!(
            cmd,
            "Curve"
                | "CurveCartesian"
                | "Circle"
                | "Ellipse"
                | "Hyperbola"
                | "Parabola"
                | "Conic"
                | "Spline"
                | "BezierCurve"
        )
    }) {
        let hidden = format!("\0curve{}", c.len());
        super::define_after_label(c, &hidden, source)?.ok_or("missing curve")?
    } else {
        function(c, source)?
    };
    let output = match command {
        "Curvature" => CurvatureKind::Scalar,
        "CurvatureVector" => CurvatureKind::Vector,
        _ => CurvatureKind::Circle,
    };
    c.add(
        label,
        Def::Analysis(AnalysisDef::Curvature {
            point,
            source,
            output,
        }),
    )
    .map_err(|e| e.to_string())
}

/// `CmdSpline` refuses a degree below 3 or above the number of points, when
/// it is given one. The degree can stop to fit later, so a replay makes the
/// spline all the same.
fn check_spline_degree(c: &Construction, points: Id, degree: Id, text: &str) -> Result<(), String> {
    let count = c.elements(points).map_or(0, |list| list.len());
    // `(int) evaluateDouble()`, 0 without a value
    let degree = c.number(degree).unwrap_or(f64::NAN) as i32;
    if c.new_line && !usize::try_from(degree).is_ok_and(|degree| (3..=count).contains(&degree)) {
        return Err(format!("illegal argument `{text}`"));
    }
    Ok(())
}

fn derived_curve(
    c: &mut Construction,
    label: &str,
    name: &str,
    args: &[&str],
) -> Result<Id, String> {
    let def = match (name, args) {
        ("ParametricDerivative", [curve]) => {
            let id = if let Some(id) = c.id(curve) {
                id
            } else {
                let hidden = format!("\0arg{}", c.len());
                super::define_after_label(c, &hidden, curve)?.ok_or("missing parametric curve")?
            };
            AnalysisDef::ParametricDerivative(id)
        }
        ("Spline", [list, tail @ ..]) if tail.len() <= 2 => {
            let points = argument(c, list, Kind::List)?;
            let degree = tail
                .first()
                .map(|s| argument(c, s, Kind::Number))
                .transpose()?;
            if let (Some(text), Some(degree)) = (tail.first(), degree) {
                check_spline_degree(c, points, degree, text)?;
            }
            let weight = tail
                .get(1)
                .map(|s| {
                    if let Some(id) = c
                        .id(s)
                        .filter(|&id| matches!(c.kind(id), Kind::Function | Kind::FunctionNVar))
                    {
                        Ok(id)
                    } else {
                        let hidden = format!("\0arg{}", c.len());
                        expr::define_slope(c, &hidden, s)
                    }
                })
                .transpose()?;
            AnalysisDef::Spline(SplineInput {
                points,
                degree: degree.map(packed).transpose()?,
                weight: weight.map(packed).transpose()?,
            })
        }
        ("Spline", _) if args.len() >= 4 => {
            let list = format!("{{{}}}", args.join(", "));
            AnalysisDef::Spline(SplineInput {
                points: argument(c, &list, Kind::List)?,
                degree: None,
                weight: None,
            })
        }
        ("BezierCurve", [a, b, d, e]) => {
            let mut points = Vec::with_capacity(4);
            for p in [a, b, d, e] {
                let id = argument(c, p, Kind::Point)?;
                points.push(c.label(id).to_string());
            }
            // `AlgoBezierCurve.buildFunction`: each coefficient is one
            // number, the inner points weighted by 3
            let coordinate = |axis| {
                let [a, b, c, d] = [0, 1, 2, 3].map(|i| match i {
                    1 | 2 => format!("{axis}(3*{})", points[i]),
                    _ => format!("{axis}({})", points[i]),
                });
                format!("{a}*t^3 + {b}*((1-t)*t^2) + {c}*((1-t)^2*t) + {d}*(1-t)^3")
            };
            return define_cartesian_curve(
                c,
                label,
                &[&coordinate("x"), &coordinate("y"), "t", "0", "1"],
            );
        }
        _ => return Err(format!("unsupported {name} arguments")),
    };
    c.add(label, Def::Analysis(def)).map_err(|e| e.to_string())
}
