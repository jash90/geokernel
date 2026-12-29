// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionSerializer.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/StringTemplate.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::{super::superscript, Format, MAX_TEXT_BYTES};
use crate::expr::commands::probability::Probability;
use crate::expr::eval::{Ctx, Env, Val};
use crate::expr::{self, Bin, Entry, Lit, Node, Un, NONE};
use crate::kernel::{Def, Id};

fn fold_entry<'a>(c: &'a crate::kernel::Construction, term: &'a expr::Slot) -> Option<&'a Entry> {
    match term.object_id() {
        Some(id) => expr::function_object_entry(c, id),
        None => term.function_tree(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Printed {
    Zero,
    Question,
    NegativeQuestion,
    Other,
}

impl Printed {
    fn of(text: &str) -> Self {
        match text {
            "0" => Self::Zero,
            "?" => Self::Question,
            "-?" => Self::NegativeQuestion,
            _ => Self::Other,
        }
    }
}

impl Format {
    /// AlgoDefined needs only to know whether the entire default value
    /// string is "?". Keep just the outcomes that its simplifications can
    /// expose, so large formulas need not be rendered.
    pub(super) fn has_value<const M: bool>(self, ctx: &Ctx<'_, M>, i: u32) -> Option<bool> {
        self.printed(ctx, i, expr::parse::MAX_DEPTH)
            .map(|printed| printed != Printed::Question)
    }

    fn printed<const M: bool>(self, ctx: &Ctx<'_, M>, i: u32, depth: u32) -> Option<Printed> {
        if depth == 0 {
            return Some(Printed::Other);
        }
        let node = ctx.node(i);
        match node {
            Node::Probability(op, _) if op.is_function() => return Some(Printed::Other),
            Node::Un(Un::X | Un::Y, _) if ctx.e.vars == 0 => {
                if ctx.stop(1) {
                    return None;
                }
                return Some(Printed::of(&self.number(ctx.full_number(i))));
            }
            Node::Apply(id, _) => {
                if ctx.stop(1) {
                    return None;
                }
                if let (crate::Def::Expr(def), crate::Value::Function) =
                    (ctx.c.def(id), ctx.c.value(id))
                {
                    let entry = expr::entry(ctx.c, def);
                    let nested = Ctx {
                        e: entry,
                        env: &Env::None,
                        ..*ctx
                    };
                    return self.printed(&nested, entry.root, depth - 1);
                }
                return Some(Printed::Other);
            }
            Node::Var
            | Node::VarY
            | Node::MinusOne
            | Node::Degree
            | Node::AngleLiteral(_)
            | Node::Bool(_)
            | Node::Tuple(..)
            | Node::Polar(..)
            | Node::Text
            | Node::If(..)
            | Node::List(..)
            | Node::Un(..)
            | Node::Apply2(..) | Node::ApplyN(..)
            // an inverted function prints its value, never a lone `?`
            | Node::Inverse(_) => {
                return Some(Printed::Other);
            }
            _ => (),
        }
        if ctx.stop(1) {
            return None;
        }
        Some(match node {
            Node::Bin(op @ (Bin::Add | Bin::Sub), a, b) => {
                let right = self.printed(ctx, b, depth - 1)?;
                let left = self.printed(ctx, a, depth - 1)?;
                match (left, right) {
                    (_, Printed::Zero) => left,
                    (Printed::Zero, _) if op == Bin::Add => right,
                    _ => Printed::Other,
                }
            }
            // The degree suffix is printed before the factor rule, as in
            // `binary()`: 0° prints as 0°, not as the dropped factor 0.
            Node::Bin(Bin::Mul, _, b) if matches!(ctx.node(b), Node::Degree) => Printed::Other,
            Node::Bin(Bin::Mul, a, b) => match self.multiplier(ctx, a, b)? {
                Some("1") => self.printed(ctx, b, depth - 1)?,
                Some("-1") => match self.printed(ctx, b, depth - 1)? {
                    Printed::Question => Printed::NegativeQuestion,
                    Printed::NegativeQuestion if cancels_negative(ctx, b) => Printed::Question,
                    _ => Printed::Other,
                },
                Some("0") => Printed::Zero,
                _ => Printed::Other,
            },
            Node::Bin(Bin::FoldCount, a, b) => Printed::of(&self.number(expr::math::fold_count(
                ctx.full_number(a),
                ctx.full_number(b),
            ))),
            Node::Bin(..) => Printed::Other,
            Node::Item(a) => self.printed(ctx, a, depth - 1)?,
            _ => Printed::of(&self.expression(ctx, i, true, 0)?),
        })
    }

    fn multiplier<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        a: u32,
        b: u32,
    ) -> Option<Option<&'static str>> {
        let value = match ctx.node(a) {
            Node::Num(_) if matches!(ctx.e.lits[a as usize], Lit::DetachedParameter(_)) => {
                return Some(None)
            }
            Node::Num(value) => value,
            Node::MinusOne => -1.0,
            Node::Local(depth, _) if self.local.is_some_and(|(local, _)| local == depth) => {
                if matches!(ctx.e.nodes[ctx.e.root as usize], Node::SystemFunction(..)) {
                    return Some(None);
                }
                self.local?.1
            }
            Node::Obj(id) => match ctx.c.value(id) {
                crate::Value::Number(value) => value,
                _ => return Some(None),
            },
            _ => return Some(None),
        };
        Some(match self.number(value).as_str() {
            "1" => Some("1"),
            "-1" => Some("-1"),
            "0" | "-0"
                if value.abs() < crate::tol::MAX_PRECISION
                    && !matches!(ctx.e.lits[a as usize], Lit::LineSlope { keep_zero: true })
                    && polynomial_expression(ctx, b)? =>
            {
                Some("0")
            }
            _ => None,
        })
    }

    pub(super) fn source<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        src: &str,
        depth: u32,
    ) -> Option<String> {
        if ctx.stop(src.len() as u64) || depth > expr::parse::MAX_DEPTH {
            return None;
        }
        if let Ok(parsed) = expr::parse::parse(ctx.c, src) {
            let entry = Entry::new(ctx.c, parsed, false);
            let nested = Ctx {
                e: &entry,
                env: &Env::None,
                ..*ctx
            };
            return self.expression(&nested, entry.root, false, 0);
        }
        if let Some((name, args)) = crate::script::split_call(src) {
            let args = args
                .iter()
                .map(|arg| self.source(ctx, arg, depth + 1))
                .collect::<Option<Vec<_>>>()?;
            return Some(self.command(name, &args));
        }
        Some(src.to_owned())
    }

    pub(super) fn expression<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        i: u32,
        substitute: bool,
        outer: u8,
    ) -> Option<String> {
        if ctx.stop(1) {
            return None;
        }
        let term = |a, precedence| self.expression(ctx, a, substitute, precedence);
        let text = match ctx.node(i) {
            Node::Num(x)
                if x == std::f64::consts::PI
                    && !(self.slider_step
                        && matches!(&ctx.e.lits[i as usize], Lit::Special(_, Some(s)) if self.style_xml || self.edit_definition || s.contains('E'))) =>
            {
                if self.latex {
                    r"\pi ".into()
                } else if self.xml && !self.xml_test {
                    "pi".into()
                } else {
                    "π".into()
                }
            }
            Node::Num(x)
                if x == std::f64::consts::E
                    && !(self.slider_step
                        && matches!(&ctx.e.lits[i as usize], Lit::Special(_, Some(_)))) =>
            {
                // `MySpecialDouble` of Euler's number: `getEulerNumber`
                if self.latex {
                    r"\textit{e}".into()
                } else {
                    "ℯ".into()
                }
            }
            Node::Num(x) => match &ctx.e.lits[i as usize] {
                Lit::DetachedParameter(name) => Self::label(name, self.latex),
                Lit::Special(_, Some(spelling))
                    if self.style_xml
                        && spelling.contains('.')
                        && spelling.parse::<f64>() == Ok(x) =>
                {
                    spelling.to_string()
                }
                Lit::Special(_, Some(spelling))
                    if self.slider_step && spelling.parse::<f64>() == Ok(x.abs()) =>
                {
                    // The sign belongs to the node, not its stored token.
                    let sign = if x.is_sign_negative() { "-" } else { "" };
                    if self.style_xml {
                        format!("{sign}{spelling}")
                    } else if let Some((mantissa, power)) = spelling.split_once('E') {
                        let power = power.strip_prefix('+').unwrap_or(power);
                        format!("{sign}{mantissa}*10^({power})")
                    } else if !self.edit_definition && spelling.contains('.') {
                        self.number(x)
                    } else {
                        format!("{sign}{spelling}")
                    }
                }
                _ => self.number(x),
            },
            Node::MinusOne => "-1".into(),
            // `GeoVec2D.toString` of the imaginary unit: the template's
            // imaginary sign (`ί`, `i` in LaTeX)
            Node::Imaginary => {
                if self.latex {
                    "i".into()
                } else {
                    "\u{3af}".into()
                }
            }
            Node::Degree => {
                if self.latex {
                    r"^{\circ}".into()
                } else {
                    "°".into()
                }
            }
            Node::AngleLiteral(v) => match &ctx.e.lits[i as usize] {
                Lit::Angle(text) => text.to_string(),
                _ => format!("{} rad", self.number(v)),
            },
            Node::Bool(b) => b.to_string(),
            Node::ObjectDefined(id) if self.xml && !substitute => {
                self.command("Defined", &[ctx.c.label(id).to_owned()])
            }
            Node::Defined(arg, _) if self.xml && !substitute => {
                self.command("Defined", &[term(arg, 0)?])
            }
            Node::Var => ctx.fold_variable.unwrap_or(ctx.e).variable(ctx.c).into(),
            Node::VarY => "y".into(),
            // an anonymous argument of a saved command (`$arg(r - 1)`)
            // shows its definition
            Node::Obj(id) if !substitute && ctx.c.label(id).starts_with('\0') => {
                match ctx.c.def(id) {
                    crate::kernel::Def::Expr(def) => {
                        let entry = expr::entry(ctx.c, def);
                        let nested = Ctx { e: entry, ..*ctx };
                        self.expression(&nested, entry.root, false, outer)?
                    }
                    _ => self.object_value(ctx, id)?,
                }
            }
            Node::Obj(id) | Node::FunctionObject(id) if !substitute => {
                Self::label(ctx.c.label(id), self.latex)
            }
            Node::Obj(id) | Node::FunctionObject(id) => self.object_value(ctx, id)?,
            // an element of a named list keeps its call (`L(3)`)
            Node::ListOp(expr::ListOp::Index, list, index)
                if !substitute && named_list(ctx, list).is_some() =>
            {
                let name = Self::label(named_list(ctx, list)?, self.latex);
                self.function(&name, &[term(index, 0)?])
            }
            // The evaluator walks an Element command one index at a
            // time. Its definition keeps every index in the same call.
            Node::ListOp(expr::ListOp::Element(_), mut list, index) if !substitute => {
                let mut args = vec![term(index, 0)?];
                while let Node::ListOp(expr::ListOp::ElementRow, row, n) = ctx.node(list) {
                    if ctx.stop(1) {
                        return None;
                    }
                    args.push(term(n, 0)?);
                    list = row;
                }
                args.push(term(list, 0)?);
                args.reverse();
                self.command("Element", &args)
            }
            Node::ListOp(op, list, index) if !substitute && list_command(op).is_some() => {
                let mut args = vec![term(list, 0)?];
                if index != NONE {
                    args.push(term(index, 0)?);
                }
                self.command(list_command(op)?, &args)
            }
            Node::ItemObject(id) if substitute => self.object_value(ctx, id)?,
            Node::ItemObject(id) => Self::label(ctx.c.label(id), self.latex),
            Node::Tuple(x, y) => self.pair(&term(x, 0)?, &term(y, 0)?),
            Node::Polar(r, phi) => {
                self.parenthesize(format_args!("{}; {}", term(r, 0)?, term(phi, 0)?))
            }
            // the `AND_INTERVAL` of a comparison chain prints as the chain
            Node::Bin(Bin::And, a, b) if matches!(ctx.e.lits[i as usize], Lit::Chain) => {
                let chain = self.chain(ctx, a, b, substitute)?;
                return self.finish(chain, COMPARISON, outer);
            }
            Node::Bin(Bin::Min | Bin::Max, ..)
                if substitute && ctx.e.vars > 0 && !reads_function_variable(ctx, i)? =>
            {
                self.value(ctx, i)?
            }
            Node::Bin(Bin::Mul | Bin::Pow, a, b)
                if matches!(ctx.node(b), Node::Bin(Bin::FoldCount, ..))
                    && reads_function_variable(ctx, a)? =>
            {
                return self.function_fold(ctx, i, substitute, outer);
            }
            Node::Bin(op, a, b) => return self.binary(ctx, op, a, b, substitute, outer),
            // `BETA_INCOMPLETE` and `BETA_INCOMPLETE_REGULARIZED`
            Node::BetaIncomplete {
                regularized,
                a,
                b,
                x,
            } => {
                let (p, q, r) = (term(a, 0)?, term(b, 0)?, term(x, 0)?);
                let function = match (self.latex, regularized) {
                    (false, true) => self.function("betaRegularized", &[p, q, r]),
                    (false, false) => self.function("beta", &[p, q, r]),
                    (true, true) => format!(r"\operatorname{{I}} \left( {p}, {q}, {r} \right)"),
                    (true, false) => format!(r"\Beta \left( {p}, {q}, {r} \right)"),
                };
                return self.finish(function, 70, outer);
            }
            // `notString`: `¬` before a leaf, brackets around anything else
            Node::Un(Un::Not, a) => {
                let inner = term(a, 0)?;
                let arg = if is_leaf(ctx.node(a))
                    || self.xml && matches!(ctx.node(a), Node::ObjectDefined(_) | Node::Defined(..))
                {
                    inner
                } else {
                    self.parenthesize(&inner)
                };
                return if self.latex {
                    self.finish(format!(r"\neg {arg}"), NOT, outer)
                } else {
                    self.finish(format!("\u{ac}{arg}"), NOT, outer)
                };
            }
            // `XCOORD` and `YCOORD` in value form: the coordinate of the
            // point, when the argument does not read the variable
            Node::Un(op @ (Un::X | Un::Y), a) if substitute && !reads_variable(ctx, a)? => {
                match ctx.full(a).val {
                    Val::V(x, y) => self.number(if op == Un::X { x } else { y }),
                    _ => self.unary(ctx, op, a, substitute)?,
                }
            }
            Node::Un(op, a) => self.unary(ctx, op, a, substitute)?,
            Node::Apply(id, _) if self.expanded && super::expand::is_secret(ctx.c, id) => {
                self.kept_call(ctx, id, outer)?
            }
            // the operation of a function without a tree (`FREEHAND`)
            Node::Apply(id, a) if self.expanded && super::expand::is_freehand(ctx.c, id) => {
                format!("freehand({})", term(a, 0)?)
            }
            Node::Apply(id, a)
                if (self.expanded || ctx.c.label(id).starts_with('\0'))
                    && super::expand::is_data(ctx.c, id) =>
            {
                Self::data_operation(&term(a, 0)?, self.latex)
            }
            Node::Apply(id, a) => {
                self.function(&Self::label(ctx.c.label(id), self.latex), &[term(a, 0)?])
            }
            Node::ApplyN(id, first, n) => {
                let arguments = (first..first + n)
                    .map(|j| term(j, 0))
                    .collect::<Option<Vec<_>>>()?;
                self.function(&Self::label(ctx.c.label(id), self.latex), &arguments)
            }
            Node::Apply2(id, a, b) => {
                if self.xml && substitute {
                    if let Some(expanded) = super::expand::expanded_at(ctx.c, ctx.e, i) {
                        if !matches!(
                            expanded.nodes[expanded.root as usize],
                            Node::Apply2(..) | Node::ApplyN(..)
                        ) {
                            if ctx.stop(expanded.nodes.len() as u64) {
                                return None;
                            }
                            let text = self.entry_value::<M>(ctx.c, &expanded, ctx.meter, true)?;
                            return Some(self.parenthesize(text));
                        }
                    }
                }
                let label = Self::label(ctx.c.label(id), self.latex);
                match (ctx.node(a), ctx.node(b)) {
                    (Node::Un(Un::X, p), Node::Un(Un::Y, q)) if p == q => {
                        self.function(&label, &[term(p, 0)?])
                    }
                    _ => self.function(&label, &[term(a, 0)?, term(b, 0)?]),
                }
            }
            Node::If(expr::IfMode::Algo, ..)
                if substitute && ctx.e.vars > 0 && ctx.if_alternative(i).is_some() =>
            {
                return term(ctx.if_alternative(i)?, outer);
            }
            Node::If(mode, cond, a, b) => {
                let mut args = vec![term(cond, 0)?, term(a, 0)?];
                // `IF_LIST`: the further conditions and values in one call
                let mut rest = b;
                while matches!(mode, expr::IfMode::List | expr::IfMode::ListNext) && rest != NONE {
                    let Node::If(expr::IfMode::ListNext, cond, a, b) = ctx.node(rest) else {
                        break;
                    };
                    args.push(term(cond, 0)?);
                    args.push(term(a, 0)?);
                    rest = b;
                }
                if rest != NONE {
                    args.push(term(rest, 0)?);
                }
                self.command("If", &args)
            }
            // `NInvert` keeps its function secret: the command prints
            // (`AlgoFunctionInvert` sets the secret masking algo)
            Node::Inverse(a) => {
                let argument = match ctx.node(a) {
                    Node::Apply(id, x) if matches!(ctx.node(x), Node::Var) => {
                        Self::label(ctx.c.label(id), self.latex)
                    }
                    Node::FunctionObject(id) => Self::label(ctx.c.label(id), self.latex),
                    _ => term(a, 0)?,
                };
                self.command("NInvert", &[argument])
            }
            Node::PolynomialPart(..) if self.xml => self.polynomial(ctx.e.polynomial()?)?,
            // the function a sum over a local variable makes: the sum of
            // the expression at each value (`FunctionFold`)
            Node::Local(depth, expr::Elem::Num)
                if self.local.is_some_and(|(local, _)| local == depth) =>
            {
                self.number(self.local?.1)
            }
            Node::Call(expr::CallOp::SumFold | expr::CallOp::Fold, first, 4)
                if matches!(ctx.node(first + 1), Node::Local(..))
                    && reads_function_variable(ctx, first)? =>
            {
                return self.function_fold(ctx, i, substitute, outer);
            }
            Node::Call(op @ (expr::CallOp::SumFold | expr::CallOp::Fold), first, 4)
                if !substitute && matches!(ctx.e.lits[i as usize], Lit::Variables(_)) =>
            {
                let Lit::Variables(name) = &ctx.e.lits[i as usize] else {
                    unreachable!()
                };
                let command = if op == expr::CallOp::SumFold {
                    "Sum"
                } else {
                    "Product"
                };
                self.command(
                    command,
                    &[
                        term(first, 0)?,
                        Self::label(name, self.latex),
                        term(first + 2, 0)?,
                        term(first + 3, 0)?,
                    ],
                )
            }
            Node::ListOp(op @ (expr::ListOp::Sum | expr::ListOp::Product), list, limit)
                if ctx.e.tys[list as usize] == expr::Ty::List(expr::Elem::Function) =>
            {
                return self.folded_value(ctx, op, list, limit, outer);
            }
            Node::List(start, len) => match (self.latex, matrix_columns(ctx, start, len)) {
                (true, Some(cols)) => {
                    // `MyList.toMatrixString`
                    let mut text =
                        format!(r"\left(\begin{{array}}{{{}}}", "r".repeat(cols as usize));
                    for row in start..start + len {
                        let Node::Item(inner) = ctx.node(row) else {
                            unreachable!("a row of the matrix")
                        };
                        let Node::List(first, _) = ctx.node(inner) else {
                            unreachable!("a list literal")
                        };
                        for cell in first..first + cols {
                            if cell != first {
                                self.append(&mut text, "&")?;
                            }
                            self.append(&mut text, &term(cell, 0)?)?;
                        }
                        self.append(&mut text, r"\\")?;
                    }
                    self.append(&mut text, r" \end{array}\right)")?;
                    text
                }
                _ => {
                    let (left, sep, right) = if self.latex {
                        (r"\left\{", r",\;", r"\right\}")
                    } else {
                        ("{", ", ", "}")
                    };
                    let mut text = left.to_owned();
                    for n in start..start + len {
                        if n != start {
                            self.append(&mut text, sep)?;
                        }
                        self.append(&mut text, &term(n, 0)?)?;
                    }
                    self.append(&mut text, right)?;
                    text
                }
            },
            Node::Text => {
                let Lit::Text(text) = &ctx.e.lits[i as usize] else {
                    return None;
                };
                self.quoted(text)
            }
            Node::Cmd(def, _) => match self.command_definition(ctx, def) {
                Some(command) => command,
                None => self.value(ctx, i)?,
            },
            Node::Probability(Probability::Exponential { function: true }, [_, rate, x, flag]) => {
                let x = term(x, 0)?;
                // The plain text writes the rate's value, after a space when
                // it is a labelled object (`ExpressionNode.multiply` keeps
                // it); LaTeX writes it without brackets.
                let named = matches!(ctx.node(rate), Node::Obj(id)
                    if !ctx.c.label(id).starts_with('\0'));
                let rate = if substitute || !self.latex {
                    self.number(ctx.full_number(rate))
                } else {
                    term(rate, 0)?
                };
                let cumulative = flag == NONE || matches!(ctx.full(flag).val, Val::B(true, _));
                let product = match (self.latex, named) {
                    (true, _) => r" \; ",
                    (false, true) => " ",
                    (false, false) => "",
                };
                let exponent = match rate.as_str() {
                    "1" => format!("-{x}"),
                    "-1" => x.clone(),
                    _ => format!("-{rate}{product}{x}"),
                };
                let survival = if self.latex {
                    format!(r"\mathit{{e}}^{{{exponent}}}")
                } else {
                    format!("\u{212f}^({exponent})")
                };
                let branch = if cumulative {
                    format!("1 - {survival}")
                } else {
                    match rate.as_str() {
                        "1" => survival,
                        "-1" => format!("-{survival}"),
                        _ => format!("{rate}{product}{survival}"),
                    }
                };
                if self.latex {
                    format!(
                        r"\left\{{\begin{{array}}{{ll}} 0& : {x} < 0\\ {branch}& : \text{{otherwise}} \end{{array}}\right. "
                    )
                } else {
                    format!("If({x} < 0, 0, {branch})")
                }
            }
            Node::Probability(Probability::LogNormal { function: true }, [mean, sd, x, flag]) => {
                // The reference builds the expression from the live inputs,
                // so unsubstituted text keeps their names, not the command.
                let x = term(x, 0)?;
                let (mean, sd, base) = if substitute {
                    let mean = self.number(ctx.full_number(mean));
                    let sd = self.number(ctx.full_number(sd));
                    (mean, sd.clone(), sd)
                } else {
                    // The squared deviation needs power-level brackets, so
                    // `s + 1` is written as `(s + 1)²`.
                    (term(mean, 60)?, term(sd, 0)?, term(sd, 80)?)
                };
                // A negative number is not bracketed at power level.
                let base = if base.starts_with('-') {
                    self.parenthesize(&base)
                } else {
                    base
                };
                let log = if self.latex {
                    format!(r"\ln\left({x} \right)")
                } else {
                    format!("ln({x})")
                };
                let offset = if mean == "0" {
                    log
                } else if let Some(positive) = mean.strip_prefix('-') {
                    format!("{log} + {positive}")
                } else {
                    format!("{log} - {mean}")
                };
                let cumulative = flag == NONE || matches!(ctx.full(flag).val, Val::B(true, _));
                let branch = match (self.latex, cumulative) {
                    (true, true) => format!(
                        r"\operatorname{{erf}}\left(\frac{{{offset}}}{{\sqrt{{2}} \; \left|{sd}\right|}} \right) \cdot 0.5 + 0.5"
                    ),
                    (false, true) => format!("erf(({offset}) / (sqrt(2) abs({sd}))) * 0.5 + 0.5"),
                    (true, false) => format!(
                        r"\frac{{\mathit{{e}}^{{-\frac{{\left({offset} \right)^{{2}}}}{{{base}^{{2}} \cdot 2}}}}}}{{\left|{sd}\right| \; \sqrt{{2 \; \pi }} \; {x}}}"
                    ),
                    (false, false) => {
                        format!("ℯ^(-({offset})² / ({base}² * 2)) / (abs({sd}) sqrt(2π) {x})")
                    }
                };
                if self.latex {
                    format!(
                        r"\left\{{\begin{{array}}{{ll}} 0& : {x} ≤ 0\\ {branch}& : \text{{otherwise}} \end{{array}}\right. "
                    )
                } else {
                    format!("If({x} ≤ 0, 0, {branch})")
                }
            }
            Node::Probability(
                Probability::Weibull { function: true },
                [shape_node, scale_node, x, flag],
            ) => {
                // The reference builds the expression from the live inputs,
                // so unsubstituted LaTeX keeps their names, not the command.
                // Plain text shows the function's value string either way.
                let x = term(x, 0)?;
                let number = |i| self.number(ctx.full_number(i));
                let (shape, lowered, scale) = if substitute || !self.latex {
                    let (shape, scale) = (number(shape_node), number(scale_node));
                    (shape.clone(), shape, scale)
                } else {
                    // LaTeX fractions need no parentheses around either part.
                    (
                        term(shape_node, 0)?,
                        term(shape_node, 40)?,
                        term(scale_node, 0)?,
                    )
                };
                let lowered = minus_one(&shape, &lowered);
                let cumulative = flag == NONE || matches!(ctx.full(flag).val, Val::B(true, _));
                let branch = if self.latex {
                    let ratio = format!(r"\left(\frac{{{x}}}{{{scale}}} \right)");
                    let power = if shape == "1" {
                        ratio.clone()
                    } else {
                        format!("{ratio}^{{{shape}}}")
                    };
                    let survival = format!(r"\mathit{{e}}^{{-{power}}}");
                    if cumulative {
                        format!("1 - {survival}")
                    } else {
                        format!(
                            r"\frac{{{shape}}}{{{scale}}} \; {ratio}^{{{lowered}}} \; {survival}"
                        )
                    }
                } else {
                    let scale = self.quotient_operand(ctx, scale_node, scale);
                    let ratio = format!("({x} / {scale})");
                    let power = self.plain_power(ctx, &ratio, shape_node, &shape);
                    let survival = format!("ℯ^(-{power})");
                    if cumulative {
                        format!("1 - {survival}")
                    } else {
                        format!("{shape} / {scale} {ratio}^({lowered}) {survival}")
                    }
                };
                if self.latex {
                    format!(
                        r"\left\{{\begin{{array}}{{ll}} 0& : {x} < 0\\ {branch}& : \text{{otherwise}} \end{{array}}\right. "
                    )
                } else {
                    format!("If({x} < 0, 0, {branch})")
                }
            }
            Node::Probability(
                Probability::Gamma { function: true },
                [shape_node, scale_node, x, flag],
            ) => {
                // The reference builds the expression from the live inputs,
                // so unsubstituted LaTeX keeps their names, not the command.
                // Plain text shows the function's value string either way.
                let x = term(x, 0)?;
                let number = |i| self.number(ctx.full_number(i));
                let (shape, lowered, scale, base) = if substitute || !self.latex {
                    let (shape, scale) = (number(shape_node), number(scale_node));
                    (shape.clone(), shape, scale.clone(), scale)
                } else {
                    (
                        term(shape_node, 0)?,
                        term(shape_node, 40)?,
                        term(scale_node, 0)?,
                        term(scale_node, 80)?,
                    )
                };
                let base = if base.starts_with('-') {
                    self.parenthesize(&base)
                } else {
                    base
                };
                let scale = self.quotient_operand(ctx, scale_node, scale);
                let lowered = minus_one(&shape, &lowered);
                let cumulative = flag == NONE || matches!(ctx.full(flag).val, Val::B(true, _));
                let branch = match (self.latex, cumulative) {
                    (true, true) => format!(
                        r"\frac{{ \gamma \left( {shape}, \frac{{{x}}}{{{scale}}} \right)}}{{ \Gamma \left( {shape} \right)}}"
                    ),
                    (false, true) => format!("gamma({shape}, {x} / {scale}) / gamma({shape})"),
                    (true, false) => {
                        // A power to 1 prints its base, and a factor 1 drops.
                        let factor = match shape.as_str() {
                            "1" if base == "1" => String::new(),
                            "1" => format!(r"{base} \; "),
                            _ => format!(r"{base}^{{{shape}}} \; "),
                        };
                        format!(
                            r"\frac{{{x}^{{{lowered}}} \; \mathit{{e}}^{{-\frac{{{x}}}{{{scale}}}}}}}{{{factor} \Gamma \left( {shape} \right)}}"
                        )
                    }
                    (false, false) => {
                        let power = self.plain_power(ctx, &base, shape_node, &shape);
                        format!("({x}^({lowered}) ℯ^(-{x} / {scale})) / ({power} gamma({shape}))")
                    }
                };
                if self.latex {
                    format!(
                        r"\left\{{\begin{{array}}{{ll}} 0& : {x} < 0\\ {branch}& : \text{{otherwise}} \end{{array}}\right. "
                    )
                } else {
                    format!("If({x} < 0, 0, {branch})")
                }
            }
            Node::Probability(
                Probability::Erlang { function: true },
                [shape_node, rate_node, x, flag],
            ) => {
                // The reference builds the expression from the live inputs,
                // so unsubstituted LaTeX keeps their names, not the command.
                // Plain text shows the function's value string either way.
                // The serializer drops a factor ±1 next to x, prints
                // `0 - 1` as `-1` and, in LaTeX, a power to 1 as its base.
                let x = term(x, 0)?;
                let (shape, lowered, rate, factor, base) = if substitute || !self.latex {
                    let (shape, rate) = (
                        self.number(ctx.full_number(shape_node)),
                        self.number(ctx.full_number(rate_node)),
                    );
                    (shape.clone(), shape, rate.clone(), rate.clone(), rate)
                } else {
                    (
                        term(shape_node, 0)?,
                        term(shape_node, 40)?,
                        term(rate_node, 0)?,
                        term(rate_node, 60)?,
                        term(rate_node, 80)?,
                    )
                };
                let base = if base.starts_with('-') {
                    self.parenthesize(&base)
                } else {
                    base
                };
                // Plain text puts no space after a literal coefficient.
                let space = if self.latex {
                    r" \; "
                } else if matches!(ctx.node(rate_node), Node::Obj(_)) {
                    " "
                } else {
                    ""
                };
                let product = match rate.as_str() {
                    "1" => x.clone(),
                    "-1" => format!("-{x}"),
                    _ => format!("{factor}{space}{x}"),
                };
                let lowered = minus_one(&shape, &lowered);
                let factorial = format!("{}!", self.parenthesize(&lowered));
                let cumulative = flag == NONE || matches!(ctx.full(flag).val, Val::B(true, _));
                let branch = if cumulative {
                    if self.latex {
                        format!(
                            r"\frac{{ \gamma \left( {shape}, {product} \right)}}{{{factorial}}}"
                        )
                    } else {
                        format!("gamma({shape}, {product}) / {factorial}")
                    }
                } else {
                    let exponent = match rate.as_str() {
                        "0" => "-0".to_owned(),
                        "-1" => x.clone(),
                        _ => format!("-{product}"),
                    };
                    let power = if self.latex {
                        if shape == "1" {
                            base
                        } else {
                            format!("{base}^{{{shape}}}")
                        }
                    } else {
                        self.plain_power(ctx, &base, shape_node, &shape)
                    };
                    let numeric = power.starts_with(|c: char| c.is_ascii_digit());
                    if self.latex {
                        let times = if numeric || power.starts_with(r"\frac") {
                            r"\cdot"
                        } else {
                            r"\;"
                        };
                        format!(
                            r"\frac{{\mathit{{e}}^{{{exponent}}} \; {x}^{{{lowered}}} {times} {power}}}{{{factorial}}}"
                        )
                    } else {
                        let times = if numeric { " * " } else { " " };
                        format!("(ℯ^({exponent}) {x}^({lowered}){times}{power}) / {factorial}")
                    }
                };
                if self.latex {
                    format!(
                        r"\left\{{\begin{{array}}{{ll}} 0& : {x} < 0\\ {branch}& : \text{{otherwise}} \end{{array}}\right. "
                    )
                } else {
                    format!("If({x} < 0, 0, {branch})")
                }
            }
            Node::Probability(
                Probability::FDistribution { function: true },
                [numerator, denominator, x, flag],
            ) => {
                // `AlgoFDistributionDF` builds the expression from the live
                // inputs, so unsubstituted LaTeX keeps their names. Plain
                // text shows the function's value string either way. The
                // serializer drops a factor ±1 next to x and a `+ 0`, and
                // turns `+ -` into `-`; it keeps the halves unsimplified.
                let x = term(x, 0)?;
                let (half_n, factor, half_d, base, summand) = if substitute || !self.latex {
                    let (n, d) = (
                        self.number(ctx.full_number(numerator)),
                        self.number(ctx.full_number(denominator)),
                    );
                    // Unlike the t distribution, a plain-text quotient and
                    // a power base do not bracket a fraction definition: the
                    // reference attaches its expression to the output
                    // without resolving it, so each parameter stays a leaf
                    // wrapper and `StringTemplate.isSinglePowerArg` takes
                    // its `isLeaf` branch. A power base is bracketed only
                    // when its text starts with a minus.
                    (n.clone(), n, d.clone(), d.clone(), d)
                } else {
                    (
                        term(numerator, 0)?,
                        term(numerator, 60)?,
                        term(denominator, 0)?,
                        term(denominator, 80)?,
                        term(denominator, 40)?,
                    )
                };
                let base = if base.starts_with('-') {
                    self.parenthesize(&base)
                } else {
                    base
                };
                // Plain text puts no space after a literal coefficient.
                let space = if self.latex {
                    r" \; "
                } else if matches!(ctx.node(numerator), Node::Obj(_)) {
                    " "
                } else {
                    ""
                };
                let product = match factor.as_str() {
                    "1" => x.clone(),
                    "-1" => format!("-{x}"),
                    _ => format!("{factor}{space}{x}"),
                };
                let plus = |left: &str, right: &str| match right.strip_prefix('-') {
                    Some(rest) => format!("{left} - {rest}"),
                    None => format!("{left} + {right}"),
                };
                let sum = if summand == "0" {
                    product.clone()
                } else {
                    plus(&product, &summand)
                };
                let half = |value: &str| {
                    if self.latex {
                        format!(r"\frac{{{value}}}{{2}}")
                    } else {
                        format!("{value} / 2")
                    }
                };
                let (half_n, half_d) = (half(&half_n), half(&half_d));
                let cumulative = flag == NONE || matches!(ctx.full(flag).val, Val::B(true, _));
                let branch = match (self.latex, cumulative) {
                    (true, true) => format!(
                        r"\operatorname{{I}} \left( {half_n}, {half_d}, \frac{{{product}}}{{{sum}}} \right)"
                    ),
                    (false, true) => {
                        format!("betaRegularized({half_n}, {half_d}, ({product}) / ({sum}))")
                    }
                    (true, false) => format!(
                        r"\frac{{{base}^{{{half_d}}} \; \left({product} \right)^{{{half_n}}}}}{{\Beta \left( {half_n}, {half_d} \right) \; {x} \; \left({sum} \right)^{{{}}}}}",
                        plus(&half_n, &half_d)
                    ),
                    (false, false) => format!(
                        "({base}^({half_d}) ({product})^({half_n})) / (beta({half_n}, {half_d}) {x} ({sum})^({}))",
                        plus(&half_n, &half_d)
                    ),
                };
                if self.latex {
                    format!(
                        r"\left\{{\begin{{array}}{{ll}} 0& : {x} < 0\\ {branch}& : \text{{otherwise}} \end{{array}}\right. "
                    )
                } else {
                    format!("If({x} < 0, 0, {branch})")
                }
            }
            Node::Probability(
                Probability::ChiSquared { function: true },
                [_, freedom, x, flag],
            ) => {
                // The reference builds the expression from the live input,
                // so unsubstituted LaTeX keeps its name, not the command.
                // Plain text shows the function's value string either way.
                // Neither simplifies the halved degrees of freedom.
                let x = term(x, 0)?;
                let freedom = if substitute || !self.latex {
                    self.number(ctx.full_number(freedom))
                } else {
                    term(freedom, 0)?
                };
                let cumulative = flag == NONE || matches!(ctx.full(flag).val, Val::B(true, _));
                let branch = match (self.latex, cumulative) {
                    (true, true) => format!(
                        r"\frac{{ \gamma \left( \frac{{{freedom}}}{{2}}, \frac{{{x}}}{{2}} \right)}}{{ \Gamma \left( \frac{{{freedom}}}{{2}} \right)}}"
                    ),
                    (false, true) => {
                        format!("gamma({freedom} / 2, {x} / 2) / gamma({freedom} / 2)")
                    }
                    (true, false) => format!(
                        r"\frac{{\mathit{{e}}^{{\frac{{-{x}}}{{2}}}} \; {x}^{{\frac{{{freedom}}}{{2}} - 1}}}}{{2^{{\frac{{{freedom}}}{{2}}}} \;  \Gamma \left( \frac{{{freedom}}}{{2}} \right)}}"
                    ),
                    (false, false) => format!(
                        "(ℯ^((-{x}) / 2) {x}^({freedom} / 2 - 1)) / (2^({freedom} / 2) gamma({freedom} / 2))"
                    ),
                };
                if self.latex {
                    format!(
                        r"\left\{{\begin{{array}}{{ll}} 0& : {x} < 0\\ {branch}& : \text{{otherwise}} \end{{array}}\right. "
                    )
                } else {
                    format!("If({x} < 0, 0, {branch})")
                }
            }
            Node::Probability(
                Probability::TDistribution { function: true },
                [_, freedom_node, x, flag],
            ) => {
                let x = term(x, 0)?;
                if !substitute {
                    let flag = if flag == NONE {
                        "true".into()
                    } else {
                        term(flag, 0)?
                    };
                    return Some(self.command("TDistribution", &[term(freedom_node, 0)?, x, flag]));
                }
                let value = ctx.full_number(freedom_node);
                let freedom = self.number(value);
                // A plain-text quotient brackets a number whose definition
                // is a fraction (`StringTemplate.isSinglePowerArg`).
                let operand = self.quotient_operand(ctx, freedom_node, freedom.clone());
                // The serializer drops a printed `0 + `.
                let plus = |term: &str| {
                    if freedom == "0" {
                        term.to_owned()
                    } else {
                        format!("{freedom} + {term}")
                    }
                };
                let cumulative = flag == NONE || matches!(ctx.full(flag).val, Val::B(true, _));
                if cumulative {
                    return Some(if self.latex {
                        let sum = plus(&format!("{x}^{{2}}"));
                        format!(
                            r"0.5 + \left(\operatorname{{I}} \left( \frac{{{freedom}}}{{2}}, 0.5, 1 \right) - \operatorname{{I}} \left( \frac{{{freedom}}}{{2}}, 0.5, \frac{{{freedom}}}{{{sum}}} \right) \right) \; \frac{{\operatorname{{sgn}}\left({x} \right)}}{{2}}"
                        )
                    } else {
                        let sum = plus(&format!("{x}²"));
                        format!(
                            "0.5 + (betaRegularized({operand} / 2, 0.5, 1) - betaRegularized({operand} / 2, 0.5, {operand} / ({sum}))) sgn({x}) / 2"
                        )
                    });
                }
                let lifted = plus("1");
                // `n π` drops a factor ±1, and an exact 0 swallows π.
                let pi = if self.latex { r"\pi " } else { "π" };
                let scaled = match freedom.as_str() {
                    "1" => pi.to_owned(),
                    "-1" => format!("-{pi}"),
                    "0" | "-0" if value.abs() < crate::tol::MAX_PRECISION => "0".to_owned(),
                    _ if self.latex => format!(r"{freedom} \; {pi}"),
                    // Plain text puts no space after a literal coefficient.
                    _ if matches!(ctx.node(freedom_node), Node::Obj(_)) => {
                        format!("{freedom} {pi}")
                    }
                    _ => format!("{freedom}{pi}"),
                };
                if self.latex {
                    format!(
                        r"\frac{{\left(\frac{{{x}^{{2}}}}{{{freedom}}} + 1 \right)^{{-\frac{{{lifted}}}{{2}}}} \;  \Gamma \left( \frac{{{lifted}}}{{2}} \right)}}{{\sqrt{{{scaled}}} \;  \Gamma \left( \frac{{{freedom}}}{{2}} \right)}}"
                    )
                } else {
                    format!(
                        "(({x}² / {operand} + 1)^(-({lifted}) / 2) gamma(({lifted}) / 2)) / (sqrt({scaled}) gamma({operand} / 2))"
                    )
                }
            }
            Node::Probability(
                op @ (Probability::Normal { function: true }
                | Probability::Cauchy { function: true }
                | Probability::Logistic { function: true }),
                [mean, deviation, x, flag],
            ) => {
                let x = term(x, 0)?;
                let cauchy = matches!(op, Probability::Cauchy { .. });
                if !substitute {
                    let flag = if flag == NONE {
                        "true".into()
                    } else {
                        term(flag, 0)?
                    };
                    let name = match op {
                        Probability::Cauchy { .. } => "Cauchy",
                        Probability::Logistic { .. } => "Logistic",
                        _ => "Normal",
                    };
                    return Some(
                        self.command(name, &[term(mean, 0)?, term(deviation, 0)?, x, flag]),
                    );
                }
                let mean = self.number(ctx.full_number(mean));
                let sd = self.number(ctx.full_number(deviation));
                // A power base is bracketed when its text starts with a
                // minus or its definition is a fraction
                // (`StringTemplate.isSinglePowerArg`).
                let base = if sd.starts_with('-') {
                    self.parenthesize(&sd)
                } else {
                    self.fraction_operand(ctx, deviation, sd.clone())
                };
                let offset = if mean == "0" {
                    x
                } else if let Some(positive) = mean.strip_prefix('-') {
                    format!("{x} + {positive}")
                } else {
                    format!("{x} - {mean}")
                };
                let cumulative = flag == NONE || matches!(ctx.full(flag).val, Val::B(true, _));
                if matches!(op, Probability::Logistic { .. }) {
                    let tail = if self.latex {
                        format!(r"\mathit{{e}}^{{-\frac{{{offset}}}{{\left|{sd}\right|}}}}")
                    } else {
                        format!("ℯ^(-({offset}) / abs({sd}))")
                    };
                    match (self.latex, cumulative) {
                        (true, true) => format!(r"\left({tail} + 1 \right)^{{-1}}"),
                        (false, true) => format!("({tail} + 1)⁻¹"),
                        (true, false) => format!(
                            r"\frac{{{tail}}}{{\left({tail} + 1 \right)^{{2}} \; \left|{sd}\right|}}"
                        ),
                        (false, false) => format!("{tail} / (({tail} + 1)² abs({sd}))"),
                    }
                } else if cauchy {
                    match (self.latex, cumulative) {
                        (true, true) => format!(
                            r"\frac{{\operatorname{{tan⁻¹}} \left( \frac{{{offset}}}{{\left|{sd}\right|}} \right)}}{{\pi }} + 0.5"
                        ),
                        (false, true) => format!("tan⁻¹(({offset}) / abs({sd})) / π + 0.5"),
                        (_, false) => {
                            if self.latex {
                                format!(
                                    r"\frac{{\left|{sd}\right|}}{{\left({base}^{{2}} + \left({offset} \right)^{{2}} \right) \; \pi }}"
                                )
                            } else {
                                format!("abs({sd}) / (({base}² + ({offset})²) π)")
                            }
                        }
                    }
                } else if cumulative {
                    if self.latex {
                        format!(
                            r"\frac{{\operatorname{{erf}}\left(\frac{{{offset}}}{{\left|{sd}\right| \; \sqrt{{2}}}} \right) + 1}}{{2}}"
                        )
                    } else {
                        format!("(erf(({offset}) / (abs({sd}) sqrt(2))) + 1) / 2")
                    }
                } else {
                    if self.latex {
                        format!(
                            r"\frac{{\mathit{{e}}^{{\frac{{-\left({offset} \right)^{{2}}}}{{{base}^{{2}} \cdot 2}}}}}}{{\left|{sd}\right| \; \sqrt{{2 \; \pi }}}}"
                        )
                    } else {
                        format!("ℯ^((-({offset})²) / ({base}² * 2)) / (abs({sd}) sqrt(2π))")
                    }
                }
            }
            Node::Item(a) => return term(a, outer),
            // a function of several variables prints its body
            Node::SystemFunction(_, body) => return term(body, outer),
            Node::Local(depth, _) if system_parameter(ctx, depth).is_some() => {
                system_parameter(ctx, depth)?.to_owned()
            }
            Node::Local(..) if !substitute => match &ctx.e.lits[i as usize] {
                Lit::Variables(name) => Self::label(name, self.latex),
                _ => self.value(ctx, i)?,
            },
            _ => self.value(ctx, i)?,
        };
        Some(text)
    }

    /// A call that an expanded tree kept: of a function whose tree
    /// GeoGebra keeps secret. The text is the command in place of the
    /// callee's whole tree (`ExpressionNode.toString`), in the brackets
    /// that the root of that tree needs.
    fn kept_call<const M: bool>(self, ctx: &Ctx<'_, M>, id: Id, outer: u8) -> Option<String> {
        let Def::Calculus(d) = ctx.c.def(id) else {
            unreachable!("an expanded tree keeps only a secret call");
        };
        let level = ctx
            .c
            .calculus_record(id)
            .and_then(|record| record.tree.as_ref())
            .map_or(80, root_level);
        self.finish(self.secret_definition(ctx.c, &d), level, outer)
    }

    /// The printed value `text` of the operand `i`, bracketed when the
    /// definition of `i` is a fraction (`StringTemplate.isSinglePowerArg`).
    fn fraction_operand<const M: bool>(self, ctx: &Ctx<'_, M>, i: u32, text: String) -> String {
        if self.slider_step && matches!(ctx.node(i), Node::Num(_)) {
            return if self.scientific_operand(ctx, i) {
                self.parenthesize(text)
            } else {
                text
            };
        }
        if self.style_xml && matches!(ctx.node(i), Node::Obj(_)) {
            return text;
        }
        if expr::fraction::definition_is_fraction(ctx.c, ctx.e, i) {
            self.parenthesize(&text)
        } else {
            text
        }
    }

    // A literal with E stands for a product in the editor. Its
    // exponent must stay grouped even where XML keeps the token.
    fn scientific_operand<const M: bool>(self, ctx: &Ctx<'_, M>, i: u32) -> bool {
        self.slider_step
            && matches!(&ctx.e.lits[i as usize], Lit::Special(_,Some(spelling)) if spelling.contains('E'))
    }

    /// `base` to the power `exponent`, the printed value of `i`, in plain
    /// text: an integer is written above the line, and only a fraction has
    /// brackets (`StringTemplate.powerString`).
    fn plain_power<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        base: &str,
        i: u32,
        exponent: &str,
    ) -> String {
        match superscript(exponent) {
            Some(digits) => format!("{base}{digits}"),
            None => format!(
                "{base}^{}",
                self.fraction_operand(ctx, i, exponent.to_owned())
            ),
        }
    }

    /// The same for an operand of a quotient, which LaTeX does not bracket.
    fn quotient_operand<const M: bool>(self, ctx: &Ctx<'_, M>, i: u32, text: String) -> String {
        if self.latex {
            text
        } else {
            self.fraction_operand(ctx, i, text)
        }
    }

    fn binary<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        op: Bin,
        a: u32,
        b: u32,
        substitute: bool,
        outer: u8,
    ) -> Option<String> {
        let term = |i, precedence| self.expression(ctx, i, substitute, precedence);
        // `NROOT(x, n)`, the n-th root of `x`, kept as `x^(1/n)`
        if let (Bin::RootPow, Node::Bin(Bin::Div, one, n)) = (op, ctx.node(b)) {
            if matches!(ctx.node(one), Node::Num(x) if x == 1.0) {
                let (x, n) = (term(a, 0)?, term(n, 0)?);
                let root = if self.latex {
                    format!(r"\sqrt[{n}]{{{x}}}")
                } else {
                    format!("nroot({x},{n})")
                };
                return Some(root);
            }
        }
        // the built-in functions of two arguments (`twoVar`, `LOGB`, `ROUND2`,
        // `POLYGAMMA`, `GAMMA_INCOMPLETE`, `GAMMA_INCOMPLETE_REGULARIZED`, `BETA`)
        if is_function_op(op) {
            let (x, y) = (term(a, 0)?, term(b, 0)?);
            let function = if !self.latex {
                self.function(binary_name(op), &[x, y])
            } else {
                match op {
                    Bin::LogB => format!(r"\log_{{{x}}}\left({y} \right)"),
                    Bin::Polygamma => format!(r"\psi_{{{x}}}\left({y} \right)"),
                    Bin::GammaIncomplete => format!(r" \gamma \left( {x}, {y} \right)"),
                    Bin::GammaRegularized => {
                        format!(r"\operatorname{{P}} \left( {x}, {y} \right)")
                    }
                    Bin::Beta => format!(r"\Beta \left( {x}, {y} \right)"),
                    Bin::LambertW => {
                        format!(r"\operatorname{{LambertW}}\left({x}, {y} \right)")
                    }
                    _ => format!(
                        r"\operatorname{{{}}} \left( {x}, {y} \right)",
                        binary_name(op)
                    ),
                }
            };
            return self.finish(function, 70, outer);
        }
        let joined = |level: u8, latex: &str, plain: &str| -> Option<(u8, String)> {
            let sign = if self.latex { latex } else { plain };
            Some((
                level,
                format!("{}{sign}{}", term(a, level)?, term(b, level)?),
            ))
        };
        let (precedence, expr) = match op {
            Bin::FoldCount => {
                let count = crate::expr::math::fold_count(ctx.full_number(a), ctx.full_number(b));
                (80, self.number(count))
            }
            Bin::Mul if matches!(ctx.node(b), Node::Degree) => {
                (80, format!("{}{}", term(a, 80)?, term(b, 0)?))
            }
            Bin::Mul if self.xml => (50, self.xml_product(ctx, a, b, substitute)?),
            Bin::Div if self.xml => {
                // `divideString`: the left side bracketed below a quotient,
                // the right one below a power
                let left = term(a, 0)?;
                let right = term(b, 0)?;
                let left = if before_quotient(ctx.node(a))
                    && !matches!(ctx.e.lits[a as usize], Lit::PiNumerator)
                {
                    self.parenthesize(left)
                } else if matches!(ctx.node(a), Node::Bin(Bin::Div, ..)) {
                    left
                } else {
                    self.fraction_operand(ctx, a, left)
                };
                let right = if before_quotient(ctx.node(b))
                    || matches!(ctx.node(b), Node::Bin(Bin::Div, ..))
                {
                    self.parenthesize(right)
                } else {
                    self.fraction_operand(ctx, b, right)
                };
                (50, format!("{left} / {right}"))
            }
            Bin::Mul if matches!(ctx.node(a), Node::MinusOne) && !self.simplify_unit_factors => {
                // with the simplifications on, `handleSpecialMultiplier` reads
                // the printed `-1` and appends the right side at the order of
                // the product; without them `-x` brackets a product or a
                // quotient (`-(x * a)`)
                let level =
                    if !self.latex && !substitute && matches!(ctx.node(b), Node::Bin(Bin::Mul, ..))
                    {
                        // A product is bracketed even if the right factor
                        // turns it into a suffix, as in -(k * 1°).
                        81
                    } else {
                        u8::from(!(substitute && self.simplify_coefficients)) * 10 + 50
                    };
                let mut right = term(b, level)?;
                if right.starts_with('-') {
                    right = self.parenthesize(right);
                }
                (60, format!("-{right}"))
            }
            Bin::Div if self.latex => (80, format!(r"\frac{{{}}}{{{}}}", term(a, 0)?, term(b, 0)?)),
            Bin::Pow | Bin::RootPow => {
                // `sin(x)^2` prints as `sin²(x)`, but not in the XML template
                if !self.xml {
                    if let Some(power) = self.trig_power(ctx, a, b, substitute)? {
                        return self.finish(power, 70, outer);
                    }
                }
                let exponent = term(b, 0)?;
                let power = if self.xml {
                    // the exponent always in brackets
                    format!("^{}", self.parenthesize(&exponent))
                } else if self.latex {
                    // LaTeX prints `x^1` as `x`, and brackets a power
                    if exponent == "1" {
                        String::new()
                    } else if matches!(ctx.node(b), Node::Bin(Bin::Pow, ..)) {
                        format!("^{{{}}}", self.parenthesize(&exponent))
                    } else {
                        format!("^{{{exponent}}}")
                    }
                } else if single_power_argument(ctx.node(b)) && !self.scientific_operand(ctx, b) {
                    // only the printed value of a fraction has brackets
                    let exponent = if substitute {
                        self.fraction_operand(ctx, b, exponent)
                    } else {
                        exponent
                    };
                    match superscript(&exponent) {
                        Some(digits) => digits,
                        None => format!("^{exponent}"),
                    }
                } else {
                    format!("^{}", self.parenthesize(&exponent))
                };
                // the base is bracketed here and only here: around
                // everything but a leaf, a root or a cube root, and around
                // a leading minus
                let base = term(a, 0)?;
                let root = matches!(
                    ctx.node(a),
                    Node::Bin(Bin::RootPow, ..) | Node::Un(Un::Cbrt, _)
                );
                let base = if root
                    || single_operand(ctx, a, substitute)
                        && !base.starts_with('-')
                        && !self.scientific_operand(ctx, a)
                {
                    base
                } else {
                    self.parenthesize(base)
                };
                (70, format!("{base}{power}"))
            }
            Bin::Mul => {
                if substitute && self.simplify_coefficients {
                    match self.multiplier(ctx, a, b)? {
                        Some("1") => return term(b, outer),
                        Some("-1") => {
                            let level = if matches!(ctx.e.lits[a as usize], Lit::LineSlope { .. }) {
                                50
                            } else {
                                60
                            };
                            return Some(format!("-{}", term(b, level)?));
                        }
                        Some("0") => return Some("0".into()),
                        _ => (),
                    }
                }
                let left = term(a, 50)?;
                // A zero term can disappear from a sum while the sum
                // still has a lower precedence than this product.
                let left = if substitute
                    && self.simplify_coefficients
                    && left != "0"
                    && matches!(ctx.node(a), Node::Bin(Bin::Add | Bin::Sub, ..))
                    && !left.starts_with('(')
                    && !self.latex
                {
                    self.parenthesize(left)
                } else {
                    left
                };
                // `handleSpecialMultiplier` reads the printed factor: a
                // product or a difference that prints as `1` or `-1` is one too
                // (`append` with the product's order: a product or a quotient
                // on the right keeps no brackets, `-(1 - x)^(11 - 1)`)
                if self.simplify_unit_factors
                    || substitute
                        && self.simplify_coefficients
                        && matches!(
                            ctx.node(a),
                            Node::Bin(..)
                                | Node::Call(expr::CallOp::SumFold | expr::CallOp::Fold, ..)
                        )
                {
                    match left.as_str() {
                        "0" if substitute
                            && self.simplify_coefficients
                            && polynomial_expression(ctx, b)? =>
                        {
                            return Some(left)
                        }
                        "1" => return term(b, 50),
                        "-1" => {
                            let right = term(b, 50)?;
                            if self.simplify_unit_factors && cancels_negative(ctx, b) {
                                if let Some(positive) = right.strip_prefix('-') {
                                    return Some(positive.into());
                                }
                            }
                            return Some(format!("-{right}"));
                        }
                        _ => (),
                    }
                }
                // a product or a quotient on the right needs no brackets
                // (`requiresBrackets`), a negative one does: `2(-b)`
                let right = term(b, 50)?;
                if !self.latex && !substitute && right == "1°" {
                    // StringTemplate.appendMultiplySpecial also treats a
                    // printed unit degree as the degree suffix.
                    let left = if is_leaf(ctx.node(a)) || product_brackets(ctx.node(a)) {
                        left
                    } else {
                        self.parenthesize(left)
                    };
                    return self.finish(format!("{left}°"), 80, outer);
                }
                let sep = product_separator(self, ctx, a, ctx, b, (&left, &right), substitute);
                let right = if right.starts_with('-') {
                    self.parenthesize(right)
                } else {
                    right
                };
                (50, format!("{left}{sep}{right}"))
            }
            Bin::Add | Bin::Sub => {
                let zero = |i| match ctx.node(i) {
                    Node::Num(x) => {
                        x == 0.0 && !matches!(ctx.e.lits[i as usize], Lit::DetachedParameter(_))
                    }
                    Node::Obj(id) => ctx.c.value(id) == crate::Value::Number(0.0),
                    _ => false,
                };
                // the XML template drops a zero of a sum only
                if substitute && !(self.keep_zero_terms || self.xml && op == Bin::Sub) {
                    if zero(b) {
                        return term(a, outer);
                    }
                    if op == Bin::Add && zero(a) {
                        return term(b, outer);
                    }
                }
                // `plusString` brackets the right operand below a sum
                // (`1 + u ⊗ v`); `minusString` also a sum (`a - (b + c)`)
                let right = term(b, if op == Bin::Add { 40 } else { SUBTRAHEND })?;
                if substitute && self.simplify_coefficients && right == "0" {
                    return term(a, outer);
                }
                let left = term(a, 40)?;
                if substitute && self.simplify_coefficients && op == Bin::Add && left == "0" {
                    return Some(right);
                }
                let (negative, term) = right
                    .strip_prefix('-')
                    .map_or((false, right.as_str()), |rest| (true, rest));
                let sign = if (op == Bin::Sub) ^ negative {
                    " - "
                } else {
                    " + "
                };
                (40, format!("{left}{sign}{term}"))
            }
            Bin::Div => {
                let operand = |i, left: bool| {
                    // divideString allows a quotient on the left. A
                    // degree suffix still represents a product on both
                    // sides, even though its printed form binds tightly.
                    let node = ctx.node(i);
                    let nested = left && matches!(node, Node::Bin(Bin::Div, ..));
                    // In a value only the product with the sign needs them:
                    // `x / (-2)`, `(-x) / 2`.
                    let product = matches!(node, Node::Bin(Bin::Mul, sign, _)
                        if !substitute || matches!(ctx.node(sign), Node::MinusOne));
                    let text = term(i, if nested || product { 50 } else { 60 })?;
                    Some(
                        if product && !(left && matches!(ctx.e.lits[i as usize], Lit::PiNumerator))
                            || self.scientific_operand(ctx, i)
                            || matches!(node, Node::Obj(_)) && !single_operand(ctx, i, substitute)
                        {
                            self.parenthesize(text)
                        } else {
                            text
                        },
                    )
                };
                (
                    50,
                    format!("{} / {}", operand(a, true)?, operand(b, false)?),
                )
            }
            // `COMPAREterm`, also `⊆`, `⊂`, `∥` and `⟂`: an operand is
            // bracketed below `∈` (`StringTemplate.append` by the
            // `Operation` order)
            Bin::Less
            | Bin::Greater
            | Bin::LessEqual
            | Bin::GreaterEqual
            | Bin::Equal
            | Bin::NotEqual
            | Bin::Subset
            | Bin::SubsetStrict
            | Bin::Parallel
            | Bin::Perpendicular => {
                let sign = comparison_sign(op, self.latex);
                (
                    COMPARISON,
                    format!("{}{sign}{}", term(a, ELEMENT)?, term(b, ELEMENT)?),
                )
            }
            // `IS_ELEMENT_OF` and `SET_DIFFERENCE`: brackets only around
            // what binds looser, a comparison; a second difference on the
            // right keeps its brackets
            Bin::Element => {
                let sign = if self.latex { r" \in " } else { " ∈ " };
                (
                    ELEMENT,
                    format!("{}{sign}{}", term(a, ELEMENT)?, term(b, ELEMENT)?),
                )
            }
            Bin::SetDifference => {
                let sign = if self.latex { r" \setminus " } else { r" \ " };
                let right = if matches!(ctx.node(b), Node::Bin(Bin::SetDifference, ..)) {
                    self.parenthesize(term(b, 0)?)
                } else {
                    term(b, SET_DIFFERENCE)?
                };
                (
                    SET_DIFFERENCE,
                    format!("{}{sign}{right}", term(a, SET_DIFFERENCE)?),
                )
            }
            // `VECTORPRODUCT`: brackets around what binds looser (a sum, a
            // comparison, a set operator); a product, a quotient or a power
            // needs none. A second `⊗` on the right keeps its brackets.
            Bin::VectorProduct => {
                let sign = if self.latex { r" \otimes " } else { " ⊗ " };
                let right = if matches!(ctx.node(b), Node::Bin(Bin::VectorProduct, ..)) {
                    self.parenthesize(term(b, 0)?)
                } else {
                    term(b, VECTOR_PRODUCT)?
                };
                (
                    VECTOR_PRODUCT,
                    format!("{}{sign}{right}", term(a, VECTOR_PRODUCT)?),
                )
            }
            // `andString`, `orString`, `xorString` and `IMPLICATION`: what
            // binds looser than the operator keeps its brackets; the right
            // side of an implication is bracketed below `||` only
            Bin::And => joined(AND, r" \wedge ", " ∧ ")?,
            Bin::Xor => joined(XOR, r" \oplus ", " ⊕ ")?,
            Bin::Or => joined(OR, r" \vee ", " ∨ ")?,
            Bin::Implies => {
                let sign = if self.latex { r" \to " } else { " → " };
                (
                    IMPLICATION,
                    format!("{}{sign}{}", term(a, IMPLICATION)?, term(b, OR)?),
                )
            }
            _ => return Some(self.command(binary_name(op), &[term(a, 0)?, term(b, 0)?])),
        };
        self.finish(expr, precedence, outer)
    }

    /// `AlgoPolynomialFromCoordinates.buildPolyFunctionExpression` of the
    /// coefficients (lowest power first), printed: the leading term with
    /// its sign, every other one added or subtracted with its absolute
    /// coefficient, a unit coefficient left out.
    fn polynomial(self, coefficients: &[f64]) -> Option<String> {
        let mut text: Option<String> = None;
        for (k, &coefficient) in coefficients.iter().enumerate().rev() {
            if !coefficient.is_finite() {
                return None;
            }
            if coefficient == 0.0 {
                continue;
            }
            let power = match k {
                0 => None,
                1 => Some("x".to_owned()),
                _ => Some(format!("x^({k})")),
            };
            let near = |v: f64| (coefficient - v).abs() <= crate::tol::STANDARD_PRECISION;
            let part = if near(1.0) || text.is_some() && near(-1.0) {
                power.unwrap_or_else(|| "1".into())
            } else {
                let shown = if text.is_some() {
                    coefficient.abs()
                } else {
                    coefficient
                };
                match power {
                    None => self.number(shown),
                    // `MinusOne` times the power
                    Some(power) if shown == -1.0 => format!("(-{power})"),
                    Some(power) => format!("({} * {power})", self.number(shown)),
                }
            };
            text = Some(match text {
                None => part,
                Some(sum) if coefficient < 0.0 => format!("{sum} - {part}"),
                Some(sum) => format!("{sum} + {part}"),
            });
            if text.as_ref().is_some_and(|t| t.len() > MAX_TEXT_BYTES) {
                return None;
            }
        }
        Some(text.unwrap_or_else(|| "0".into()))
    }

    /// FunctionFold joins the copied expressions with addition or
    /// multiplication. Print terms at the precedence of that operation
    /// without building a potentially very deep binary tree.
    fn folded_value<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        op: expr::ListOp,
        list: u32,
        limit: u32,
        outer: u8,
    ) -> Option<String> {
        let terms = ctx.function_fold_terms(list, limit)?;
        // Reverse retains labelled elements. Slices and copies print
        // their numeric coefficients as literal digits instead.
        let copied = match ctx.node(list) {
            Node::Obj(id) => matches!(ctx.c.def(id), Def::Expr(d) if {
                let e = expr::entry(ctx.c, d);
                matches!(e.nodes[e.root as usize],
                    Node::ListOp(expr::ListOp::First | expr::ListOp::Last | expr::ListOp::Join, ..)
                    | Node::If(..) | Node::Call(expr::CallOp::Take, ..))
            }),
            _ => false,
        };
        let product = op == expr::ListOp::Product;
        let level = if product { 50 } else { 40 };
        let mut result = String::new();
        let mut previous: Option<expr::Slot> = None;
        for term in terms {
            let angle = (term.kind == crate::kernel::Kind::Angle)
                .then(|| term.numeric_cell())
                .flatten();
            let term = if let Some(value) = term.numeric_cell() {
                let parsed = expr::reparse(
                    ctx.c,
                    crate::kernel::Kind::Function,
                    &[Node::Num(value)],
                    &[
                        if !copied
                            && term
                                .object_id()
                                .is_some_and(|id| !ctx.c.label(id).starts_with('\0'))
                        {
                            Lit::NondigitNumber
                        } else {
                            Lit::default()
                        },
                    ],
                    0,
                )?;
                expr::Slot::function_copy(expr::function_entry(ctx.c, parsed))
            } else {
                term.clone()
            };
            let entry = fold_entry(ctx.c, &term)?;
            let current = Ctx::<M> {
                fold_variable: Some(ctx.fold_variable.unwrap_or(ctx.e)),
                meter: ctx.meter,
                ..Ctx::new(ctx.c, entry, &Env::None)
            };
            let mut value = match angle {
                Some(angle) => self.angle(angle),
                None => self.expression(
                    &current,
                    entry.root,
                    true,
                    if terms.len() == 1 { outer } else { level },
                )?,
            };
            if terms.len() == 1 {
                return Some(value);
            }
            if let Some(last) = &previous {
                if product {
                    let last = fold_entry(ctx.c, last)?;
                    if self.simplify_coefficients
                        && result == "0"
                        && polynomial_expression(&current, entry.root)?
                    {
                        continue;
                    }
                    let prior = Ctx::<M> {
                        meter: ctx.meter,
                        ..Ctx::new(ctx.c, last, &Env::None)
                    };
                    let sep = product_separator(
                        self,
                        &prior,
                        last.root,
                        &current,
                        entry.root,
                        (&result, &value),
                        true,
                    );
                    if self.simplify_coefficients && matches!(result.as_str(), "1" | "-1") {
                        result.pop();
                    } else {
                        self.append(&mut result, sep)?;
                    }
                    if value.starts_with('-') {
                        value = self.parenthesize(value);
                    }
                } else if self.simplify_coefficients && value == "0" {
                    continue;
                } else if self.simplify_coefficients && result == "0" {
                    result.clear();
                } else if let Some(rest) = value.strip_prefix('-') {
                    self.append(&mut result, " - ")?;
                    self.append(&mut result, rest)?;
                    previous = Some(term);
                    continue;
                } else {
                    self.append(&mut result, " + ")?;
                }
            }
            self.append(&mut result, &value)?;
            previous = Some(term);
        }
        self.finish(result, level, outer)
    }

    /// FunctionFold joins a copy evaluated at each index, even when
    /// the summand is independent of that index (Sum(x, x, 1, 3)).
    fn function_fold<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        i: u32,
        substitute: bool,
        outer: u8,
    ) -> Option<String> {
        let (body, local, from, to, product) = match ctx.node(i) {
            Node::Call(op, first, 4) => {
                let (Node::Item(body), Node::Local(depth, _)) =
                    (ctx.node(first), ctx.node(first + 1))
                else {
                    return None;
                };
                (
                    body,
                    Some(depth),
                    first + 2,
                    first + 3,
                    op == expr::CallOp::Fold,
                )
            }
            Node::Bin(op, body, count) => {
                let Node::Bin(Bin::FoldCount, from, to) = ctx.node(count) else {
                    return None;
                };
                (body, None, from, to, op == Bin::Pow)
            }
            _ => return None,
        };
        let (from, to) = (ctx.full_number(from), ctx.full_number(to));
        let level = if product { 50 } else { 40 };
        let mut result = String::new();
        for index in expr::eval::fold_values(from, to)? {
            if ctx.stop(1) {
                return None;
            }
            let format = Self {
                local: local.map(|depth| (depth, index)).or(self.local),
                ..self
            };
            let term = format.expression(ctx, body, substitute, level)?;
            let mut rest = term.as_str();
            if !result.is_empty() {
                if product {
                    result.push_str(if self.latex { r" \; " } else { " " });
                } else if let Some(positive) = term.strip_prefix('-') {
                    result.push_str(" - ");
                    rest = positive;
                } else {
                    result.push_str(" + ");
                }
            }
            if rest.is_empty() || result.len().saturating_add(rest.len()) > MAX_TEXT_BYTES {
                return None;
            }
            result.push_str(rest);
        }
        self.finish(result, level, outer)
    }

    /// `multiplyString` in the XML template: the product in brackets of its
    /// own, ` * ` between the factors, a factor bracketed below a product
    /// (`requiresBrackets`) and a right factor that starts with a minus; a
    /// unary minus brackets a product or anything looser on its right.
    fn xml_product<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        a: u32,
        b: u32,
        substitute: bool,
    ) -> Option<String> {
        let right = self.expression(ctx, b, substitute, 0)?;
        let right_node = ctx.node(b);
        if matches!(ctx.node(a), Node::MinusOne) {
            let bracket = right.starts_with('-')
                || !is_leaf(right_node)
                    && (product_brackets(right_node)
                        || matches!(right_node, Node::Bin(Bin::Mul | Bin::Div, ..)));
            let right = if bracket {
                self.parenthesize(right)
            } else {
                right
            };
            let minus = format!("-{right}");
            return Some(if self.xml_test {
                minus
            } else {
                self.parenthesize(minus)
            });
        }
        let left = self.expression(ctx, a, substitute, 0)?;
        if !substitute && right == "1°" {
            let left = if is_leaf(ctx.node(a)) {
                left
            } else {
                self.parenthesize(left)
            };
            return Some(format!("{left}°"));
        }
        let left = if product_brackets(ctx.node(a)) {
            self.parenthesize(left)
        } else {
            left
        };
        let right = if product_brackets(right_node) || right.starts_with('-') {
            self.parenthesize(right)
        } else {
            right
        };
        let product = format!("{left} * {right}");
        Some(if self.xml_test {
            product
        } else {
            self.parenthesize(product)
        })
    }

    /// The text of a node of level `precedence`: `None` past the size
    /// bound, in brackets where an operand of level `outer` needs them.
    fn finish(self, expr: String, precedence: u8, outer: u8) -> Option<String> {
        if expr.len() > MAX_TEXT_BYTES {
            return None;
        }
        Some(if precedence < outer {
            self.parenthesize(expr)
        } else {
            expr
        })
    }

    /// `andIntervalString`: a comparison chain such as `1 < a < 3` or
    /// `{1} ⊆ l ⊆ m`, the left links, the sign of the last and its right
    /// operand, which the link before shares. The links are joined left to
    /// right, so the left part is a link or a chain of them.
    fn chain<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        a: u32,
        b: u32,
        substitute: bool,
    ) -> Option<String> {
        let Node::Bin(op, _, right) = ctx.node(b) else {
            return None;
        };
        let sign = comparison_sign(op, self.latex);
        Some(format!(
            "{}{sign}{}",
            self.expression(ctx, a, substitute, 0)?,
            self.expression(ctx, right, substitute, 0)?
        ))
    }

    /// A built-in function of one argument (`ExpressionSerializer`).
    fn unary<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        op: Un,
        a: u32,
        substitute: bool,
    ) -> Option<String> {
        let node = ctx.node(a);
        let arg = self.expression(ctx, a, substitute, 0)?;
        // `ExpressionSerializer` prints an inverse function in the XML
        // template under its internal name (`asin`), not the localized
        // `sin⁻¹` the test template shows.
        let name = match (self.xml && !self.xml_test, op) {
            (true, Un::Asin) => "asin",
            (true, Un::Acos) => "acos",
            (true, Un::Atan) => "atan",
            (true, Un::Asinh) => "asinh",
            (true, Un::Acosh) => "acosh",
            (true, Un::Atanh) => "atanh",
            _ => unary_name(op),
        };
        Some(match (self.latex, op) {
            // `tpl.appendWithBrackets` puts no space before the bracket
            (true, Un::Erf) => format!(r"\operatorname{{erf}}\left({arg} \right)"),
            (true, Un::Psi) => format!(r"\psi\left({arg} \right)"),
            (true, Un::Zeta) => format!(r"\zeta\left( {arg} \right)"),
            (true, Un::LambertW) => format!(r"\operatorname{{LambertW}}\left({arg} \right)"),
            (true, Un::Dirac) => format!(r" Dirac \left( {arg} \right)"),
            (true, Un::Heaviside) => format!(r" Heaviside \left( {arg} \right)"),
            (true, Un::Sqrt) => format!(r"\sqrt{{{arg}}}"),
            (true, Un::Cbrt) => format!(r"\sqrt[3]{{{arg}}}"),
            (true, Un::Abs) => format!(r"\left|{arg}\right|"),
            (false, Un::Abs) => format!("abs({arg})"),
            // brackets around a sum, a product, a quotient, a power, a
            // negation or a factorial, none around a leaf or a function
            (_, Un::Factorial) => {
                let plain = !arg.starts_with('-') && single_operand(ctx, a, substitute);
                let function = follows_power(node) && !matches!(node, Node::Un(Un::Factorial, _));
                let arg = if plain || function {
                    arg
                } else {
                    self.parenthesize(arg)
                };
                format!("{arg}!")
            }
            (false, Un::Exp) if self.xml => format!("exp({arg})"),
            // `ℯ^x`; LaTeX brackets a power in the exponent
            (false, Un::Exp) => {
                if is_leaf(node) {
                    format!("ℯ^{arg}")
                } else {
                    format!("ℯ^{}", self.parenthesize(&arg))
                }
            }
            (true, Un::Exp) => {
                if matches!(node, Node::Bin(Bin::Pow, ..)) {
                    format!(r"\mathit{{e}}^{{{}}}", self.parenthesize(&arg))
                } else {
                    format!(r"\mathit{{e}}^{{{arg}}}")
                }
            }
            // `addLogBracketsIfNecessary`: no brackets around `abs`
            (true, Un::Ln) if matches!(node, Node::Un(Un::Abs, _)) => format!(r"\ln{arg}"),
            (true, Un::Ln) => format!(r"\ln\left({arg} \right)"),
            (true, Un::Log10) => format!(r"\log_{{10}} \left({arg}\right)"),
            (true, Un::Log2) => format!(r"\log_{{2}} \left({arg}\right)"),
            (true, Un::Sgn) => format!(r"\operatorname{{sgn}}{}", self.parenthesize(&arg)),
            (true, Un::Floor) => format!(r"\left\lfloor {arg}\right\rfloor "),
            (true, Un::Ceil) => format!(r"\left\lceil {arg}\right\rceil "),
            (true, Un::Round) => format!(r"\operatorname{{round}} \left( {arg} \right)"),
            (true, Un::Gamma) => format!(r" \Gamma \left( {arg} \right)"),
            (true, Un::X) => format!(r" x \left( {arg} \right)"),
            (true, Un::Y) => format!(r" y \left( {arg}\right)"),
            (true, Un::Z) => format!(r" z \left( {arg}\right)"),
            (false, _) => self.function(name, &[arg]),
            (true, _) => format!(
                r"\operatorname{{{}}} \left( {arg} \right)",
                unary_latex_name(op)
            ),
        })
    }

    /// `trigPowerString`: a trigonometric or hyperbolic function to a
    /// constant positive integer power prints as `sin²(x)` and
    /// `\operatorname{sin} ^{2}\left( x \right)`. The inner `None` says that
    /// this is no such power; the outer `None` is past the size bound.
    fn trig_power<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        a: u32,
        b: u32,
        substitute: bool,
    ) -> Option<Option<String>> {
        if !matches!(ctx.node(a), Node::Un(op, _) if is_trig(op)) || !constant_expression(ctx, b)? {
            return Some(None);
        }
        let index = ctx.full_number(b);
        if !(index > 0.0 && crate::expr::math::is_integer(index)) {
            return Some(None);
        }
        let exponent = self.expression(ctx, b, substitute, 0)?;
        let left = self.expression(ctx, a, substitute, 80)?;
        let left = left.trim();
        // the name ends at the first space in LaTeX, at the bracket in
        // plain text; everything after it follows the power
        let split = if self.latex {
            left.find(' ')
        } else {
            left.find('(')
        };
        let split = split?;
        // `numberToIndex` of `(int) Math.round(indexD)`
        let index = (index.round() as i64) as i32;
        let digits = superscript(&index.to_string())?;
        Some(Some(if self.latex {
            format!("{} ^{{{exponent}}}{}", &left[..split], &left[split + 1..])
        } else {
            format!("{}{digits}{}", &left[..split], &left[split..])
        }))
    }
}

