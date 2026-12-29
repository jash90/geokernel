// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Equation.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Polynomial.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Term.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/AlgebraProcessor.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/commands/ParametricProcessor.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoDependentConic.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoConic.java
//   source/shared/common/src/main/java/org/geogebra/common/main/settings/config/equationforms/DefaultEquationBehaviour.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Equations in `x` and `y` that make a line or a conic, as GeoGebra's
//! input bar reads them: `a: 2x + 3y = 6`, `y = m x + b`,
//! `c: x^2 + y^2 = r^2`.
//!
//! Both sides are parsed as ordinary expressions whose `x` and `y` are
//! GeoGebra's function variables ([`parse::parse_equation`]), then expanded
//! into one polynomial, the normal form `lhs - rhs`, exactly as
//! `Equation.initEquation` builds it with `Polynomial.fromNode`. The terms
//! keep GeoGebra's order, and their coefficients are trees of the merged
//! arena that read the objects the equation names: a term may hold the `m`
//! of `y = m x + b`. The call of a function whose argument reads `x` or `y`
//! is expanded into the body of the function with the argument substituted
//! (`makePolyTreeFromFunction`), so `h(x) = y` with `h(x) = 2x` is the line
//! `y = 2x`.
//!
//! What the equation makes (`AlgebraProcessor.processEquation`). First
//! comes function dependence: applying a function to an argument that
//! reads `x` marks the equation (`isFunctionDependent`, set by
//! `makePolyTreeFromFunction` while the normal form is built), and
//! `y = <rhs in x>` then makes a function — as an `f(x) = ...` line does —
//! however polynomial the body of the function expands to: `y = h(x)`
//! with `h(x) = x^2` is a function, not a parabola. A call with a
//! constant argument leaves a plain equation (`y = h(1) x` is a line),
//! and so does every other function-dependent equation, whose implicit
//! curve of degree 1 or 2 GeoGebra still shows as a line or a conic
//! (`h(x) = y` with `h(x) = 2x` is the line `y = 2x`).
//!
//! The degree of the normal form makes of the rest:
//!
//! - degree 0 or 1: a line with the raw coefficients `(coeff(x), coeff(y),
//!   constant)` of the normal form (`GeoLine(a, b, c)`), however small they
//!   are: `0x + 0y = 1` is the undefined line `(0, 0, -1)`;
//! - degree 2: a conic with the coefficients `a x^2 + b xy + c y^2 + dx +
//!   ey + f = 0` (`GeoConic(coeffs)`);
//! - higher-degree polynomials are implicit curves, except that the
//!   explicit graph form `y = <rhs in x>` makes a function. Equations
//!   with a dynamic exponent can change kinds when recomputed.
//! - scalar equations with variable divisors, non-polynomial powers or
//!   unary functions can retain the live difference of the two sides.
//!
//! The line or conic is dependent when a coefficient reads an object, as
//! `AlgoDependentLine` and `AlgoDependentConic` are: the construction
//! keeps one expression entry per coefficient (three for a line, six for a
//! conic) in its equation table (see [`kernel::EquationDef`]), recomputes
//! them when an object changes and classifies the conic again.

pub(crate) mod implicit;

use super::parse;
use super::{
    children, eval, math, shift_children, types, Bin, CallOp, Elem, Entry, ListOp, Lit, Node, Raw,
    Slot, Ty, Un, NONE,
};
use crate::algo;
use crate::algo::conic_nd::ConicData;
use crate::kernel::{
    Construction, Def, EquationDef, EquationForm, EquationRecord, Error, Id, Kind, Value,
};
use crate::tol::STANDARD_PRECISION;

/// `Polynomial.MAX_ALLOWED_DEGREE`: the largest exponent of a polynomial
/// equation; a larger one, like a non-integer or a negative exponent,
/// makes the equation no polynomial.
const MAX_ALLOWED_DEGREE: f64 = 300.0;

/// Upper bound on the terms one expansion may hold, so that a long product
/// cannot grow without end. Checked on the merged terms: the product of two
/// merged polynomials holds many more terms before `simplify` merges them
/// (squaring a 129-term binomial power makes 16 641 raw terms that merge to
/// 257), so the bound on the raw product is [`MAX_PRODUCT_TERMS`] instead.
const MAX_TERMS: usize = 4096;

/// Upper bound on the raw terms one multiplication may build before they
/// are merged: a memory bound only, sized so every dense univariate
/// expansion up to `MAX_ALLOWED_DEGREE` stays inside it.
const MAX_PRODUCT_TERMS: usize = 1_000_000;

/// The memo of one run of number evaluations over a builder's arena: the
/// value of a subtree by its node index, shared by every tree that reads it.
type NumberMemo = std::collections::HashMap<u32, Option<f64>>;

/// What a node of a builder's arena is while fractions are kept: not looked
/// at yet, reading an object, no number for another reason (the variable,
/// an operation that evaluates no number), or the constant
/// [`Kept::Value`].
#[derive(Clone, Copy, PartialEq)]
enum Kept {
    Unknown,
    Object,
    Other,
    Value(f64),
}

impl Kept {
    fn value(self) -> Option<f64> {
        match self {
            Kept::Value(v) => Some(v),
            _ => None,
        }
    }
}

/// What is known of the nodes of an arena that keeps fractions: the kind
/// of every node reached so far and the depth of every node, so that a
/// shared subtree is looked at once however many trees reference it.
#[derive(Default)]
struct KeptArena {
    kinds: Vec<Kept>,
    depths: Vec<u32>,
}

/// The deepest coefficient tree whose symbolic form is kept. A deeper one
/// belongs to a large expansion: its constants fold from there on, as they
/// do without fractions, because the evaluator reads the trees
/// recursively and a merged sum nests a level per summand.
const MAX_KEPT_DEPTH: u32 = 256;

/// How deep the memoized evaluation of the coefficient trees of one
/// polynomial may recurse: unlike a parsed expression (bounded by
/// [`parse::MAX_NESTING`]), the builder's arena is a DAG whose deepest path
/// is the term chain of one power, bounded by [`MAX_TERMS`] coefficient
/// additions, so a long expansion stays readable while the recursion keeps
/// far under the stack.
const MAX_COEFFICIENT_DEPTH: u32 = 2 * MAX_TERMS as u32;

/// Upper bound on the nodes the bodies of the function calls of one
/// equation may add to the arena, so that nested calls cannot grow without
/// end.
pub(super) const MAX_FUNCTION_NODES: usize = 4096;

/// Upper bound on the nodes that the terms of `Sum` and `Product` add to a
/// tree that needs them one by one.
const MAX_FOLD_NODES: usize = 1 << 16;

/// The terms of a fold up to this many make a chain, as GeoGebra adds them;
/// more of them make a balanced tree, whose depth stays small.
const MAX_FOLD_CHAIN: usize = 64;

/// The work for the polynomial of a `Sum` or `Product`: that of a product of
/// some thousand factors, which would grow with the square of their number.
const MAX_FOLD_EXPANSION: u64 = 1 << 20;

/// Defines `name: lhs = rhs` as the line, conic, function or implicit curve the equation
/// makes, as GeoGebra's algebra processor does. The equation must have one
/// top-level `=`; inequalities are refused.
pub(crate) fn define(c: &mut Construction, name: &str, text: &str) -> Result<Id, String> {
    if let Some(result) = list_equation(c, name, text) {
        return result;
    }
    define_equation(c, name, text)
}

fn define_equation(c: &mut Construction, name: &str, text: &str) -> Result<Id, String> {
    let (lhs_text, rhs_text) = split_equation(text)?;
    if lhs_text.trim() == "X" {
        if let Some(result) = parametric_line(c, Some(name), rhs_text.trim()) {
            return result;
        }
        if let Some(result) = super::parametric_conic::define(c, name, rhs_text.trim()) {
            return result;
        }
        if let Some(id) = crate::script::parametric::equation_curve(c, name, rhs_text.trim()) {
            return Ok(id);
        }
    }
    let lhs = parse::parse_equation_left(c, lhs_text)?;
    let rhs = parse::parse_equation(c, rhs_text)?;
    for (side, parsed) in [("left", &lhs), ("right", &rhs)] {
        if !matches!(parsed.root_operand(c), Ty::Num(_) | Ty::Bool) {
            return Err(format!("the {side} side of the equation must be a number"));
        }
    }
    // one arena for both sides: the right side's nodes follow the left's
    let sides = [lhs.clone(), rhs.clone()];
    let offset = lhs.nodes.len() as u32;
    let mut nodes = lhs.nodes;
    for mut node in rhs.nodes {
        shift_children(&mut node, offset);
        nodes.push(node);
    }
    let mut lits = lhs.lits;
    lits.extend(rhs.lits);
    let rhs_root = rhs.root + offset;
    let mut builder = Builder {
        nodes,
        lits,
        function_nodes: MAX_FUNCTION_NODES,
        function_dependent: false,
        powers: Powers::Classify,
        abort_at: u64::MAX,
        exhausted: false,
        derivative_parameter: None,
        coefficient_locals: None,
        expansion_work: None,
        expansion_spent: false,
        max_degree: u32::MAX,
        keep_fractions: false,
        kept: None,
        command_values: false,
        fold_nodes: MAX_FOLD_NODES,
        fold_numbers: Vec::new(),
    };

    let expanded = build_normal(c, &mut builder, lhs.root, rhs_root);
    // A variable power cannot decide the class before both sides have
    // been visited. A non-polynomial sibling always needs the residual.
    let expanded = match (builder.powers, expanded) {
        (Powers::Deferred, Err(NotPolynomial::Residual)) => Err(NotPolynomial::Residual),
        (Powers::Deferred, _) => Err(NotPolynomial::VariableDegree),
        (_, result) => result,
    };
    let poly = match expanded {
        Ok(poly) => poly,
        Err(why) => {
            let what = match why {
                NotPolynomial::VariableDegree if !is_function_form(lhs_text, rhs.uses_y) => {
                    return implicit::definition(c, name, sides).map_err(|e| e.to_string());
                }
                NotPolynomial::VariableDegree => "unsupported variable exponent",
                NotPolynomial::Residual
                    if !is_function_form(lhs_text, rhs.uses_y)
                        && implicit::supports_residual(&sides) =>
                {
                    return implicit::residual_definition(c, name, sides)
                        .map_err(|e| e.to_string());
                }
                NotPolynomial::Residual | NotPolynomial::ImplicitCurve => {
                    "implicit curves are not supported: write a line or a conic in x and y"
                }
            };
            return function_or_refuse(c, name, lhs_text, rhs_text, rhs.uses_y, what);
        }
    };
    // `processEquation` checks `isFunctionDependent` before the degree: a
    // right side that applies a function to an argument reading `x` keeps
    // `y = <rhs>` a function, however polynomial the body of the function
    // expands to (`y = h(x)` with `h(x) = x^2`). Every other
    // function-dependent equation would be an implicit curve, of which
    // GeoGebra shows the degree 1 and 2 ones as the line and the conic the
    // degree makes below.
    if builder.function_dependent && is_function_form(lhs_text, rhs.uses_y) {
        return super::define_function(c, name, rhs_text.trim(), "x");
    }
    match poly.degree() {
        0 | 1 => {
            let coeffs = coefficients(c, &mut builder, &poly, &[(1, 0), (0, 1), (0, 0)])?;
            add(c, name, false, coeffs, sides, None).map_err(|e| e.to_string())
        }
        2 => {
            let coeffs = coefficients(
                c,
                &mut builder,
                &poly,
                &[(2, 0), (1, 1), (0, 2), (1, 0), (0, 1), (0, 0)],
            )?;
            add(c, name, true, coeffs, sides, None).map_err(|e| e.to_string())
        }
        _ if is_function_form(lhs_text, rhs.uses_y) => {
            super::define_function(c, name, rhs_text.trim(), "x")
        }
        _ => implicit::definition(c, name, sides).map_err(|e| e.to_string()),
    }
}

/// The only name in `source` that no object has: it binds the parameter. A
/// pair of numbers (including labelled ones) still defines a point.
pub(crate) fn free_parameter(c: &Construction, source: &str) -> Option<String> {
    use super::lex::{tokens, Tok};
    let mut parameter = None;
    for token in tokens(source).ok()? {
        let Tok::Name { text, call: false } = token.tok else {
            continue;
        };
        if !crate::script::is_variable(&text)
            || matches!(text.as_str(), "X" | "x" | "y" | "z" | "i" | "e")
            || c.id(&text).is_some()
        {
            continue;
        }
        if parameter.as_ref().is_some_and(|p| p != &text) {
            return None;
        }
        parameter = Some(text);
    }
    parameter
}

/// `VectorArithmetic.computeCoord`: the trees of the two coordinates of a sum
/// of points and multiples of vectors.
pub(super) fn vector_coordinates(
    c: &Construction,
    b: &mut Builder,
    tys: &[Ty],
    i: u32,
) -> Option<[u32; 2]> {
    let vector = |i: u32| tys[i as usize] == Ty::Vec;
    let number = |i: u32| matches!(tys[i as usize], Ty::Num(_));
    match b.node(i) {
        Node::Tuple(x, y) => Some([x, y]),
        Node::Bin(op @ (Bin::Add | Bin::Sub), p, q) if vector(p) && vector(q) => {
            let p = vector_coordinates(c, b, tys, p)?;
            let q = vector_coordinates(c, b, tys, q)?;
            Some([0, 1].map(|k| b.push(Node::Bin(op, p[k], q[k]))))
        }
        Node::Bin(Bin::Mul, p, q) if number(p) && vector(q) => {
            let q = vector_coordinates(c, b, tys, q)?;
            Some(q.map(|q| b.push(Node::Bin(Bin::Mul, p, q))))
        }
        // the reference takes no quotient apart: `v t / 2` makes a curve
        Node::Bin(Bin::Mul, p, q) if vector(p) && number(q) => {
            let p = vector_coordinates(c, b, tys, p)?;
            Some(p.map(|p| b.push(Node::Bin(Bin::Mul, p, q))))
        }
        _ if vector(i) && !b.contains_var(c, i) => {
            Some([Un::X, Un::Y].map(|coordinate| b.push(Node::Un(coordinate, i))))
        }
        _ => None,
    }
}

/// `X = P + t v`: the line keeps the whole right side for its user form.
fn vector_line(
    c: &mut Construction,
    label: Option<&str>,
    rhs: &str,
    parameter: &str,
) -> Option<Result<Id, String>> {
    let side = parse::parse_variable(c, rhs, parameter).ok()?;
    if !side.uses_var || side.tys[side.root as usize] != Ty::Vec {
        return None;
    }
    let mut b = line_builder();
    for (node, lit) in side.nodes.iter().copied().zip(&side.lits) {
        b.push_lit(node, lit.clone());
    }
    let coordinates = vector_coordinates(c, &mut b, &side.tys, side.root)?;
    add_parametric(c, label, b, coordinates, [side.clone(), side], parameter)
}

/// ParametricProcessor.processParametricFunction: X=(x0+dx*s,y0+dy*s)
/// has equation dx*y - dy*x = dx*y0 - x0*dy. Keep the two coordinates
/// for the user form, while the three coefficients read live objects.
pub(crate) fn parametric_line(
    c: &mut Construction,
    label: Option<&str>,
    rhs: &str,
) -> Option<Result<Id, String>> {
    let parameter = free_parameter(c, rhs)?;
    let pair = rhs
        .strip_prefix('(')
        .and_then(|rhs| rhs.strip_suffix(')'))
        .and_then(crate::script::split_arguments);
    let Some([x, y]) = pair.as_deref() else {
        return vector_line(c, label, rhs, &parameter);
    };
    let coordinates = [
        parse::parse_variable(c, x, &parameter).ok()?,
        parse::parse_variable(c, y, &parameter).ok()?,
    ];
    if !coordinates.iter().any(|side| side.uses_var) {
        return None;
    }
    let mut b = line_builder();
    let mut roots = [0; 2];
    for (root, side) in roots.iter_mut().zip(&coordinates) {
        if !matches!(side.tys[side.root as usize], Ty::Num(_)) {
            return None;
        }
        let offset = b.nodes.len() as u32;
        for (mut node, lit) in side.nodes.iter().copied().zip(&side.lits) {
            shift_children(&mut node, offset);
            b.push_lit(node, lit.clone());
        }
        *root = side.root + offset;
    }
    add_parametric(c, label, b, roots, coordinates, &parameter)
}

fn line_builder() -> Builder {
    let mut b = Builder::empty();
    b.powers = Powers::Reject;
    b.max_degree = 1;
    b.limit_expansion(MAX_FUNCTION_NODES as u64);
    b
}

