// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/javacc/org/geogebra/common/kernel/parser/Parser.jj
//   source/shared/common/src/main/java/org/geogebra/common/kernel/parser/FunctionParser.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/parser/function/ParserFunctionsFactory.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MySpecialDouble.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdIf.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CmdSequence.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/CommandProcessor.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoObject.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Recursive-descent parser with the precedence of GeoGebra's grammar,
//! loosest first: implications (`->`, left associative), `||`, `⊕`, `&&`,
//! comparisons (`== != ⊆ ⊂ ∥ ⟂ < > <= >=`, all at one level; a chain
//! `1 < a < 3` is the conjunction of its links, which share the middle
//! operand), `∈`, the set difference `\`, sums, then products (`*`, `⊗`
//! and implicit), then quotients (`/` binds tighter than a product, so
//! `a/2a` is `(a/2)·a`), unary signs, powers (right associative,
//! `-2^2 = -4`), factorials, square roots, negations (`!a^2` is `(!a)^2`),
//! then elements.

mod cas_input;

use super::commands;
use super::decimal::Dec;
use super::eval;
use super::lex::{split_bars, tokens_with_square_calls, Tok, Token};
use super::math::{self, PI_180};
use super::names::{binary_builtin, builtin_name, ternary, unary_builtin};
use super::types::check;
use super::{Bin, CallOp, Elem, ListOp, Lit, Node, Ty, Un, NONE};
use crate::algo::{intersect, predicate, vector};
use crate::kernel::{Construction, Id, Kind};
use std::collections::HashMap;
use std::f64::consts::{E, PI};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Brackets, bars and calls nested deeper than this are rejected, so that
/// parsing never overflows the stack.
pub(crate) const MAX_NESTING: u32 = 64;
/// Expression trees deeper than this are rejected (evaluation recurses).
pub(crate) const MAX_DEPTH: u32 = 256;
/// Upper bound on the nodes one evaluation visits, functions expanded.
pub(crate) const MAX_COST: u64 = 1 << 20;

/// `MySpecialDouble.getConstantDecimal` of `π` and `ℯ`.
const PI_DECIMAL: &str = "3.1415926535897932385";
const E_DECIMAL: &str = "2.7182818284590452353";

/// Speculative command forms share an overall work limit even when their
/// provisional range reads are discarded.
struct CellBudget {
    remaining: Option<usize>,
    visits: Option<usize>,
}

const MAX_CELL_VISITS: usize = crate::spreadsheet::MAX_CELLS_PER_OPERATION * 16;

impl Default for CellBudget {
    fn default() -> Self {
        Self {
            remaining: Some(crate::spreadsheet::MAX_CELLS_PER_OPERATION),
            visits: Some(MAX_CELL_VISITS),
        }
    }
}

impl CellBudget {
    fn charge(&mut self, count: usize) -> Result<(), String> {
        self.remaining = self.remaining.and_then(|budget| budget.checked_sub(count));
        self.charge_visits(count)?;
        if self.exhausted() {
            return Err(crate::spreadsheet::LIMIT.into());
        }
        Ok(())
    }

    fn charge_visits(&mut self, count: usize) -> Result<(), String> {
        self.visits = self.visits.and_then(|budget| budget.checked_sub(count));
        self.visits
            .map(|_| ())
            .ok_or_else(|| crate::spreadsheet::LIMIT.into())
    }

    fn exhausted(&self) -> bool {
        self.remaining.is_none() || self.visits.is_none()
    }

    fn reset(&mut self, remaining: Option<usize>) {
        // Do not refund work, or mask an error, when abandoning a form.
        self.remaining = self.remaining.and(remaining);
    }
}

/// A parsed and type-checked expression.
#[derive(Clone)]
pub(crate) struct Parsed {
    pub(crate) nodes: Vec<Node>,
    /// What GeoGebra's number object of each constant is (see [`Lit`]).
    pub(crate) lits: Vec<Lit>,
    pub(crate) tys: Vec<Ty>,
    pub(crate) root: u32,
    /// Objects the expression reads, directly or through a command.
    pub(crate) parents: Vec<Id>,
    /// Objects named in the expression.
    pub(crate) inputs: Vec<Id>,
    /// Whether the variable `x` occurs.
    pub(crate) uses_var: bool,
    /// Whether the variable `y` of an equation occurs (see [`equation`]).
    pub(crate) uses_y: bool,
    pub(crate) depth: u32,
    pub(crate) cost: u64,
    /// How many times one evaluation reads `x`.
    pub(crate) vars: u64,
}

impl Parsed {
    /// The type of the whole expression where a number is expected.
    pub(super) fn root_operand(&self, c: &Construction) -> Ty {
        let root = self.root as usize;
        super::types::operand_type(c, &self.nodes, root, self.tys[root])
    }
}

pub(crate) fn parse(c: &Construction, src: &str) -> Result<Parsed, String> {
    parse_in(c, src, Mode::Expression)
}

/// Parses the expression of an inline geometry command argument.
pub(super) fn parse_argument(c: &Construction, src: &str) -> Result<Parsed, String> {
    parse_in(c, src, Mode::Argument)
}

pub(super) fn parse_point_increment(c: &Construction, src: &str) -> Result<Parsed, String> {
    parse_in(c, src, Mode::PointIncrement)
}

pub(super) fn parse_step_with_paths(
    c: &Construction,
    src: &str,
    paths: super::point_anchor::Paths<'_>,
) -> Result<Parsed, String> {
    // Point increments never bind free function operands.
    parse_once(
        c,
        src,
        Mode::PointIncrement,
        &mut Some(MAX_CELL_VISITS),
        false,
        false,
        paths,
    )
}

pub(super) fn parse_parameter(c: &Construction, src: &str, name: &str) -> Result<Parsed, String> {
    parse_in(c, src, Mode::Parameter(name))
}

/// The body of a function of `name`: no other variable is free in it.
pub(super) fn parse_variable(c: &Construction, src: &str, name: &str) -> Result<Parsed, String> {
    bound_function(parse_in(c, src, Mode::Variable(name, false))?)
}

/// Only the named function builder runs the extra binding pass for
/// function-valued sums. Other callers, e.g. parametric coordinates,
/// cannot use a placeholder as an already bound variable.
pub(super) fn named_body(c: &Construction, src: &str, name: &str) -> Result<Parsed, String> {
    parse_in(
        c,
        src,
        if name == "x" {
            Mode::Function
        } else {
            Mode::Variable(name, false)
        },
    )
}

fn bound_function(parsed: Parsed) -> Result<Parsed, String> {
    if parsed
        .lits
        .iter()
        .any(|lit| matches!(lit, Lit::FoldParameter(_)))
    {
        Err("unbound variable in a list expression".into())
    } else {
        Ok(parsed)
    }
}

/// An XML expression can contain an explicit variable left over from
/// the previous heading of a function sum. The binding pass verifies it.
pub(super) fn saved_variable(c: &Construction, src: &str, name: &str) -> Result<Parsed, String> {
    parse_in(c, src, Mode::Variable(name, true))
}

pub(super) fn parse_function(c: &Construction, src: &str) -> Result<Parsed, String> {
    bound_function(parse_in(c, src, Mode::Function)?)
}

pub(super) fn parse_system(
    c: &Construction,
    src: &str,
    parameters: &[&str],
) -> Result<Parsed, String> {
    parse_in(c, src, Mode::System(parameters))
}

/// [`parse`] with the variables an equation may read: `x` and `y` are
/// GeoGebra's function variables, not objects (`Equation.initEquation`
/// replaces the `x`, `y` and `z` nodes).
pub(crate) fn parse_equation(c: &Construction, src: &str) -> Result<Parsed, String> {
    parse_in(c, src, Mode::Equation)
}

/// [`parse_equation`] for the left side of an equation: exactly as
/// `Equation.initEquation` resolves a lone variable on the left as a whole,
/// so `xy = 1` is no equation in `x·y` while `2xy = 1` is one.
pub(crate) fn parse_equation_left(c: &Construction, src: &str) -> Result<Parsed, String> {
    parse_in(c, src, Mode::EquationLeft)
}

pub(super) fn parse_scoped_equation(
    c: &Construction,
    src: &str,
    parameters: &[&str],
) -> Result<Parsed, String> {
    parse_in(c, src, Mode::ScopedEquation(parameters))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode<'a> {
    Expression,
    Function,
    Argument,
    PointIncrement,
    Equation,
    EquationLeft,
    Parameter(&'a str),
    Variable(&'a str, bool),
    System(&'a [&'a str]),
    ScopedEquation(&'a [&'a str]),
}

fn parse_in(c: &Construction, src: &str, mode: Mode<'_>) -> Result<Parsed, String> {
    parse_in_with_work(c, src, mode, &mut Some(MAX_CELL_VISITS), false)
}

pub(super) fn parse_spreadsheet_coordinate(
    c: &Construction,
    src: &str,
    budget: &mut usize,
) -> Result<Option<Parsed>, String> {
    let mut work = Some(*budget);
    let parsed = parse_in_with_work(c, src, Mode::Argument, &mut work, true);
    *budget = work.ok_or(crate::spreadsheet::LIMIT)?;
    match parsed {
        Err(error) if error == crate::spreadsheet::LIMIT => Err(error),
        result => Ok(result.ok()),
    }
}

/// The internal answer of a parse whose function operands, read at the
/// variables, joined a text: it is parsed again with the functions as
/// objects, which a text shows by their definition (`"" + f`).
const TEXT_WITH_FUNCTION: &str = "\0text with a function operand";

fn parse_in_with_work(
    c: &Construction,
    src: &str,
    mode: Mode<'_>,
    work: &mut Option<usize>,
    share_cell_work: bool,
) -> Result<Parsed, String> {
    match parse_once(
        c,
        src,
        mode,
        work,
        share_cell_work,
        true,
        Default::default(),
    ) {
        Err(error) if error == TEXT_WITH_FUNCTION => parse_once(
            c,
            src,
            mode,
            work,
            share_cell_work,
            false,
            Default::default(),
        ),
        result => result,
    }
}

/// A complete command argument and a member of a literal list stay
/// function objects in XML. Extra parentheses do not change this.
/// In contrast, scalar builtins like sin apply their argument to x.
pub(super) fn whole_object_argument(tokens: &[Token], at: usize) -> bool {
    let (mut begin, mut end) = (at, at + 1);
    while begin > 0
        && matches!(tokens[begin - 1].tok, Tok::LParen)
        && tokens
            .get(end)
            .is_some_and(|t| matches!(t.tok, Tok::RParen))
    {
        if let Some(Tok::Name { text, call: true }) = begin
            .checked_sub(2)
            .and_then(|i| tokens.get(i))
            .map(|t| &t.tok)
        {
            return unary_builtin(text).is_none();
        }
        begin -= 1;
        end += 1;
    }
    begin > 0
        && matches!(
            tokens[begin - 1].tok,
            Tok::Comma | Tok::LParen | Tok::LBrace
        )
        && tokens
            .get(end)
            .is_some_and(|t| matches!(t.tok, Tok::Comma | Tok::RParen | Tok::RBrace))
}

/// Parentheses and scalar builtins leave a bare function at the
/// variable. A command argument, for example g in Derivative(g), is
/// the function object itself.
fn wrapped_operand(tokens: &[Token], at: usize) -> bool {
    if at == 0
        || !matches!(tokens[at - 1].tok, Tok::LParen)
        || !matches!(tokens.get(at + 1).map(|t| &t.tok), Some(Tok::RParen))
    {
        return false;
    }
    match at
        .checked_sub(2)
        .and_then(|i| tokens.get(i))
        .map(|t| &t.tok)
    {
        Some(Tok::Name { text, call: true }) => unary_builtin(text).is_some(),
        _ => true,
    }
}

fn parse_once(
    c: &Construction,
    src: &str,
    mode: Mode<'_>,
    work: &mut Option<usize>,
    share_cell_work: bool,
    function_operands: bool,
    step_paths: super::point_anchor::Paths<'_>,
) -> Result<Parsed, String> {
    let equation = matches!(
        mode,
        Mode::Equation | Mode::EquationLeft | Mode::ScopedEquation(_)
    );
    let preprocessed = split_bars(src);
    let src: &str = &preprocessed;
    let point_increment = mode == Mode::PointIncrement;
    let toks = tokens_with_square_calls(src, point_increment)?;
    // a name that is no object and no command reads as a product of
    // single-letter variables (`VariableReplacerAlgorithm`), never when the
    // name alone is the whole left side
    let whole_name = mode == Mode::EquationLeft
        && matches!(
            &toks[..],
            [Token {
                tok: Tok::Name { call: false, .. },
                ..
            }]
        );
    // A coordinate applied to a scalar is multiplication only if
    // the same letter occurs as a formal of this expression, possibly
    // after the call. A different free coordinate does not qualify.
    let mut step_formals = [false; 3];
    if point_increment {
        for token in &toks {
            if let Tok::Name { text, call: false } = &token.tok {
                match text.as_str() {
                    "x" => step_formals[0] = true,
                    "y" if c.id("y").is_none() => step_formals[1] = true,
                    "z" if c.id("z").is_none() => step_formals[2] = true,
                    _ => {}
                }
            }
        }
    }
    let mut p = Parser {
        c,
        src,
        step_formals,
        toks,
        pos: 0,
        nodes: Vec::new(),
        lits: Vec::new(),
        bare: Vec::new(),
        brackets: Vec::new(),
        nesting: 0,
        calls: HashMap::new(),
        parents: Vec::new(),
        inputs: Vec::new(),
        uses_var: false,
        uses_y: false,
        equation,
        open_calls: u32::from(!equation),
        line_operand: 0,
        point_increment,
        step_paths,
        split_names: equation && !whole_name,
        inline_argument: mode == Mode::Argument || point_increment,
        only_parameter: match mode {
            Mode::Variable(..) => true,
            Mode::System(names) => !names.contains(&"x"),
            _ => false,
        },
        system_parameters: match mode {
            Mode::System(names) => names.len() as u8,
            _ => 0,
        },
        saved_variable: matches!(mode, Mode::Variable(_, true)),
        function_body: false,
        function_operands: function_operands && !point_increment,
        expanded_function: false,
        expanded_nvar: false,
        literal_y: false,
        coordinate_products: Vec::new(),
        parameter: if let Mode::Parameter(name) | Mode::Variable(name, _) = mode {
            Some(name)
        } else {
            None
        },
        cas_variables: Vec::new(),
        watching_cells: false,
        share_cell_work,
        list_probe_deadline: eval::carrier_deadline(),
        cell_work: CellBudget {
            visits: *work,
            ..CellBudget::default()
        },
        locals: match mode {
            Mode::System(names) | Mode::ScopedEquation(names) => {
                names.iter().map(|n| (n.to_string(), Elem::Num)).collect()
            }
            _ => Vec::new(),
        },
    };
    if p.toks.is_empty() {
        return Err("empty expression".into());
    }
    // a lone function in the argument of a command that binds a variable
    // stays the function (`Curve(f, t, t, 0, 1)` is refused)
    p.function_body = matches!(mode, Mode::Function | Mode::Variable(..) | Mode::System(_));
    let root = p.expression();
    // `value, condition[, condition...]` is `Operation.IF_SHORT`: the value
    // where every condition holds, otherwise undefined
    let root = match root {
        Ok(value)
            if matches!(
                mode,
                Mode::Expression | Mode::Function | Mode::Variable(..) | Mode::Parameter(_)
            ) && matches!(
                p.toks.get(p.pos),
                Some(Token {
                    tok: Tok::Comma,
                    ..
                })
            ) =>
        {
            p.short_if(value)
        }
        root => root,
    };
    *work = p.cell_work.visits;
    // Speculative command parsing may fall back after an error. A work
    // budget that was exhausted still rejects the whole operation.
    if p.cell_work.exhausted() {
        return Err(crate::spreadsheet::LIMIT.into());
    }
    let root = root?;
    let root = if let Mode::System(names) | Mode::ScopedEquation(names) = mode {
        p.push(Node::SystemFunction(names.len() as u8, root))
    } else {
        root
    };
    if let Some(t) = p.toks.get(p.pos) {
        return Err(format!("unexpected `{}`", &src[t.start..t.end]));
    }
    // `f + y` with `f` a function of `x` is refused; `a + y` with `a` a
    // function of `x` and `y` is a function of both
    if p.expanded_function && p.literal_y && !p.expanded_nvar {
        return Err("a function of x cannot be used with y".into());
    }
    let expand_line_calls = p.uses_var
        || equation
        || matches!(
            mode,
            Mode::Function | Mode::Parameter(_) | Mode::Variable(..) | Mode::System(_)
        );
    let (tys, depth, cost, vars) = if point_increment {
        super::types::check_step(c, &p.nodes, root, expand_line_calls)?
    } else {
        super::types::check_line_calls(c, &p.nodes, root, expand_line_calls)?
    };
    let r = root as usize;
    if (p.expanded_function || p.expanded_nvar) && tys[r] == Ty::Text {
        return Err(TEXT_WITH_FUNCTION.into());
    }
    if depth[r] > MAX_DEPTH {
        return Err("the expression is nested too deeply".into());
    }
    if cost[r] > MAX_COST {
        return Err("the expression is too large to evaluate".into());
    }
    let mut result = Parsed {
        root,
        depth: depth[r],
        cost: cost[r],
        vars: vars[r],
        nodes: p.nodes,
        lits: p.lits,
        tys,
        parents: p.parents,
        inputs: p.inputs,
        uses_var: p.uses_var,
        uses_y: p.uses_y,
    };
    if point_increment {
        super::point_increment::bind_formals(c, &mut result, p.step_paths.element_classes)?;
    }
    Ok(result)
}