/// `StringTemplate.isSinglePowerArg` for the operand `i` of a power or a
/// factorial: a leaf, and in value form a number whose definition is no
/// fraction.
fn single_operand<const M: bool>(ctx: &Ctx<'_, M>, i: u32, substitute: bool) -> bool {
    match ctx.node(i) {
        Node::Obj(_) if substitute => !expr::fraction::definition_is_fraction(ctx.c, ctx.e, i),
        Node::ListOp(expr::ListOp::Sum | expr::ListOp::Product, list, limit)
            if substitute && ctx.e.tys[list as usize] == expr::Ty::List(expr::Elem::Function) =>
        {
            // The displayed value expands to the actual sum or product.
            match ctx.function_fold_terms(list, limit) {
                Some([term]) => {
                    term.numeric_cell().is_some()
                        || fold_entry(ctx.c, term)
                            .is_some_and(|entry| is_leaf(entry.nodes[entry.root as usize]))
                }
                _ => false,
            }
        }
        node => is_leaf(node),
    }
}

/// The name of the parameter `depth` of a function of several variables.
fn system_parameter<'a, const M: bool>(ctx: &Ctx<'a, M>, depth: u32) -> Option<&'a str> {
    let Node::SystemFunction(count, _) = ctx.e.nodes[ctx.e.root as usize] else {
        return None;
    };
    if depth >= u32::from(count) {
        return None;
    }
    match ctx.e.variable(ctx.c) {
        "x" => ["x", "y"].get(depth as usize).copied(),
        names => names.split(", ").nth(depth as usize),
    }
}