/// Adds the line whose coordinates are the trees `roots` in `b`.
fn add_parametric(
    c: &mut Construction,
    label: Option<&str>,
    mut b: Builder,
    roots: [u32; 2],
    coordinates: [parse::Parsed; 2],
    parameter: &str,
) -> Option<Result<Id, String>> {
    // `getPolyCoeffs` takes no quotient of the parameter apart: `(t / 2, t)`
    // is a curve.
    if roots
        .into_iter()
        .any(|root| super::parametric_conic::degree(c, &mut b, root).is_none_or(|n| n > 1))
    {
        return None;
    }
    let mut affine = |root: u32| {
        let poly = b.expand(c, root).ok()?;
        if poly.degree() > 1 {
            return None;
        }
        let roots = poly.univariate_coefficients(&mut b)?;
        let zero = b.push(Node::Num(0.0));
        Some([
            roots[0].unwrap_or(zero),
            roots.get(1).copied().flatten().unwrap_or(zero),
        ])
    };
    let [x0, dx] = affine(roots[0])?;
    let [y0, dy] = affine(roots[1])?;
    let minus = b.push(Node::Num(-1.0));
    let a = b.multiply(minus, dy);
    let first = b.multiply(dx, y0);
    let second = b.multiply(x0, dy);
    let rhs = b.push(Node::Bin(Bin::Sub, first, second));
    let constant = b.multiply(minus, rhs);
    let poly = Poly(vec![
        Term {
            x: 1,
            y: 0,
            coeff: a,
        },
        Term {
            x: 0,
            y: 1,
            coeff: dx,
        },
        Term {
            x: 0,
            y: 0,
            coeff: constant,
        },
    ]);
    let generated;
    let name = match label {
        Some(name) => name,
        None => {
            generated = (1..)
                .map(|k| format!("eq{k}"))
                .find(|name| c.resolve_label(name).is_none())?;
            &generated
        }
    };
    Some(
        coefficients(c, &mut b, &poly, &[(1, 0), (0, 1), (0, 0)]).and_then(|coeffs| {
            add(c, name, false, coeffs, coordinates, Some(parameter)).map_err(|e| e.to_string())
        }),
    )
}

impl Construction {
    /// Whether a line was entered as a pair of affine parameter expressions.
    pub fn is_parametric_line(&self, id: Id) -> bool {
        matches!(
            self.def(id),
            Def::Equation(EquationDef { conic: false, .. })
        ) && user_side_entry(self, id, true).is_some_and(|e| e.curve_parameter.is_some())
    }

    /// Whether a parametric line was entered as one vector expression.
    pub(crate) fn is_vector_line(&self, id: Id) -> bool {
        self.is_parametric_line(id)
            && user_side_entry(self, id, true).is_some_and(|e| e.tys[e.root as usize] == Ty::Vec)
    }
}

/// `x + y = 1..5` and `1..2 = {sin(x), x}`: an equation of a list makes one
/// equation per element (`Equation.apply` of a `MyList`), kept as a list.
/// `None` when neither side is a list.
fn list_equation(c: &mut Construction, name: &str, text: &str) -> Option<Result<Id, String>> {
    let (left, right) = split_equation(text).ok()?;
    let left_elements = side_elements(left);
    let right_elements = side_elements(right);
    if left_elements.is_none() && right_elements.is_none() {
        return None;
    }
    Some(define_equation_list(
        c,
        name,
        left,
        right,
        left_elements,
        right_elements,
    ))
}

fn define_equation_list(
    c: &mut Construction,
    name: &str,
    left: &str,
    right: &str,
    left_elements: Option<Vec<String>>,
    right_elements: Option<Vec<String>>,
) -> Result<Id, String> {
    let pairs: Vec<(String, String)> = match (left_elements, right_elements) {
        (Some(left), Some(right)) => {
            // two lists of another length leave the result undefined
            // (`GeoList` of the unequal `MyList`s)
            if left.len() != right.len() {
                return undefined_list(c, name);
            }
            left.into_iter().zip(right).collect()
        }
        (Some(left), None) => left
            .into_iter()
            .map(|element| (element, right.to_owned()))
            .collect(),
        (None, Some(right)) => right
            .into_iter()
            .map(|element| (left.to_owned(), element))
            .collect(),
        (None, None) => unreachable!("one side is a list"),
    };
    let start = c.checkpoint();
    let result = (|| {
        let mut elements = Vec::with_capacity(pairs.len());
        for (left, right) in &pairs {
            elements.push(define_element(c, &format!("{left} = {right}"))?);
        }
        list_of(c, name, &elements)
    })();
    if result.is_ok() {
        return result;
    }
    // no list could be made: the equation is read as one equation
    c.discard_since(start);
    define_equation(c, name, &format!("{left} = {right}"))
}

/// One element of a list of equations. It keeps its class even when it is
/// undefined: an equation that is no polynomial is the implicit curve of
/// its sides (`AlgoDependentEquation`).
fn define_element(c: &mut Construction, text: &str) -> Result<Id, String> {
    let label = format!("\0eq{}", c.len());
    match define(c, &label, text) {
        Ok(id) => Ok(id),
        Err(error) => {
            let Ok((left, right)) = split_equation(text) else {
                return Err(error);
            };
            let left = parse::parse_equation_left(c, left)?;
            let right = parse::parse_equation(c, right)?;
            implicit::definition(c, &label, [left, right]).map_err(|e| e.to_string())
        }
    }
}

pub(crate) fn is_range_side(text: &str) -> bool {
    text.contains("..") && side_elements(text).is_some()
}

/// The elements of a list side: a range of whole numbers (`1..5`) or a brace
/// literal. `None` for any other expression.
fn side_elements(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    if let Some((from, to)) = text.split_once("..") {
        let from = super::lex::plain_number(from.trim())?;
        let to = super::lex::plain_number(to.trim())?;
        if !math::is_integer(from) || !math::is_integer(to) {
            return None;
        }
        let (from, to) = (from as i64, to as i64);
        let step = if to >= from { 1 } else { -1 };
        let mut elements = Vec::new();
        let mut value = from;
        loop {
            elements.push(value.to_string());
            if value == to {
                break;
            }
            value += step;
            if elements.len() > 1000 {
                return None;
            }
        }
        return Some(elements);
    }
    let inner = text.strip_prefix('{')?.strip_suffix('}')?;
    if inner.trim().is_empty() {
        return Some(Vec::new());
    }
    let mut elements = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, ch) in inner.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                elements.push(inner[start..i].trim().to_owned());
                start = i + 1;
            }
            _ => {}
        }
    }
    elements.push(inner[start..].trim().to_owned());
    Some(elements)
}

/// The list of the objects `elements`, as a list expression holds them.
fn list_of(c: &mut Construction, name: &str, elements: &[Id]) -> Result<Id, String> {
    let len = elements.len();
    let mut nodes = Vec::with_capacity(len + 1);
    for &id in elements {
        nodes.push(Node::ItemObject(id));
    }
    nodes.push(Node::List(0, len as u32));
    let lits = vec![Lit::default(); nodes.len()];
    let root = nodes.len() as u32 - 1;
    let parsed =
        super::reparse(c, Kind::List, &nodes, &lits, root).ok_or("cannot list the elements")?;
    super::add(c, name, parsed, Kind::List)
}

/// A list the equation could not make: defined nowhere (`?`).
fn undefined_list(c: &mut Construction, name: &str) -> Result<Id, String> {
    let parsed = parse::parse(c, "NaN")?;
    super::add(c, name, parsed, Kind::List)
}

/// A line or conic used as a temporary argument in a saved presentation.
/// Use the ordinary equation normal form, without defining an object
/// or accepting residual curves and inequalities.
pub(super) fn presentation_geometry(
    c: &Construction,
    text: &str,
    evaluate: bool,
) -> Option<(Vec<Id>, Value, Option<ConicData>)> {
    let (lhs, rhs) = split_equation(text).ok()?;
    let mut b = Builder::empty();
    b.max_degree = 2;
    b.abort_at = super::eval::work_deadline();
    let mut inputs = Vec::new();
    let mut side = |parsed: parse::Parsed| {
        if !matches!(parsed.root_operand(c), super::Ty::Num(_))
            || !parsed
                .nodes
                .iter()
                .all(|node| super::arithmetic_node(node) || matches!(node, Node::Var | Node::VarY))
            || !super::eval::reserve_work(parsed.nodes.len() as u64)
        {
            return None;
        }
        for &id in &parsed.parents {
            if !inputs.contains(&id) {
                inputs.push(id);
            }
        }
        Some(b.append_tree(&Entry::new(c, parsed, false)))
    };
    let left = side(parse::parse_equation_left(c, lhs).ok()?)?;
    let right = side(parse::parse_equation(c, rhs).ok()?)?;
    let limit = super::eval::work_deadline()
        .saturating_sub(super::work_done())
        .min(super::MAX_PRESENTATION_WORK);
    b.limit_expansion(limit);
    let poly = build_normal(c, &mut b, left, right).ok()?;
    if poly.degree() > 2 || !super::eval::reserve_work(limit - b.expansion_left()) {
        return None;
    }
    let conic = poly.degree() == 2;
    if !evaluate {
        return Some((inputs, Value::Undefined, conic.then(ConicData::new)));
    }
    let mut values = [0.; 6];
    let vars = [(2, 0), (1, 1), (0, 2), (1, 0), (0, 1), (0, 0)];
    let start = if conic { 0 } else { 3 };
    let parsed = coefficients(c, &mut b, &poly, &vars[start..]).ok()?;
    for (out, coefficient) in values[start..].iter_mut().zip(parsed) {
        *out = super::presentation_value(c, &Entry::new(c, coefficient, false))?;
    }
    if conic {
        let mut record = ConicData::new();
        record.continuous = c.continuous();
        set_conic(&mut record, &values);
        let value = algo::general_conic::value(Kind::Conic, &record);
        Some((inputs, value, Some(record)))
    } else {
        Some((inputs, line_value(&values[start..]), None))
    }
}

/// The normal form `lhs - rhs` of both sides, expanded, or why either side
/// is no polynomial in `x` and `y`. GeoGebra negates the right side and
/// adds the left one to it, which fixes the order of the terms.
fn build_normal(
    c: &Construction,
    b: &mut Builder,
    lhs: u32,
    rhs: u32,
) -> Result<Poly, NotPolynomial> {
    let left = b.expand(c, lhs)?;
    let right = b.expand(c, rhs)?;
    let mut normal = right.negated(b)?;
    normal.add(&left, b)?;
    Ok(normal)
}

/// `functionOrImplicitPoly`: whether the equation is the implicit function
/// form `y = <rhs>` whose right side reads no `y`, the form that makes a
/// function.
fn is_function_form(lhs_text: &str, rhs_uses_y: bool) -> bool {
    lone_coordinate(lhs_text) == Some("y") && !rhs_uses_y
}

/// The coordinate a side consists of: `y` for `y` and `(y)`.
pub(crate) fn lone_coordinate(side: &str) -> Option<&str> {
    let mut side = side.trim();
    while let Some(inner) = side.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        side = inner.trim();
    }
    matches!(side, "x" | "y").then_some(side)
}

/// What stands beside a lone coordinate.
pub(crate) enum Beside {
    /// A side of an equation, `true` when it reads `y`.
    Side(bool),
    /// A point, a list, a text or an object: no side of an equation.
    Value,
}

/// Reads the side of an equation beside a lone coordinate. `None` when it
/// cannot be read.
pub(crate) fn beside_coordinate(c: &Construction, text: &str) -> Option<Beside> {
    // a list stays one even when its elements read `x` (`y = {x, 2x}`)
    if side_elements(text).is_some() {
        return Some(Beside::Value);
    }
    let side = parse::parse_equation(c, text).ok()?;
    let number = matches!(side.root_operand(c), Ty::Num(_) | Ty::Bool | Ty::Function);
    Some(if number || side.uses_var || side.uses_y {
        Beside::Side(side.uses_y)
    } else {
        Beside::Value
    })
}

/// Non-polynomial equations of the form `y = <rhs in x>` make functions.
fn function_or_refuse(
    c: &mut Construction,
    name: &str,
    lhs_text: &str,
    rhs_text: &str,
    rhs_uses_y: bool,
    what: &str,
) -> Result<Id, String> {
    if is_function_form(lhs_text, rhs_uses_y) {
        return super::define_function(c, name, rhs_text.trim(), "x");
    }
    Err(what.into())
}

/// The coefficient trees of the monomials `vars` of the polynomial
/// (`Polynomial.getCoefficient` sums the terms of one monomial), one
/// expression per coefficient.
pub(super) fn coefficients(
    c: &Construction,
    builder: &mut Builder,
    poly: &Poly,
    vars: &[(u32, u32)],
) -> Result<Vec<parse::Parsed>, String> {
    vars.iter()
        .map(|&v| poly.coefficient(c, builder, v))
        .collect()
}

/// Splits `lhs = rhs` at the one `=` between them: the top-level `=` that
/// is not part of `==`, `!=`, `<=` or `>=` and sits outside every bracket.
pub(crate) fn split_equation(text: &str) -> Result<(&str, &str), String> {
    let (split, ordered) = equation_separator(text)?;
    match split {
        Some(i) => Ok((&text[..i], &text[i + 1..])),
        None if ordered => Err("inequalities are not supported".into()),
        None => Err("expected an equation `lhs = rhs`".into()),
    }
}

/// Whether a definition has a standalone top-level equals sign.
pub(crate) fn has_equation_separator(text: &str) -> bool {
    !matches!(equation_separator(text), Ok((None, _)))
}

fn equation_separator(text: &str) -> Result<(Option<usize>, bool), String> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut split = None;
    let mut ordered = false;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'=' if depth == 0 => {
                let before = i.checked_sub(1).and_then(|j| bytes.get(j));
                let part_of_comparison = matches!(before, Some(b'=' | b'<' | b'>' | b'!'))
                    || matches!(bytes.get(i + 1), Some(b'='));
                if part_of_comparison {
                    continue;
                }
                if split.is_some() {
                    return Err("an equation may have only one `=`".into());
                }
                split = Some(i);
            }
            b'<' | b'>' if depth == 0 => ordered = true,
            _ => {}
        }
    }
    Ok((split, ordered))
}

// The polynomial expansion.

/// One monomial: the degrees of `x` and `y` and the root of its
/// coefficient tree, an index into the builder's arena.
#[derive(Clone, Copy)]
pub(crate) struct Term {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) coeff: u32,
}

/// A polynomial in `x` and `y`: GeoGebra's `Polynomial`, as its list of
/// terms in the order the operations produced them. Always simplified:
/// every operation ends in [`Poly::simplify`], which leaves no two terms
/// of one monomial and no term of a constant zero coefficient.
#[derive(Clone)]
pub(crate) struct Poly(Vec<Term>);

/// Why an expression is no polynomial in `x` and `y`.
pub(crate) enum NotPolynomial {
    /// A valid scalar operation on a coordinate cannot be represented by coefficients.
    Residual,
    /// Unsupported input or a polynomial expansion limit.
    ImplicitCurve,
    /// An exponent reads an object (`x^n`): GeoGebra makes an implicit
    /// polynomial of its value, which this kernel does not have.
    VariableDegree,
}

#[derive(Clone, Copy)]
enum Powers {
    /// Expand with the live exponent for a polynomial or calculus command.
    Evaluate,
    /// Parametric line extraction requires a fixed degree.
    Reject,
    /// First pass over a typed equation, before computing its current kind.
    Classify,
    /// The first pass encountered an exponent that reads an object.
    Deferred,
}

/// The merged arena of the two sides of an equation, which the coefficient
/// trees of its terms are built in.
pub(crate) struct Builder {
    pub(crate) nodes: Vec<Node>,
    lits: Vec<Lit>,
    /// How many more nodes the bodies of function calls may add (see
    /// [`MAX_FUNCTION_NODES`]).
    function_nodes: usize,
    /// Whether the expansion applied a function to an argument that reads
    /// `x` or `y` (`Equation.isFunctionDependent`, set by
    /// `makePolyTreeFromFunction`): such an equation is no plain line or
    /// conic, however polynomial its normal form is.
    function_dependent: bool,
    powers: Powers,
    /// Where the work meter ends for the tree this builder grows: a walk
    /// that charges past it stops building (`u64::MAX` never stops). The
    /// no-CAS rules set it so that one pass of `rule_derivative` cannot
    /// build a tree far past the budget before the next pass is checked.
    pub(crate) abort_at: u64,
    pub(crate) exhausted: bool,
    /// The local parameter selected by a partial derivative.
    pub(crate) derivative_parameter: Option<u32>,
    expansion_work: Option<u64>,
    /// Whether an expansion stopped because `expansion_work` ran out,
    /// rather than at a nonpolynomial operation.
    expansion_spent: bool,
    max_degree: u32,
    coefficient_locals: Option<[f64; 9]>,
    /// Whether the coefficient trees keep the form GeoGebra's symbolic
    /// polynomial gives them (`keepFraction`): constants do not fold into
    /// one number, so a coefficient can still be read as a fraction (see
    /// `algo::calculus::poly_function_tree`).
    keep_fractions: bool,
    /// What is known of the nodes while fractions are kept
    /// ([`KeptArena`]): the arena is a DAG, and `isConstant` of a shared
    /// subtree would otherwise walk it once per reference.
    kept: Option<KeptArena>,
    /// Whether a command has a value as a number: in the function that a
    /// calculus command reads, not in the fraction of a number.
    command_values: bool,
    /// How many more nodes the terms of folds may add
    /// ([`MAX_FOLD_NODES`]).
    fold_nodes: usize,
    /// The numbers that stand for the variable of a fold, in ascending
    /// order: GeoGebra computes with them but does not take them for typed
    /// constants.
    fold_numbers: Vec<u32>,
}