pub(super) struct Parser<'a> {
    pub(super) c: &'a Construction,
    src: &'a str,
    pub(super) toks: Vec<Token>,
    pub(super) pos: usize,
    pub(super) nodes: Vec<Node>,
    lits: Vec<Lit>,
    /// Literals written as such, which `unaryMinus` negates in place
    /// (`-0.1`); a bracketed one (`-(0.1)`) or a letter constant (`-π`) is
    /// multiplied by -1 instead, which gives a plain number.
    bare: Vec<bool>,
    /// Whether each node was written in brackets (`hasBrackets`).
    brackets: Vec<bool>,
    nesting: u32,
    /// The nested calls read so far, by their position (see
    /// [`Parser::call`]).
    calls: HashMap<usize, Vec<ReadCall>>,
    parents: Vec<Id>,
    inputs: Vec<Id>,
    pub(super) uses_var: bool,
    uses_y: bool,
    /// Whether `y` reads as the second variable of an equation, not as the
    /// coordinate function (see [`parse_equation`]).
    pub(super) equation: bool,
    /// How many calls enclose the next name, one more outside an equation: a
    /// call at 1 is an operand of the equation itself.
    open_calls: u32,
    /// How many operands after `∥` or `⟂` are being parsed: a line made
    /// by a command is accepted there.
    line_operand: u32,
    point_increment: bool,
    step_formals: [bool; 3],
    step_paths: super::point_anchor::Paths<'a>,
    inline_argument: bool,
    parameter: Option<&'a str>,
    /// Whether `x` is free beside the parameter: not in the body of a
    /// function of another variable, but in the arguments of a command
    /// that binds it.
    pub(super) only_parameter: bool,
    saved_variable: bool,
    /// How many parameters the function of several variables being parsed
    /// has; its first locals are they.
    system_parameters: u8,
    /// Whether the whole input is the body of a function (`g(x) = f`).
    function_body: bool,
    /// Whether a function written as an arithmetic operand is read at the
    /// variables; off on the second parse of a text (see
    /// [`TEXT_WITH_FUNCTION`]).
    function_operands: bool,
    /// Whether a function of one variable, or one of two, was written as
    /// an operand and read at the variables (`FunctionExpander`).
    expanded_function: bool,
    expanded_nvar: bool,
    /// Whether `y` itself was written.
    literal_y: bool,
    /// The products `x·a` read from `x(a)` (`replaceXYZnodes`).
    coordinate_products: Vec<u32>,
    /// Whether a name that resolves as nothing may read as a product of
    /// single-letter variables (see [`parse_in`]).
    split_names: bool,
    /// The variables of the `Sequence`s being parsed, outermost first.
    pub(super) locals: Vec<(String, Elem)>,
    cas_variables: Vec<String>,
    watching_cells: bool,
    share_cell_work: bool,
    list_probe_deadline: u64,
    cell_work: CellBudget,
}

/// All a call reads besides its tokens and the construction.
#[derive(PartialEq)]
struct CallContext {
    locals: Vec<(String, Elem)>,
    cas_variables: usize,
    /// The numbers of parents and inputs, and their hash.
    read: (usize, usize, u64),
    nesting: u32,
    line_operand: u32,
    equation: bool,
    uses_var: bool,
    uses_y: bool,
    watching_cells: bool,
}

/// A nested call that was read: where, and what it left behind.
struct ReadCall {
    context: CallContext,
    result: Result<CallTree, String>,
}

struct CallTree {
    root: u32,
    nodes: Vec<Node>,
    lits: Vec<Lit>,
    bare: Vec<bool>,
    brackets: Vec<bool>,
    end: usize,
    /// What it added to the parents and the inputs.
    parents: Vec<Id>,
    inputs: Vec<Id>,
    uses_var: bool,
    uses_y: bool,
    watching_cells: bool,
}