/// Whether the subtree at `i` reads a variable (`containsFunctionVariable`).
fn reads_variable<const M: bool>(ctx: &Ctx<'_, M>, i: u32) -> Option<bool> {
    if ctx.e.vars == 0 && !matches!(ctx.e.nodes[ctx.e.root as usize], Node::SystemFunction(..)) {
        return Some(false);
    }
    let mut stack = vec![i];
    while let Some(i) = stack.pop() {
        if ctx.stop(1) {
            return None;
        }
        match ctx.node(i) {
            Node::Var | Node::VarY | Node::Local(..) => return Some(true),
            node => stack.extend(expr::children(&node)),
        }
    }
    Some(false)
}

/// Whether the subtree at `i` reads the function variable itself.
fn reads_function_variable<const M: bool>(ctx: &Ctx<'_, M>, i: u32) -> Option<bool> {
    let mut stack = vec![i];
    while let Some(i) = stack.pop() {
        if ctx.stop(1) {
            return None;
        }
        match ctx.node(i) {
            Node::Var => return Some(true),
            Node::Local(depth, _) if system_parameter(ctx, depth).is_some() => return Some(true),
            Node::Num(_) if matches!(ctx.e.lits[i as usize], Lit::DetachedParameter(_)) => {
                return Some(true)
            }
            node => stack.extend(expr::children(&node)),
        }
    }
    Some(false)
}