impl Builder {
    pub(crate) fn push(&mut self, node: Node) -> u32 {
        self.nodes.push(node);
        self.lits.push(Lit::default());
        if let Some(kept) = &mut self.kept {
            let depth = 1 + children(&node)
                .map(|child| kept.depths[child as usize])
                .max()
                .unwrap_or(0);
            kept.kinds.push(Kept::Unknown);
            kept.depths.push(depth);
            if depth > MAX_KEPT_DEPTH {
                self.keep_fractions = false;
            }
        }
        (self.nodes.len() - 1) as u32
    }

    pub(crate) fn node(&self, i: u32) -> Node {
        self.nodes[i as usize]
    }

    pub(crate) fn lit(&self, i: u32) -> &Lit {
        &self.lits[i as usize]
    }

    pub(crate) fn push_lit(&mut self, node: Node, lit: Lit) -> u32 {
        let i = self.push(node);
        self.lits[i as usize] = lit;
        i
    }

    /// Append a coordinate tree after charging its nodes in the caller.
    pub(crate) fn append_tree(&mut self, entry: &Entry) -> u32 {
        let offset = self.nodes.len() as u32;
        self.nodes
            .extend(entry.nodes.iter().copied().map(|mut node| {
                shift_children(&mut node, offset);
                node
            }));
        self.lits.extend_from_slice(&entry.lits);
        self.kept_depths_from(offset as usize);
        offset + entry.root
    }

    /// The depth of the nodes from `first` on, whose children all come
    /// before them in the arena.
    fn kept_depths_from(&mut self, first: usize) {
        if let Some(kept) = &mut self.kept {
            kept.kinds.resize(self.nodes.len(), Kept::Unknown);
            kept.depths.resize(first, 0);
            for node in self.nodes.iter().skip(first) {
                let depth = 1 + children(node)
                    .map(|child| kept.depths[child as usize])
                    .max()
                    .unwrap_or(0);
                kept.depths.push(depth);
            }
        }
    }

    /// A builder over the whole tree of the function `e`, which the
    /// calculus commands expand (see `algo::calculus`).
    pub(crate) fn function(e: &super::Entry) -> Self {
        Builder {
            nodes: e.nodes.clone(),
            lits: e.lits.clone(),
            function_nodes: MAX_FUNCTION_NODES,
            function_dependent: false,
            powers: Powers::Evaluate,
            abort_at: u64::MAX,
            exhausted: false,
            derivative_parameter: None,
            expansion_work: None,
            expansion_spent: false,
            max_degree: u32::MAX,
            coefficient_locals: None,
            keep_fractions: false,
            kept: None,
            command_values: e.vars != 0,
            fold_nodes: MAX_FOLD_NODES,
            fold_numbers: Vec::new(),
        }
    }

    /// An empty builder, for a tree the calculus commands build from
    /// numbers alone (see `algo::calculus`).
    pub(crate) fn empty() -> Self {
        Builder {
            nodes: Vec::new(),
            lits: Vec::new(),
            function_nodes: MAX_FUNCTION_NODES,
            function_dependent: false,
            powers: Powers::Evaluate,
            abort_at: u64::MAX,
            exhausted: false,
            derivative_parameter: None,
            expansion_work: None,
            expansion_spent: false,
            max_degree: u32::MAX,
            coefficient_locals: None,
            keep_fractions: false,
            kept: None,
            command_values: false,
            fold_nodes: MAX_FOLD_NODES,
            fold_numbers: Vec::new(),
        }
    }

    /// The trees of `side`, whose indices they keep.
    pub(super) fn of_sides(side: &parse::Parsed) -> Self {
        let mut b = Self::empty();
        for (node, lit) in side.nodes.iter().copied().zip(&side.lits) {
            b.push_lit(node, lit.clone());
        }
        b.powers = Powers::Reject;
        b.limit_expansion(MAX_FUNCTION_NODES as u64);
        b
    }

    /// The normal form of the equation of two trees.
    pub(super) fn normal(
        &mut self,
        c: &Construction,
        [left, right]: [u32; 2],
    ) -> Result<Poly, NotPolynomial> {
        build_normal(c, self, left, right)
    }

    pub(crate) fn limit_expansion(&mut self, work: u64) {
        self.expansion_work = Some(work);
    }

    fn charge_expansion(&mut self, units: u64) -> Result<(), NotPolynomial> {
        if let Some(left) = &mut self.expansion_work {
            let Some(rest) = left.checked_sub(units) else {
                self.expansion_spent = true;
                return Err(NotPolynomial::ImplicitCurve);
            };
            *left = rest;
        }
        Ok(())
    }

    /// What is left of the work of [`Self::limit_expansion`].
    pub(crate) fn expansion_left(&self) -> u64 {
        self.expansion_work.unwrap_or(u64::MAX)
    }

    /// Whether a failed expansion ran out of its work allowance.
    pub(crate) fn expansion_spent(&self) -> bool {
        self.expansion_spent
    }

    fn coefficient_local(&self, index: u32) -> Option<f64> {
        self.coefficient_locals
            .as_ref()?
            .get((u32::MAX - index) as usize)
            .copied()
    }

    /// `ExpressionNode.makePolynomialTree` of the subtree at `i`, with the
    /// operations of `Polynomial.apply` and `Term` on the coefficients.
    pub(crate) fn expand(&mut self, c: &Construction, i: u32) -> Result<Poly, NotPolynomial> {
        self.charge_expansion(1)?;
        match self.node(i) {
            Node::Var => Ok(Poly(vec![Term {
                x: 1,
                y: 0,
                coeff: self.push(Node::Num(1.0)),
            }])),
            Node::VarY => Ok(Poly(vec![Term {
                x: 0,
                y: 1,
                coeff: self.push(Node::Num(1.0)),
            }])),
            Node::Bin(Bin::Add, a, b) => {
                let mut p = self.expand(c, a)?;
                let q = self.expand(c, b)?;
                p.add(&q, self)?;
                Ok(p)
            }
            Node::Bin(Bin::Sub, a, b) => {
                let mut p = self.expand(c, a)?;
                let q = self.expand(c, b)?;
                p.sub(&q, self)?;
                Ok(p)
            }
            Node::Bin(Bin::Mul, a, b) => {
                let mut p = self.expand(c, a)?;
                let q = self.expand(c, b)?;
                p.mul(&q, self)?;
                Ok(p)
            }
            Node::Bin(Bin::Div, a, b) => {
                let mut p = self.expand(c, a)?;
                let q = self.expand(c, b)?;
                if q.degree() != 0 {
                    // `Polynomial.apply`: dividing by a variable makes the
                    // equation no polynomial
                    return Err(NotPolynomial::Residual);
                }
                let divisor = q.constant();
                p.apply_coefficients(self, |b, coeff| b.divide(coeff, divisor))?;
                Ok(p)
            }
            Node::Bin(Bin::Pow | Bin::RootPow, base, exponent) => self.power(c, base, exponent),
            Node::Apply(f, arg) => {
                // `makePolyTreeFromFunction`: a call whose argument reads
                // `x` or `y` is the body of the function, its variable
                // replaced by the argument, and the equation becomes
                // function dependent (`setFunctionDependent`); any other
                // call is one constant coefficient, like the operations
                // below
                if self.contains_var(c, arg) {
                    self.function_dependent = true;
                    let body = self.inline_function(c, f, arg)?;
                    self.expand(c, body)
                } else {
                    Ok(Poly(vec![Term {
                        x: 0,
                        y: 0,
                        coeff: i,
                    }]))
                }
            }
            Node::Apply2(f, x, y) if self.contains_var(c, x) || self.contains_var(c, y) => {
                self.function_dependent = true;
                let body = self.inline_plane_function(c, f, x, y)?;
                self.expand(c, body)
            }
            Node::ApplyN(f, first, len) if self.contains_var(c, i) => {
                self.function_dependent = true;
                let body = self.inline_full_call(c, f, first, len)?;
                self.expand(c, body)
            }
            Node::Un(..) if self.contains_var(c, i) => Err(NotPolynomial::Residual),
            // anything else is one constant coefficient, as
            // `makePolynomialTree` wraps a non-polynomial operation in one
            // term; a variable inside it makes the equation no polynomial
            // The terms of a range fold, and thus the coefficients and
            // degree, can change on each edit. Retain the original sides
            // and unroll the range under the normal expansion allowance
            // during update, before substituting function parameters.
            Node::Call(CallOp::SumFold | CallOp::Fold, _, 4)
                if matches!(self.powers, Powers::Classify | Powers::Deferred)
                    && self.contains_var(c, i)
                    && !self.draws_numbers(i) =>
            {
                Err(NotPolynomial::VariableDegree)
            }
            Node::Call(..) | Node::ListOp(..)
                if matches!(self.powers, Powers::Evaluate)
                    && self.is_function_fold(c, i)
                    && !self.draws_numbers(i) =>
            {
                self.expansion_work.get_or_insert(MAX_FOLD_EXPANSION);
                let terms = self.unroll_fold(c, i).ok_or(NotPolynomial::ImplicitCurve)?;
                self.expand(c, terms)
            }
            _ if self.contains_var(c, i) => Err(NotPolynomial::ImplicitCurve),
            _ => Ok(Poly(vec![Term {
                x: 0,
                y: 0,
                coeff: i,
            }])),
        }
    }

    /// Whether the node is a `Sum` or `Product` over a range whose terms
    /// read the variable, or the `Sum` of a list of functions.
    pub(crate) fn is_function_fold(&self, c: &Construction, i: u32) -> bool {
        match self.node(i) {
            Node::Call(CallOp::Fold | CallOp::SumFold, ..) => self.contains_var(c, i),
            Node::ListOp(ListOp::Sum | ListOp::Product, list, _) => {
                self.function_list(c, list).is_some()
            }
            _ => false,
        }
    }