/// See [`Parser::saved`].
type Saved = (usize, usize, usize, bool, bool, Option<usize>, usize);

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.tok)
    }

    pub(super) fn eat(&mut self, tok: &Tok) -> bool {
        if self.peek() == Some(tok) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    pub(super) fn expect(&mut self, tok: &Tok, what: &str) -> Result<(), String> {
        if self.eat(tok) {
            Ok(())
        } else {
            Err(format!("expected `{what}`"))
        }
    }

    pub(super) fn push(&mut self, node: Node) -> u32 {
        let node = if self.point_increment {
            self.point_step_node(node)
        } else {
            node
        };
        self.nodes.push(node);
        self.lits.push(Lit::default());
        self.bare.push(false);
        self.brackets.push(false);
        (self.nodes.len() - 1) as u32
    }

    /// Marks `left - right` as the equation `left = right` it was read from,
    /// for the Giac translation of the solving commands.
    #[cfg(feature = "giac")]
    pub(super) fn mark_equation(&mut self, i: u32) {
        self.lits[i as usize] = Lit::Text("=".into());
    }

    /// Keeps the text of a solving command's second argument on its node;
    /// the objects it names become parents, so the command follows them.
    #[cfg(feature = "giac")]
    pub(super) fn mark_hint(&mut self, i: u32, hint: String) {
        for name in hint.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            if name.chars().next().is_some_and(char::is_alphabetic) {
                if let Some(id) = self.lookup(name) {
                    self.read(id, false);
                }
            }
        }
        self.lits[i as usize] = Lit::Text(hint.into());
    }

    /// The source text from token `from` to the closing bracket of the call.
    #[cfg(feature = "giac")]
    pub(super) fn hint_text(&self, from: usize) -> Option<String> {
        let start = self.toks.get(from)?.start;
        let mut depth = 0i32;
        for token in &self.toks[from..] {
            match token.tok {
                Tok::LParen | Tok::LBrace => depth += 1,
                Tok::RParen if depth == 0 => {
                    return Some(self.src[start..token.start].trim().to_string());
                }
                Tok::RParen | Tok::RBrace => depth -= 1,
                _ => {}
            }
        }
        None
    }

    /// A constant that is a `MySpecialDouble` in GeoGebra, with its decimal.
    fn push_special(&mut self, v: f64, dec: Option<Dec>, spelling: Option<Arc<str>>) -> u32 {
        let i = self.push(Node::Num(v));
        self.lits[i as usize] = Lit::Special(dec.filter(|_| v.is_finite()), spelling);
        i
    }

    pub(super) fn node(&self, i: u32) -> Node {
        self.nodes[i as usize]
    }

    /// The object a reference names when it is a function of one variable
    /// (a `Node::FunctionObject` of kind `Function`), for a fold that
    /// applies it.
    pub(super) fn applied_function(&self, i: u32) -> Option<Id> {
        match self.node(i) {
            Node::FunctionObject(id) if self.c.kind(id) == Kind::Function => Some(id),
            _ => None,
        }
    }

    /// A function fold gives the expression a formal x. When reading
    /// a numeric point step, only its result class is needed. A real
    /// free variable in an argument must still make the step invalid.
    pub(super) fn mark_function_fold(&mut self) {
        if !self.point_increment {
            self.push_var();
        }
    }

    /// The variable `x`, marking the expression as one that uses it.
    pub(super) fn push_var(&mut self) -> u32 {
        self.uses_var = true;
        self.push(Node::Var)
    }

    /// A reference to the object `id`, registered as a parent — what
    /// writing its label would parse to (`Name` and `Object` insert these
    /// for the object their argument resolved to).
    pub(super) fn object_reference(&mut self, id: Id) -> u32 {
        self.read(id, true);
        self.push(Node::Obj(id))
    }

    /// A string literal node with the text `text`.
    pub(super) fn text_literal(&mut self, text: &str) -> u32 {
        let id = self.push(Node::Text);
        self.lits[id as usize] = Lit::Text(text.into());
        id
    }

    /// Keeps the `names` of the local variables of the command `i`.
    pub(super) fn name_variables(&mut self, i: u32, names: &[String]) {
        self.lits[i as usize] = Lit::Variables(names.join(",").into());
    }

    /// The text of a string literal node.
    pub(super) fn literal_text(&self, i: u32) -> Option<&str> {
        match &self.lits[i as usize] {
            Lit::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The construction the expression parses in.
    pub(super) fn construction(&self) -> &Construction {
        self.c
    }

    /// The label of the object `id`.
    pub(super) fn label(&self, id: Id) -> &str {
        self.c.label(id)
    }

    /// The label of an input inside a custom tool.
    pub(super) fn name_in_tool(&self, id: Id) -> Option<&str> {
        self.c.name_in_tool(id)
    }

    /// The kind of the object `id`.
    pub(super) fn kind(&self, id: Id) -> Kind {
        self.c.kind(id)
    }

    /// The object named `label`, if the construction has it.
    pub(super) fn lookup(&self, label: &str) -> Option<Id> {
        if label.contains('$') {
            let address = crate::spreadsheet::Address::parse(label)?;
            return self.c.id(&address.label());
        }
        self.c.resolve_label(label)
    }

    pub(super) fn read(&mut self, id: Id, input: bool) {
        if !self.parents.contains(&id) {
            self.parents.push(id);
        }
        if input && !self.inputs.contains(&id) {
            self.inputs.push(id);
        }
    }

    /// `expressionnode`: implications of disjunctions, left associative.
    pub(super) fn expression(&mut self) -> Result<u32, String> {
        let mut left = self.disjunction()?;
        while self.eat(&Tok::Implies) {
            let right = self.disjunction()?;
            left = self.push(Node::Bin(Bin::Implies, left, right));
        }
        Ok(left)
    }

    /// `ORterm`, `XORterm` and `ANDterm`: each a left-associative chain of
    /// the next.
    fn disjunction(&mut self) -> Result<u32, String> {
        self.chain(&Tok::Or, Bin::Or, Self::exclusive)
    }

    fn exclusive(&mut self) -> Result<u32, String> {
        self.chain(&Tok::Xor, Bin::Xor, Self::conjunction)
    }

    fn conjunction(&mut self) -> Result<u32, String> {
        self.chain(&Tok::And, Bin::And, Self::comparison)
    }

    fn chain(
        &mut self,
        tok: &Tok,
        op: Bin,
        next: fn(&mut Self) -> Result<u32, String>,
    ) -> Result<u32, String> {
        let mut left = next(self)?;
        while self.eat(tok) {
            let right = next(self)?;
            left = self.push(Node::Bin(op, left, right));
        }
        Ok(left)
    }

    /// `COMPAREterm`: sums joined by comparisons. A chain compares each
    /// sum with the next, and the comparisons are joined left to right by
    /// `AND_INTERVAL`, a conjunction. `⊆`, `⊂`, `∥` and `⟂` chain with them.
    fn comparison(&mut self) -> Result<u32, String> {
        let mut left = self.list_op()?;
        let mut joined: Option<u32> = None;
        loop {
            let op = match self.peek() {
                Some(Tok::Less) => Bin::Less,
                Some(Tok::Greater) => Bin::Greater,
                Some(Tok::LessEqual) => Bin::LessEqual,
                Some(Tok::GreaterEqual) => Bin::GreaterEqual,
                Some(Tok::Equal) => Bin::Equal,
                Some(Tok::NotEqual) => Bin::NotEqual,
                Some(Tok::Subset) => Bin::Subset,
                Some(Tok::SubsetStrict) => Bin::SubsetStrict,
                Some(Tok::Parallel) => Bin::Parallel,
                Some(Tok::Perpendicular) => Bin::Perpendicular,
                _ => break,
            };
            self.pos += 1;
            // the operand after `∥` or `⟂` may be a line made by a command
            self.line_operand += u32::from(op.is_line_test());
            let right = self.list_op();
            self.line_operand -= u32::from(op.is_line_test());
            let right = right?;
            let link = self.push(Node::Bin(op, left, right));
            joined = Some(match joined {
                None => link,
                Some(j) => {
                    let chain = self.push(Node::Bin(Bin::And, j, link));
                    self.lits[chain as usize] = Lit::Chain;
                    chain
                }
            });
            left = right;
        }
        Ok(joined.unwrap_or(left))
    }

    /// `listopnode`: `\` differences joined by `∈`, left associative.
    /// `∈` binds tighter than every comparison and looser than `\`.
    fn list_op(&mut self) -> Result<u32, String> {
        let mut left = self.set_difference()?;
        while self.eat(&Tok::Element) {
            let right = self.set_difference()?;
            left = self.push(Node::Bin(Bin::Element, left, right));
        }
        Ok(left)
    }

    /// `setdifferencenode`: ranges joined by `\`, left associative; `\`
    /// binds looser than `…`, `+` and `-`, and tighter than `∈`.
    fn set_difference(&mut self) -> Result<u32, String> {
        let mut left = self.range()?;
        while self.eat(&Tok::SetDifference) {
            let right = self.range()?;
            left = self.push(Node::Bin(Bin::SetDifference, left, right));
        }
        Ok(left)
    }

    /// The ellipsis creates a list from the two bounds.
    fn range(&mut self) -> Result<u32, String> {
        let mut left = self.sum()?;
        while self.eat(&Tok::Range) {
            let right = self.sum()?;
            left = self.push(Node::Range(left, right, NONE));
        }
        Ok(left)
    }

    /// sum = product (('+' | '-') product)*
    fn sum(&mut self) -> Result<u32, String> {
        let mut left = self.product()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Plus) => Bin::Add,
                Some(Tok::Minus) => Bin::Sub,
                _ => return Ok(left),
            };
            self.pos += 1;
            let right = self.product()?;
            left = self.push(Node::Bin(op, left, right));
        }
    }

    /// `multterm`: quotients joined by `*`, by `⊗` or by juxtaposition.
    /// `⊗` binds like a product, so `u ⊗ v + 1` is `(u ⊗ v) + 1` and
    /// `u ⊗ v w` is `(u ⊗ v) w`; it is left associative, and its right
    /// operand is a quotient, so `u ⊗ v / 2` is `u ⊗ (v / 2)`.
    fn product(&mut self) -> Result<u32, String> {
        let mut left = self.quotient()?;
        loop {
            let op: Option<Bin> = match self.peek() {
                Some(Tok::Star) => Some(Bin::Mul),
                Some(Tok::VectorProduct) => Some(Bin::VectorProduct),
                _ => None,
            };
            if let Some(op) = op {
                self.pos += 1;
                let right = self.quotient()?;
                left = self.push(Node::Bin(op, left, right));
            } else if self.starts_factor() {
                let right = self.power_quotient()?;
                left = self.implicit_product(left, right);
            } else {
                return Ok(left);
            }
        }
    }

    /// Whether the next token can start an implicit factor; never `|`,
    /// which could also close an absolute value.
    fn starts_factor(&self) -> bool {
        matches!(
            self.peek(),
            Some(
                Tok::Num(_)
                    | Tok::Name { .. }
                    | Tok::LParen
                    | Tok::Degree
                    | Tok::Gradian
                    | Tok::Sqrt
                    | Tok::Imaginary
                    | Tok::Infinity
                    | Tok::Undefined
                    | Tok::Not
                    | Tok::LBrace
            )
        )
    }

    /// `divterm`: mixed numbers joined by `/`.
    fn quotient(&mut self) -> Result<u32, String> {
        let mut left = self.mixed_number()?;
        while self.eat(&Tok::Slash) {
            let right = self.mixed_number()?;
            if !self.brackets[left as usize]
                && matches!(self.node(left), Node::Bin(Bin::Mul, _, b) if matches!(self.node(b), Node::Num(PI)))
            {
                self.lits[left as usize] = Lit::PiNumerator;
            }
            left = self.push(Node::Bin(Bin::Div, left, right));
        }
        Ok(left)
    }

    /// `mixednumberterm`: a signed power, then `⁤` and a fraction
    /// (`2⁤3/4`). `handleInvisiblePlus` adds a whole number and a proper
    /// fraction of whole numbers that is not negative; anything else is an
    /// illegal addition. Both are literals here, so the mixed number is
    /// one.
    fn mixed_number(&mut self) -> Result<u32, String> {
        let mut left = self.unary()?;
        while self.eat(&Tok::InvisiblePlus) {
            let numerator = self.unary()?;
            let denominator = if self.eat(&Tok::Slash) {
                Some(self.unary()?)
            } else {
                None
            };
            let literal = |p: &Self, i: u32| match p.node(i) {
                Node::Num(v) if matches!(p.lits[i as usize], Lit::Special(..)) => Some(v),
                _ => None,
            };
            let whole = literal(self, left).filter(|v| v % 1.0 == 0.0);
            let fraction = denominator.and_then(|d| {
                let (n, d) = (literal(self, numerator)?, literal(self, d)?);
                let integer = |v: f64| v.is_finite() && (v - v.round()).abs() < 1e-8;
                (integer(n) && integer(d) && n.abs() < d.abs() && n / d >= 0.0).then_some(n / d)
            });
            let (Some(whole), Some(fraction)) = (whole, fraction) else {
                return Err("illegal addition".into());
            };
            left = self.push_special(whole + fraction, None, None);
        }
        Ok(left)
    }

    /// `powerdivterm`: like a quotient, but the first factor has no sign.
    fn power_quotient(&mut self) -> Result<u32, String> {
        let mut left = self.power()?;
        while self.eat(&Tok::Slash) {
            let right = self.unary()?;
            left = self.push(Node::Bin(Bin::Div, left, right));
        }
        Ok(left)
    }

    /// The parser's multiplication by juxtaposition: `sin a` applies `sin`,
    /// and a degree sign joins the right factor (`Parser.multterm`).
    fn implicit_product(&mut self, left: u32, right: u32) -> u32 {
        if let Some(special) = self.multiply_special(left, right, 0) {
            return special;
        }
        // Juxtaposition has no operator token for function_operand to
        // detect. Once a product is certain, read its function factor
        // at the variables just as for an explicit multiplication.
        let left = match self.node(left) {
            Node::FunctionObject(id)
                if self.function_operands && self.c.kind(id) == Kind::Function =>
            {
                self.function_at_variable(id)
            }
            _ => left,
        };
        let right = match self.node(right) {
            Node::FunctionObject(id) if self.function_operands => match self.c.kind(id) {
                Kind::Function => self.function_at_variable(id),
                Kind::FunctionNVar => self.nvar_at_variables(id),
                _ => right,
            },
            _ => right,
        };
        if self.is_degree(right) {
            if let Node::Bin(Bin::Mul, a, b) = self.node(left) {
                let inner = self.push(Node::Bin(Bin::Mul, b, right));
                return self.push(Node::Bin(Bin::Mul, a, inner));
            }
        }
        self.push(Node::Bin(Bin::Mul, left, right))
    }

    /// `FunctionParser.multiplySpecial`: a bare one-argument function name
    /// times a factor is that function applied to the factor; `a sin b`
    /// is `a sin(b)`.
    fn multiply_special(&mut self, left: u32, right: u32, depth: u32) -> Option<u32> {
        match self.node(left) {
            Node::FnName(op) => Some(self.push(Node::Un(op, right))),
            // `sin^2 x`, `sin²(x)`, `sin^-1 x`
            Node::Bin(Bin::Pow, f, exponent) => match self.node(f) {
                Node::FnName(op) => Some(self.inverse_or_power(op, right, exponent)),
                _ => None,
            },
            Node::Bin(Bin::Mul, a, b) if depth < MAX_NESTING => {
                let special = self.multiply_special(b, right, depth + 1)?;
                Some(self.push(Node::Bin(Bin::Mul, a, special)))
            }
            _ => None,
        }
    }

    /// `FunctionParser.inverseOrPower`: `op^e x` is `op(x)^e`, and with a
    /// constant exponent -1 the inverse function (`minusFirstPower`). In
    /// `sin^2(a)^3` the power belongs outside: `(sin(a)^2)^3`.
    fn inverse_or_power(&mut self, op: Un, arg: u32, exponent: u32) -> u32 {
        if let Node::Bin(Bin::Pow, base, outer) = self.node(arg) {
            if !self.brackets[arg as usize] && self.brackets[base as usize] {
                let inner = self.inverse_or_power(op, base, exponent);
                return self.push(Node::Bin(Bin::Pow, inner, outer));
            }
        }
        let minus_one = self
            .constant_value(exponent, 0)
            .is_some_and(|v| math::is_equal(v, -1.0));
        if minus_one {
            return self.minus_first_power(op, arg);
        }
        let f = self.push(Node::Un(op, arg));
        self.push(Node::Bin(Bin::Pow, f, exponent))
    }

    /// `FunctionParser.minusFirstPower`: `sin^-1 x` is the inverse
    /// function, in degrees for the trigonometric ones; `sec^-1 x` is
    /// `acos(1/x)`; any other function is raised to the power -1.
    fn minus_first_power(&mut self, op: Un, arg: u32) -> u32 {
        let inverse = match op {
            Un::Sin => Some(Un::AsinD),
            Un::Cos => Some(Un::AcosD),
            Un::Tan => Some(Un::AtanD),
            Un::Sinh => Some(Un::Asinh),
            Un::Cosh => Some(Un::Acosh),
            Un::Tanh => Some(Un::Atanh),
            _ => None,
        };
        if let Some(inverse) = inverse {
            return self.push(Node::Un(inverse, arg));
        }
        let of_reciprocal = match op {
            Un::Sec => Some(Un::Acos),
            Un::Csc => Some(Un::Asin),
            Un::Sech => Some(Un::Acosh),
            Un::Csch => Some(Un::Asinh),
            Un::Coth => Some(Un::Atanh),
            _ => None,
        };
        if let Some(inverse) = of_reciprocal {
            let one = self.push(Node::Num(1.0));
            let r = self.push(Node::Bin(Bin::Div, one, arg));
            return self.push(Node::Un(inverse, r));
        }
        if op == Un::Cot {
            // `π/2 - atan(x)`
            let pi = self.push_special(PI, Dec::parse(PI_DECIMAL), None);
            let two = self.push(Node::Num(2.0));
            let half = self.push(Node::Bin(Bin::Div, pi, two));
            let atan = self.push(Node::Un(Un::Atan, arg));
            return self.push(Node::Bin(Bin::Sub, half, atan));
        }
        let f = self.push(Node::Un(op, arg));
        let m = self.push(Node::Num(-1.0));
        self.push(Node::Bin(Bin::Pow, f, m))
    }

    /// The value of a subtree that reads no object and no `x`
    /// (`isConstant` and `evaluateDouble`); `None` otherwise, and for trees
    /// nested too deep to look at.
    fn constant_value(&self, i: u32, depth: u32) -> Option<f64> {
        self.scalar_value(i, depth, false)
    }

    fn scalar_value(&self, i: u32, depth: u32, allow_objects: bool) -> Option<f64> {
        if depth > MAX_NESTING {
            return None;
        }
        let value = |j: u32| self.scalar_value(j, depth + 1, allow_objects);
        Some(match self.node(i) {
            Node::Obj(id) if allow_objects => match self.c.value(id) {
                crate::Value::Number(n) => n,
                _ => return None,
            },
            Node::Num(v) => v,
            Node::MinusOne => -1.0,
            Node::Degree => PI_180,
            Node::AngleLiteral(v) => v,
            Node::Un(op, a) => eval::scalar(op, value(a)?, false),
            Node::Bin(op, a, b) => {
                let (x, y) = (value(a)?, value(b)?);
                match op {
                    Bin::Add => x + y,
                    Bin::Sub => x - y,
                    Bin::Mul => x * y,
                    Bin::Div => x / y,
                    Bin::Pow | Bin::RootPow => math::my_pow(x, y),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    fn cell_coordinate(&mut self, root: u32) -> Result<Option<f64>, String> {
        if let Some(value) = self.scalar_value(root, 0, true) {
            return Ok(Some(value));
        }
        let nodes = &self.nodes[..=root as usize];
        self.cell_work.charge_visits(nodes.len())?;
        let Ok((tys, depth, cost, vars)) = check(self.c, nodes, root) else {
            return Ok(None);
        };
        let r = root as usize;
        if !matches!(tys[r], Ty::Num(_)) || depth[r] > MAX_DEPTH || vars[r] != 0 {
            return Ok(None);
        }
        self.cell_work.charge_visits(cost[r] as usize)?;
        let parsed = Parsed {
            root,
            depth: depth[r],
            cost: cost[r],
            vars: vars[r],
            nodes: nodes.to_vec(),
            lits: self.lits[..=r].to_vec(),
            tys,
            parents: Vec::new(),
            inputs: Vec::new(),
            uses_var: false,
            uses_y: false,
        };
        Ok(super::value_of_tree(self.c, &parsed))
    }

    /// `ExpressionNode.isConstantDouble(f, Kernel.PI_180)`.
    fn is_degree(&self, i: u32) -> bool {
        match self.node(i) {
            Node::Degree => true,
            Node::Num(v) => v == PI_180,
            _ => false,
        }
    }

    /// `ExpressionNode.unaryMinus`: a constant is negated, `x°` becomes
    /// `(-x)°`, anything else is multiplied by -1.
    fn unary_minus(&mut self, e: u32, depth: u32) -> u32 {
        match self.node(e) {
            Node::AngleLiteral(v) if self.bare[e as usize] => {
                let Lit::Angle(text) = &self.lits[e as usize] else {
                    unreachable!("an angle literal");
                };
                let text = text
                    .strip_prefix('-')
                    .map_or_else(|| format!("-{text}"), str::to_owned);
                self.angle_literal(-v, text.into())
            }
            // Parentheses wrap the literal in an ExpressionNode. The
            // outer sign is then a product, even in `-(-3)` or `-(?)`.
            // MySpecialDouble also retains the product for the letter
            // constants pi and Euler's number, but not a decimal spelling.
            Node::Num(v)
                if !self.brackets[e as usize]
                    && !(matches!(v, PI | E)
                        && matches!(self.lits[e as usize], Lit::Special(_, None))) =>
            {
                let lit = &self.lits[e as usize];
                if lit.special() && self.bare[e as usize] {
                    let Lit::Special(decimal, spelling) = &self.lits[e as usize] else {
                        unreachable!("a special literal")
                    };
                    // `unaryMinus` of a recurring decimal yields a plain number.
                    if spelling.as_deref().is_some_and(|s| s.contains('\u{305}')) {
                        return self.push(Node::Num(-v));
                    }
                    let dec = decimal.as_ref().map(Dec::negated);
                    let n = self.push_special(-v, dec, spelling.clone());
                    self.bare[n as usize] = true;
                    n
                } else {
                    self.push(Node::Num(-v))
                }
            }
            Node::Bin(Bin::Mul, a, b)
                if depth < MAX_NESTING && matches!(self.node(b), Node::Degree) =>
            {
                let a = self.unary_minus(a, depth + 1);
                self.push(Node::Bin(Bin::Mul, a, b))
            }
            _ => {
                let m = self.push(Node::MinusOne);
                self.push(Node::Bin(Bin::Mul, m, e))
            }
        }
    }

    /// `enunary`: `-e`, `--e`, `+e` or `e`.
    fn unary(&mut self) -> Result<u32, String> {
        let mut minus = 0u32;
        while self.eat(&Tok::Minus) {
            minus += 1;
        }
        if minus == 0 && self.eat(&Tok::Plus) {
            return self.power();
        }
        let e = self.power()?;
        Ok(if minus % 2 == 1 {
            self.unary_minus(e, 0)
        } else {
            e
        })
    }

    /// `enpower`: `a^b^c` is `a^(b^c)`; an exponent may carry one sign.
    fn power(&mut self) -> Result<u32, String> {
        let base = self.factorial()?;
        let mut exponents = Vec::new();
        loop {
            match self.peek() {
                Some(Tok::Caret) => {
                    self.pos += 1;
                    let minus = self.eat(&Tok::Minus);
                    if !minus {
                        self.eat(&Tok::Plus);
                    }
                    let f = self.factorial()?;
                    exponents.push(if minus { self.unary_minus(f, 0) } else { f });
                }
                Some(&Tok::Power(n)) => {
                    // `convertIndexToNumber`
                    self.pos += 1;
                    let f = self.push_special(n, Dec::from_f64(n), Some(n.to_string().into()));
                    exponents.push(f);
                }
                _ => break,
            }
        }
        let Some(mut exponent) = exponents.pop() else {
            return Ok(base);
        };
        while let Some(previous) = exponents.pop() {
            exponent = self.push(Node::Bin(Bin::Pow, previous, exponent));
        }
        // `fixPowerFactorial`: `x(x+1)^2` is `x (x+1)^2`
        if let Some((var, argument)) = self.coordinate_product(base) {
            let power = self.push(Node::Bin(Bin::Pow, argument, exponent));
            return Ok(self.push(Node::Bin(Bin::Mul, var, power)));
        }
        Ok(self.push(Node::Bin(Bin::Pow, base, exponent)))
    }

    /// The variable and the argument of `x(a)` read as the product `x·a`.
    fn coordinate_product(&self, i: u32) -> Option<(u32, u32)> {
        match self.node(i) {
            Node::Bin(Bin::Mul, var, argument) if self.coordinate_products.contains(&i) => {
                Some((var, argument))
            }
            _ => None,
        }
    }

    /// `enfactorial`: one optional `!`.
    fn factorial(&mut self) -> Result<u32, String> {
        let e = if self.eat(&Tok::Sqrt) {
            let e = self.negation()?;
            self.push(Node::Un(Un::Sqrt, e))
        } else {
            self.negation()?
        };
        Ok(if self.eat(&Tok::Bang) {
            // `fixPowerFactorial`: `x(x+1)!` is `x (x+1)!`
            if let Some((var, argument)) = self.coordinate_product(e) {
                let factorial = self.push(Node::Un(Un::Factorial, argument));
                self.push(Node::Bin(Bin::Mul, var, factorial))
            } else {
                self.push(Node::Un(Un::Factorial, e))
            }
        } else {
            e
        })
    }

    /// `NOTterm`: `¬` or a `!` in front of an element negates it; a `!`
    /// after an operand is a factorial.
    fn negation(&mut self) -> Result<u32, String> {
        if self.eat(&Tok::Not) || self.eat(&Tok::Bang) {
            let e = self.element()?;
            return Ok(self.push(Node::Un(Un::Not, e)));
        }
        self.element()
    }

    fn element(&mut self) -> Result<u32, String> {
        self.nesting += 1;
        if self.nesting > MAX_NESTING {
            self.nesting -= 1;
            return Err("the expression is nested too deeply".into());
        }
        let e = self.element_inner();
        self.nesting -= 1;
        e
    }

    fn element_inner(&mut self) -> Result<u32, String> {
        let Some(token) = self.toks.get(self.pos).cloned() else {
            return Err("unexpected end of the expression".into());
        };
        self.pos += 1;
        match token.tok {
            Tok::Text(text) => {
                let id = self.push(Node::Text);
                self.lits[id as usize] = Lit::Text(text.into());
                Ok(id)
            }
            Tok::Num(v) => Ok(self.numeric_literal(v, token.start, token.end)),
            Tok::Degree => Ok(self.push(Node::Degree)),
            Tok::Gradian => Ok(self.angle_literal(PI / 200.0, "ᵍ".into())),
            // `<IMAGINARY>`: the keyboard's imaginary unit
            Tok::Imaginary => Ok(self.push(Node::Imaginary)),
            Tok::Infinity => Ok(self.push(Node::Num(f64::INFINITY))),
            Tok::Undefined => Ok(self.push(Node::Num(f64::NAN))),
            Tok::LParen => {
                let first = self.expression()?;
                let node = if self.eat(&Tok::Comma) || self.eat(&Tok::Bar) {
                    let second = self.expression()?;
                    Some(Node::Tuple(first, second))
                } else if self.eat(&Tok::Semicolon) {
                    let second = self.expression()?;
                    Some(Node::Polar(first, second))
                } else {
                    None
                };
                self.expect(&Tok::RParen, ")")?;
                Ok(match node {
                    Some(n) => self.push(n),
                    None => {
                        // a bracketed literal is no longer negated in place
                        self.bare[first as usize] = false;
                        self.brackets[first as usize] = true;
                        first
                    }
                })
            }
            Tok::Bar => {
                let e = self.expression()?;
                self.expect(&Tok::Bar, "|")?;
                Ok(self.push(Node::Un(Un::Abs, e)))
            }
            Tok::LBrace => self.list_items(Self::expression),
            Tok::Name { text, call: false } if self.eat(&Tok::Colon) => {
                let end = self.cell_address()?;
                self.cell_range(&text, &end, Elem::Empty)
            }
            Tok::Name { text, call } => {
                // `f'` that names no object is the hidden derivative of `f`
                // that [`super::derivative_helpers`] made
                let derivative = (text.ends_with('\'') && self.c.id(&text).is_none())
                    .then(|| super::derivative_label(&text))
                    .filter(|label| self.c.id(label).is_some());
                let text = derivative.as_deref().unwrap_or(&text);
                if call {
                    self.open_calls += 1;
                    let result = self.call(text);
                    self.open_calls -= 1;
                    result
                } else {
                    self.name(text, call)
                }
            }
            _ => Err(format!(
                "unexpected `{}`",
                &self.src[token.start..token.end]
            )),
        }
    }

    fn numeric_literal(&mut self, v: f64, start: usize, end: usize) -> u32 {
        let degree = self.peek() == Some(&Tok::Degree);
        if let Some((minutes, seconds)) = self.angle_subdivisions(v, degree) {
            let degrees = if degree { v } else { 0.0 };
            let radians = (degrees + (minutes + seconds / 60.0) / 60.0) * PI / 180.0;
            let end = self.toks[self.pos - 1].end;
            return self.angle_literal(radians, self.src[start..end].into());
        }
        // `MySpecialDouble.toDecimal`: the literal as written
        let text = &self.src[start..end];
        let dec = Dec::parse(text);
        // `50%` is a literal (`Parser.parseDouble`)
        let (v, dec, spelling) = if self.eat(&Tok::Percent) {
            let hundredth = Dec::parse("0.01");
            let dec = dec.zip(hundredth).and_then(|(d, h)| d.mul(&h));
            (v * 0.01, dec, format!("{text}%").into())
        } else {
            (v, dec, text.into())
        };
        let n = self.push_special(v, dec, Some(spelling));
        self.bare[n as usize] = true;
        if self.eat(&Tok::Degree) {
            // `30°` is `30 * °` (`Parser.myDouble`)
            let d = self.push(Node::Degree);
            return self.push(Node::Bin(Bin::Mul, n, d));
        }
        n
    }

    fn angle_literal(&mut self, radians: f64, text: Arc<str>) -> u32 {
        let node = self.push(Node::AngleLiteral(radians));
        self.lits[node as usize] = Lit::Angle(text);
        self.bare[node as usize] = true;
        node
    }

    /// Read the optional minutes and seconds of `Parser.myDouble`.
    fn angle_subdivisions(&mut self, leading: f64, degree: bool) -> Option<(f64, f64)> {
        let leading_pos = self.pos;
        let component = if degree {
            let Tok::Num(value) = self.toks.get(self.pos + 1)?.tok else {
                return None;
            };
            self.pos += 2;
            value
        } else {
            leading
        };
        if self.eat(&Tok::AngleSecond) {
            return Some((0.0, component));
        }
        if self.eat(&Tok::AngleMinute) {
            if let Some(Tok::Num(seconds)) = self.peek().cloned() {
                if self
                    .toks
                    .get(self.pos + 1)
                    .is_some_and(|t| t.tok == Tok::AngleSecond)
                {
                    self.pos += 2;
                    return Some((component, seconds));
                }
            }
            return Some((component, 0.0));
        }
        self.pos = leading_pos;
        None
    }

    fn cell_address(&mut self) -> Result<String, String> {
        let Some(text) = self.name_at(self.pos).map(str::to_owned) else {
            return Err("expected a spreadsheet address".into());
        };
        self.pos += 1;
        Ok(text)
    }

    fn cell_range(&mut self, first: &str, last: &str, template: Elem) -> Result<u32, String> {
        let range = crate::spreadsheet::Range::parse(first, last)?;
        self.cell_work.charge(range.cell_count())?;
        let start = self.nodes.len() as u32;
        for address in range.column_major() {
            let label = address.label();
            let id = self
                .c
                .id(&label)
                .ok_or_else(|| format!("unknown object `{label}`"))?;
            self.read(id, true);
            self.push(Node::CellItem(id));
        }
        Ok(self.push(Node::CellRange(
            start,
            self.nodes.len() as u32 - start,
            template,
        )))
    }

    fn spreadsheet_command(&mut self, name: &str) -> Result<Option<u32>, String> {
        use crate::spreadsheet::Address;

        let result = match name {
            "CellRange" => {
                self.expect(&Tok::LParen, "(")?;
                let first = self.cell_address()?;
                self.expect(&Tok::Comma, ",")?;
                let last = self.cell_address()?;
                let mut template = Elem::Empty;
                if self.eat(&Tok::Comma) {
                    let arg = self.expression()?;
                    if matches!(self.node(arg), Node::Text) {
                        template = match self.literal_text(arg) {
                            Some("text") => Elem::Text,
                            Some("point" | "vector") => Elem::Vec,
                            Some("boolean") => Elem::Bool,
                            Some("list") => Elem::List,
                            Some("function") => Elem::Function,
                            _ => Elem::Empty,
                        };
                    }
                }
                self.expect(&Tok::RParen, ")")?;
                self.cell_range(&first, &last, template)?
            }
            "Row" | "Column" | "ColumnName" => {
                let [arg] = self.arguments()?[..] else {
                    return Err(format!("`{name}` takes one argument"));
                };
                let address = match self.node(arg) {
                    Node::Obj(id) | Node::FunctionObject(id) => Address::parse(self.label(id)),
                    _ => None,
                };
                match name {
                    "Row" => self.push(Node::Num(address.map_or(f64::NAN, |a| f64::from(a.row)))),
                    "Column" => {
                        self.push(Node::Num(address.map_or(f64::NAN, |a| f64::from(a.column))))
                    }
                    _ => match address {
                        Some(address) => self.text_literal(&Address::column_name(address.column)),
                        None => {
                            let condition = self.push(Node::Bool(false));
                            let text = self.text_literal("");
                            self.push(Node::If(super::IfMode::Algo, condition, text, NONE))
                        }
                    },
                }
            }
            "Cell" => {
                let [column, row] = self.arguments()?[..] else {
                    return Err("`Cell` takes two arguments".into());
                };
                let address = self
                    .cell_coordinate(column)?
                    .zip(self.cell_coordinate(row)?)
                    .and_then(|(column, row)| Address::from_numbers(column, row));
                let tool_cells = self.c.tool_cells();
                let selected = address.and_then(|a| match &tool_cells {
                    Some(slots) => slots
                        .iter()
                        .find(|&&(address, _)| address == a)
                        .map(|&(_, id)| id),
                    None => self.c.spreadsheet_cell(a),
                });
                let kind = selected.map_or(Kind::Number, |id| self.c.kind(id));
                if self.constant_value(column, 0).is_some() && self.constant_value(row, 0).is_some()
                {
                    if let Some(id) = address.and_then(|a| self.c.id(&a.label())) {
                        self.cell_work.charge(1)?;
                        self.read(id, true);
                        self.push(Node::CellWatch(id));
                    }
                } else if !self.watching_cells {
                    self.watching_cells = true;
                    let scoped = tool_cells.is_some();
                    let slots = tool_cells.into_iter().flatten().chain(
                        self.c
                            .spreadsheet_slots()
                            .take(if scoped { 0 } else { usize::MAX }),
                    );
                    for (address, id) in slots {
                        self.cell_work.charge(1)?;
                        if self.c.id(&address.label()) == Some(id) {
                            self.read(id, true);
                            self.push(Node::CellWatch(id));
                        }
                    }
                }
                self.push(Node::CellLookup(column, row, kind))
            }
            _ => return Ok(None),
        };
        Ok(Some(result))
    }

    fn point_increment_list_call(&mut self, op: ListOp) -> Option<u32> {
        let [Token {
            tok: Tok::LParen,
            start,
            ..
        }, Token {
            tok: Tok::Name { text, call: false },
            ..
        }, Token {
            tok: Tok::RParen, ..
        }, ..] = &self.toks[self.pos..]
        else {
            return None;
        };
        // Explicit saved calls take precedence over objects with the same
        // name. Parentheses after that object mean a product.
        let bracketed = self.src.as_bytes()[*start] == b'[';
        let id = match op {
            ListOp::Length if bracketed => self.c.id(text)?,
            ListOp::Sum if bracketed => self.lookup(text)?,
            _ => return None,
        };
        if self.c.kind(id) != Kind::List {
            return None;
        }
        self.pos += 3;
        self.read(id, true);
        let arg = self.push(Node::Obj(id));
        Some(self.push(Node::ListOp(op, arg, NONE)))
    }

    /// A call. A command that is not of the first form it is read as reads
    /// its arguments again for the next, so a call that contains another
    /// keeps what it read: nested commands would multiply otherwise.
    fn call(&mut self, text: &str) -> Result<u32, String> {
        let start = self.pos;
        if self.share_cell_work || !self.contains_call() {
            return self.name(text, true);
        }
        let context = CallContext {
            locals: self.locals.clone(),
            cas_variables: self.cas_variables.len(),
            read: self.read_so_far(),
            nesting: self.nesting,
            line_operand: self.line_operand,
            equation: self.equation,
            uses_var: self.uses_var,
            uses_y: self.uses_y,
            watching_cells: self.watching_cells,
        };
        let base = self.nodes.len();
        let kept = self
            .calls
            .get(&start)
            .and_then(|calls| calls.iter().find(|kept| kept.context == context));
        if let Some(kept) = kept {
            let tree = kept.result.as_ref().map_err(String::clone)?;
            self.nodes.extend(tree.nodes.iter().map(|node| {
                let mut node = *node;
                super::map_children(&mut node, |child| child + base as u32);
                node
            }));
            self.lits.extend_from_slice(&tree.lits);
            self.bare.extend_from_slice(&tree.bare);
            self.brackets.extend_from_slice(&tree.brackets);
            self.parents.extend_from_slice(&tree.parents);
            self.inputs.extend_from_slice(&tree.inputs);
            self.pos = tree.end;
            self.uses_var = tree.uses_var;
            self.uses_y = tree.uses_y;
            self.watching_cells = tree.watching_cells;
            return Ok(tree.root + base as u32);
        }
        let visits = self.cell_work.visits;
        let remaining = self.cell_work.remaining;
        let result = self.name(text, true);
        // the cells a call visits are charged each time it is read
        if (visits, remaining) == (self.cell_work.visits, self.cell_work.remaining) {
            let result = result.clone().map(|root| CallTree {
                root: root - base as u32,
                nodes: self.nodes[base..]
                    .iter()
                    .map(|node| {
                        let mut node = *node;
                        super::map_children(&mut node, |child| child - base as u32);
                        node
                    })
                    .collect(),
                lits: self.lits[base..].to_vec(),
                bare: self.bare[base..].to_vec(),
                brackets: self.brackets[base..].to_vec(),
                end: self.pos,
                parents: self.parents[context.read.0..].to_vec(),
                inputs: self.inputs[context.read.1..].to_vec(),
                uses_var: self.uses_var,
                uses_y: self.uses_y,
                watching_cells: self.watching_cells,
            });
            let calls = self.calls.entry(start).or_default();
            calls.push(ReadCall { context, result });
        }
        result
    }

    fn read_so_far(&self) -> (usize, usize, u64) {
        let mut hasher = std::hash::DefaultHasher::new();
        (&self.parents, &self.inputs).hash(&mut hasher);
        (self.parents.len(), self.inputs.len(), hasher.finish())
    }

    /// Whether the brackets that open at the next token contain a call.
    fn contains_call(&self) -> bool {
        let mut depth = 0usize;
        for token in self.toks.get(self.pos..).unwrap_or_default() {
            match token.tok {
                Tok::LParen => depth += 1,
                Tok::RParen => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return false;
                    }
                }
                Tok::Name { call: true, .. } => return true,
                _ if depth == 0 => return false,
                _ => {}
            }
        }
        false
    }

    /// Whether the function named by the token before `pos` is an operand
    /// of an arithmetic operator or the whole body of a function: the
    /// reference reads it at the variables there (`FunctionExpander`,
    /// `GeoFunction.operationSymb`). Elsewhere, as the argument of a
    /// command, it stays the function object.
    fn function_operand(&self) -> bool {
        let operator = |tok: Option<&Tok>| {
            matches!(
                tok,
                Some(
                    Tok::Plus
                        | Tok::Minus
                        | Tok::Star
                        | Tok::Slash
                        | Tok::Caret
                        | Tok::Power(_)
                        | Tok::Less
                        | Tok::Greater
                        | Tok::LessEqual
                        | Tok::GreaterEqual
                )
            )
        };
        let next = self.toks.get(self.pos).map(|t| &t.tok);
        let previous = self
            .pos
            .checked_sub(2)
            .and_then(|i| self.toks.get(i))
            .map(|t| &t.tok);
        self.function_operands
            && (operator(next)
                || operator(previous)
                || self.function_body
                    && (self.toks.len() == 1 || wrapped_operand(&self.toks, self.pos - 1)))
    }

    /// The node of the first `count` variables of the function being
    /// parsed, in order: the parameters of a function of several
    /// variables, `x` and `y` otherwise.
    fn variable_nodes(&mut self, count: usize) -> Vec<u32> {
        (0..count)
            .map(|k| {
                if k < usize::from(self.system_parameters) {
                    let elem = self.locals[k].1;
                    self.push(Node::Local(k as u32, elem))
                } else if k == 0 {
                    self.uses_var = true;
                    self.push(Node::Var)
                } else {
                    self.uses_y = true;
                    self.push(Node::VarY)
                }
            })
            .collect()
    }

    /// The function `id` of one variable read at the variable.
    fn function_at_variable(&mut self, id: Id) -> u32 {
        self.expanded_function = true;
        let x = self.variable_nodes(1)[0];
        let result = self.push(Node::Apply(id, x));
        self.lits[result as usize] = Lit::FunctionOperand;
        result
    }

    /// The function `id` of two variables read at the variables.
    fn nvar_at_variables(&mut self, id: Id) -> u32 {
        self.expanded_nvar = true;
        let [x, y] = self.variable_nodes(2)[..] else {
            unreachable!("two variables")
        };
        self.push(Node::Apply2(id, x, y))
    }

    // Keep unrelated branches out of the recursive frame. Each nested
    // call retains the parser up to this point while parsing its arguments.
    /// A name: a constant, the variable `x`, an object, a built-in function
    /// or a command (`Parser.functionOrCommand`, `FunctionParser`).
    fn name(&mut self, text: &str, call: bool) -> Result<u32, String> {
        if self.point_increment && text.ends_with(['\'', '’']) && self.lookup(text).is_none() {
            let base = text.trim_end_matches(['\'', '’']);
            let order = text[base.len()..].chars().count() as u32;
            if let Some(id) = self
                .lookup(base)
                .filter(|&id| self.c.kind(id) == Kind::Function)
            {
                if call
                    && self
                        .toks
                        .get(self.pos)
                        .is_some_and(|tok| self.src.as_bytes()[tok.start] == b'[')
                {
                    return Err(format!("unknown command `{text}`"));
                }
                self.read(id, true);
                let f = self.push(Node::FunctionObject(id));
                if !call {
                    let first = self.call_run(&[f]);
                    return Ok(self.push(Node::Call(
                        super::CallOp::StepDerivative(order),
                        first,
                        1,
                    )));
                }
                let arg = match self.arguments()?[..] {
                    [a] => a,
                    [x, y] => self.push(Node::Tuple(x, y)),
                    _ => return Err("a primed function needs a single argument or a pair".into()),
                };
                let first = self.call_run(&[f, arg]);
                return Ok(self.push(Node::Call(super::CallOp::StepDerivative(order), first, 2)));
            }
        }
        if self.point_increment && call {
            if matches!(
                text,
                "x" | "y"
                    | "z"
                    | "IsDefined"
                    | "Defined"
                    | "Slope"
                    | "Distance"
                    | "Length"
                    | "Segment"
                    | "Polygon"
            ) {
                if let Some(value) = self.step_geometry(text) {
                    return Ok(value);
                }
            }
            let op = match text {
                "Length" => Some(ListOp::Length),
                "Sum" if self.c.id(text).is_some() => Some(ListOp::Sum),
                _ => None,
            };
            if let Some(node) = op.and_then(|op| self.point_increment_list_call(op)) {
                return Ok(node);
            }
        }
        if let Some(index) = self.cas_variables.iter().position(|name| name == text) {
            let variable = self.push(Node::CasVariable(index as u8));
            if call {
                let argument = self.element()?;
                return Ok(self.push(Node::Bin(Bin::Mul, variable, argument)));
            }
            return Ok(variable);
        }
        // the variable of a `Sequence` hides an object of the same name
        // A formal has already been resolved to a FunctionVariable
        // before a command such as Sum or Sequence binds a local name.
        if self.parameter != Some(text) || !self.only_parameter {
            if let Some(depth) = self.locals.iter().rposition(|(name, _)| name == text) {
                return self.local_name(text, call, depth);
            }
        }
        if self.parameter == Some(text) {
            self.uses_var = true;
            let variable = self.push(Node::Var);
            if !call {
                return Ok(variable);
            }
            let arg = self.element()?;
            if matches!(text, "x" | "y") && self.is_coordinate_operand(arg) {
                let coordinate = if text == "x" { Un::X } else { Un::Y };
                return Ok(self.push(Node::Un(coordinate, arg)));
            }
            return Ok(self.push(Node::Bin(Bin::Mul, variable, arg)));
        }
        let free = |s: &str| self.c.id(s).is_none();
        // A sum can introduce a variable of its own. Confirm that it
        // belongs to a function fold once the surrounding call is typed.
        if self.function_body
            && self.system_parameters == 0
            && !call
            && (!self.locals.is_empty() || self.saved_variable)
            && matches!(text, "x" | "t")
            && free(text)
            && (text != "x" || self.only_parameter)
        {
            self.uses_var = true;
            let index = self.push(Node::Var);
            self.lits[index as usize] = Lit::FoldParameter(if text == "x" { "x" } else { "t" });
            return Ok(index);
        }
        // `Parser.numVecVariable`: `i` is the imaginary unit when no object
        // and no variable of an enclosing `Sequence` has the label (those
        // were found above); an object labelled `i` stays an object
        if text == "i" && free("i") {
            return Ok(self.push(Node::Imaginary));
        }
        let letter = match text {
            "pi" | "Pi" | "\u{3c0}" => Some((PI, PI_DECIMAL)),
            "\u{212f}" => Some((E, E_DECIMAL)),
            "e" if free("e") => Some((E, E_DECIMAL)),
            _ => None,
        };
        if let Some((v, dec)) = letter {
            return Ok(self.push_special(v, Dec::parse(dec), None));
        }
        let constant = match text {
            // `TRUE` and `FALSE` tokens, never labels
            "true" | "True" => Some(Node::Bool(true)),
            "false" | "False" => Some(Node::Bool(false)),
            "deg" if free("deg") => Some(Node::Degree),
            "Infinity" | "infinity" | "inf" => Some(Node::Num(f64::INFINITY)),
            "Undefined" | "NaN" => Some(Node::Num(f64::NAN)),
            "x" if !call && !self.only_parameter => {
                self.uses_var = true;
                if self.point_increment {
                    let id = self.push(Node::Var);
                    self.lits[id as usize] = Lit::FoldParameter("x");
                    return Ok(id);
                }
                Some(Node::Var)
            }
            "y" | "z" | "t" if self.point_increment && !call && free(text) => {
                // Keep the heading until the step's binding pass. An
                // unbound y can make y(...) a product, but cannot bind x.
                self.uses_var = true;
                let id = self.push(Node::Var);
                self.lits[id as usize] = Lit::FoldParameter(match text {
                    "y" => "y",
                    "z" => "z",
                    _ => "t",
                });
                return Ok(id);
            }
            "y" if self.equation && !call && free("y") => {
                self.uses_y = true;
                self.literal_y = true;
                Some(Node::VarY)
            }
            _ => None,
        };
        if let Some(node) = constant {
            return Ok(self.push(node));
        }
        if text == "rad" && free("rad") {
            return Ok(self.angle_literal(1.0, "rad".into()));
        }
        if self.point_increment && text == "t" && call && free(text) {
            let time = self.push_var();
            let argument = self.element()?;
            return Ok(self.push(Node::Bin(Bin::Mul, time, argument)));
        }
        let coordinate = match text {
            "x" | "xcoord" => Some(Un::X),
            "y" | "ycoord" => Some(Un::Y),
            "z" | "zcoord" if call => Some(Un::Z),
            _ => None,
        };
        if let (Some(op), true) = (coordinate, call) {
            return self.coordinate_call(text, op);
        }
        if text.starts_with("log_{") && self.lookup(text).is_none() {
            if let Some((base, rhs)) = text.strip_prefix("log_{").and_then(|s| s.split_once('}')) {
                if let Some(base) = super::plain_number(base) {
                    let base = self.push(Node::Num(base));
                    let arg = if rhs.is_empty() {
                        self.element()?
                    } else if let Some(number) = super::plain_number(rhs) {
                        self.push(Node::Num(number))
                    } else {
                        return Err(format!("invalid logarithm argument `{rhs}`"));
                    };
                    return Ok(self.push(Node::Bin(Bin::LogB, base, arg)));
                }
            }
        }
        let explicit_command = self.point_increment
            && call
            && self
                .toks
                .get(self.pos)
                .is_some_and(|tok| crate::bound::square_command(text, &self.src[tok.start..]));
        if !explicit_command {
            if let Some(id) = self.lookup(text) {
                if self.point_increment
                    && call
                    && !matches!(self.locals.last(), Some((_, Elem::List)))
                    && self
                        .toks
                        .get(self.pos)
                        .is_some_and(|tok| self.src.as_bytes()[tok.start] == b'[')
                {
                    // A square call must name a command. Zip delays
                    // typing its list locals and resolves applications
                    // in the body. A numeric Sequence local does not.
                    return Err(format!("unknown command `{text}`"));
                }
                return self.object_name(text, call, id);
            }
        }
        if call {
            if self.point_increment {
                if let Some(node) = self.step_calculus(text)? {
                    return Ok(node);
                }
            }
            if let Some(node) = self.spreadsheet_command(text)? {
                return Ok(node);
            }
            // `If` and the commands of a list (see `commands`)
            let uses_var = self.uses_var;
            if let Some(node) = commands::parse(self, text)? {
                if self.point_increment
                    && matches!(self.node(node), Node::ListOp(ListOp::Length, _, NONE))
                {
                    // Length[x * L] counts functions. No x is required of
                    // the caller, just as in IsDefined[x^2 + n].
                    self.uses_var = uses_var;
                }
                return Ok(node);
            }
            // `gamma(a, b, x)`: the function table has `gamma` of one or
            // two arguments only, so the reference reads three or more as
            // the command `Gamma`, the distribution
            if text == "gamma" && self.argument_commas().len() >= 2 {
                return commands::parse(self, "Gamma")?
                    .ok_or_else(|| format!("`{text}` does not take a distribution"));
            }
        }
        if coordinate.is_some() || builtin_name(text) {
            if !call {
                return match unary_builtin(text) {
                    Some(op) => Ok(self.push(Node::FnName(op))),
                    None => Err(format!("`{text}` needs arguments")),
                };
            }
            let args = self.arguments()?;
            let node = match (
                unary_builtin(text),
                binary_builtin(text),
                ternary(text),
                &args[..],
            ) {
                (Some(op), _, _, &[a]) => Node::Un(op, a),
                (_, Some(op), _, &[a, b]) => Node::Bin(op, a, b),
                (_, _, Some(regularized), &[a, b, x]) => Node::BetaIncomplete {
                    regularized,
                    a,
                    b,
                    x,
                },
                // `Dirac(x, t)`: the second argument is not read
                (Some(Un::Dirac), _, _, &[a, _]) => Node::Un(Un::Dirac, a),
                _ => return Err(format!("`{text}` does not take {} argument(s)", args.len())),
            };
            return Ok(self.push(node));
        }
        if call {
            return self.command();
        }
        self.unresolved_name(text)
    }

    pub(super) fn in_step_calculus(&self) -> bool {
        self.point_increment && self.function_operands
    }

    fn step_calculus(&mut self, name: &str) -> Result<Option<u32>, String> {
        use super::CallOp;
        let op = match name {
            "Integral" | "NIntegral" | "IntegralBetween" => CallOp::StepIntegral {
                numeric: name == "NIntegral",
            },
            "Derivative" | "NDerivative" => CallOp::StepDifferentiate {
                numeric: name == "NDerivative",
            },
            _ => return Ok(None),
        };
        // Keep a bare function as an object, but bind arithmetic such
        // as 2*f at the integration variable before the command runs.
        let old = std::mem::replace(&mut self.function_operands, true);
        let args = self.arguments();
        self.function_operands = old;
        let args = args?;
        let first = self.call_run(&args);
        Ok(Some(self.push(Node::Call(op, first, args.len() as u32))))
    }

    fn local_name(&mut self, text: &str, call: bool, depth: usize) -> Result<u32, String> {
        let local = self.push(Node::Local(depth as u32, self.locals[depth].1));
        // Text(f, false) keeps the binder inside a numeric fold in f.
        self.lits[local as usize] = Lit::Variables(text.into());
        if !call {
            return Ok(local);
        }
        if self.locals[depth].1 != Elem::List || matches!(text, "x" | "y") {
            // `x(A)` and `y(A)`: the coordinate of a point or a line,
            // and the product with anything else (`replaceXYZnodes`)
            let arg = self.element()?;
            if matches!(text, "x" | "y") && self.is_coordinate_operand(arg) {
                let coordinate = if text == "x" { Un::X } else { Un::Y };
                return Ok(self.push(Node::Un(coordinate, arg)));
            }
            return Ok(self.push(Node::Bin(Bin::Mul, local, arg)));
        }
        let args = self.arguments()?;
        // `f(a)`: the function the variable holds when it is one, the
        // product with the arguments otherwise (`MULTIPLY_OR_FUNCTION`)
        let first = self.nodes.len() as u32;
        self.push(Node::Item(local));
        for arg in args {
            self.push(Node::Item(arg));
        }
        let len = self.nodes.len() as u32 - first;
        Ok(self.push(Node::Call(CallOp::LocalApply, first, len)))
    }

    fn coordinate_call(&mut self, text: &str, op: Un) -> Result<u32, String> {
        let args = self.arguments()?;
        match args[..] {
            [a] => {
                // `replaceXYZnodes` of an equation: `x(y)` applied to
                // something that is not a point or a vector is the
                // product `x·y`, so `y = x(x+1)` is the parabola
                // y = x² + x and `x(y) = 1` the hyperbola xy = 1
                // `FunctionNVar.fixStructure` does the same for `x(x+1)`
                // in a function of `x`
                let multiplies = if self.point_increment {
                    let formal = match text {
                        // A named function used alongside another
                        // free coordinate can supply the x heading.
                        "x" => self.step_formals.iter().any(|&v| v),
                        "y" => self.step_formals[1],
                        "z" => self.step_formals[2],
                        _ => false,
                    };
                    formal && !self.is_coordinate_operand(a)
                } else {
                    op != Un::Z
                        && !self.is_coordinate_operand(a)
                        && (self.equation && (op == Un::X || self.c.id("y").is_none())
                            || op == Un::X && self.uses_var && !self.only_parameter)
                };
                if multiplies {
                    let var = match op {
                        Un::Y if !self.point_increment => {
                            self.uses_y = true;
                            self.push(Node::VarY)
                        }
                        _ => {
                            self.uses_var = true;
                            self.push(Node::Var)
                        }
                    };
                    let product = self.push(Node::Bin(Bin::Mul, var, a));
                    if self.point_increment {
                        self.lits[product as usize] = Lit::StepProduct(op, var);
                    }
                    self.coordinate_products.push(product);
                    Ok(product)
                } else {
                    // `x(A)`: never an object, `x` and `y` are not labels
                    Ok(self.push(Node::Un(op, a)))
                }
            }
            _ => Err(format!("`{text}` takes one argument")),
        }
    }

    fn object_name(&mut self, text: &str, call: bool, id: Id) -> Result<u32, String> {
        if self.equation && matches!(self.c.def(id), crate::Def::XAxis | crate::Def::YAxis) {
            return Err("a line cannot be used in an expression".into());
        }
        self.read(id, true);
        if self.c.kind(id) == Kind::FunctionNVar {
            if !call {
                if self.function_operand() {
                    return Ok(self.nvar_at_variables(id));
                }
                return Ok(self.push(Node::FunctionObject(id)));
            }
            let args = self.arguments()?;
            let arity = super::system_arity(self.c, id);
            if arity > 2 {
                if args.len() != arity || arity > 17 {
                    return Err(format!("the function `{text}` takes {arity} arguments"));
                }
                let first = self.nodes.len() as u32;
                for root in args {
                    self.push(Node::Item(root));
                }
                return Ok(self.push(Node::ApplyN(id, first, arity as u32)));
            }
            return match args[..] {
                [a, b] => Ok(self.push(Node::Apply2(id, a, b))),
                // `f(A)`: the function at the coordinates of a point
                // (`FunctionNVar.evaluate` of a `VectorValue`)
                [a] if self.is_point_or_vector(a) => {
                    let x = self.push(Node::Un(Un::X, a));
                    let y = self.push(Node::Un(Un::Y, a));
                    Ok(self.push(Node::Apply2(id, x, y)))
                }
                _ => Err(format!("the function `{text}` takes two arguments")),
            };
        }
        if !call && self.c.kind(id) == Kind::Function {
            if self.function_operand() {
                return Ok(self.function_at_variable(id));
            }
            return Ok(self.push(Node::FunctionObject(id)));
        }
        // `FunctionParser.makeFunctionNode`: a function of one variable
        // takes its first argument, whatever else follows (`f(3, 4)` is
        // `f(3)`); no argument is no call
        let callable = match self.c.kind(id) {
            Kind::Function => true,
            // an equation has the length of the object in place of the call
            Kind::Segment | Kind::Arc | Kind::Sector if call && self.open_calls == 1 => {
                self.arguments()?;
                return Ok(self.push(Node::Obj(id)));
            }
            // and refuses the product with any other of them
            kind => self.open_calls != 1 && super::evaluatable::is_evaluatable(kind),
        };
        if call && callable {
            return match self.arguments()?[..] {
                [a, ..] => Ok(self.push(Node::Apply(id, a))),
                [] => Err(format!("the function `{text}` takes one argument")),
            };
        }
        // `c(t)` of a curve (`VEC_FUNCTION`): `evaluateCurve` of a number
        if call && !self.equation && self.c.kind(id) == Kind::Curve {
            return match self.arguments()?[..] {
                [a] => Ok(self.push(Node::Apply(id, a))),
                _ => Err(format!("the curve `{text}` takes one parameter")),
            };
        }
        let obj = self.push(Node::Obj(id));
        if !call {
            return Ok(obj);
        }
        if self.c.kind(id) == Kind::List {
            // `l(n)`: an element (`ELEMENT_OF`); `l(i, j, ...)` picks
            // from the element of each index in turn
            // (`ExpressionNodeEvaluator.handleElementOf`)
            let indexes = self.arguments()?;
            if indexes.is_empty() {
                return Err(format!("`{text}(...)` takes an index"));
            }
            // a list of geometric objects: a copy of the element, as
            // `Element(list, n)` makes it
            let objects = self.c.elements(id).and_then(|l| l.get(0)).is_some_and(|e| {
                matches!(e, super::Element::Value(kind, _)
                        if matches!(kind, Kind::Circle | Kind::Conic | Kind::Segment
                            | Kind::Line | Kind::Ray | Kind::Function))
            });
            if let ([index], true) = (indexes.as_slice(), objects || self.point_increment) {
                return self.element_command(obj as usize, obj, *index, true);
            }
            if let Some(node) = super::element_of::parse(self, obj, &indexes) {
                return Ok(node);
            }
            let mut node = obj;
            for n in indexes {
                node = self.push(Node::ListOp(ListOp::Index, node, n));
            }
            return Ok(node);
        }
        // `a(b)` with a number `a` is the product `a·b`, one element
        // (`MULTIPLY_OR_FUNCTION`): `a(b)/c` is `(a·b)/c`.
        let arg = self.element()?;
        Ok(self.push(Node::Bin(Bin::Mul, obj, arg)))
    }

    fn unresolved_name(&mut self, text: &str) -> Result<u32, String> {
        let free = |s: &str| self.c.id(s).is_none();
        let alphanumeric = text.chars().all(char::is_alphanumeric);
        let unary_prefix = alphanumeric
            && text
                .char_indices()
                .skip(1)
                .take_while(|(end, _)| *end <= MAX_NESTING as usize)
                .any(|(end, _)| unary_builtin(&text[..end]).is_some());
        if let Some(factors) = (!unary_prefix)
            .then(|| self.juxtaposed_labels(text))
            .flatten()
        {
            let mut factors = factors.into_iter();
            let mut product = self.name(factors.next().expect("nonempty product"), false)?;
            for factor in factors {
                let right = if let Some(number) = super::plain_number(factor) {
                    self.push_special(number, Dec::parse(factor), None)
                } else {
                    self.name(factor, false)?
                };
                product = self.implicit_product(product, right);
            }
            return Ok(product);
        }
        if alphanumeric && text.len() <= MAX_NESTING as usize {
            if let Some(node) = self.compact_name(text)? {
                return Ok(node);
            }
        }
        // `t2` in a function of `t` is `t * 2` (`VariableReplacerAlgorithm`)
        if let Some(digits) = self.parameter.and_then(|name| text.strip_prefix(name)) {
            if self.only_parameter && digits.bytes().all(|b| b.is_ascii_digit()) {
                if let Some(number) = super::plain_number(digits) {
                    let variable = self.push_var();
                    let number = self.push(Node::Num(number));
                    return Ok(self.implicit_product(variable, number));
                }
            }
        }
        if self.split_names && text.len() > 1 && text.bytes().all(|b| b.is_ascii_alphabetic()) {
            // `VariableReplacerAlgorithm`: inside an equation a name of
            // letters that resolves as nothing is a product of one-letter
            // variables (`2xy` is `2*x*y`), while `xy` alone on the left
            // stays one unknown name
            let mut product = self.name(&text[..1], false)?;
            for k in 1..text.len() {
                let right = self.name(&text[k..k + 1], false)?;
                product = self.implicit_product(product, right);
            }
            return Ok(product);
        }
        if text.len() <= MAX_NESTING as usize {
            let mut letters = text.chars();
            if let Some(first) = letters.next() {
                if !letters.as_str().is_empty()
                    && text.chars().all(|letter| {
                        let mut bytes = [0; 4];
                        (letter.is_ascii_lowercase() || letter == 'π')
                            && (matches!(letter, 'e' | 'π')
                                || letter == 'x' && !self.only_parameter
                                || self.parameter == Some(&*letter.encode_utf8(&mut [0; 4]))
                                || letter == 'i' && free("i")
                                || self.c.id(letter.encode_utf8(&mut bytes)).is_some())
                    })
                {
                    let variable = match self.parameter.map(|name| name.as_bytes()) {
                        Some(&[name]) => char::from(name),
                        _ => 'x',
                    };
                    let prefix = text.trim_end_matches(variable);
                    let power = text.len() - prefix.len();
                    if power > 1 {
                        let var = self.name(variable.encode_utf8(&mut [0; 4]), false)?;
                        let exponent = self.push(Node::Num(power as f64));
                        let right = self.push(Node::Bin(Bin::Pow, var, exponent));
                        if prefix.is_empty() {
                            return Ok(right);
                        }
                        let left = self.name(prefix, false)?;
                        return Ok(self.implicit_product(left, right));
                    }
                    let mut bytes = [0; 4];
                    let mut product = self.name(first.encode_utf8(&mut bytes), false)?;
                    for letter in letters {
                        let right = self.name(letter.encode_utf8(&mut bytes), false)?;
                        product = self.implicit_product(product, right);
                    }
                    return Ok(product);
                }
            }
        }
        Err(format!("unknown object `{text}`"))
    }

    /// Once the whole name failed lookup, InputTokenizer takes the first
    /// matching label at each position, preserving any attached subscript.
    fn juxtaposed_labels<'t>(&self, mut rest: &'t str) -> Option<Vec<&'t str>> {
        let mut factors = Vec::new();
        let mut multi_letter = false;
        // Name lookup hashes each prefix. Bound the total bytes looked up,
        // independently of the depth of the product that was found.
        let mut work = MAX_COST;
        while !rest.is_empty() {
            if factors.len() >= MAX_DEPTH as usize {
                return None;
            }
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 0 {
                factors.push(&rest[..digits]);
                rest = &rest[digits..];
                continue;
            }
            let mut in_index = false;
            let mut label = None;
            for (i, ch) in rest.char_indices() {
                in_index = match ch {
                    '{' => true,
                    '}' => false,
                    _ => in_index,
                };
                let end = i + ch.len_utf8();
                let (head, tail) = rest.split_at(end);
                if in_index || tail.starts_with(['_', '\'']) {
                    continue;
                }
                work = work.checked_sub(end as u64)?;
                let object = self.lookup(head).is_some_and(|_| {
                    !(tail.starts_with(|ch: char| ch.is_ascii_digit())
                        && crate::spreadsheet::Address::parse(head).is_some())
                });
                let local = self.parameter == Some(head)
                    || self.locals.iter().any(|(name, _)| name == head);
                if object || local {
                    label = Some((head, tail));
                    break;
                }
            }
            let (head, tail) = if let Some((head, tail)) = label {
                multi_letter |= head.chars().count() > 1;
                (head, tail)
            } else {
                ["pi", "Pi", "π", "ℯ", "e", "i", "x", "y"]
                    .into_iter()
                    .filter(|&head| match head {
                        "x" => !self.only_parameter,
                        "y" => self.equation,
                        _ => true,
                    })
                    .find_map(|head| {
                        let tail = rest.strip_prefix(head)?;
                        (!tail.starts_with('_')).then_some((head, tail))
                    })?
            };
            factors.push(head);
            rest = tail;
        }
        (multi_letter && factors.len() > 1).then_some(factors)
    }

    /// `VariableReplacerAlgorithm` reads unary functions and constants at
    /// the start of unresolved names, as in `sinθ` and `pi2a`.
    fn compact_name(&mut self, text: &str) -> Result<Option<u32>, String> {
        let unary = text
            .char_indices()
            .rev()
            .filter(|(end, _)| *end != 0)
            .find_map(|(end, _)| Some((unary_builtin(&text[..end])?, &text[end..])));
        if let Some((op, rest)) = unary {
            let arg = self.name(rest, false)?;
            return Ok(Some(self.push(Node::Un(op, arg))));
        }
        let Some((prefix, rest)) = ["pi", "Pi", "PI", "π", "ℯ", "e"]
            .into_iter()
            .find_map(|prefix| Some((prefix, text.strip_prefix(prefix)?)))
        else {
            return Ok(None);
        };
        if rest.is_empty()
            || prefix == "e"
                && !(self.inline_argument
                    && self.lookup(prefix).is_none()
                    && rest.bytes().all(|b| b.is_ascii_digit()))
        {
            return Ok(None);
        }
        let prefix = if prefix == "PI" { "pi" } else { prefix };
        let mut product = self.name(prefix, false)?;
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            let literal = &rest[..digits];
            let number = self.push_special(
                literal.parse().unwrap_or(f64::NAN),
                Dec::parse(literal),
                None,
            );
            product = self.implicit_product(product, number);
        }
        if digits < rest.len() {
            let right = self.name(&rest[digits..], false)?;
            product = self.implicit_product(product, right);
        }
        Ok(Some(product))
    }

    /// Top-level comma positions in the upcoming call.
    pub(super) fn argument_commas(&self) -> Vec<usize> {
        let mut depth = 0usize;
        let mut commas = Vec::new();
        for (j, t) in self.toks.iter().enumerate().skip(self.pos) {
            match t.tok {
                Tok::LParen | Tok::LBrace => depth += 1,
                Tok::RParen | Tok::RBrace => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                Tok::Comma if depth == 1 => commas.push(j),
                _ => {}
            }
        }
        commas
    }

    pub(super) fn name_at(&self, i: usize) -> Option<&str> {
        match &self.toks.get(i)?.tok {
            Tok::Name { text, call: false } => Some(text),
            _ => None,
        }
    }

    pub(super) fn object_at(&self, i: usize) -> Option<Id> {
        let name = self.name_at(i)?;
        if self.locals.iter().any(|(local, _)| local == name) {
            return None;
        }
        self.c.id(name)
    }

    pub(super) fn kind_at(&self, i: usize, kind: Kind) -> Option<Id> {
        self.object_at(i).filter(|&id| self.c.kind(id) == kind)
    }

    pub(super) fn list_element_type(&self, i: u32) -> Option<Elem> {
        match check(self.c, &self.nodes, i).ok()?.0[i as usize] {
            Ty::List(elem) => Some(elem),
            _ => None,
        }
    }

    pub(super) fn list_template_type(&self, i: u32) -> Option<Elem> {
        let ty = self.list_element_type(i)?;
        if ty != Elem::Any {
            return Some(ty);
        }
        match self.node(i) {
            Node::List(first, len) if len > 0 => {
                let (types, ..) = check(self.c, &self.nodes, first).ok()?;
                Some(super::types::elem_of(types[first as usize]))
            }
            Node::Obj(id) => {
                let element = self.c.elements(id)?.get(0)?;
                Some(match element {
                    super::Element::List(_) => Elem::List,
                    super::Element::Text(_) => Elem::Text,
                    super::Element::Value(kind, _) => match kind {
                        Kind::Point | Kind::Vector => Elem::Vec,
                        Kind::Boolean => Elem::Bool,
                        Kind::Number | Kind::Angle => Elem::Num,
                        _ => return None,
                    },
                })
            }
            _ => None,
        }
    }

    /// A command of a list (of anything else it is the command of the
    /// script parser of the same name): `form` makes its node from the
    /// arguments and whether each is a list, `None` when they are not what
    /// the command of a list takes. `None` then, with nothing read.
    pub(super) fn list_command(
        &mut self,
        form: impl FnOnce(&mut Self, &[u32], &[bool]) -> Result<Option<Node>, String>,
    ) -> Result<Option<u32>, String> {
        self.list_command_arguments(false, form)
    }

    /// Like a list command, but a bare function name in the first slot
    /// stands for the function of x.
    pub(super) fn function_command(
        &mut self,
        form: impl FnOnce(&mut Self, &[u32], &[bool]) -> Result<Option<Node>, String>,
    ) -> Result<Option<u32>, String> {
        self.list_command_arguments(true, form)
    }

    fn list_command_arguments(
        &mut self,
        takes_function: bool,
        form: impl FnOnce(&mut Self, &[u32], &[bool]) -> Result<Option<Node>, String>,
    ) -> Result<Option<u32>, String> {
        self.command_arguments(
            |p| p.parse_arguments(takes_function),
            |p, args| {
                let lists: Vec<bool> = args.iter().map(|&a| p.is_list(a)).collect();
                form(p, args, &lists)
            },
        )
    }

    /// Variadic list commands classify each argument within its own arena
    /// span to keep type probing independent of its siblings. The probe
    /// returns the root, its type, and whether it is a vector.
    pub(super) fn typed_list_command(
        &mut self,
        form: impl FnOnce(&mut Self, &[(u32, Option<Ty>, bool)]) -> Result<Option<Node>, String>,
    ) -> Result<Option<u32>, String> {
        let mut nodes = Vec::new();
        self.command_arguments(
            |p| {
                p.parse_arguments_as(false, |p, start, root| {
                    // An argument only refers to nodes created while reading
                    // it. Rebase the probe so check keeps its own body root
                    // and budget for nested rewrites.
                    nodes.clear();
                    nodes.extend_from_slice(&p.nodes[start as usize..]);
                    for node in &mut nodes {
                        super::map_children(node, |child| child - start);
                    }
                    let local_root = root - start;
                    let Ok((tys, depth, ..)) = check(p.c, &nodes, local_root) else {
                        return (root, None, false);
                    };
                    let ty = tys[local_root as usize];
                    // Use the same rule as the XML reader of an anonymous argument.
                    let vector = ty == Ty::Vec
                        && depth[local_root as usize] <= MAX_DEPTH
                        && super::argument_is_vector_at(p.c, &nodes, &tys, local_root);
                    (root, Some(ty), vector)
                })
            },
            form,
        )
    }

    fn command_arguments<A>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<Vec<A>, String>,
        form: impl FnOnce(&mut Self, &[A]) -> Result<Option<Node>, String>,
    ) -> Result<Option<u32>, String> {
        let saved = self.saved();
        // On an error the script parser reports what is wrong.
        let args = read(self).unwrap_or_default();
        let node = if args.is_empty() {
            None
        } else {
            form(self, &args)?
        };
        match node {
            Some(node) => Ok(Some(self.push(node))),
            None => {
                // not a list: the script parser's command
                self.reset(saved);
                Ok(None)
            }
        }
    }

    /// The state a command that read its arguments leaves behind (see
    /// [`Parser::reset`]), so that a command that takes no part of them
    /// can hand them to the script parser untouched.
    pub(super) fn saved(&self) -> Saved {
        (
            self.pos,
            self.parents.len(),
            self.inputs.len(),
            self.uses_var,
            self.watching_cells,
            self.cell_work.remaining,
            self.nodes.len(),
        )
    }

    /// Puts the parser back to a [`Parser::saved`] state.
    pub(super) fn reset(&mut self, saved: Saved) {
        self.pos = saved.0;
        self.parents.truncate(saved.1);
        self.inputs.truncate(saved.2);
        self.uses_var = saved.3;
        self.watching_cells = saved.4;
        self.cell_work.reset(saved.5);
        // what was read again must not slow the checks of what follows
        self.nodes.truncate(saved.6);
        self.lits.truncate(saved.6);
        self.bare.truncate(saved.6);
        self.brackets.truncate(saved.6);
    }

    /// Whether the subtree at `i` is a list.
    pub(super) fn is_list(&self, i: u32) -> bool {
        matches!(check(self.c, &self.nodes, i), Ok((tys, ..)) if matches!(tys[i as usize], Ty::List(_)))
    }

    pub(super) fn is_text(&self, i: u32) -> bool {
        matches!(check(self.c, &self.nodes, i), Ok((tys, ..)) if tys[i as usize] == Ty::Text)
    }

    pub(super) fn uses_function_variable(&self, i: u32) -> bool {
        matches!(self.node(i), Node::Apply(_, arg) if matches!(self.node(arg), Node::Var))
            || check(self.c, &self.nodes, i).is_ok_and(|(_, _, _, vars)| vars[i as usize] != 0)
    }

    /// Whether the subtree at `i` reads the function variable, by walking it
    /// (no type check): `Sum` and `Product` ask this of every argument.
    pub(super) fn reads_function_variable(&self, i: u32) -> bool {
        // A tree shares its subtrees, so every node is walked once.
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![i];
        while let Some(n) = stack.pop() {
            if std::mem::replace(&mut seen[n as usize], true) {
                continue;
            }
            match self.nodes[n as usize] {
                Node::Var | Node::VarY => return true,
                mut node => {
                    let children = std::cell::RefCell::new(Vec::new());
                    super::map_children(&mut node, |child| {
                        children.borrow_mut().push(child);
                        child
                    });
                    stack.append(&mut children.into_inner());
                }
            }
        }
        false
    }

    pub(super) fn is_number(&self, i: u32) -> bool {
        matches!(check(self.c, &self.nodes, i), Ok((tys, ..)) if matches!(tys[i as usize], Ty::Num(_)))
    }

    /// Some list algorithms dispatch on the first element at creation.
    pub(super) fn first_list_kind(&mut self, start: usize, i: u32) -> Result<Option<Kind>, String> {
        Ok(match self.list_head(start, i)? {
            ListHead::First(kind) => Some(kind),
            ListHead::Empty | ListHead::Unknown => None,
        })
    }

    /// The first element of the list at `i`, whose nodes start at `start`,
    /// as the command is made.
    pub(super) fn list_head(&mut self, start: usize, i: u32) -> Result<ListHead, String> {
        self.list_head_with_locals(start, i, false)
    }

    pub(super) fn list_head_with_locals(
        &mut self,
        start: usize,
        i: u32,
        defer_locals: bool,
    ) -> Result<ListHead, String> {
        if let Node::Obj(id) = self.node(i) {
            return Ok(match super::list_slots(self.c, id) {
                Some([first, ..]) => ListHead::First(first.kind),
                Some([]) => ListHead::Empty,
                None => ListHead::Unknown,
            });
        }
        let end = i as usize + 1;
        let count = end - start;
        if self.share_cell_work {
            self.cell_work.charge_visits(count)?;
        }
        let reserved = eval::with_work_deadline(self.list_probe_deadline, || {
            eval::reserve_work(count as u64)
        });
        if !reserved {
            if self.share_cell_work {
                self.cell_work.visits = None;
                return Err(crate::spreadsheet::LIMIT.into());
            }
            return Err("List dispatch exceeds the evaluation budget".into());
        }
        let mut nodes = self.nodes[start..end].to_vec();
        for node in &mut nodes {
            super::map_children(node, |child| child - start as u32);
        }
        if defer_locals
            && !self.locals.is_empty()
            && eval::reads_outer_local(&nodes, (count - 1) as u32)
        {
            return Ok(ListHead::Unknown);
        }
        let Some(parsed) = super::reparse(
            self.c,
            Kind::List,
            &nodes,
            &self.lits[start..end],
            (count - 1) as u32,
        ) else {
            return Ok(ListHead::Unknown);
        };
        let entry = super::Entry::new(self.c, parsed, false);
        let before = eval::work_done();
        // Ordinary list probes share the evaluation allowance, not the smaller
        // spreadsheet visit limit. Spreadsheet callers still spend their own budget.
        let mut deadline = self.list_probe_deadline;
        if self.share_cell_work {
            deadline = deadline
                .min(before.saturating_add(self.cell_work.visits.unwrap_or_default() as u64));
        }
        let kind =
            eval::with_work_deadline(deadline, || eval::root_list_first_kind(self.c, &entry));
        if self.share_cell_work {
            if kind.is_err() {
                self.cell_work.visits = None;
                return Err(crate::spreadsheet::LIMIT.into());
            }
            self.cell_work
                .charge_visits((eval::work_done() - before) as usize)?;
        }
        kind.map_err(|()| "List dispatch exceeds the evaluation budget".into())
    }

    /// Preserve the initial template class of supported list selections.
    pub(super) fn element_command(
        &mut self,
        start: usize,
        list: u32,
        index: u32,
        from_end: bool,
    ) -> Result<u32, String> {
        let op = |kind| {
            if from_end {
                ListOp::ObjectIndex(kind)
            } else {
                ListOp::Element(kind)
            }
        };
        let root = self.push(Node::ListOp(op(None), list, index));
        let end = self.nodes.len();
        let count = end - start;
        if self.share_cell_work {
            self.cell_work.charge_visits(count)?;
        }
        let reserved = eval::with_work_deadline(self.list_probe_deadline, || {
            eval::reserve_work(count as u64)
        });
        let before = eval::work_done();
        let mut deadline = self.list_probe_deadline;
        if self.share_cell_work {
            deadline = deadline
                .min(before.saturating_add(self.cell_work.visits.unwrap_or_default() as u64));
        }
        let result = eval::with_work_deadline(deadline, || {
            if !reserved {
                return Err(());
            }
            let mut nodes = self.nodes[start..end].to_vec();
            for node in &mut nodes {
                super::map_children(node, |child| child - start as u32);
            }
            let Some(parsed) = super::reparse(
                self.c,
                Kind::Point,
                &nodes,
                &self.lits[start..end],
                root - start as u32,
            ) else {
                return Ok(None);
            };
            let list = (list - start as u32) as usize;
            // An empty named list may have a class from its previous
            // contents or the file. A new empty list has none.
            if let Node::Obj(id) = parsed.nodes[list] {
                if matches!(self.c.value(id), crate::Value::List { len: 0 }) {
                    return Ok(self.c.list_type(id).filter(|kind| {
                        matches!(
                            kind,
                            Kind::Point
                                | Kind::Vector
                                | Kind::Angle
                                | Kind::Boolean
                                | Kind::Text
                                | Kind::List
                        ) || super::list::is_element_object(*kind)
                    }));
                }
            }
            // A list of points, of functions, a mixed list, or a list of
            // geometric objects (`AlgoListElement` copies the element of
            // any class).
            if !matches!(
                (parsed.tys[list], parsed.nodes[list]),
                (Ty::List(Elem::Vec | Elem::Complex | Elem::Any | Elem::Object | Elem::Function), _)
                    // A stored numeric list can hold angles. Reading its
                    // existing slots does not evaluate an inline sequence.
                    | (Ty::List(Elem::Num), Node::Obj(_))
            ) {
                return Ok(None);
            }
            let entry = super::Entry::new(self.c, parsed, false);
            eval::root_element_kind(self.c, &entry)
        });
        if self.share_cell_work {
            if result.is_err() {
                self.cell_work.visits = None;
                return Err(crate::spreadsheet::LIMIT.into());
            }
            self.cell_work
                .charge_visits((eval::work_done() - before) as usize)?;
        }
        let kind = result.map_err(|()| "Element classification exceeds the evaluation budget")?;
        let bindings = self.step_paths.element_classes;
        let kind = if self.point_increment && !bindings.is_empty() {
            bindings
                .binary_search_by_key(&root, |&(i, _)| i)
                .ok()
                .map(|pos| bindings[pos].1)
                .or(kind)
        } else {
            kind
        };
        self.nodes[root as usize] = Node::ListOp(op(kind), list, index);
        // An Element used in a function body reads its declared arguments,
        // just like a named function occurring as an arithmetic operand.
        if self.system_parameters == 2 && kind == Some(Kind::FunctionNVar) {
            let vars = self.variable_nodes(2);
            let first = self.call_run(&[root, vars[0], vars[1]]);
            return Ok(self.push(Node::Call(CallOp::ElementOf, first, 3)));
        }
        Ok(root)
    }

    /// AlgoDimension chooses its output kind from the list at creation.
    pub(super) fn is_matrix(&self, i: u32) -> bool {
        if let Node::Obj(id) = self.node(i) {
            return self.c.elements(id).is_some_and(|list| {
                vector::matrix::dimensions(list, vector::matrix::budget()).is_some()
            });
        }
        let Some(parsed) = super::reparse(self.c, Kind::List, &self.nodes, &self.lits, i) else {
            return false;
        };
        let entry = super::Entry::new(self.c, parsed, false);
        let mut items = Vec::new();
        super::eval::root_list(
            self.c,
            &entry,
            &super::eval::Lists::new(Vec::new()),
            &mut items,
        )
        .is_some_and(|len| {
            vector::matrix::dimensions(super::List::new(&items, len), vector::matrix::budget())
                .is_some()
        })
    }

    pub(super) fn wrap_list(&mut self, args: &[u32]) -> u32 {
        let start = self.nodes.len() as u32;
        for &arg in args {
            self.push(Node::Item(arg));
        }
        self.push(Node::List(start, args.len() as u32))
    }

    /// Whether the subtree at `i` is a point, a vector or a complex number,
    /// the argument `x(...)` and `y(...)` read as a coordinate of.
    pub(super) fn is_point_or_vector(&self, i: u32) -> bool {
        matches!(check(self.c, &self.nodes, i), Ok((tys, ..)) if matches!(tys[i as usize], Ty::Vec | Ty::Complex))
    }

    fn is_coordinate_operand(&self, i: u32) -> bool {
        super::types::is_line(self.c, &self.nodes, i) || self.is_point_or_vector(i)
    }

    pub(super) fn coordinate_kind(&self, i: u32) -> Option<Kind> {
        let (types, ..) = check(self.c, &self.nodes, i).ok()?;
        matches!(types[i as usize], Ty::Vec | Ty::Complex)
            .then(|| super::types::vec_kind(self.c, &self.nodes, &types, i))
    }

    pub(super) fn is_vector_argument(&self, i: u32) -> bool {
        check(self.c, &self.nodes, i)
            .is_ok_and(|(tys, ..)| super::argument_is_vector_at(self.c, &self.nodes, &tys, i))
    }

    pub(super) fn checked_type(&self, i: u32) -> Result<Ty, String> {
        let (types, ..) = check(self.c, &self.nodes, i)?;
        Ok(types[i as usize])
    }

    fn list_items(&mut self, item: fn(&mut Self) -> Result<u32, String>) -> Result<u32, String> {
        let mut elements = Vec::new();
        if !self.eat(&Tok::RBrace) {
            elements.push(item(self)?);
            while self.eat(&Tok::Comma) {
                elements.push(item(self)?);
            }
            self.expect(&Tok::RBrace, "}")?;
        }
        let first = self.nodes.len() as u32;
        for &e in &elements {
            let item = match self.node(e) {
                Node::Obj(id) if super::list::object_kind(self.c.kind(id)) => {
                    for p in super::list::object_parents(self.c, id) {
                        self.read(p, false);
                    }
                    Node::ItemObject(id)
                }
                _ => Node::Item(e),
            };
            self.push(item);
        }
        Ok(self.push(Node::List(first, elements.len() as u32)))
    }

    /// For `Zip(Object(k), k, {"a", ...})` the names are fixed. Resolve
    /// them like separate `Object` calls and keep live graph dependencies.
    /// `CommandProcessor.updateObject` seeds the template with the last
    /// successful lookup. `AlgoObject.compute` rejects other classes.
    pub(super) fn zip_object_names(&mut self, variable: &str) -> Option<u32> {
        if self.lookup("Object").is_some()
            || self.locals.iter().any(|(name, _)| name == "Object")
            || self.parameter == Some("Object")
            || self.cas_variables.iter().any(|name| name == "Object")
            || variable == "Object"
        {
            return None;
        }
        // zip_variables has already checked the comma-separated binding.
        // Leave the parser untouched for computed labels and other bodies.
        let token = |i: usize| self.toks.get(self.pos + i).map(|t| &t.tok);
        if !matches!(token(1), Some(Tok::Name { text, call: true }) if text == "Object")
            || !matches!(token(3), Some(Tok::Name { text, call: false }) if text == variable)
            || token(4) != Some(&Tok::RParen)
            || token(5) != Some(&Tok::Comma)
            || token(8) != Some(&Tok::LBrace)
        {
            return None;
        }
        let mut i = 9;
        let mut objects = Vec::new();
        loop {
            let Tok::Text(label) = token(i)? else {
                return None;
            };
            objects.push(self.lookup(label));
            match token(i + 1)? {
                Tok::Comma => i += 2,
                Tok::RBrace if token(i + 2) == Some(&Tok::RParen) => break,
                _ => return None,
            }
        }
        let template = objects
            .iter()
            .rev()
            .flatten()
            .next()
            .map_or(Kind::Number, |&id| self.kind(id));
        self.pos += i + 3;
        let elements: Vec<_> = objects
            .into_iter()
            .map(|object| match object {
                Some(id) if self.kind(id) == template => self.object_reference(id),
                _ => self.push(Node::Num(f64::NAN)),
            })
            .collect();
        let first = self.call_run(&elements);
        let zip = self.push(Node::Call(
            CallOp::ZipObjects(template),
            first,
            elements.len() as u32,
        ));
        self.name_variables(zip, &[variable.to_owned()]);
        Some(zip)
    }

    /// A list argument of a `Zip`: a list literal whose items read the
    /// function variable is a list of functions, as GeoGebra makes a
    /// `GeoFunction` of every item of `{x, x+1}` (`GeoList` of
    /// `createTemplateElement`).
    pub(super) fn zip_list_argument(&mut self) -> Result<u32, String> {
        if !self.whole_list_item() {
            return self.expression();
        }
        let equation = std::mem::replace(&mut self.equation, true);
        let result = self.function_list_literal();
        self.equation = equation;
        result
    }

    fn function_list_literal(&mut self) -> Result<u32, String> {
        if self.nesting >= MAX_NESTING {
            return Err("the expression is nested too deeply".into());
        }
        self.expect(&Tok::LBrace, "{")?;
        self.nesting += 1;
        let result = self.list_items(Self::function_list_item);
        self.nesting -= 1;
        result
    }

    /// Whether the list argument at the next token is a whole `{...}`
    /// literal, the only shape whose items can be read as functions.
    fn whole_list_item(&self) -> bool {
        if self.toks.get(self.pos).map(|t| &t.tok) != Some(&Tok::LBrace) {
            return false;
        }
        let mut depth = 0usize;
        for (j, t) in self.toks.iter().enumerate().skip(self.pos) {
            match t.tok {
                Tok::LBrace => depth += 1,
                Tok::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        return matches!(
                            self.toks.get(j + 1).map(|t| &t.tok),
                            Some(Tok::Comma | Tok::RParen | Tok::RBrace)
                        );
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// One item of a `Sequence` or `Zip` list: an expression in the function
    /// variable is a function of it, which the list holds.
    pub(super) fn function_list_item(&mut self) -> Result<u32, String> {
        if self.whole_list_item() {
            return self.function_list_literal();
        }
        let saved = (
            self.uses_var,
            self.uses_y,
            self.literal_y,
            self.expanded_function,
            self.expanded_nvar,
        );
        let start = self.nodes.len();
        let item = self.expression()?;
        let function = self.nodes[start..]
            .iter()
            .any(|n| matches!(n, Node::Var | Node::VarY));
        if !function {
            return Ok(item);
        }
        // the variable is the function's own, not one the list reads
        (
            self.uses_var,
            self.uses_y,
            self.literal_y,
            self.expanded_function,
            self.expanded_nvar,
        ) = saved;
        let first = self.nodes.len() as u32;
        self.push(Node::Item(item));
        Ok(self.push(Node::Call(CallOp::Lambda, first, 1)))
    }

    /// `( expression, expression, ... )` after a function name.
    pub(super) fn arguments(&mut self) -> Result<Vec<u32>, String> {
        self.parse_arguments(false)
    }

    /// The items of a `{a, b, ...}` literal that is the whole argument list,
    /// folded with `bin`: `Sum` and `Product` read their arguments this way
    /// when they are expressions (`CmdSum` wraps them in a list and folds
    /// it). `None`, and nothing read, for any other shape.
    pub(super) fn folded_arguments(&mut self, bin: Bin) -> Result<Option<u32>, String> {
        let saved = self.saved();
        if !self.eat(&Tok::LParen) {
            return Ok(None);
        }
        if !self.eat(&Tok::LBrace) {
            self.reset(saved);
            return Ok(None);
        }
        let mut items = Vec::new();
        if !self.eat(&Tok::RBrace) {
            items.push(self.expression()?);
            while self.eat(&Tok::Comma) {
                items.push(self.expression()?);
            }
            self.expect(&Tok::RBrace, "}")?;
        }
        if !self.eat(&Tok::RParen) {
            self.reset(saved);
            return Ok(None);
        }
        // Only several expressions of the function variable need the fold;
        // a list of values keeps its list command.
        if items.len() < 2 || !items.iter().any(|&item| self.reads_function_variable(item)) {
            self.reset(saved);
            return Ok(None);
        }
        let mut folded = items[0];
        for &item in items.iter().skip(1) {
            folded = self.push(Node::Bin(bin, folded, item));
            if self.point_increment {
                self.lits[folded as usize] = Lit::StepFoldPart;
            }
        }
        if self.point_increment {
            self.lits[folded as usize] = Lit::StepFold(items.into());
        }
        Ok(Some(folded))
    }

    pub(super) fn parse_arguments(&mut self, takes_function: bool) -> Result<Vec<u32>, String> {
        self.parse_arguments_as(takes_function, |_, _, root| root)
    }

    fn parse_arguments_as<A>(
        &mut self,
        takes_function: bool,
        mut classify: impl FnMut(&Self, u32, u32) -> A,
    ) -> Result<Vec<A>, String> {
        self.expect(&Tok::LParen, "(")?;
        let mut read = |p: &mut Self| {
            let start = p.nodes.len() as u32;
            let root = p.argument(takes_function)?;
            Ok::<_, String>(classify(p, start, root))
        };
        let mut args = vec![read(self)?];
        while self.eat(&Tok::Comma) {
            args.push(read(self)?);
        }
        self.expect(&Tok::RParen, ")")?;
        Ok(args)
    }

    pub(super) fn iteration_argument(&mut self, binary: bool) -> Result<u32, String> {
        if binary
            && self
                .toks
                .get(self.pos + 1)
                .is_some_and(|t| t.tok == Tok::Comma)
        {
            if let Some(f) = self.kind_at(self.pos, Kind::FunctionNVar) {
                self.pos += 1;
                self.read(f, true);
                let x = self.push(Node::Var);
                let y = self.push(Node::VarY);
                return Ok(self.push(Node::Apply2(f, x, y)));
            }
        }
        self.argument(true)
    }

    pub(super) fn argument(&mut self, takes_function: bool) -> Result<u32, String> {
        // an argument that is a function may be one of `x`
        let only_parameter = self.only_parameter && !takes_function;
        let outer = std::mem::replace(&mut self.only_parameter, only_parameter);
        let argument = self.any_argument(takes_function);
        self.only_parameter = outer;
        argument
    }

    fn any_argument(&mut self, takes_function: bool) -> Result<u32, String> {
        if takes_function
            && matches!(
                self.toks.get(self.pos + 1).map(|t| &t.tok),
                Some(Tok::Comma | Tok::RParen)
            )
        {
            if let Some(f) = self.kind_at(self.pos, Kind::Function) {
                self.pos += 1;
                self.read(f, true);
                self.uses_var = true;
                let x = self.push(Node::Var);
                return Ok(self.push(Node::Apply(f, x)));
            }
        }
        self.expression()
    }

    /// A command call such as `Distance(A, B)`, read by the script parser.
    /// Its result is computed inside the expression: no helper object is
    /// created.
    // A coordinate or measure can read anonymous geometry, for example
    // y(Intersect(FitLine(S), x=n)). The private objects live only as
    // long as this read. Record the original inputs for file operations.
    fn step_geometry(&mut self, name: &str) -> Option<u32> {
        if self.c.id(name).is_some() {
            return None;
        }
        let end = self.call_end()?;
        let arguments = &self.toks[self.pos..end];
        let geometry = |t: &Token| {
            let Tok::Name { text, call: true } = &t.tok else {
                return matches!(t.tok, Tok::Assign);
            };
            matches!(
                text.as_str(),
                "Intersect"
                    | "ClosestPoint"
                    | "Point"
                    | "PointIn"
                    | "Segment"
                    | "Ray"
                    | "Vector"
                    | "Line"
                    | "FitLine"
                    | "FitLineX"
                    | "FitLineY"
                    | "PerpendicularLine"
                    | "OrthogonalLine"
                    | "Midpoint"
                    | "Circle"
            )
        };
        if !matches!(name, "Segment" | "Polygon") && !arguments.iter().any(geometry) {
            return None;
        }
        // An inline calculation inside a Sequence or Zip can only be
        // evaluated once when it is independent of every local.
        if !self.locals.is_empty() && arguments.iter().any(|token| {
            matches!(&token.tok,Tok::Name{text,..} if self.locals.iter().any(|(local,_)| local==text))
        }) {return None;}
        let source = &self.src[self.toks[self.pos - 1].start..self.toks[end].end];
        let (inputs, value) = self.step_paths.measurement(self.c, source)?;
        for id in inputs {
            self.read(id, true);
        }
        self.pos = end + 1;
        Some(self.push(value))
    }

    fn call_end(&self) -> Option<usize> {
        let mut depth = 0usize;
        let mut end = None;
        for (j, t) in self.toks.iter().enumerate().skip(self.pos) {
            match t.tok {
                Tok::LParen => depth += 1,
                Tok::RParen => {
                    // a closing bracket of an enclosing call
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    if depth == 0 {
                        end = Some(j);
                        break;
                    }
                }
                _ => {}
            }
        }
        end
    }

    fn command(&mut self) -> Result<u32, String> {
        let start = self.toks[self.pos - 1].start;
        let end = self.call_end().ok_or("missing closing `)`")?;
        let text = &self.src[start..self.toks[end].end];
        let nested = self.toks[self.pos..end]
            .iter()
            .any(|t| matches!(t.tok, Tok::Name { call: true, .. }));
        if nested {
            // its result would need a helper object
            return Err(format!(
                "`{text}`: a command inside a command is not supported"
            ));
        }
        let open = self.toks[self.pos].start;
        let close = self.toks[end].start;
        self.pos = end + 1;
        // The list path already handled explicit saved Length calls; the
        // scalar command parser still expects parentheses (e.g. Length[s]).
        let def = if self.point_increment && self.src.as_bytes()[open] == b'[' {
            let name = &self.src[start..open];
            let args = &self.src[open + 1..close];
            crate::script::parse_def(self.c, &format!("{name}({args})"))?
        } else if let Some(corner) = crate::kernel::views::nested_corner(self.c, text) {
            corner?
        } else {
            crate::script::parse_def(self.c, text)?
        };
        let kind = def.kind();
        // A line or a ray is an operand of `∥` or `⟂` only: on the right of
        // the operator, or written right before it; the type checker
        // refuses every other use of it.
        let line_test = predicate::is_line_kind(kind)
            && (self.line_operand > 0
                || matches!(self.peek(), Some(Tok::Parallel | Tok::Perpendicular)));
        if !matches!(
            kind,
            Kind::Number | Kind::Angle | Kind::Point | Kind::Vector | Kind::Boolean | Kind::Segment
        ) && !line_test
        {
            return Err(format!(
                "`{text}` is a {kind}, not a number, a point, a boolean or a segment"
            ));
        }
        self.c.check(&def).map_err(|e| e.to_string())?;
        let def = intersect::prepare(self.c, def);
        for &p in def.parents().as_slice() {
            self.read(p, false);
        }
        for p in intersect::hidden_parents(self.c, &def) {
            self.read(p, false);
        }
        for p in vector::hidden_parents(self.c, &def) {
            self.read(p, false);
        }
        let hint = intersect::hint(self.c, &def);
        Ok(self.push(Node::Cmd(def, hint)))
    }
}

/// The forms of the list command `op` named `text`: the list alone, and
/// the list and a number when `count` (`Sum(list, n)`); a first argument
/// that is no list is the script parser's command (see
/// [`Parser::list_command`]).
pub(super) fn list_form(
    text: &str,
    op: ListOp,
    count: bool,
    args: &[u32],
    lists: &[bool],
) -> Result<Option<Node>, String> {
    match (args, lists) {
        (_, [false, ..]) => Ok(None),
        (&[l], _) => Ok(Some(Node::ListOp(op, l, NONE))),
        (&[l, n], _) if count => Ok(Some(Node::ListOp(op, l, n))),
        _ => Err(list_arity(text, args.len())),
    }
}

/// The error of a list command with `n` arguments of the wrong kind.
/// What a list holds first as a command is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ListHead {
    First(Kind),
    Empty,
    /// A list of local variables, or one the probe could not read.
    Unknown,
}

pub(super) fn list_arity(text: &str, n: usize) -> String {
    format!("`{text}` of a list does not take {n} arguments")
}

#[cfg(test)]
mod spreadsheet_tests {
    use super::*;

    #[test]
    fn repeated_dynamic_lookups_share_one_set_of_watchers() {
        let c = crate::script::load("FillCells(A1:A1000, 2)\nn = 1").unwrap();
        let formula = vec!["Cell(n,1)"; 100].join("+");
        let expr = parse(&c, &formula).unwrap();
        assert_eq!(
            expr.nodes
                .iter()
                .filter(|node| matches!(node, Node::CellWatch(_)))
                .count(),
            1000
        );
    }

    #[test]
    fn lookup_coordinate_probes_share_the_parse_work_budget() {
        let c = crate::script::load("A1 = 2").unwrap();
        let unit = "Cell(If(true,1,2),1)";
        let short = format!("{unit}+1");
        assert_eq!(c.numeric_value(&short), Some(3.0));
        let source = std::iter::repeat_n(unit, 100).collect::<Vec<_>>().join("+");
        assert!(matches!(parse(&c, &source), Err(error) if error == crate::spreadsheet::LIMIT));
    }

    #[test]
    fn element_probe_charges_the_arena_span_once() {
        let c = Construction::new();
        let mut budget = 8;
        let parsed = parse_spreadsheet_coordinate(&c, "Element({1},1)", &mut budget)
            .unwrap()
            .unwrap();
        assert_eq!(parsed.tys[parsed.root as usize], Ty::Num(0));
        assert_eq!(budget, 3);
    }

    #[test]
    fn abandoned_cell_parses_still_consume_the_work_budget() {
        let mut budget = CellBudget::default();
        let per_form = crate::spreadsheet::MAX_CELLS_PER_OPERATION;
        let start = budget.remaining;
        for _ in 0..MAX_CELL_VISITS / per_form {
            budget.charge(per_form).unwrap();
            budget.reset(start);
        }
        assert!(budget.charge(1).is_err());
        budget.reset(start);
        assert!(budget.exhausted());
    }
}