/// `isTrigFunction`: the trigonometric and hyperbolic functions, without
/// their inverses.
fn is_trig(op: Un) -> bool {
    matches!(
        op,
        Un::Sin
            | Un::Cos
            | Un::Tan
            | Un::Sec
            | Un::Csc
            | Un::Cot
            | Un::Sinh
            | Un::Cosh
            | Un::Tanh
            | Un::Sech
            | Un::Csch
            | Un::Coth
    )
}

// StringTemplate strips a printed minus when the right operand's
// first multiplier is exactly -1.
fn cancels_negative<const M: bool>(ctx: &Ctx<'_, M>, i: u32) -> bool {
    matches!(ctx.node(i), Node::Bin(Bin::Mul, a, _) if match ctx.node(a) {
        Node::MinusOne | Node::Num(-1.0) => true,
        Node::Obj(id) => ctx.c.value(id) == crate::Value::Number(-1.0),
        _ => false,
    })
}

/// `StringTemplate.requiresBrackets` for a factor of a product: an
/// operation that binds looser than a product (a sum, `⊗`, a comparison,
/// a set operator, a negation); the built-in functions of two arguments
/// bind like a product.
fn product_brackets(node: Node) -> bool {
    match node {
        Node::Bin(op, ..) => {
            !matches!(
                op,
                Bin::Mul | Bin::Div | Bin::Pow | Bin::RootPow | Bin::FoldCount
            ) && !is_function_op(op)
                && !op.is_command()
        }
        Node::Un(Un::Not, _) => true,
        _ => false,
    }
}