    fn function_list<'c>(&self, c: &'c Construction, list: u32) -> Option<&'c [Slot]> {
        let Node::Obj(id) = self.node(list) else {
            return None;
        };
        let slots = super::list_slots(c, id)?;
        (slots.first()?.kind == Kind::Function || super::mixed_function_items(c, id))
            .then_some(slots)
    }

    /// The tree of the terms of [`Self::is_function_fold`], one by one:
    /// `AlgoFoldFunctions` and `AlgoFoldExpression` make such a function of
    /// them, which the derivative and the polynomials read. `None` for
    /// bounds without a value and for more terms than [`MAX_FOLD_NODES`]
    /// hold.
    pub(crate) fn unroll_fold(&mut self, c: &Construction, i: u32) -> Option<u32> {
        let mut terms = Vec::new();
        let mut join = Bin::Add;
        match self.node(i) {
            Node::Call(op @ (CallOp::Fold | CallOp::SumFold), first, 4) => {
                if op == CallOp::Fold {
                    join = Bin::Mul;
                }
                let (Node::Item(body), Node::Local(variable, _)) =
                    (self.node(first), self.node(first + 1))
                else {
                    return None;
                };
                let from = self.evaluated(c, first + 2)?;
                let to = self.evaluated(c, first + 3)?;
                for value in eval::fold_values(from, to)? {
                    terms.push(self.fold_term(body, variable, value, 0)?);
                }
            }
            Node::ListOp(op @ (ListOp::Sum | ListOp::Product), list, limit) => {
                if op == ListOp::Product {
                    join = Bin::Mul;
                }
                let slots = self.function_list(c, list)?;
                let count = match limit {
                    NONE => slots.len(),
                    limit => usize::try_from(self.evaluated(c, limit)? as i32).ok()?,
                };
                for slot in slots.get(..count)? {
                    terms.push(match slot.object_id() {
                        _ if slot.numeric_cell().is_some() => {
                            self.charge_fold_node()?;
                            self.push(Node::Num(slot.numeric_cell()?))
                        }
                        Some(function) => {
                            self.charge_fold_node()?;
                            let x = self.push(Node::Var);
                            self.push(Node::Apply(function, x))
                        }
                        None => {
                            let tree = slot.function_tree()?;
                            for _ in &tree.nodes {
                                self.charge_fold_node()?;
                            }
                            self.append_tree(tree)
                        }
                    });
                }
            }
            _ => return None,
        }
        while terms.len() > MAX_FOLD_CHAIN {
            terms = terms
                .chunks(2)
                .map(|pair| match *pair {
                    [a, b] => self.push(Node::Bin(join, a, b)),
                    _ => pair[0],
                })
                .collect();
        }
        terms
            .into_iter()
            .reduce(|sum, term| self.push(Node::Bin(join, sum, term)))
    }

    fn charge_fold_node(&mut self) -> Option<()> {
        // Stop before allocating a partial term tree. The enclosing
        // evaluation can have less work left than this expansion.
        self.exhausted |= self.fold_nodes == 0
            || super::work_done() >= self.abort_at
            || !super::eval::reserve_work(1);
        if self.exhausted {
            return None;
        }
        self.fold_nodes -= 1;
        Some(())
    }

    /// The value of a number of a fold: a bound or a count.
    fn evaluated(&self, c: &Construction, i: u32) -> Option<f64> {
        let i = match self.node(i) {
            Node::Item(number) => number,
            _ => i,
        };
        self.number_value(c, i)
    }

    /// The tree `i` with `value` for the variable of the fold.
    fn fold_term(&mut self, i: u32, variable: u32, value: f64, depth: u32) -> Option<u32> {
        if depth > super::MAX_DEPTH {
            return None;
        }
        self.charge_fold_node()?;
        let node = self.node(i);
        if matches!(node, Node::Local(index, _) if index == variable) {
            let number = self.push(Node::Num(value));
            self.fold_numbers.push(number);
            return Some(number);
        }
        let lit = self.lits[i as usize].clone();
        let node = self.with_children(
            node,
            &|b: &Self, slot| b.node(slot),
            &mut |b: &mut Self, child| b.fold_term(child, variable, value, depth + 1).ok_or(()),
        );
        Some(self.push_lit(node.ok()?, lit))
    }

    /// Whether the subtree at `i` holds a value of the variable of a fold.
    pub(crate) fn is_fold_number(&self, i: u32) -> bool {
        self.fold_numbers.binary_search(&i).is_ok()
    }

    /// `node` with the children that `copy` makes of its own. The slots of
    /// a list or a command, which `slot` reads, follow each other in the
    /// copy too.
    pub(crate) fn with_children<E>(
        &mut self,
        mut node: Node,
        slot: &dyn Fn(&Self, u32) -> Node,
        copy: &mut dyn FnMut(&mut Self, u32) -> Result<u32, E>,
    ) -> Result<Node, E> {
        if let Node::List(first, len)
        | Node::CellRange(first, len, _)
        | Node::TextCmd(_, first, len)
        | Node::ApplyN(_, first, len)
        | Node::Call(_, first, len) = &mut node
        {
            let mut slots = Vec::with_capacity(*len as usize);
            for i in *first..first.saturating_add(*len) {
                let inner = slot(self, i);
                slots.push(self.with_children(inner, slot, copy)?);
            }
            *first = self.nodes.len() as u32;
            for slot in slots {
                self.push(slot);
            }
            return Ok(node);
        }
        let mut copies = Vec::new();
        for child in children(&node) {
            copies.push((child, copy(self, child)?));
        }
        super::map_children(&mut node, |child| {
            copies
                .iter()
                .find(|(old, _)| *old == child)
                .map_or(child, |(_, new)| *new)
        });
        Ok(node)
    }

    /// The body of the function `f`, copied into this arena with its
    /// variable replaced by `arg`: `h(x) = 2x` in `f: h(x) = y` gives the
    /// line `y = 2x`.
    pub(crate) fn inline_function(
        &mut self,
        c: &Construction,
        f: Id,
        arg: u32,
    ) -> Result<u32, NotPolynomial> {
        if super::evaluatable::is_evaluatable(c.kind(f)) {
            return Ok(match super::evaluatable::typed_body(c, f) {
                Some(body) => self.copy_body(body, body.root, &[arg], 0)?,
                None => super::evaluatable::tree(c, f, arg, |node| self.push(node)),
            });
        }
        let body = match (super::function_object_entry(c, f), c.value(f)) {
            (Some(body), Value::Function) => body,
            _ => return Err(NotPolynomial::ImplicitCurve),
        };
        let root = body.root;
        self.copy_body(body, root, &[arg], 0)
    }

    /// [`Self::inline_function`] for a function of two variables.
    pub(crate) fn inline_plane_function(
        &mut self,
        c: &Construction,
        f: Id,
        x: u32,
        y: u32,
    ) -> Result<u32, NotPolynomial> {
        self.inline_system(c, f, &[x, y])
    }

    /// ApplyN stores a run of Item references. Substitute their roots
    /// simultaneously so that one actual argument never captures another.
    pub(crate) fn inline_full_call(
        &mut self,
        c: &Construction,
        f: Id,
        first: u32,
        len: u32,
    ) -> Result<u32, NotPolynomial> {
        if !(3..=17).contains(&len) {
            return Err(NotPolynomial::ImplicitCurve);
        }
        self.charge_expansion(u64::from(len))?;
        let mut args = [0; 17];
        let args = &mut args[..len as usize];
        for (root, slot) in args.iter_mut().zip(first..first + len) {
            let Node::Item(i) = self.node(slot) else {
                return Err(NotPolynomial::ImplicitCurve);
            };
            *root = i;
        }
        self.inline_system(c, f, args)
    }

    fn inline_system(
        &mut self,
        c: &Construction,
        f: Id,
        args: &[u32],
    ) -> Result<u32, NotPolynomial> {
        let body = super::function_object_entry(c, f)
            .filter(|_| c.value(f) == Value::FunctionNVar)
            .ok_or(NotPolynomial::ImplicitCurve)?;
        let Node::SystemFunction(arity, root) = body.nodes[body.root as usize] else {
            return Err(NotPolynomial::ImplicitCurve);
        };
        if usize::from(arity) != args.len() {
            return Err(NotPolynomial::ImplicitCurve);
        }
        self.copy_body(body, root, args, 0)
    }

    /// One node of that body at `i`, its children copied the same way.
    fn copy_body(
        &mut self,
        body: &Entry,
        i: u32,
        args: &[u32],
        depth: u32,
    ) -> Result<u32, NotPolynomial> {
        if depth > parse::MAX_NESTING || self.function_nodes == 0 {
            return Err(NotPolynomial::ImplicitCurve);
        }
        self.function_nodes -= 1;
        let shift = if args.len() == 1 {
            0
        } else {
            args.len() as u32
        };
        let node = match body.nodes[i as usize] {
            Node::Var => return Ok(args[0]),
            Node::VarY if shift != 0 => return Ok(args[1]),
            Node::Local(k, _) if k < shift => return Ok(args[k as usize]),
            Node::Local(k, element) => Node::Local(k - shift, element),
            node => node,
        };
        // the members of a list of functions read the variable unseen
        if matches!(node, Node::ListOp(ListOp::Sum | ListOp::Product, list, _)
            if body.tys[list as usize] == Ty::List(Elem::Function))
        {
            return Err(NotPolynomial::ImplicitCurve);
        }
        let deeper = depth + 1;
        let node = self.with_children(
            node,
            &|_, slot| match body.nodes[slot as usize] {
                Node::Local(depth, element) if depth >= shift => {
                    Node::Local(depth - shift, element)
                }
                node => node,
            },
            &mut |b: &mut Self, child| b.copy_body(body, child, args, deeper),
        )?;
        let copy = self.push(node);
        self.lits[copy as usize] = body.lits[i as usize].clone();
        Ok(copy)
    }

    /// `Polynomial.apply(POWER, ...)`: the exponent must be a constant
    /// integer in `[0, MAX_ALLOWED_DEGREE]`, or the base must be a constant
    /// whose one coefficient is raised as a tree. With
    /// [`Powers::Evaluate`] (the calculus commands of
    /// a function), an exponent that is itself a number object expands with
    /// its value: the truncated `(int)` power, which stays a polynomial
    /// only while the value is a whole number not below zero (the variable
    /// degree of `Equation.isPolynomial`); a compound exponent that reads
    /// objects is not dynamic and only its value counts.
    fn power(&mut self, c: &Construction, base: u32, exponent: u32) -> Result<Poly, NotPolynomial> {
        let mut p = self.expand(c, base)?;
        let e = self.expand(c, exponent)?;
        if e.degree() != 0 {
            return Err(NotPolynomial::Residual);
        }
        let exp_coeff = e.constant();
        if p.degree() == 0 {
            // `apply` raises the one coefficient to that power as a tree
            let coeff = p.0[0].coeff;
            p.0[0].coeff = self.push(Node::Bin(Bin::Pow, coeff, exp_coeff));
            return Ok(p);
        }
        if matches!(self.powers, Powers::Evaluate) {
            if matches!(self.node(exp_coeff), Node::Obj(_)) {
                let Some(value) = self.number_value(c, exp_coeff) else {
                    // `rt.evaluate` is no `NumberValue`: no polynomial
                    return Err(NotPolynomial::VariableDegree);
                };
                // `Equation.isPolynomial` of the recorded variable degree
                if !value.is_finite() {
                    return Err(NotPolynomial::VariableDegree);
                }
                if !math::is_integer(value) || value < -STANDARD_PRECISION {
                    return Err(NotPolynomial::Residual);
                }
                let power = java_int(value).max(0) as u32;
                if p.degree().saturating_mul(power) > self.max_degree {
                    return Err(NotPolynomial::ImplicitCurve);
                }
                p.pow(power, self)?;
                return Ok(p);
            }
            let Some(power) = self.number_value(c, exp_coeff) else {
                return Err(NotPolynomial::ImplicitCurve);
            };
            if power.is_finite() && (!math::is_integer(power) || power < 0.) {
                return Err(NotPolynomial::Residual);
            }
            if !math::is_integer(power) || !(0.0..=MAX_ALLOWED_DEGREE).contains(&power) {
                return Err(NotPolynomial::ImplicitCurve);
            }
            if p.degree().saturating_mul(power as u32) > self.max_degree {
                return Err(NotPolynomial::ImplicitCurve);
            }
            p.pow(power as u32, self)?;
            return Ok(p);
        }
        if self.contains_object(exp_coeff) {
            if matches!(self.powers, Powers::Classify | Powers::Deferred) {
                // Keep the variable dependence while inspecting enclosing
                // operations and siblings. Discard this provisional normal
                // form unconditionally in define_equation.
                self.powers = Powers::Deferred;
                return Ok(p);
            }
            return Err(NotPolynomial::VariableDegree);
        }
        let Some(power) = self.constant_value(exp_coeff) else {
            return Err(NotPolynomial::ImplicitCurve);
        };
        if power.is_finite() && (!math::is_integer(power) || power < 0.) {
            return Err(NotPolynomial::Residual);
        }
        if !math::is_integer(power) || !(0.0..=MAX_ALLOWED_DEGREE).contains(&power) {
            return Err(NotPolynomial::ImplicitCurve);
        }
        p.pow(power as u32, self)?;
        Ok(p)
    }

    /// Whether the subtree at `i` reads the variable `x` or `y`
    /// (`containsFunctionVariable`), also as the variable of a list of
    /// functions that `Sum` adds.
    pub(crate) fn contains_var(&self, c: &Construction, i: u32) -> bool {
        match self.node(i) {
            Node::Var | Node::VarY => true,
            Node::ListOp(ListOp::Sum | ListOp::Product, list, _)
                if self.function_list(c, list).is_some() =>
            {
                true
            }
            Node::Local(..) if self.derivative_parameter.is_some() => true,
            node => children(&node).any(|child| self.contains_var(c, child)),
        }
    }

    /// Whether a random command stands in the subtree at `i`.
    fn draws_numbers(&self, i: u32) -> bool {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![i];
        while let Some(i) = stack.pop() {
            if std::mem::replace(&mut seen[i as usize], true) {
                continue;
            }
            let node = self.node(i);
            if matches!(node, Node::Random(..) | Node::RandomList(..)) {
                return true;
            }
            stack.extend(children(&node));
        }
        false
    }

    /// Whether the subtree at `i` reads an object (`isDynamicGeoElement`):
    /// the coefficient of such a term is recomputed when the object
    /// changes, and it survives `simplify` even at the value 0. The walk
    /// marks the nodes it has seen, because the arena is a DAG (the
    /// polynomial powers reuse coefficient trees) and a plain recursion
    /// would walk a shared subtree once per reference.
    pub(crate) fn contains_object(&self, i: u32) -> bool {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![i];
        while let Some(i) = stack.pop() {
            if seen[i as usize] {
                continue;
            }
            seen[i as usize] = true;
            match self.node(i) {
                Node::Obj(_)
                | Node::Apply(..)
                | Node::Apply2(..)
                | Node::ApplyN(..)
                | Node::Cmd(..)
                | Node::If(..) => return true,
                node if self.is_command_object(&node) => return true,
                Node::Local(index, _) if self.coefficient_local(index).is_some() => return true,
                node => stack.extend(children(&node)),
            }
        }
        false
    }

    /// Whether the node is a command in a coefficient: its result is an
    /// object, like that of [`Node::Cmd`], also when it reads none
    /// (`Command.isConstant`).
    fn is_command_object(&self, node: &Node) -> bool {
        !matches!(self.powers, Powers::Reject) && matches!(node, Node::Call(..) | Node::ListOp(..))
    }

    /// The value of a subtree that reads no object (`isConstant` with
    /// `evaluateDouble`); `None` when it does read one, or is nested too
    /// deeply to look at.
    pub(crate) fn constant_value(&self, i: u32) -> Option<f64> {
        self.constant_at(i, 0)
    }

    /// The value of a subtree with the current values of the objects it
    /// reads (`evaluateDouble`): like [`constant_value`](Self::constant_value),
    /// but a number object counts as a value too (`isNumberValue`, which
    /// the exponent checks of `Polynomial.apply` and the no-CAS rules of
    /// `Derivative` and `ExpressionNode.integral` use). `None` when the
    /// tree reads something that is no number, or is nested too deeply.
    pub(crate) fn number_value(&self, c: &Construction, i: u32) -> Option<f64> {
        let mut memo = NumberMemo::default();
        self.number_at(c, i, 0, parse::MAX_NESTING, &mut memo)
    }

    /// The values of many coefficient trees read with one shared memo
    /// ([`number_value`](Self::number_value) of each): the builder's arena
    /// is a DAG whose polynomial operations reuse coefficient trees, so one
    /// memo makes every shared subtree evaluate once however many trees
    /// reference it.
    pub(crate) fn number_values(
        &self,
        c: &Construction,
        roots: impl IntoIterator<Item = u32>,
    ) -> Vec<Option<f64>> {
        let mut memo = NumberMemo::default();
        roots
            .into_iter()
            .map(|root| self.number_at(c, root, 0, MAX_COEFFICIENT_DEPTH, &mut memo))
            .collect()
    }

    fn number_at(
        &self,
        c: &Construction,
        i: u32,
        depth: u32,
        limit: u32,
        memo: &mut NumberMemo,
    ) -> Option<f64> {
        if let Some(value) = memo.get(&i) {
            return *value;
        }
        if depth > limit {
            return None;
        }
        let value = |j: u32, memo: &mut NumberMemo| self.number_at(c, j, depth + 1, limit, memo);
        let result = Some(match self.node(i) {
            Node::Num(v) => v,
            Node::MinusOne => -1.0,
            Node::Degree => math::PI_180,
            Node::AngleLiteral(v) => v,
            Node::Local(index, _) => self.coefficient_local(index)?,
            Node::Obj(id) => match c.value(id) {
                Value::Number(v) => v,
                _ => return None,
            },
            // CmdLength resolves a point or vector to a dependent numeric
            // object. Evaluate the original operand as geometry, including
            // vector expressions and Cartesian coordinates of points.
            Node::Un(Un::Length | Un::X | Un::Y | Un::Z, _) if !self.draws_numbers(i) => {
                self.geometry_coefficient(c, i, limit - depth)?
            }
            // the numbers a random command drew belong to its object: its tree
            // here would draw new ones
            Node::Call(..) | Node::ListOp(..) if self.command_values && !self.draws_numbers(i) => {
                self.geometry_coefficient(c, i, limit - depth)?
            }
            Node::Un(op, a) => eval::scalar(op, value(a, memo)?, false),
            Node::Bin(op, a, b) => {
                let (x, y) = (value(a, memo)?, value(b, memo)?);
                match op {
                    Bin::Add => x + y,
                    Bin::Sub => x - y,
                    Bin::Mul => x * y,
                    Bin::Div => x / y,
                    Bin::Pow | Bin::RootPow => math::my_pow(x, y),
                    // the constant factor of an F density (`AlgoFDistributionDF`)
                    Bin::Beta => super::special::beta(x, y),
                    _ => return None,
                }
            }
            _ => return None,
        });
        memo.insert(i, result);
        result
    }

    fn geometry_coefficient(&self, c: &Construction, i: u32, max_depth: u32) -> Option<f64> {
        let meter = eval::Lists::new(Vec::new());
        if !meter.charge(self.nodes.len() as u64) {
            return None;
        }
        let parsed = self.finish(c, i).ok()?;
        if parsed.vars != 0 || parsed.depth > max_depth {
            return None;
        }
        let entry = Entry::new(c, parsed, false);
        let (value, _) = eval::root(c, &entry, Some(&meter));
        match value {
            Raw::Num(v) if !meter.over() => Some(v),
            _ => None,
        }
    }

    fn constant_at(&self, i: u32, depth: u32) -> Option<f64> {
        if depth > parse::MAX_NESTING {
            return None;
        }
        let value = |j: u32| self.constant_at(j, depth + 1);
        Some(match self.node(i) {
            Node::Num(v) => v,
            Node::MinusOne => -1.0,
            Node::Degree => math::PI_180,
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

    /// [`keep_fractions`](Self::keep_fractions) on: from now on the
    /// coefficients follow `Term` with `keepFraction`, until a tree grows
    /// past [`MAX_KEPT_DEPTH`].
    pub(crate) fn keep_fractions(&mut self) {
        self.keep_fractions = true;
        self.kept.get_or_insert_with(KeptArena::default);
        self.kept_depths_from(0);
    }

    /// The depth of the subtree at `i` while fractions are kept.
    pub(crate) fn depth(&mut self, i: u32) -> u32 {
        self.kept_depths_from(self.kept.as_ref().map_or(0, |kept| kept.depths.len()));
        self.kept.as_ref().map_or(0, |kept| kept.depths[i as usize])
    }

    /// What the subtree at `i` is (`isConstant`, `evaluateDouble` and
    /// whether it reads an object), answered once per node. Every node not
    /// yet answered below `i` is collected and then resolved in arena
    /// order, where its children come first.
    fn kept(&mut self, i: u32) -> Kept {
        let known = self.kept.as_ref().is_some_and(|kept| {
            kept.kinds.len() > i as usize && !matches!(kept.kinds[i as usize], Kept::Unknown)
        });
        if !known {
            let Some(mut kinds) = self
                .kept
                .as_mut()
                .map(|kept| std::mem::take(&mut kept.kinds))
            else {
                return match self.constant_value(i) {
                    Some(_) => Kept::Value(0.0),
                    None if self.contains_object(i) => Kept::Object,
                    None => Kept::Other,
                };
            };
            kinds.resize(self.nodes.len(), Kept::Unknown);
            if matches!(kinds[i as usize], Kept::Unknown) {
                let mut order = Vec::new();
                let mut stack = vec![i];
                while let Some(j) = stack.pop() {
                    if !matches!(kinds[j as usize], Kept::Unknown) {
                        continue;
                    }
                    kinds[j as usize] = Kept::Other;
                    order.push(j);
                    stack.extend(children(&self.nodes[j as usize]));
                }
                order.sort_unstable();
                for j in order {
                    kinds[j as usize] = self.kept_kind(j, &kinds);
                }
            }
            if let Some(kept) = self.kept.as_mut() {
                kept.kinds = kinds;
            }
        }
        self.kept
            .as_ref()
            .map_or(Kept::Other, |kept| kept.kinds[i as usize])
    }

    /// The kind of the node `j`, whose children's kinds are known.
    fn kept_kind(&self, j: u32, kinds: &[Kept]) -> Kept {
        let kind = |child: u32| kinds[child as usize];
        match self.nodes[j as usize] {
            Node::Obj(_)
            | Node::Apply(..)
            | Node::Apply2(..)
            | Node::ApplyN(..)
            | Node::Cmd(..)
            | Node::If(..) => return Kept::Object,
            node if self.is_command_object(&node) => return Kept::Object,
            Node::Local(index, _) if self.coefficient_local(index).is_some() => {
                return Kept::Object
            }
            _ => {}
        }
        let value = (|| match self.nodes[j as usize] {
            Node::Num(v) => Some(v),
            Node::MinusOne => Some(-1.0),
            Node::Degree => Some(math::PI_180),
            Node::AngleLiteral(v) => Some(v),
            Node::Un(op, a) => Some(eval::scalar(op, kind(a).value()?, false)),
            Node::Bin(op, a, b) => {
                let (x, y) = (kind(a).value()?, kind(b).value()?);
                match op {
                    Bin::Add => Some(x + y),
                    Bin::Sub => Some(x - y),
                    Bin::Mul => Some(x * y),
                    Bin::Div => Some(x / y),
                    Bin::Pow | Bin::RootPow => Some(math::my_pow(x, y)),
                    _ => None,
                }
            }
            _ => None,
        })();
        match value {
            Some(v) => Kept::Value(v),
            None if children(&self.nodes[j as usize]).any(|child| kind(child) == Kept::Object) => {
                Kept::Object
            }
            None => Kept::Other,
        }
    }

    /// Whether a coefficient reads an object, and its value when it does
    /// not (`simplify`), whichever way the arena keeps its constants: with
    /// the kept nodes known, their kinds answer without a walk.
    fn coefficient(&mut self, i: u32) -> (bool, Option<f64>) {
        if self.kept.is_some() {
            match self.kept(i) {
                Kept::Value(v) => (false, Some(v)),
                Kept::Object => (true, None),
                _ => (false, None),
            }
        } else {
            let reads = self.contains_object(i);
            (reads, (!reads).then(|| self.constant_value(i)).flatten())
        }
    }

    /// The value of a constant subtree: from the kept nodes when the arena
    /// has them (a sum of a long expansion nests deeper than
    /// [`constant_value`](Self::constant_value) looks), else as it is.
    fn constant(&mut self, i: u32) -> Option<f64> {
        if self.kept.is_some() {
            self.kept(i).value()
        } else {
            self.constant_value(i)
        }
    }

    /// `Term.add` of two coefficients: constants fold into one number,
    /// and the tree is otherwise the operation.
    pub(crate) fn add(&mut self, a: u32, b: u32) -> u32 {
        if self.keep_fractions {
            return self.term_add(a, b);
        }
        match (self.constant(a), self.constant(b)) {
            (Some(x), Some(y)) => self.push(Node::Num(x + y)),
            _ => self.push(Node::Bin(Bin::Add, a, b)),
        }
    }

    /// `Term.multiply` of two coefficients, with its constant reductions.
    pub(crate) fn multiply(&mut self, a: u32, b: u32) -> u32 {
        if self.keep_fractions {
            return self.term_multiply(a, b);
        }
        match (self.constant(a), self.constant(b)) {
            (Some(x), Some(y)) => self.push(Node::Num(x * y)),
            (Some(0.0), _) => self.push(Node::Num(0.0)),
            (Some(1.0), _) => b,
            _ => self.push(Node::Bin(Bin::Mul, a, b)),
        }
    }

    /// `Term.divide` of two coefficients, with its constant reductions.
    pub(crate) fn divide(&mut self, a: u32, b: u32) -> u32 {
        if self.keep_fractions {
            return self.term_divide(a, b);
        }
        match (self.constant(a), self.constant(b)) {
            (Some(x), Some(y)) => self.push(Node::Num(x / y)),
            (Some(0.0), _) => self.push(Node::Num(0.0)),
            (_, Some(1.0)) => a,
            _ => self.push(Node::Bin(Bin::Div, a, b)),
        }
    }

    /// `Term.multiply` while fractions are kept: a factor 0 or 1 reduces,
    /// a constant goes in front of a node, and a constant times a product
    /// or a quotient is taken into its first factor; two constants stay a
    /// product.
    fn term_multiply(&mut self, a: u32, b: u32) -> u32 {
        match self.kept(a).value() {
            Some(0.0) => self.push(Node::Num(0.0)),
            Some(1.0) => b,
            Some(_) => {
                if let Node::Bin(op @ (Bin::Mul | Bin::Div), left, right) = self.node(b) {
                    if self.kept(left).value().is_some() {
                        let head = self.term_multiply(a, left);
                        return if op == Bin::Mul {
                            self.term_multiply(head, right)
                        } else {
                            self.term_divide(head, right)
                        };
                    }
                }
                self.push(Node::Bin(Bin::Mul, a, b))
            }
            None if self.kept(b).value().is_some() => self.term_multiply(b, a),
            None => self.push(Node::Bin(Bin::Mul, a, b)),
        }
    }

    /// `Term.divide` while fractions are kept: a zero numerator reduces,
    /// a divisor of 1 keeps the numerator, and a quotient divided again is
    /// multiplied by its divisor's right side; two constants stay a
    /// quotient.
    fn term_divide(&mut self, a: u32, b: u32) -> u32 {
        match self.kept(a).value() {
            Some(0.0) => self.push(Node::Num(0.0)),
            Some(_) => {
                if let Node::Bin(Bin::Div, left, right) = self.node(b) {
                    let quotient = self.term_divide(a, left);
                    return self.term_multiply(quotient, right);
                }
                self.push(Node::Bin(Bin::Div, a, b))
            }
            None if self.kept(b).value() == Some(1.0) => a,
            None => self.push(Node::Bin(Bin::Div, a, b)),
        }
    }

    /// `Term.add` while fractions are kept: a zero summand drops, the
    /// constant goes in front, and a constant plus a sum or a difference
    /// is added to its first summand; two constants stay a sum.
    fn term_add(&mut self, a: u32, b: u32) -> u32 {
        match self.kept(a).value() {
            Some(0.0) => b,
            Some(_) => {
                if let Node::Bin(op @ (Bin::Add | Bin::Sub), left, right) = self.node(b) {
                    if self.kept(left).value().is_some() {
                        let head = self.term_add(a, left);
                        return if op == Bin::Add {
                            self.term_add(head, right)
                        } else {
                            let minus_one = self.push(Node::Num(-1.0));
                            let negated = self.term_multiply(minus_one, right);
                            self.term_add(head, negated)
                        };
                    }
                }
                self.push(Node::Bin(Bin::Add, a, b))
            }
            None if self.kept(b).value().is_some() => self.term_add(b, a),
            None => self.push(Node::Bin(Bin::Add, a, b)),
        }
    }

    /// `ExpressionNode.multiply` of `SymbolicPolyFunction.buildDerivative`:
    /// the coefficient `a` times the power `factor` it is differentiated
    /// by. A coefficient of exactly 1 becomes that factor, a factor of 1
    /// keeps the coefficient, and a coefficient of exactly 0 stays.
    pub(crate) fn scale(&mut self, a: u32, factor: u32) -> u32 {
        if !self.keep_fractions {
            return self.multiply(a, factor);
        }
        match (self.node(a), self.node(factor)) {
            (Node::Num(1.0), _) => factor,
            (Node::Num(0.0), _) => a,
            (_, Node::Num(1.0)) => a,
            _ => self.push(Node::Bin(Bin::Mul, factor, a)),
        }
    }

    /// `ExpressionNode.divide` of `SymbolicPolyFunction.buildIntegral`:
    /// the coefficient `a` over the power `divisor` it is integrated by,
    /// always a quotient.
    pub(crate) fn quotient(&mut self, a: u32, divisor: u32) -> u32 {
        if self.keep_fractions {
            self.push(Node::Bin(Bin::Div, a, divisor))
        } else {
            self.divide(a, divisor)
        }
    }

    pub(crate) fn collect_reads(
        &self,
        c: &Construction,
        i: u32,
        parents: &mut Vec<Id>,
        inputs: &mut Vec<Id>,
    ) {
        // The arena is a DAG (the polynomial powers reuse coefficient
        // trees), so the walk keeps every node it has seen: a node shared
        // by two parents is read once, as its reads are already collected.
        let mut seen = vec![false; self.nodes.len()];
        let mut read = |id: Id, input: bool| {
            if !parents.contains(&id) {
                parents.push(id);
            }
            if input && !inputs.contains(&id) {
                inputs.push(id);
            }
        };
        let mut stack = vec![i];
        while let Some(i) = stack.pop() {
            if seen[i as usize] {
                continue;
            }
            seen[i as usize] = true;
            match self.node(i) {
                Node::Obj(id) | Node::FunctionObject(id) => read(id, true),
                Node::Apply(f, a) => {
                    read(f, true);
                    stack.push(a);
                }
                Node::Apply2(f, x, y) => {
                    read(f, true);
                    stack.extend([y, x]);
                }
                Node::ApplyN(f, first, len) => {
                    read(f, true);
                    stack.extend((first..first + len).rev());
                }
                Node::Cmd(def, _) => {
                    for &p in def.parents().as_slice() {
                        read(p, false);
                    }
                    for p in crate::algo::intersect::hidden_parents(c, &def) {
                        read(p, false);
                    }
                    for p in crate::algo::vector::hidden_parents(c, &def) {
                        read(p, false);
                    }
                    let node = self.node(i);
                    let mut kids: Vec<u32> = children(&node).collect();
                    kids.reverse();
                    stack.extend(kids);
                }
                node => {
                    let mut kids: Vec<u32> = children(&node).collect();
                    kids.reverse();
                    stack.extend(kids);
                }
            }
        }
    }

    /// The tree at `root` as a self-contained [`parse::Parsed`], with the
    /// objects it reads as its parents: what the calculus commands hand to
    /// the expression table.
    pub(crate) fn finish(&self, c: &Construction, root: u32) -> Result<parse::Parsed, String> {
        let (mut parents, mut inputs) = (Vec::new(), Vec::new());
        self.collect_reads(c, root, &mut parents, &mut inputs);
        let (tys, depth, cost, vars_read) = types::check(c, &self.nodes, root)?;
        let r = root as usize;
        Ok(parse::Parsed {
            root,
            depth: depth[r],
            cost: cost[r],
            vars: vars_read[r],
            nodes: self.nodes.clone(),
            lits: self.lits.clone(),
            tys,
            parents,
            inputs,
            uses_var: false,
            uses_y: false,
        })
    }
}

/// Java's `(int)` cast of a double: truncation toward zero, saturating at
/// the `int` bounds (`Polynomial.apply`'s `(int) power`).
fn java_int(v: f64) -> i64 {
    if v >= i32::MAX as f64 {
        i32::MAX as i64
    } else if v <= i32::MIN as f64 {
        i32::MIN as i64
    } else {
        v.trunc() as i64
    }
}

impl Poly {
    pub(crate) fn terms(&self) -> &[Term] {
        &self.0
    }

    /// The degree of the polynomial: the largest sum of the variable
    /// degrees of its terms (`Polynomial.degree`).
    pub(crate) fn degree(&self) -> u32 {
        self.0
            .iter()
            .map(|t| t.x.saturating_add(t.y))
            .max()
            .unwrap_or(0)
    }

    /// The coefficient tree of the one term of a degree 0 polynomial.
    fn constant(&self) -> u32 {
        self.0[0].coeff
    }

    /// The coefficient tree of one monomial of the finished polynomial:
    /// the terms of that monomial summed left to right
    /// (`Polynomial.getCoefficient` starts from `0`, whose first addition
    /// gives the first coefficient unchanged).
    fn coefficient(
        &self,
        c: &Construction,
        b: &mut Builder,
        vars: (u32, u32),
    ) -> Result<parse::Parsed, String> {
        let terms = self.terms_of(vars);
        let mut acc: Option<u32> = None;
        for term in terms {
            acc = Some(match acc {
                None => term,
                Some(a) => b.add(a, term),
            });
        }
        let root = acc.unwrap_or_else(|| b.push(Node::Num(0.0)));
        let (mut parents, mut inputs) = (Vec::new(), Vec::new());
        b.collect_reads(c, root, &mut parents, &mut inputs);
        let (tys, depth, cost, vars_read) = types::check(c, &b.nodes, root)?;
        let r = root as usize;
        Ok(parse::Parsed {
            root,
            depth: depth[r],
            cost: cost[r],
            vars: vars_read[r],
            nodes: b.nodes.clone(),
            lits: b.lits.clone(),
            tys,
            parents,
            inputs,
            uses_var: false,
            uses_y: false,
        })
    }

    pub(super) fn univariate_coefficients(&self, b: &mut Builder) -> Option<Vec<Option<u32>>> {
        self.0
            .iter()
            .all(|term| term.y == 0)
            .then(|| self.coefficient_roots(b))
    }

    /// The coefficient root of every power of `x` from `0` up to the
    /// polynomial's degree, summed like [`Poly::coefficient`] sums one
    /// monomial; `None` for a power no term has, whose coefficient
    /// GeoGebra reads as zero.
    pub(crate) fn coefficient_roots(&self, b: &mut Builder) -> Vec<Option<u32>> {
        let degree = self.degree() as usize;
        let mut roots = vec![None; degree + 1];
        for term in &self.0 {
            let acc = &mut roots[term.x as usize];
            *acc = Some(match (*acc, term.coeff) {
                (None, coeff) => coeff,
                (Some(a), coeff) => b.add(a, coeff),
            });
        }
        roots
    }

    /// The coefficient roots of the monomial `vars`, in term order.
    fn terms_of(&self, vars: (u32, u32)) -> Vec<u32> {
        self.0
            .iter()
            .filter(|t| (t.x, t.y) == vars)
            .map(|t| t.coeff)
            .collect()
    }

    /// `Polynomial.sub`: `-1` times `e`, added to this polynomial.
    fn sub(&mut self, e: &Poly, b: &mut Builder) -> Result<(), NotPolynomial> {
        let negated = e.negated(b)?;
        self.add(&negated, b)
    }

    /// This polynomial times `-1`, on a copy (`Polynomial.sub` builds it
    /// on one).
    fn negated(&self, b: &mut Builder) -> Result<Poly, NotPolynomial> {
        let mut negated = self.clone();
        negated.apply_coefficients(b, |b, coeff| {
            let minus_one = b.push(Node::Num(-1.0));
            // `Polynomial.multiply(-1.0d)` scales every coefficient
            if b.keep_fractions {
                b.multiply(coeff, minus_one)
            } else {
                b.multiply(minus_one, coeff)
            }
        })?;
        Ok(negated)
    }

    /// `Polynomial.add`: the terms of `e` appended to this one's, then
    /// [`Poly::simplify`].
    fn add(&mut self, e: &Poly, b: &mut Builder) -> Result<(), NotPolynomial> {
        self.0.extend(e.0.iter().copied());
        self.simplify(b)
    }

    /// `Polynomial.multiply`: every term of this polynomial times every
    /// term of `e`, the variables joined, then [`Poly::simplify`].
    fn mul(&mut self, e: &Poly, b: &mut Builder) -> Result<(), NotPolynomial> {
        let count = self.0.len().saturating_mul(e.0.len());
        if count > MAX_PRODUCT_TERMS
            || (b.max_degree != u32::MAX && self.degree().saturating_add(e.degree()) > b.max_degree)
        {
            return Err(NotPolynomial::ImplicitCurve);
        }
        b.charge_expansion(count as u64)?;
        let mut out = Vec::with_capacity(count);
        for ti in &self.0 {
            for tj in &e.0 {
                let x = ti.x.checked_add(tj.x).ok_or(NotPolynomial::ImplicitCurve)?;
                let y = ti.y.checked_add(tj.y).ok_or(NotPolynomial::ImplicitCurve)?;
                let coeff = b.multiply(ti.coeff, tj.coeff);
                out.push(Term { x, y, coeff });
            }
        }
        self.0 = out;
        self.simplify(b)?;
        if self.0.len() > MAX_TERMS {
            return Err(NotPolynomial::ImplicitCurve);
        }
        Ok(())
    }

    /// `Polynomial.power`: by repeated squaring, exactly upstream's
    /// recursion (`p == 0` clears to `1`, `p == 1` stays as it is).
    fn pow(&mut self, p: u32, b: &mut Builder) -> Result<(), NotPolynomial> {
        if p == 0 {
            let one = b.push(Node::Num(1.0));
            self.0 = vec![Term {
                x: 0,
                y: 0,
                coeff: one,
            }];
            return Ok(());
        }
        // `Polynomial.power`: `Integer.MAX_VALUE` returns unchanged
        // ("correctness is handled elsewhere"), which the saturated
        // `(int)` cast of a huge dynamic exponent reaches
        if p < 2 || p == i32::MAX as u32 {
            return Ok(());
        }
        let exp = self.clone();
        self.mul(&exp, b)?;
        self.pow(p / 2, b)?;
        if p % 2 == 1 {
            self.mul(&exp, b)?;
        }
        Ok(())
    }

    /// `Polynomial.multiply(number)` and `divide(number)` on every term.
    fn apply_coefficients(
        &mut self,
        b: &mut Builder,
        op: impl Fn(&mut Builder, u32) -> u32,
    ) -> Result<(), NotPolynomial> {
        for term in &mut self.0 {
            term.coeff = op(b, term.coeff);
        }
        self.simplify(b)
    }

    /// `Polynomial.simplify`: the terms of one monomial are summed and the
    /// merged ones consumed (upstream nulls every `t[j]`, also when the sum
    /// is 0 and the first term is dropped), a term whose coefficient is the
    /// constant 0 is dropped, and a polynomial of no terms keeps a single
    /// constant 0.
    fn simplify(&mut self, b: &mut Builder) -> Result<(), NotPolynomial> {
        let count = self.0.len() as u64;
        b.charge_expansion(count.saturating_mul(count + 1) / 2)?;
        let mut kept: Vec<Term> = Vec::with_capacity(self.0.len());
        let mut consumed = vec![false; self.0.len()];
        for i in 0..self.0.len() {
            if consumed[i] {
                continue;
            }
            consumed[i] = true;
            let mut term = self.0[i];
            for (j, other) in self.0.iter().enumerate().skip(i + 1) {
                if (other.x, other.y) == (term.x, term.y) {
                    consumed[j] = true;
                    term.coeff = b.add(term.coeff, other.coeff);
                }
            }
            // `simplify` drops a term only of a constant coefficient 0; a
            // coefficient that reads an object stays, whatever its value
            let (reads_object, value) = b.coefficient(term.coeff);
            let constant_zero = !reads_object && value == Some(0.0);
            if !constant_zero {
                kept.push(term);
            }
        }
        if kept.is_empty() {
            let zero = b.push(Node::Num(0.0));
            kept.push(Term {
                x: 0,
                y: 0,
                coeff: zero,
            });
        }
        self.0 = kept;
        Ok(())
    }
}

// Adding the object.

/// Adds the equation object: one expression entry per coefficient, then
/// the object, whose definition names the record of this equation. A
/// rejected object takes the entries and the record with it.
pub(super) fn add(
    c: &mut Construction,
    name: &str,
    conic: bool,
    coeffs: Vec<parse::Parsed>,
    sides: [parse::Parsed; 2],
    parameter: Option<&str>,
) -> Result<Id, Error> {
    let first_entry = c.exprs.entries.len();
    let mut indices = Vec::with_capacity(coeffs.len());
    for parsed in coeffs {
        let entry = Entry::new(c, parsed, false);
        let index = c.exprs.entries.len() as u32;
        c.exprs.entries.push(entry);
        indices.push(index);
    }
    let [lhs, rhs] = &sides;
    let has_explicit_body = !conic && lhs.nodes[lhs.root as usize] == Node::VarY && !rhs.uses_y;
    let sides = sides.map(|parsed| {
        let index = c.exprs.entries.len() as u32;
        let mut entry = Entry::new(c, parsed, true);
        entry.curve_parameter = parameter.map(Into::into);
        entry.grows = true;
        c.exprs.entries.push(entry);
        index
    });
    let index = c.equations.len() as u32;
    c.equations.push((
        c.len(),
        EquationRecord {
            coeffs: indices,
            sides,
            has_explicit_body,
        },
    ));
    match c.add(name, Def::Equation(EquationDef { conic, index })) {
        Ok(id) => {
            // Classic's algebra-input form keeps the sides of the typed equation.
            c.set_equation_form(id, EquationForm::User)?;
            Ok(id)
        }
        Err(e) => {
            c.equations.pop();
            c.exprs.entries.truncate(first_entry);
            Err(e)
        }
    }
}

/// Replaces the coefficients of the equation `d`, which reads no object,
/// with the constants `values`, in place (`GeoLine.rotate`,
/// `GeoConicND.rotate` of an independent object). The typed sides stay,
/// as a line keeps its definition; the explicit body goes, as the line no
/// longer is `y = ` its right side. False when `d` reads objects or the
/// count of `values` differs.
pub(crate) fn set_constant_coefficients(
    c: &mut Construction,
    d: EquationDef,
    values: &[f64],
) -> bool {
    let Some((_, record)) = c.equations.get(d.index as usize) else {
        return false;
    };
    if record.coeffs.len() != values.len() || !parents(c, d).is_empty() {
        return false;
    }
    let coeffs = record.coeffs.clone();
    for (&index, &v) in coeffs.iter().zip(values) {
        let nodes = vec![Node::Num(v)];
        let Ok((tys, depth, cost, vars)) = types::check(c, &nodes, 0) else {
            return false;
        };
        let parsed = parse::Parsed {
            root: 0,
            depth: depth[0],
            cost: cost[0],
            vars: vars[0],
            nodes,
            lits: vec![Lit::default()],
            tys,
            parents: Vec::new(),
            inputs: Vec::new(),
            uses_var: false,
            uses_y: false,
        };
        let mut entry = Entry::new(c, parsed, false);
        entry.raw = Raw::Num(v);
        c.exprs.entries[index as usize] = entry;
    }
    c.equations[d.index as usize].1.has_explicit_body = false;
    true
}

/// The coefficient and side trees of `d`.
pub(super) fn trees(c: &Construction, d: EquationDef) -> Vec<u32> {
    let record = &c.equations[d.index as usize].1;
    record.coeffs.iter().chain(&record.sides).copied().collect()
}

/// The coefficient entries of `d`'s record.
fn entries(c: &Construction, d: EquationDef) -> &[u32] {
    c.equations
        .get(d.index as usize)
        .map_or(&[][..], |(_, r)| &r.coeffs)
}

/// `Construction::check` of an equation definition: its record is there
/// and has an entry per coefficient.
pub(crate) fn check(c: &Construction, d: EquationDef) -> Result<(), Error> {
    let Some((_, record)) = c.equations.get(d.index as usize) else {
        return Err(Error::UnknownObject);
    };
    if record.coeffs.len() != usize::from(d.conic) * 3 + 3 {
        return Err(Error::UnknownObject);
    }
    if record
        .coeffs
        .iter()
        .chain(&record.sides)
        .any(|&e| e as usize >= c.exprs.entries.len())
    {
        return Err(Error::UnknownObject);
    }
    Ok(())
}

/// The objects the equation reads: both its coefficients and its typed sides.
pub(crate) fn parents(c: &Construction, d: EquationDef) -> Vec<Id> {
    let mut out = Vec::new();
    let Some((_, record)) = c.equations.get(d.index as usize) else {
        return out;
    };
    for &e in record.coeffs.iter().chain(&record.sides) {
        for &p in &c.exprs.entries[e as usize].parents {
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// The original side of a user equation, with its free coordinate variables.
pub(super) fn side_entry(c: &Construction, equation: Id, left: bool) -> Option<&Entry> {
    // Parameter coordinates describe a vector rather than the two scalar
    // sides. LeftSide and RightSide use the ordinary line coefficients.
    user_side_entry(c, equation, left).filter(|entry| entry.curve_parameter.is_none())
}

pub(super) fn user_side_entry(c: &Construction, equation: Id, left: bool) -> Option<&Entry> {
    let sides = match c.def(equation) {
        Def::Equation(def) => c.equations.get(def.index as usize)?.1.sides,
        Def::ImplicitCurve(index)
            if c.equation_form(equation) == Some(&EquationForm::User)
                || c.is_expression_implicit(equation) =>
        {
            c.implicit_curves.get(index as usize)?.1.sides()?
        }
        _ => return None,
    };
    c.exprs.entries.get(sides[usize::from(!left)] as usize)
}

pub(super) fn side_parents(c: &Construction, equation: Id, left: bool) -> &[Id] {
    side_entry(c, equation, left).map_or(&[], |entry| &entry.parents)
}

/// GeoLine.definitionAsFunction uses the typed right-hand side of y = f(x).
pub(super) fn line_function_entry(c: &Construction, line: Id) -> Option<&Entry> {
    let Def::Equation(def) = c.def(line) else {
        return None;
    };
    let record = &c.equations.get(def.index as usize)?.1;
    if !record.has_explicit_body {
        return None;
    }
    c.exprs.entries.get(record.sides[1] as usize)
}

/// GeoConic.getFunction exposes the right side of an explicit equation.
pub(crate) fn conic_function_entry(c: &Construction, id: Id) -> Option<&Entry> {
    let left = side_entry(c, id, true)?;
    if left.nodes[left.root as usize] != Node::VarY {
        return None;
    }
    let right = side_entry(c, id, false)?;
    (!right.nodes.iter().any(|node| matches!(node, Node::VarY))).then_some(right)
}

/// Evaluate a side object at a pair of coordinates.
pub(super) fn sample_side(
    c: &Construction,
    id: Id,
    x: f64,
    y: f64,
    meter: &eval::Lists,
) -> Option<f64> {
    let (Def::Expr(def), Value::FunctionNVar) = (c.def(id), c.value(id)) else {
        return None;
    };
    let e = super::entry(c, def);
    let Node::Side(equation, left) = e.nodes[e.root as usize] else {
        return None;
    };
    if let Some(entry) = side_entry(c, equation, left) {
        if !meter.charge(1) {
            return None;
        }
        let env = eval::Env::Pair(x, y);
        let ctx = eval::Ctx::<true> {
            meter: Some(meter),
            ..eval::Ctx::new(c, entry, &env)
        };
        return Some(ctx.fast(entry.root));
    }
    let (lhs, rhs) = match c.value(equation) {
        Value::Line { a: 0.0, b, c } => (y, -c / b),
        Value::Line { a, b: 0.0, c } => (x, -c / a),
        Value::Line { a, b, c } => {
            let g = crate::equation::equation_scale(&[a, b, c]);
            (a / g * x + b / g * y, -c / g)
        }
        Value::Circle { cx, cy, r } => ((x - cx).powi(2) + (y - cy).powi(2), r * r),
        Value::ImplicitCurve => {
            let coefficients = c.implicit_coefficients(equation)?;
            let constant = coefficients
                .first()
                .and_then(|row| row.first())
                .copied()
                .unwrap_or(0.0);
            (
                crate::plot::implicit::evaluate(coefficients, x, y) - constant,
                -constant,
            )
        }
        Value::Conic { .. } => {
            let [a, b, constant, h, u, v] = c.conic(equation)?.matrix;
            let coefficients = [a, 2.0 * h, b, 2.0 * u, 2.0 * v, constant];
            let g = crate::equation::equation_scale(&coefficients);
            let lhs = coefficients[..5]
                .iter()
                .zip([x * x, x * y, y * y, x, y])
                .filter(|(coefficient, _)| coefficient.abs() >= STANDARD_PRECISION)
                .map(|(coefficient, term)| coefficient / g * term)
                .sum();
            (lhs, -constant / g)
        }
        _ => return None,
    };
    Some(if left { lhs } else { rhs })
}

pub(crate) fn define_side(
    c: &mut Construction,
    label: &str,
    input: &str,
) -> Option<Result<Id, String>> {
    if !input.starts_with("LeftSide") && !input.starts_with("RightSide") {
        return None;
    }
    let (command, args) = crate::script::split_call(input)?;
    if !matches!(command, "LeftSide" | "RightSide") {
        return None;
    }
    let &[arg] = args.as_slice() else {
        return Some(Err(format!("`{command}` takes one equation")));
    };
    let start = c.checkpoint();
    let result = (|| {
        let equation = if let Some(id) = c.id(arg) {
            id
        } else if split_equation(arg).is_ok() {
            let hidden = format!("\0equation{}", c.len());
            define(c, &hidden, arg)?
        } else {
            return Err(format!("expected an equation, got `{arg}`"));
        };
        if !matches!(
            c.kind(equation),
            Kind::Line | Kind::Circle | Kind::Conic | Kind::ImplicitCurve
        ) {
            return Err(format!("expected an equation, got `{arg}`"));
        }
        let node = Node::Side(equation, command == "LeftSide");
        let parsed = super::reparse(c, Kind::FunctionNVar, &[node], &[Lit::default()], 0)
            .ok_or("cannot build an equation side")?;
        super::add(c, label, parsed, Kind::FunctionNVar)
    })();
    if result.is_err() {
        c.discard_since(start);
    }
    Some(result)
}

/// Evaluates the coefficients and stores their results in their entries;
/// the values, and whether any changed, bit for bit.
fn evaluate_all(c: &mut Construction, d: EquationDef) -> (Vec<f64>, bool) {
    let coeffs = entries(c, d).to_vec();
    let mut values = Vec::with_capacity(coeffs.len());
    let mut changed = false;
    for index in coeffs {
        let v = evaluate_number(c, index);
        let raw = Raw::Num(v);
        let entry = &mut c.exprs.entries[index as usize];
        changed |= !entry.raw.same(raw);
        entry.raw = raw;
        entry.extra = super::StoredExtra::None;
        values.push(v);
    }
    (values, changed)
}

/// The value of coefficient entry `index` for the current values of its
/// parents.
fn evaluate_number(c: &Construction, index: u32) -> f64 {
    let entry = &c.exprs.entries[index as usize];
    let lists = entry.lists.then(|| eval::Lists::new(Vec::new()));
    match eval::root(c, entry, lists.as_ref()).0 {
        Raw::Num(v) => v,
        _ => f64::NAN,
    }
}

fn line_value(v: &[f64]) -> Value {
    let [a, b, c] = v.try_into().unwrap_or([f64::NAN; 3]);
    algo::line_value(a, b, c).unwrap_or(Value::Undefined)
}

/// `GeoConic.setCoeffs`: the matrix of the coefficients of
/// `a x^2 + b xy + c y^2 + dx + ey + f = 0`, classified.
fn set_conic(record: &mut ConicData, v: &[f64]) {
    let [a, b, c, d, e, f] = v.try_into().unwrap_or([f64::NAN; 6]);
    record.set_matrix([a, c, f, b / 2.0, d / 2.0, e / 2.0]);
}

/// The value of a new equation object, and the record of a conic one
/// (`AlgoDependentLine.compute`, `AlgoDependentConic.compute`).
pub(crate) fn initialize(c: &mut Construction, d: EquationDef) -> (Value, Option<ConicData>) {
    let (values, _) = evaluate_all(c, d);
    if d.conic {
        let mut record = ConicData::new();
        record.continuous = c.continuous();
        set_conic(&mut record, &values);
        let value = algo::general_conic::value(Kind::Conic, &record);
        (value, Some(record))
    } else {
        (line_value(&values), None)
    }
}

/// The value of the equation object `d` for the current values of its
/// parents, without storing anything (a probe).
pub(crate) fn current(c: &Construction, d: EquationDef) -> Value {
    let values: Vec<f64> = entries(c, d)
        .iter()
        .map(|&index| evaluate_number(c, index))
        .collect();
    if d.conic {
        let mut record = ConicData::new();
        record.continuous = c.continuous();
        set_conic(&mut record, &values);
        algo::general_conic::value(Kind::Conic, &record)
    } else {
        line_value(&values)
    }
}

/// Recomputes the equation object `d` whose conic record was `prev`:
/// whether any coefficient changed, its new value and, for a conic, its
/// new record. Nothing changed means nothing downstream can change.
pub(crate) fn recompute(
    c: &mut Construction,
    d: EquationDef,
    prev: ConicData,
) -> (bool, Value, Option<ConicData>) {
    let (values, changed) = evaluate_all(c, d);
    if !changed {
        return (false, Value::Undefined, None);
    }
    if d.conic {
        let mut record = prev;
        record.continuous = c.continuous();
        set_conic(&mut record, &values);
        (
            true,
            algo::general_conic::value(Kind::Conic, &record),
            Some(record),
        )
    } else {
        (true, line_value(&values), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::algo::conic_nd::ConicType;
    use crate::script::{exec, load};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn line(c: &Construction, label: &str) -> (f64, f64, f64) {
        match c.value(c.id(label).unwrap()) {
            Value::Line { a, b, c } => (a, b, c),
            other => panic!("`{label}` is not a defined line: {other:?}"),
        }
    }

    fn conic(c: &Construction, label: &str) -> ConicData {
        c.conic(c.id(label).unwrap()).unwrap()
    }

    #[test]
    fn parametric_line_redefines_x_when_that_label_already_exists() {
        for initial in ["X=(2,3)", "X=1"] {
            let mut c = load(&format!("Q=(3,4)\n{initial}")).unwrap();
            let x = c.id("X").unwrap();
            let count = c.len();
            assert_eq!(exec(&mut c, "X = (x(Q) + 1, M)").unwrap(), Some(x));
            assert_eq!(c.len(), count);
            assert!(c.id("M").is_none() && c.id("eq1").is_none());
            assert!(c.is_parametric_line(x));
            assert_eq!(line(&c, "X"), (-1., 0., 4.));
            exec(&mut c, "Q=(5,4)").unwrap();
            assert_eq!(line(&c, "X"), (-1., 0., 6.));
            assert_eq!(exec(&mut c, "X=(1,t)").unwrap(), Some(x));
            assert_eq!(line(&c, "X"), (-1., 0., 1.));
            assert_eq!(c.len(), count);
            exec(&mut c, "t=2").unwrap();
            assert_eq!(exec(&mut c, "X=(t,4)").unwrap(), Some(x));
            assert_eq!(c.value(x), Value::Point { x: 2., y: 4. });
            assert!(!c.is_parametric_line(x));
        }
    }

    #[test]
    fn parametric_line_replacement_preserves_other_equations_and_rolls_back_invalid_dependents() {
        let mut c = load("X=(2,3)\ng: y=2x+1\nA=X+(1,1)").unwrap();
        let x = c.id("X").unwrap();
        let a = c.id("A").unwrap();
        let g = line(&c, "g");
        assert!(exec(&mut c, "X=(1,t)").is_err());
        assert_eq!(c.value(x), Value::Point { x: 2., y: 3. });
        assert_eq!(c.value(a), Value::Point { x: 3., y: 4. });
        assert!(c.id("eq1").is_none());
        assert_eq!(line(&c, "g"), g);

        let mut c = load("X=(2,3)\ng: y=2x+1").unwrap();
        let x = c.id("X").unwrap();
        for n in 1..=4 {
            exec(&mut c, &format!("X=({n},t)")).unwrap();
            assert_eq!(line(&c, "X"), (-1., 0., n as f64));
            assert_eq!(c.equation_form(x), Some(&EquationForm::User));
            let checkpoint = c.checkpoint();
            exec(&mut c, "h: x+y=2").unwrap();
            c.discard_since(checkpoint);
            assert_eq!(line(&c, "g"), g);
            assert_eq!(line(&c, "X"), (-1., 0., n as f64));
            exec(&mut c, "X=(2,3)").unwrap();
            assert_eq!(c.equation_form(x), None);
            assert_eq!(c.equations.len(), 2);
        }
    }

    #[test]
    fn a_missing_coordinate_in_the_file_is_not_a_free_parameter() {
        let mut c = Construction::new();
        c.set_file_labels(true);
        assert!(exec(&mut c, "X=(1,t)").is_err());
        assert_eq!(c.len(), 0);
        c.end_file_slots();
        let line = exec(&mut c, "X=(1,t)").unwrap().unwrap();
        assert_eq!(c.id("eq1"), Some(line));
        assert!(c.is_parametric_line(line));
    }

    #[test]
    fn parametric_line_replacements_keep_the_line_form_and_live_dependents() {
        for (initial, form) in [
            ("X: y = 2x+1", EquationForm::User),
            ("X = Line(A, B)", EquationForm::Implicit),
        ] {
            let mut c = load(&format!("A=(0,0)\nB=(1,1)\n{initial}\np=x(X)\ng: y=3x+1")).unwrap();
            let x = c.id("X").unwrap();
            let p = c.id("p").unwrap();
            let g = line(&c, "g");
            for (edit, abc, parametric) in [
                ("X = (1,t)", (-1., 0., 1.), true),
                ("X: y=2x+1", (-2., 1., -1.), false),
                ("X = (2t,3t+1)", (-3., 2., -2.), true),
                ("X = Line(A,B)", (-1., 1., 0.), false),
                ("X = (1,t)", (-1., 0., 1.), true),
                ("X = Line((0,0),(1,1))", (-1., 1., 0.), false),
            ] {
                assert_eq!(
                    exec(&mut c, edit).unwrap_or_else(|e| panic!("{initial} then {edit}: {e}")),
                    Some(x)
                );
                assert_eq!(line(&c, "X"), abc, "{edit}");
                assert_eq!(c.value(p), Value::Number(abc.0), "{edit}");
                assert_eq!(c.equation_form(x), Some(&form), "{edit}");
                assert_eq!(c.is_parametric_line(x), parametric, "{edit}");
                assert_eq!(line(&c, "g"), g);
                assert!(c.id("eq1").is_none());
                assert_eq!(c.equations.len(), 2);
            }
        }
    }

    #[test]
    fn parametric_line_cycles_preserve_the_old_equation_and_its_readers() {
        let mut c = load("A=(0,0)\nB=(1,1)\nX=Line(A,B)\ng: y=2x+1\na=3").unwrap();
        let x = c.id("X").unwrap();
        let g = line(&c, "g");
        let checkpoint = c.checkpoint();
        exec(&mut c, "X=(a,t)").unwrap();
        assert!(c.rollback(checkpoint).is_err());
        let q = exec(&mut c, "Q=(x(X),0)").unwrap().unwrap();
        let count = c.len();
        let before = c.equation_coefficients(x).unwrap();
        assert!(exec(&mut c, "X=(x(Q),t)").is_err());
        assert_eq!(c.equation_coefficients(x).as_ref(), Some(&before));
        assert_eq!(c.len(), count);
        assert_eq!(line(&c, "X"), (-1., 0., 3.));
        assert_eq!(c.value(q), Value::Point { x: -1., y: 0. });
        assert_eq!(c.equation_form(x), Some(&EquationForm::Implicit));
        exec(&mut c, "X=Line(A,B)").unwrap();
        assert!(c.equation_coefficients(x).is_none());
        c.set_number(c.id("a").unwrap(), 4.).unwrap();
        assert_eq!(line(&c, "X"), (-1., 1., 0.));
        let at = c.checkpoint();
        exec(&mut c, "h: y=3x+1").unwrap();
        c.rollback(at).unwrap();
        exec(&mut c, "X=(2t,3t+1)").unwrap();
        assert_eq!(line(&c, "X"), (-3., 2., -2.));
        assert_eq!(c.value(q), Value::Point { x: -3., y: 0. });
        assert_eq!(line(&c, "g"), g);
        assert_eq!(c.equations.len(), 2);
    }

    // A reduced mutation of locusdriver. The new input Q follows X
    // in the original construction, so changing X also changes its rank.
    #[test]
    fn parametric_line_can_read_a_later_point_on_a_locus() {
        let mut c = load(
            "A=(1,1)\nB=(4,2)\nc=Circle(A,2)\nE=Point(c)\nF=Midpoint(E,B)\n\
             f=Locus(F,E)\nP=Point(f,0.0004)\nX=(x(P)+1,y(P))\nQ=Point(f,0.9996)",
        )
        .unwrap();
        let id = c.id("X").unwrap();
        let n = c.len();
        let q = c.id("Q").unwrap();
        let Value::Point { x, .. } = c.value(q) else {
            panic!("Q must be a point")
        };
        assert_eq!(exec(&mut c, "X = (x(Q) + 1, M)").unwrap(), Some(id));
        assert_eq!(c.len(), n);
        assert!(c.id("eq1").is_none() && c.id("M").is_none());
        assert!(c.is_parametric_line(id));
        assert_eq!(line(&c, "X"), (-1., 0., x + 1.));
    }

    #[test]
    fn parametric_line_cannot_replace_x_with_its_own_coordinate() {
        let mut c = load("X=(2,3)").unwrap();
        let x = c.id("X").unwrap();
        let count = c.len();
        assert!(exec(&mut c, "X=(x(X), t)").is_err());
        assert_eq!(c.len(), count);
        assert!(c.id("eq1").is_none() && c.id("t").is_none());
        assert_eq!(c.value(x), Value::Point { x: 2., y: 3. });
    }

    #[test]
    fn parametric_line_keeps_its_user_form_and_intersects_inline() {
        use crate::kernel::text::ValueTemplate;
        let c = load("X=(s,2s)\nA=Intersect[X=(s,s),x+y=2]").unwrap();
        let id = c.id("eq1").unwrap();
        assert!(c.is_parametric_line(id));
        assert_eq!(line(&c, "eq1"), (-2.0, 1.0, 0.0));
        assert_eq!(
            c.template_value_string(id, ValueTemplate::Xml).as_deref(),
            Some("X = (s, (2 * s))")
        );
        assert_eq!(c.value(c.id("A").unwrap()), Value::Point { x: 1.0, y: 1.0 });
        assert!(c.id("s").is_none() && c.id("X").is_none());
    }

    #[test]
    fn parametric_line_uses_live_affine_coefficients_and_a_local_parameter() {
        let mut c =
            load("m = 4\ng: X = (1 + 2*u, 3 + m*u)\nA = Intersect(g, x=3)\nX = (7, t)").unwrap();
        assert_eq!(line(&c, "g"), (-4.0, 2.0, -2.0));
        assert_eq!(line(&c, "eq1"), (-1.0, 0.0, 7.0));
        assert_eq!(c.value(c.id("A").unwrap()), Value::Point { x: 3.0, y: 7.0 });
        c.set_number(c.id("m").unwrap(), 1.0).unwrap();
        assert_eq!(line(&c, "g"), (-1.0, 2.0, -5.0));
        assert_eq!(c.value(c.id("A").unwrap()), Value::Point { x: 3.0, y: 4.0 });
        assert!(c.id("u").is_none() && c.id("t").is_none());
    }

    #[test]
    fn parametric_line_does_not_capture_known_coordinates() {
        let c = load("s=4\nX=(s,2s)").unwrap();
        assert_eq!(c.value(c.id("X").unwrap()), Value::Point { x: 4.0, y: 8.0 });
    }

    /// `other-inline-parabola` in the recording of the redefinitions.
    #[test]
    fn a_quadratic_operand_in_one_free_name_is_a_parabola() {
        let mut c = load("q = 1").unwrap();
        exec(&mut c, "A=Intersect(X=(u,u^2),x+y=2)").unwrap();
        let points = ["A_{1}", "A_{2}"].map(|label| match c.value(c.id(label).unwrap()) {
            Value::Point { x, y } => (x, y),
            other => panic!("{other:?}"),
        });
        for ((x, y), (a, b)) in points.into_iter().zip([(1.0, 1.0), (-2.0, 4.0)]) {
            assert!((x - a).abs() < 1e-9 && (y - b).abs() < 1e-9, "{points:?}");
        }
    }

    #[test]
    fn line_coefficients_from_multivariate_calls_are_evaluated_and_printed() {
        use crate::kernel::text::ValueTemplate;

        let literal = load("s(x,y)=x+y\neq1 : s(1,2)*x=1").unwrap();
        assert_eq!(line(&literal, "eq1"), (3.0, 0.0, -1.0));
        assert_eq!(
            literal
                .template_value_string(literal.id("eq1").unwrap(), ValueTemplate::Xml)
                .as_deref(),
            Some("((1 + 2) * x) = 1")
        );

        let mut dependent = load("m = 0\ns(x,y) = m * x\ng: y = s(1,2) * x").unwrap();
        dependent
            .set_number(dependent.id("m").unwrap(), 4.0)
            .unwrap();
        assert_eq!(line(&dependent, "g"), (-4.0, 1.0, 0.0));

        let mut c = load("s(x,y) = x + y\na = 1\ng: s(a,2) * x = 1").unwrap();
        let g = c.id("g").unwrap();
        assert_eq!(line(&c, "g"), (3.0, 0.0, -1.0));
        assert_eq!(
            c.template_value_string(g, ValueTemplate::Xml).as_deref(),
            Some("((1 + 2) * x) = 1")
        );
        c.set_number(c.id("a").unwrap(), 4.0).unwrap();
        assert_eq!(line(&c, "g"), (6.0, 0.0, -1.0));
        assert_eq!(
            c.template_value_string(g, ValueTemplate::Xml).as_deref(),
            Some("((4 + 2) * x) = 1")
        );
    }

    #[test]
    fn an_explicitly_displayed_line_updates_its_expanded_calls() {
        let mut c = load("n = 0\ng: y = (x+n)-n\nf(x) = g(x)\na = f(1)").unwrap();
        let [g, n, a] = ["g", "n", "a"].map(|label| c.id(label).unwrap());
        c.set_equation_form(g, EquationForm::Explicit).unwrap();
        assert_eq!(c.value(a), Value::Number(1.0));
        let coefficients = c.raw_line(g).unwrap();
        c.set_number(n, 9_007_199_254_740_992.0).unwrap();
        assert_eq!(c.raw_line(g).unwrap(), coefficients);
        assert_eq!(c.value(a), Value::Number(0.0));
    }

    #[test]
    fn repeated_line_expansion_in_a_constant_function_still_has_a_work_limit() {
        let mut c = load("g: y = x+x").unwrap();
        let source = format!("f(x) = {}1{}", "g(".repeat(24), ")".repeat(24));
        let error = exec(&mut c, &source).unwrap_err();
        assert!(
            error.to_string().contains("too large to evaluate"),
            "{error}"
        );
    }

    #[test]
    fn linear_equations_make_lines_with_raw_coefficients() {
        let c = load(
            "a: 2x + 3y = 6\n\
             b: y = 2x + 1\n\
             d: x = 3\n\
             g: 3x - y + 2 = 0\n\
             e: 2 = y\n",
        )
        .unwrap();
        // the coefficients of the normal form `lhs - rhs`
        assert_eq!(line(&c, "a"), (2.0, 3.0, -6.0));
        assert_eq!(line(&c, "b"), (-2.0, 1.0, -1.0));
        assert_eq!(line(&c, "d"), (1.0, 0.0, -3.0));
        assert_eq!(line(&c, "g"), (3.0, -1.0, 2.0));
        assert_eq!(line(&c, "e"), (0.0, -1.0, 2.0));
        assert_eq!(c.kind(c.id("a").unwrap()), Kind::Line);
    }

    #[test]
    fn quadratic_equations_make_conics() {
        let c = load(
            "c: x^2 + y^2 = 9\n\
             k: (x - 1)^2 + (y + 2)^2 = 4\n\
             e: x^2/4 + y^2/9 = 1\n\
             p: y = x^2 - 3\n\
             h: x y = 1\n",
        )
        .unwrap();
        let circle = conic(&c, "c");
        assert_eq!(circle.ty, ConicType::Circle);
        assert_eq!(circle.matrix, [1.0, 1.0, -9.0, 0.0, 0.0, 0.0]);
        let translated = conic(&c, "k");
        assert_eq!(translated.ty, ConicType::Circle);
        assert!(close(translated.midpoint[0], 1.0) && close(translated.midpoint[1], -2.0));
        assert!(close(translated.half_axes[0], 2.0));
        let ellipse = conic(&c, "e");
        assert_eq!(ellipse.ty, ConicType::Ellipse);
        // the coefficients [0.25, 1/9, -1] stay below the smallest size
        // GeoGebra keeps, so the classification scales the matrix by 4
        assert_eq!(ellipse.matrix, [1.0, 4.0 / 9.0, -4.0, 0.0, 0.0, 0.0]);
        assert!(close(ellipse.half_axes[0], 3.0) && close(ellipse.half_axes[1], 2.0));
        assert_eq!(conic(&c, "p").ty, ConicType::Parabola);
        let hyperbola = conic(&c, "h");
        assert_eq!(hyperbola.ty, ConicType::Hyperbola);
        // the xy coefficient 0.5 is below the smallest size, so the matrix
        // is scaled by 2
        assert_eq!(hyperbola.matrix, [0.0, 0.0, -2.0, 1.0, 0.0, 0.0]);
        assert_eq!(c.kind(c.id("c").unwrap()), Kind::Conic);
    }

    #[test]
    fn a_conic_copy_and_derivative_follow_redefinition() {
        let mut c = load("n = 1\nB20: y = n x^2\nD20 = B20\ng = B20'").unwrap();
        let [n, original, copy, derivative] =
            ["n", "B20", "D20", "g"].map(|label| c.id(label).unwrap());
        assert_eq!(c.function_value(derivative, 2.0), Some(4.0));
        c.set_number(n, 2.0).unwrap();
        assert_eq!(c.function_value(derivative, 2.0), Some(8.0));
        assert_eq!(
            c.conic(copy).unwrap().matrix,
            c.conic(original).unwrap().matrix
        );

        assert_eq!(exec(&mut c, "B20: y^2 + x = x^2").unwrap(), Some(original));
        assert_eq!(c.id("D20"), Some(copy));
        assert_eq!(
            c.conic(copy).unwrap().matrix,
            [-1.0, 1.0, 0.0, 0.0, 0.5, 0.0]
        );
        assert_eq!(c.value(derivative), Value::Undefined);
    }

    #[test]
    fn a_general_quadratic_and_degenerate_conics() {
        let c = load(
            "q: 3x^2 - 2x y + y^2 + x - 5 = 0\n\
             i: x^2 - y^2 = 0\n\
             s: (x + 1)^2 + y^2 = 0\n",
        )
        .unwrap();
        let q = conic(&c, "q");
        // a x² + b xy + c y² + dx + ey + f = 0 gives the matrix
        // [a, c, f, b/2, d/2, e/2]
        assert_eq!(q.matrix, [3.0, 1.0, -5.0, -1.0, 0.5, 0.0]);
        assert_eq!(q.ty, ConicType::Ellipse);
        assert_eq!(conic(&c, "i").ty, ConicType::IntersectingLines);
        let point = conic(&c, "s");
        assert_eq!(point.ty, ConicType::SinglePoint);
        assert!(close(point.midpoint[0], -1.0) && close(point.midpoint[1], 0.0));
    }

    #[test]
    fn a_degree_zero_equation_makes_an_undefined_line() {
        let c = load("a: 0x + 0y = 1\nb: 2 = 2\n").unwrap();
        for label in ["a", "b"] {
            assert_eq!(c.kind(c.id(label).unwrap()), Kind::Line);
            assert_eq!(c.value(c.id(label).unwrap()), Value::Undefined);
        }
    }

    #[test]
    fn coefficients_that_read_objects_update_with_them() {
        let mut c = load("m = 2\nb = 1\na: y = m x + b\nr = 3\nk: x^2 + y^2 = r^2\n").unwrap();
        // the normal form of `y = m x + b` is `-m x + y - b`
        assert_eq!(line(&c, "a"), (-2.0, 1.0, -1.0));
        assert!(matches!(c.def(c.id("a").unwrap()), Def::Equation(_)));
        assert_eq!(conic(&c, "k").ty, ConicType::Circle);
        assert!(close(conic(&c, "k").half_axes[0], 3.0));
        // the slider steps of the golden cases
        c.set_number(c.id("m").unwrap(), 3.0).unwrap();
        c.set_number(c.id("b").unwrap(), -2.0).unwrap();
        assert_eq!(line(&c, "a"), (-3.0, 1.0, 2.0));
        c.set_number(c.id("r").unwrap(), 5.0).unwrap();
        assert!(close(conic(&c, "k").half_axes[0], 5.0));
        // a coefficient that becomes zero: the line loses both its x and y
        c.set_number(c.id("r").unwrap(), 0.0).unwrap();
        assert_eq!(conic(&c, "k").ty, ConicType::SinglePoint);
        let mut c = load("m = 1\na: m x = 2\n").unwrap();
        assert_eq!(line(&c, "a"), (1.0, 0.0, -2.0));
        c.set_number(c.id("m").unwrap(), 0.0).unwrap();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Undefined);
        c.set_number(c.id("m").unwrap(), 1.0).unwrap();
        assert_eq!(line(&c, "a"), (1.0, 0.0, -2.0));
    }

    #[test]
    fn equations_that_mention_an_axis() {
        // `xAxis` and `yAxis` stay reserved names inside equations: a
        // command that reads the axis line still gives its number
        // (`y = Slope(xAxis)` is the line y = 0, `y = Distance(A, yAxis)`
        // with A = (3, 0) the line y = 3, as in GeoGebra), while the axis
        // itself is no number, so an equation that reads it as one is
        // refused — GeoGebra refuses these lines too (``Illegal
        // multiplication -1 * yAxis``). So is a line that would relabel
        // an axis.
        let c = load("A = (3, 0)\na: y = Slope(xAxis)\nb: y = Distance(A, yAxis)\n").unwrap();
        assert_eq!(line(&c, "a"), (0.0, 1.0, 0.0));
        assert_eq!(line(&c, "b"), (0.0, 1.0, -3.0));
        for refused in [
            "c: xAxis = yAxis",
            "d: y = xAxis",
            "e: xAxis + y = 1",
            "f: 2xAxis = 3",
            "g: y = x(xAxis)",
            "xAxis: 2x = 4",
            "yAxis = 3",
        ] {
            let Err(why) = load(refused) else {
                panic!("`{refused}` should be refused");
            };
            assert!(
                why.message.contains("cannot be used in an expression")
                    || why.message.contains("already exists"),
                "`{refused}` refused with `{}`",
                why.message
            );
        }
    }

    #[test]
    fn an_equation_may_read_the_coordinates_of_a_point() {
        let mut c = load("A = (1, 5)\na: x(A) + y = 2\n").unwrap();
        // `x(A)` is no variable of the equation: it belongs to the
        // constant coefficient, as in GeoGebra, so the line is
        // y = 2 - x(A)
        assert_eq!(line(&c, "a"), (0.0, 1.0, -1.0));
        c.move_point(c.id("A").unwrap(), 3.0, 0.0).unwrap();
        assert_eq!(line(&c, "a"), (0.0, 1.0, 1.0));
    }

    #[test]
    fn y_is_the_variable_and_a_label_y_is_not_an_object() {
        // `y` inside the equation is the variable, never an object
        let c = load("a: y = 2x + 1\n").unwrap();
        assert!(c.id("y").is_none());
        assert!(c.id("x").is_none());
        assert!(matches!(c.def(c.id("a").unwrap()), Def::Equation(_)));
    }

    #[test]
    fn a_variable_exponent_reclassifies_an_equation() {
        let mut c = Construction::new();
        let n = exec(&mut c, "n = 3").unwrap().unwrap();
        let a = exec(&mut c, "a: x^n + y = 1").unwrap().unwrap();
        assert_eq!(c.kind(a), Kind::ImplicitCurve);
        c.set_number(n, 2.0).unwrap();
        assert_eq!(c.kind(a), Kind::Conic);
        c.set_number(n, 1.0).unwrap();
        assert_eq!(c.kind(a), Kind::Line);
        // `y = <rhs in x>` is still the function form, whatever the exponent
        exec(&mut c, "f: y = x^n").unwrap();
        assert_eq!(c.kind(c.id("f").unwrap()), Kind::Function);
        // an exponent that is no number at all makes an implicit curve
        for script in ["a: x^0.5 = 1\n", "a: x^-1 = 1\n", "a: x^x = 1\n"] {
            let mut c = Construction::new();
            let id = exec(&mut c, script).unwrap().unwrap();
            assert!(c.is_expression_implicit(id), "{script}");
        }
    }

    #[test]
    fn terms_merged_to_zero_disappear_together() {
        let c = load(
            "a: x = x\n\
             b: x + y = x + y\n\
             d: x = x + 1\n\
             e: 2x + y = 2x + 5\n\
             f: x^2 - x^2 + y = 1\n\
             g: x^2 + y^2 = 1 + x^2\n\
             h: (x + 1)(x - 1) = y\n\
             k: y = x^2 + y\n\
             l: x^2 + 2x y + y^2 = x^2\n\
             m: (x + y)(x - y) = 1\n",
        )
        .unwrap();
        // the cancelled monomials leave no term behind: `x = x` is the
        // undefined line (0, 0, 0) and `x = x + 1` the undefined (0, 0, -1)
        for label in ["a", "b", "d"] {
            assert_eq!(c.kind(c.id(label).unwrap()), Kind::Line, "{label}");
            assert_eq!(c.value(c.id(label).unwrap()), Value::Undefined, "{label}");
        }
        assert_eq!(line(&c, "e"), (0.0, 1.0, -5.0));
        assert_eq!(line(&c, "f"), (0.0, 1.0, -1.0));
        assert_eq!(conic(&c, "g").ty, ConicType::ParallelLines);
        assert_eq!(conic(&c, "g").matrix, [0.0, 1.0, -1.0, 0.0, 0.0, 0.0]);
        assert_eq!(conic(&c, "h").ty, ConicType::Parabola);
        assert_eq!(conic(&c, "h").matrix, [1.0, 0.0, -1.0, 0.0, 0.0, -0.5]);
        assert_eq!(conic(&c, "k").ty, ConicType::DoubleLine);
        assert_eq!(conic(&c, "l").ty, ConicType::IntersectingLines);
        assert_eq!(conic(&c, "m").ty, ConicType::Hyperbola);
        assert_eq!(conic(&c, "m").matrix, [1.0, -1.0, -1.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_constant_folded_zero_coefficient_drops_the_merged_term() {
        let mut c = load("a = 1\nf: x + a = x + 2\n").unwrap();
        // the merged `x` terms are consumed although their sum folds to the
        // constant 0, so `a - 2` alone remains: the undefined line (0, 0, -1)
        assert_eq!(c.kind(c.id("f").unwrap()), Kind::Line);
        assert_eq!(c.value(c.id("f").unwrap()), Value::Undefined);
        c.set_number(c.id("a").unwrap(), 4.0).unwrap();
        assert_eq!(c.value(c.id("f").unwrap()), Value::Undefined);
        // a merged term that keeps a variable survives the fold
        let c = load("a = 1\nf: x + a x = x + 2\n").unwrap();
        assert_eq!(line(&c, "f"), (1.0, 0.0, -2.0));
    }

    #[test]
    fn digit_prefixed_names_and_coordinate_calls_read_as_products() {
        let c = load(
            "a: 2xy = 1\n\
             b: 2 xy = 3\n\
             d: x(y) = 1\n\
             e: x(y + 1) = 1\n\
             g: y = x(x + 1)\n\
             h: y(x) = 1\n\
             k: x(3) = 1\n",
        )
        .unwrap();
        // `2xy` is 2*x*y; `xy` alone on the left stays one unknown name
        assert_eq!(conic(&c, "a").ty, ConicType::Hyperbola);
        assert_eq!(conic(&c, "b").ty, ConicType::Hyperbola);
        assert_eq!(conic(&c, "d").ty, ConicType::Hyperbola);
        // x(y + 1) = x y + x
        assert_eq!(conic(&c, "e").ty, ConicType::Hyperbola);
        assert_eq!(conic(&c, "g").ty, ConicType::Parabola);
        assert_eq!(conic(&c, "h").ty, ConicType::Hyperbola);
        assert_eq!(line(&c, "k"), (3.0, 0.0, -1.0));
        let mut c = Construction::new();
        let err = exec(&mut c, "a: xy = 1").unwrap_err();
        assert!(err.contains("unknown object `xy`"), "{err}");
    }

    #[test]
    fn equation_arguments_are_substituted_simultaneously() {
        let mut c = load(
            "n = 2\nF(a,b,c) = a + n b + 3 c\n\
             e: F(y,x,1) = 3\ng: F(x,1,y) = 3\nh: F(F(x,y,0),y,1) = 3",
        )
        .unwrap();
        assert_eq!(line(&c, "e"), (2.0, 1.0, 0.0));
        assert_eq!(line(&c, "g"), (1.0, 3.0, -1.0));
        assert_eq!(line(&c, "h"), (1.0, 4.0, 0.0));
        c.set_number(c.id("n").unwrap(), 4.0).unwrap();
        assert_eq!(line(&c, "e"), (4.0, 1.0, 0.0));
        assert_eq!(line(&c, "h"), (1.0, 8.0, 0.0));
    }

    #[test]
    fn equation_calls_keep_named_arguments_and_both_iterators_distinct() {
        let mut c = load(
            "n = 2\nF(a,b,c) = a + 5 c + Sum(b*j, j, 1, 2)\n\
             G(a,b,c) = a + 2 b + 3 c\ne: G(y,n,x) = 10\n\
             h: Sum(F(x,k,y), k, 1, n) = 10",
        )
        .unwrap();
        assert_eq!(line(&c, "e"), (3.0, 1.0, -6.0));
        assert_eq!(line(&c, "h"), (2.0, 10.0, -1.0));
        c.set_number(c.id("n").unwrap(), 3.0).unwrap();
        assert_eq!(line(&c, "e"), (3.0, 1.0, -4.0));
        assert_eq!(line(&c, "h"), (3.0, 15.0, 8.0));
    }

    #[test]
    fn large_call_iterators_respect_an_enclosing_evaluation_deadline() {
        let c = load("F(a,b,c) = a + 2 b + 3 c").unwrap();
        let parsed = parse::parse_equation_left(&c, "Sum(F(x,k,y), k, 1, 100000)").unwrap();
        let entry = super::super::Entry::new(&c, parsed, true);
        let mut b = Builder::function(&entry);
        let before = super::super::work_done();
        super::super::with_evaluation_budget(256, || {
            assert!(b.expand(&c, entry.root).is_err());
        });
        let spent = super::super::work_done() - before;
        assert!(spent <= 256, "spent {spent}");
    }

    #[test]
    fn full_equation_calls_check_arity_and_both_limits() {
        let c = load("F(a,b,c) = a + b + c").unwrap();
        let f = c.id("F").unwrap();
        let mut b = Builder::empty();
        let x = b.push(Node::Var);
        let y = b.push(Node::VarY);
        let z = b.push(Node::Num(1.0));
        let first = b.push(Node::Item(x));
        b.push(Node::Item(y));
        b.push(Node::Item(z));
        b.push(Node::Item(x));
        assert!(b.inline_full_call(&c, f, first, 4).is_err());
        assert!(b.inline_full_call(&c, f, first, 18).is_err());
        b.limit_expansion(2);
        assert!(b.inline_full_call(&c, f, first, 3).is_err());
        assert!(b.expansion_spent());
        let mut b = Builder::empty();
        b.function_nodes = 1;
        assert!(b.inline_system(&c, f, &[x, y, z]).is_err());
    }

    #[test]
    fn a_function_call_whose_argument_is_a_variable_is_expanded() {
        let c = load("h(x) = 2x\nf: h(x) = y\ng: y + 1 = h(x)\n").unwrap();
        assert_eq!(line(&c, "f"), (2.0, -1.0, 0.0));
        assert_eq!(line(&c, "g"), (-2.0, 1.0, 1.0));
        let c = load("h(x) = x^2\nf: x^2 + y = h(x)\n").unwrap();
        assert_eq!(line(&c, "f"), (0.0, 1.0, 0.0));
        // the expansion follows the objects the function reads
        let mut c = load("w = 2\nh(x) = w x\nf: h(x) = y\n").unwrap();
        assert_eq!(line(&c, "f"), (2.0, -1.0, 0.0));
        c.set_number(c.id("w").unwrap(), -3.0).unwrap();
        assert_eq!(line(&c, "f"), (-3.0, -1.0, 0.0));
        // a call of a constant argument is one constant coefficient
        let c = load("h(x) = 2x\nf: h(2) = 4\n").unwrap();
        assert_eq!(c.value(c.id("f").unwrap()), Value::Undefined);
        // a body that is no polynomial makes no line
        let mut c = Construction::new();
        exec(&mut c, "h(x) = sin(x)").unwrap();
        let id = exec(&mut c, "g: h(x) = y").unwrap().unwrap();
        assert!(c.is_expression_implicit(id));
        // `y = <rhs in x>` stays the function form
        exec(&mut c, "f: y = h(x)").unwrap();
        assert_eq!(c.kind(c.id("f").unwrap()), Kind::Function);
    }

    #[test]
    fn a_function_applied_to_x_keeps_y_eq_rhs_a_function() {
        // `processEquation` checks `isFunctionDependent` before the degree:
        // a right side that applies a function to an argument reading `x`
        // makes `y = <rhs>` a function, however polynomial the body of the
        // function expands to, also through a second function and with an
        // object in the body
        let c = load(
            "h(x) = x^2\n\
             f: y = h(x)\n\
             g: y = h(x) + 1\n\
             k(x) = x + 1\n\
             q(x) = k(x)^2\n\
             p: y = q(x)\n\
             a = 2\n\
             w(x) = a x^2\n\
             r: y = w(x) + x\n\
             m = 2\n\
             n(x) = m x\n\
             s: y = n(x)",
        )
        .unwrap();
        for label in ["f", "g", "p", "r", "s"] {
            let id = c.id(label).unwrap();
            assert_eq!(c.kind(id), Kind::Function, "`{label}`");
            assert!(matches!(c.def(id), Def::Expr(_)), "`{label}`");
        }
        assert_eq!(c.function_value(c.id("f").unwrap(), 3.0), Some(9.0));
        assert_eq!(c.function_value(c.id("g").unwrap(), 3.0), Some(10.0));
        assert_eq!(c.function_value(c.id("p").unwrap(), 2.0), Some(9.0));
        assert_eq!(c.function_value(c.id("r").unwrap(), 2.0), Some(10.0));
        assert_eq!(c.function_value(c.id("s").unwrap(), 3.0), Some(6.0));
        // a step that empties the body keeps the function a function
        let mut c = load("a = 2\nh(x) = a x\nf: y = h(x)").unwrap();
        assert_eq!(c.kind(c.id("f").unwrap()), Kind::Function);
        assert_eq!(c.function_value(c.id("f").unwrap(), 5.0), Some(10.0));
        c.set_number(c.id("a").unwrap(), 0.0).unwrap();
        assert_eq!(c.kind(c.id("f").unwrap()), Kind::Function);
        assert_eq!(c.function_value(c.id("f").unwrap(), 5.0), Some(0.0));
    }

    #[test]
    fn a_call_of_a_constant_argument_keeps_a_line() {
        // `y = h(2)` and `y = h(1) x` apply the function to a constant, so
        // the equation is not function dependent and stays a line, like
        // every function-dependent equation that is not `y = <rhs>`
        let c = load("h(x) = 2x\nf: y = h(2)\ng: y = h(1) x\nk: h(x) = y").unwrap();
        assert_eq!(line(&c, "f"), (0.0, 1.0, -4.0));
        assert_eq!(line(&c, "g"), (-2.0, 1.0, 0.0));
        assert_eq!(line(&c, "k"), (2.0, -1.0, 0.0));
    }

    #[test]
    fn scalar_residuals_are_accepted_but_chained_equations_are_refused() {
        for line in ["a: sin(x) = 0", "a: x / y = 1", "a: sqrt(x) = 1"] {
            let mut c = Construction::new();
            let id = exec(&mut c, line).unwrap().unwrap();
            assert!(c.is_expression_implicit(id), "{line}");
        }
        let err = exec(&mut Construction::new(), "a: x = y = z").unwrap_err();
        assert!(err.contains("only one `=`"), "{err}");
    }

    #[test]
    fn y_of_a_function_form_makes_a_function() {
        let c = load("a: y = sin(x)\nb: y = x^3\n").unwrap();
        assert_eq!(c.kind(c.id("a").unwrap()), Kind::Function);
        assert_eq!(c.kind(c.id("b").unwrap()), Kind::Function);
        assert!(c.function_value(c.id("b").unwrap(), 2.0).is_some());
        // `y = 2` is a line (degree 1), not a function
        let c = load("a: y = 2\n").unwrap();
        assert_eq!(c.kind(c.id("a").unwrap()), Kind::Line);
    }

    #[test]
    fn a_failed_equation_changes_nothing() {
        let mut c = Construction::new();
        exec(&mut c, "A = (0, 0)").unwrap();
        let n = c.len();
        for line in [
            "a: q = 1",
            "a: A = (1, 2)",
            "a: x + A = 1",
            "a: 2x + 3y = 6",
        ] {
            // `q` and `A` are not numbers, a point is not a number;
            // the last one takes the label `a`
            if line == "a: 2x + 3y = 6" {
                exec(&mut c, line).unwrap();
                break;
            }
            assert!(exec(&mut c, line).is_err(), "{line}");
        }
        assert_eq!(c.len(), n + 1);
        assert!(matches!(c.def(c.id("a").unwrap()), Def::Equation(_)));
    }

    #[test]
    fn the_label_of_an_equation_follows_the_rules_of_labels() {
        let mut c = Construction::new();
        exec(&mut c, "a: 2x + 3y = 6").unwrap();
        // the label is taken twice
        assert!(exec(&mut c, "a: x = 1")
            .unwrap_err()
            .contains("already exists"));
        // reserved names stay reserved
        assert!(exec(&mut c, "x: y = 1").unwrap_err().contains("reserved"));
        // a function name is renamed, as `saved-labels-equation-001` records
        exec(&mut c, "sin: y = 1").unwrap();
        assert!(c.id("sin_{1}").is_some());
        // an indexed label
        exec(&mut c, "b_{1}: y = 2x").unwrap();
        assert!(c.id("b_{1}").is_some());
    }

    #[test]
    fn a_colon_also_names_an_ordinary_definition() {
        assert!(load("P: (1, 2)\ns: Segment(P, Q)\nQ: (3, 4)\n").is_err());
        let c = load("P: (1, 2)\nQ: (3, 4)\ns: Segment(P, Q)\n").unwrap();
        assert_eq!(c.value(c.id("P").unwrap()), Value::Point { x: 1.0, y: 2.0 });
        assert_eq!(c.kind(c.id("s").unwrap()), Kind::Segment);
    }
}