/// Whether an operand of a quotient is an operation before `DIVIDE` in the
/// order of `Operation`: a product or anything looser.
fn before_quotient(node: Node) -> bool {
    product_brackets(node) || matches!(node, Node::Bin(Bin::Mul, ..))
}

fn list_command(op: expr::ListOp) -> Option<&'static str> {
    use expr::ListOp;
    match op {
        ListOp::Length => Some("Length"),
        ListOp::Sum => Some("Sum"),
        ListOp::Product => Some("Product"),
        ListOp::Min => Some("Min"),
        ListOp::Max => Some("Max"),
        _ => None,
    }
}

/// `ExpressionNode.endsInNumber`: a number written in digits (not `π` or
/// `ℯ`), or a product that ends in one (`2x`).
fn ends_in_number<const M: bool>(ctx: &Ctx<'_, M>, i: u32, substitute: bool) -> bool {
    match ctx.node(i) {
        Node::MinusOne => true,
        Node::Num(x) => {
            x.is_finite()
                && x != std::f64::consts::PI
                && x != std::f64::consts::E
                && !matches!(ctx.e.lits[i as usize], Lit::NondigitNumber | Lit::DetachedParameter(_))
                // MySpecialDouble tests the first character of its spelling.
                && !(x.is_sign_negative() && ctx.e.lits[i as usize].special())
        }
        Node::Bin(Bin::Mul, _, right) => ends_in_number(ctx, right, substitute),
        // A numeric command stands for an unlabelled GeoNumeric. A slider
        // keeps its space even when a value replaces its label.
        Node::Obj(id) if substitute => {
            ctx.c.kind(id).is_number() && ctx.c.label(id).starts_with('\0')
        }
        Node::If(expr::IfMode::Algo, ..) if substitute && ctx.e.vars > 0 => ctx
            .if_alternative(i)
            .is_some_and(|active| ends_in_number(ctx, active, substitute)),
        Node::ListOp(..)
        | Node::Cmd(..)
        | Node::Bin(Bin::Min | Bin::Max, ..)
        | Node::Call(expr::CallOp::SumFold | expr::CallOp::Fold, ..)
            if substitute =>
        {
            matches!(ctx.e.tys[i as usize], expr::Ty::Num(_))
        }
        _ => false,
    }
}

/// `StringTemplate.multiplyString`: what goes between two factors. A
/// factor that is written in brackets (a sum, `⊗`, a comparison) gets a
/// space. Otherwise there is a multiplication sign before a digit (before
/// a fraction after a power in LaTeX), nothing after a number written in
/// digits (`2x`, `2π`, `2sqrt(a)`), and a space in every other case
/// (`a b`, `π a`); LaTeX writes `\;` for every space, also after a number.
fn product_separator<const M: bool>(
    format: Format,
    ctx: &Ctx<'_, M>,
    left_node: u32,
    right_ctx: &Ctx<'_, M>,
    right_node: u32,
    (left, right): (&str, &str),
    substitute: bool,
) -> &'static str {
    let latex = format.latex;
    let digit = |c: char| c.is_ascii_digit();
    let (last, first) = (left.chars().next_back(), right.chars().next());
    // the call of a secret function binds like the root of its hidden tree
    let right_kind = match (format.expanded, right_ctx.node(right_node)) {
        (_, Node::If(expr::IfMode::Algo, ..)) if substitute && right_ctx.e.vars > 0 => right_ctx
            .if_alternative(right_node)
            .map_or(right_ctx.node(right_node), |i| right_ctx.node(i)),
        (true, Node::Apply(id, _)) => right_ctx
            .c
            .calculus_record(id)
            .and_then(|record| record.tree.as_ref())
            .map_or(right_ctx.node(right_node), |e| e.nodes[e.root as usize]),
        _ => right_ctx.node(right_node),
    };
    if format.edit_definition && matches!(right_kind, Node::AngleLiteral(_)) && right == "rad" {
        return " ";
    }
    // `canOmitSpaceBeforeBracket`
    let coefficient =
        |node| ends_in_number(ctx, node, substitute) || product_brackets(ctx.node(node));
    // The fold expands to an addition before the reference decides
    // whether it needs space before a bracketed right factor.
    let folded_sum =
        matches!(right_kind, Node::ListOp(expr::ListOp::Sum, ..)) && right.starts_with('(');
    if product_brackets(right_kind) || folded_sum {
        let factor = match ctx.node(left_node) {
            Node::Bin(Bin::Mul, _, last) => last,
            _ => left_node,
        };
        if format.input_box && coefficient(factor) {
            return "";
        }
        return if latex { r" \; " } else { " " };
    }
    let sign = match (latex, first) {
        (false, Some(f)) => {
            (last.is_some_and(|c| digit(c) || c == ')') && (digit(f) || f == 'E')) || digit(f)
        }
        (true, Some(f)) => {
            // digit-fraction, e.g. `3 \cdot \frac{5}{2}`
            digit(f) || (last.is_some_and(|c| digit(c) || c == '}') && right.starts_with(r"\frac"))
        }
        _ => false,
    };
    if sign {
        return if latex { r" \cdot " } else { " * " };
    }
    if format.input_box {
        let call = match right_kind {
            Node::Apply(..) | Node::Apply2(..) | Node::ApplyN(..) => true,
            Node::Un(op, _) => !matches!(
                op,
                Un::Factorial
                    | Un::X
                    | Un::Y
                    | Un::Z
                    | Un::Real
                    | Un::Imaginary
                    | Un::Conjugate
                    | Un::Arg
                    | Un::Alt
            ),
            _ => false,
        };
        let joined = matches!(right_kind, Node::Degree) || coefficient(left_node) && !call;
        return if joined { "" } else { r" \cdot " };
    }
    let local = matches!(ctx.node(left_node), Node::Local(depth, _)
        if format.local.is_some_and(|(active, _)| active == depth));
    if !latex && (local || ends_in_number(ctx, left_node, substitute)) {
        ""
    } else if latex {
        r" \; "
    } else {
        " "
    }
}

/// StringTemplate accepts constant subexpressions and leaves, and checks
/// the operations that combine variables separately.
fn polynomial_expression<const M: bool>(ctx: &Ctx<'_, M>, i: u32) -> Option<bool> {
    if ctx.stop(1) {
        return None;
    }
    if matches!(ctx.e.lits[i as usize], Lit::WrappedVariable) {
        return Some(false);
    }
    Some(match ctx.node(i) {
        Node::Bin(Bin::Add | Bin::Sub | Bin::Mul, a, b) => {
            polynomial_expression(ctx, a)? && polynomial_expression(ctx, b)?
        }
        Node::Bin(Bin::Div | Bin::Pow, a, b) => {
            polynomial_expression(ctx, a)? && constant_expression(ctx, b)?
        }
        Node::Apply(..) | Node::Apply2(..) | Node::ApplyN(..) => false,
        Node::Bin(..) | Node::Un(..) | Node::If(..) => constant_expression(ctx, i)?,
        _ => true,
    })
}

fn constant_expression<const M: bool>(ctx: &Ctx<'_, M>, i: u32) -> Option<bool> {
    if ctx.stop(1) {
        return None;
    }
    Some(match ctx.node(i) {
        Node::Num(_)
        | Node::MinusOne
        | Node::Degree
        | Node::AngleLiteral(_)
        | Node::Imaginary
        | Node::Bool(_) => true,
        Node::Bin(_, a, b) => constant_expression(ctx, a)? && constant_expression(ctx, b)?,
        Node::Un(_, a) => constant_expression(ctx, a)?,
        Node::If(crate::expr::IfMode::Algo | crate::expr::IfMode::AlgoNext, test, yes, no) => {
            constant_expression(ctx, test)?
                && constant_expression(ctx, yes)?
                && (no == NONE || constant_expression(ctx, no)?)
        }
        _ => false,
    })
}

/// The columns of the matrix a list literal prints as in LaTeX
/// (`MyList.isMatrix`): every element is a list literal of the same length,
/// and no row starts with a list; `None` for any other list.
fn matrix_columns<const M: bool>(ctx: &Ctx<'_, M>, start: u32, len: u32) -> Option<u32> {
    let row = |r: u32| match ctx.node(r) {
        Node::Item(inner) => match ctx.node(inner) {
            Node::List(first, cols) => Some((first, cols)),
            _ => None,
        },
        _ => None,
    };
    let cols = row(start)?.1;
    let rows: Vec<_> = (start..start + len).map(row).collect();
    if rows.iter().any(|r| r.is_none_or(|(_, n)| n != cols)) {
        return None;
    }
    // a list at the head of a row makes it a tensor, not a matrix
    // (`MyList.isMatrix`); a list of empty lists still is one here, unlike
    // in a value
    let tensor = rows.iter().flatten().any(|&(first, cols)| {
        cols != 0 && matches!(ctx.node(first), Node::Item(cell) if matches!(ctx.node(cell), Node::List(..)))
    });
    (!tensor).then_some(cols)
}

/// The levels of the boolean operators, the comparisons, the list
/// operators and `⊗`, in the order of GeoGebra's `Operation`: an operand
/// is bracketed inside an operator of a lower level. The list operators
/// sit between the comparisons and the sums, which are 40; `⊗` sits
/// between the sums and the products, which are 50. A difference brackets
/// a sum on its right, so its level is just above `⊗`.
const NOT: u8 = 2;
const IMPLICATION: u8 = 5;
const OR: u8 = 10;
const XOR: u8 = 15;
const AND: u8 = 20;
const COMPARISON: u8 = 30;
const ELEMENT: u8 = 35;
const SET_DIFFERENCE: u8 = 37;
const VECTOR_PRODUCT: u8 = 41;
const SUBTRAHEND: u8 = 45;

/// The level of the root of a tree, as `expression` gives it: what binds
/// looser than a sum is bracketed inside one, a sum inside a product, and
/// a product inside a power or as the operand of a negation. Anything
/// else binds like a leaf.
fn root_level(e: &Entry) -> u8 {
    match e.nodes[e.root as usize] {
        Node::Bin(Bin::Add | Bin::Sub, ..) => 40,
        Node::Bin(Bin::Mul | Bin::Div, ..) => 50,
        Node::Bin(Bin::Pow | Bin::RootPow, ..) => 70,
        _ => 80,
    }
}

/// The built-in functions of two arguments, which `Operation` lists with
/// the functions (`ARCTAN2`, `ARCTAN2D`, `LOGB`, `ROUND2`, `NCR`, `NPR`,
/// `POLYGAMMA`, `GAMMA_INCOMPLETE`, `GAMMA_INCOMPLETE_REGULARIZED`,
/// `BETA`).
fn is_function_op(op: Bin) -> bool {
    matches!(
        op,
        Bin::Atan2
            | Bin::Atan2D
            | Bin::LogB
            | Bin::Round2
            | Bin::Ncr
            | Bin::Npr
            | Bin::Polygamma
            | Bin::GammaIncomplete
            | Bin::GammaRegularized
            | Bin::Beta
            | Bin::LambertW
    )
}

/// `isLeaf`: anything but an arithmetic operation, a built-in function,
/// an `If` of a function and a call of a user function. A command stands for
/// the helper object GeoGebra makes of it, which is a leaf too.
fn is_leaf(node: Node) -> bool {
    match node {
        Node::Bin(op, ..) => op.is_command() && !is_function_op(op) || op == Bin::FoldCount,
        Node::Un(..)
        | Node::Apply(..)
        | Node::Apply2(..)
        | Node::ApplyN(..)
        | Node::BetaIncomplete { .. } => false,
        Node::If(mode, ..) => matches!(
            mode,
            crate::expr::IfMode::Algo | crate::expr::IfMode::AlgoNext
        ),
        _ => true,
    }
}

/// Whether a node is an operation that follows `POWER` in the order of
/// GeoGebra's `Operation`: the built-in functions, a root, a call of a user
/// function and an `If`. `powerString` puts no brackets around such an
/// exponent, and the factorial none around such a base.
fn follows_power(node: Node) -> bool {
    match node {
        Node::Un(op, _) => op != Un::Not,
        Node::Bin(op, ..) => is_function_op(op) || op == Bin::RootPow,
        Node::Apply(..)
        | Node::Apply2(..)
        | Node::ApplyN(..)
        | Node::If(..)
        | Node::BetaIncomplete { .. } => true,
        _ => false,
    }
}

/// Whether an exponent needs no brackets: a leaf (`StringTemplate.isSinglePowerArg`)
/// or an operation above `POWER` in the order of `Operation`, other than `exp`.
fn single_power_argument(node: Node) -> bool {
    is_leaf(node) || follows_power(node) && !matches!(node, Node::Un(Un::Exp, _))
}

/// `lessSign`, `leqSign`, `equalSign`, `notEqualSign`, `subsetSign`,
/// `strictSubsetSign`, `parallelSign` and `perpSign`, with the space the
/// serializer puts around a sign. The LaTeX `≟` sign ends in a space of
/// its own.
fn comparison_sign(op: Bin, latex: bool) -> &'static str {
    match (op, latex) {
        (Bin::Less, _) => " < ",
        (Bin::Greater, _) => " > ",
        (Bin::LessEqual, true) => r" \leq ",
        (Bin::LessEqual, false) => " ≤ ",
        (Bin::GreaterEqual, true) => r" \geq ",
        (Bin::GreaterEqual, false) => " ≥ ",
        (Bin::Equal, true) => r" \questeq  ",
        (Bin::Equal, false) => " ≟ ",
        (Bin::NotEqual, true) => r" \neq ",
        (Bin::NotEqual, false) => " ≠ ",
        (Bin::Subset, true) => r" \subseteq ",
        (Bin::Subset, false) => " ⊆ ",
        (Bin::SubsetStrict, true) => r" \subset ",
        (Bin::SubsetStrict, false) => " ⊂ ",
        (Bin::Parallel, true) => r" \parallel ",
        (Bin::Parallel, false) => " \u{2225} ",
        (Bin::Perpendicular, true) => r" \perp ",
        (Bin::Perpendicular, false) => " \u{27c2} ",
        _ => " ? ",
    }
}

/// The names `loc.getFunction` gives the built-in functions in English:
/// an inverse function is written with `⁻¹`.
fn unary_name(op: Un) -> &'static str {
    match op {
        Un::Factorial => "factorial",
        Un::Sin => "sin",
        Un::Cos => "cos",
        Un::Tan => "tan",
        Un::Csc => "csc",
        Un::Sec => "sec",
        Un::Cot => "cot",
        Un::Sinh => "sinh",
        Un::Cosh => "cosh",
        Un::Tanh => "tanh",
        Un::Csch => "csch",
        Un::Sech => "sech",
        Un::Coth => "coth",
        Un::Asin | Un::AsinD => "sin\u{207b}\u{b9}",
        Un::Acos | Un::AcosD => "cos\u{207b}\u{b9}",
        Un::Atan | Un::AtanD => "tan\u{207b}\u{b9}",
        Un::Asinh => "sinh\u{207b}\u{b9}",
        Un::Acosh => "cosh\u{207b}\u{b9}",
        Un::Atanh => "tanh\u{207b}\u{b9}",
        Un::Sqrt => "sqrt",
        Un::Cbrt => "cbrt",
        Un::Abs => "abs",
        Un::Length => "Length",
        Un::Sgn => "sgn",
        Un::FractionalPart => "fractionalPart",
        Un::Floor => "floor",
        Un::Ceil => "ceil",
        Un::Round => "round",
        Un::Exp => "exp",
        Un::Ln => "ln",
        Un::Log10 => "lg",
        Un::Log2 => "ld",
        Un::Gamma => "gamma",
        Un::Erf => "erf",
        Un::Psi => "psi",
        Un::Dirac => "Dirac",
        Un::Heaviside => "Heaviside",
        Un::Si => "sinIntegral",
        Un::Ci => "cosIntegral",
        Un::Ei => "expIntegral",
        Un::Zeta => "zeta",
        Un::LambertW => "LambertW",
        Un::X => "x",
        Un::Y => "y",
        Un::Z => "z",
        Un::Real => "real",
        Un::Imaginary => "imaginary",
        Un::Conjugate => "conjugate",
        Un::Arg => "arg",
        Un::Alt => "alt",
        Un::Not => "¬",
    }
}

/// The name `ExpressionSerializer` gives a built-in function of one
/// argument in LaTeX.
fn unary_latex_name(op: Un) -> &'static str {
    match op {
        Un::Si => "Si",
        Un::Ci => "Ci",
        Un::Ei => "Ei",
        _ => unary_name(op),
    }
}

fn binary_name(op: Bin) -> &'static str {
    match op {
        Bin::Atan2 => "atan2",
        Bin::Atan2D => "atan2d",
        Bin::LogB => "log",
        Bin::Round2 => "round",
        Bin::Ncr => "nCr",
        Bin::Npr => "nPr",
        Bin::Polygamma => "polygamma",
        Bin::GammaIncomplete => "gamma",
        Bin::GammaRegularized => "gammaRegularized",
        Bin::LambertW => "LambertW",
        Bin::Beta => "beta",
        Bin::Mod => "Mod",
        Bin::IntDiv => "Div",
        Bin::Gcd => "GCD",
        Bin::Lcm => "LCM",
        Bin::CommonDenominator => "CommonDenominator",
        Bin::Max => "Max",
        Bin::Min => "Min",
        _ => unreachable!("operator has an infix or special form"),
    }
}

/// `lowered - 1`, where `lowered` is the operand that prints `shape`: the
/// serializer drops a printed `0` in front.
fn minus_one(shape: &str, lowered: &str) -> String {
    if shape == "0" {
        "-1".to_owned()
    } else {
        format!("{lowered} - 1")
    }
}

/// The visible label of a list node that names an object.
fn named_list<'a, const M: bool>(ctx: &Ctx<'a, M>, list: u32) -> Option<&'a str> {
    match ctx.node(list) {
        Node::Obj(id) => Some(ctx.c.label(id)).filter(|label| !label.starts_with('\0')),
        _ => None,
    }
}
