// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoNumeratorDenominator.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoNumeratorDenominatorFun.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Fractions.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/MySpecialDouble.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/StringTemplate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `Fractions.getFraction` in the mode used by `AlgoNumeratorDenominatorFun`.
//! Split a function's products, quotients and powers once, then evaluate
//! the numerator and denominator separately at each sample.
//! Also `ExpressionNode.isFraction` (`Fractions.getResolution`), which
//! decides the brackets of a number in a plain-text quotient.

use super::equation::Builder;
use super::eval::{sample_subtree, Ctx, Env, Lists, Local, Val};
use super::{entry, types, Bin, Entry, Lit, Node, Ty};
use crate::kernel::{Construction, Def, Id, Value};
use std::borrow::Cow;

/// `AlgoNumeratorDenominator`: reduce integral parts of the definition, or
/// use the continued fraction of the value if the definition has no such parts.
pub(super) fn number_parts<const M: bool>(ctx: &Ctx<'_, M>, input: u32) -> Option<(f64, f64)> {
    let value = ctx.full_number(input);
    if value.is_nan() {
        return None;
    }
    let parts = |e: &Entry, root| {
        let mut b = Builder::function(e);
        let (n, d) = get_fraction(&mut b, root, true);
        let n = b.number_value(ctx.c, n?)?;
        let d = b.number_value(ctx.c, d?)?;
        if n.is_finite() && d.is_finite() && n == n.round() && d == d.round() {
            let fraction = crate::cas::Rat::new(n as i64 as i128, d as i64 as i128)?;
            Some((fraction.num as f64, fraction.den as f64))
        } else {
            None
        }
    };
    let exact = if let Node::Obj(id) = ctx.node(input) {
        if let Some(source) = ctx.c.construction_source(id) {
            super::parse::parse(ctx.c, source).ok().and_then(|parsed| {
                let entry = Entry::new(ctx.c, parsed, false);
                parts(&entry, entry.root)
            })
        } else if let Def::Expr(def) = ctx.c.def(id) {
            let entry = entry(ctx.c, def);
            parts(entry, entry.root)
        } else {
            None
        }
    } else {
        parts(ctx.e, input)
    };
    Some(exact.unwrap_or_else(|| {
        super::derivative::decimal_to_fraction(value, crate::tol::STANDARD_PRECISION)
    }))
}

pub(super) fn project_function(
    c: &Construction,
    e: &Entry,
    input: u32,
    denominator: bool,
) -> Option<Entry> {
    let mut b = Builder::function(e);
    let (n, d) = get_fraction(&mut b, input, false);
    let root = if denominator {
        d.unwrap_or_else(|| b.push(Node::Num(1.0)))
    } else {
        n?
    };
    let entry = super::function_entry(c, b.finish(c, root).ok()?);
    super::tree_defined(c, &entry).then_some(entry)
}

/// `Fractions.getFraction`: the numerator and denominator trees of the
/// expression at `i`, `None` standing for the implicit 1. With `expand`
/// the sums are put over a common denominator (`AlgoNumeratorDenominator`)
/// and without it they are left alone
/// (`AlgoNumeratorDenominatorFun`).
pub(super) fn get_fraction(b: &mut Builder, i: u32, expand: bool) -> (Option<u32>, Option<u32>) {
    split_fraction(b, i, expand, &mut None)
}

/// The number objects whose definitions `Fractions.checkFraction` splits
/// too. Unlike GeoGebra, it stops following definitions after
/// [`MAX_DEFINITION_DEPTH`] nested objects or [`MAX_DEFINITION_NODES`]
/// copied nodes and leaves the further objects whole.
struct Definitions<'a> {
    c: &'a Construction,
    depth: u32,
    nodes: usize,
}

const MAX_DEFINITION_DEPTH: u32 = super::parse::MAX_NESTING;
const MAX_DEFINITION_NODES: usize = 1 << 16;

fn split_fraction(
    b: &mut Builder,
    i: u32,
    expand: bool,
    definitions: &mut Option<Definitions<'_>>,
) -> (Option<u32>, Option<u32>) {
    split_fraction_memo(b, i, expand, definitions, None)
}

/// The parts of every node one resolution has split so far, by index: the
/// arena is a DAG, and a coefficient subtree that several trees share is
/// split once however many reference it.
type FractionMemo = std::collections::HashMap<u32, (Option<u32>, Option<u32>)>;

fn split_fraction_memo(
    b: &mut Builder,
    i: u32,
    expand: bool,
    definitions: &mut Option<Definitions<'_>>,
    mut memo: Option<&mut FractionMemo>,
) -> (Option<u32>, Option<u32>) {
    if let Some(&(num, den)) = memo.as_deref().and_then(|memo| memo.get(&i)) {
        return (num, den);
    }
    let parts = split_fraction_once(b, i, expand, definitions, memo.as_deref_mut());
    if let Some(memo) = memo {
        memo.insert(i, parts);
    }
    parts
}

fn split_fraction_once(
    b: &mut Builder,
    i: u32,
    expand: bool,
    definitions: &mut Option<Definitions<'_>>,
    mut memo: Option<&mut FractionMemo>,
) -> (Option<u32>, Option<u32>) {
    // `getFraction` always splits recurring decimals and optionally ordinary ones.
    if let Some((num, den)) = literal_fraction(b, i, expand) {
        return (Some(num), Some(den));
    }
    let side = |b: &mut Builder,
                i: u32,
                definitions: &mut Option<Definitions<'_>>,
                memo: Option<&mut FractionMemo>|
     -> (u32, Option<u32>) {
        // checkFraction recurses into a subtree that is itself a node or
        // into the definition of a number object, splits a decimal literal
        // and leaves any other node itself
        match b.node(i) {
            Node::Num(_) => match literal_fraction(b, i, expand) {
                Some((num, den)) => (num, Some(den)),
                None => (i, None),
            },
            Node::Obj(id) => match definitions
                .as_mut()
                .and_then(|definitions| definitions.definition(b, id))
            {
                Some(Definition::Tree(root)) => {
                    let (num, den) = split_fraction_memo(b, root, expand, definitions, memo);
                    if let Some(definitions) = definitions.as_mut() {
                        definitions.depth -= 1;
                    }
                    (num.unwrap_or(root), den)
                }
                Some(Definition::Parts(num, den)) => (num, den),
                None => (i, None),
            },
            Node::Var
            | Node::MinusOne
            | Node::Degree
            | Node::AngleLiteral(_)
            | Node::Bool(_)
            | Node::VarY
            | Node::Local(..) => (i, None),
            _ => {
                let (num, den) = split_fraction_memo(b, i, expand, definitions, memo);
                (num.unwrap_or(i), den)
            }
        }
    };
    let multiply_check = |b: &mut Builder, a: Option<u32>, d: Option<u32>| -> Option<u32> {
        match (a, d) {
            (None, None) => None,
            (Some(a), None) | (None, Some(a)) => Some(a),
            (Some(a), Some(d)) => Some(b.push(Node::Bin(Bin::Mul, a, d))),
        }
    };
    // `FUNCTION`: a function applied to a number splits as its body with
    // the variable replaced by the argument's fraction
    // (followed as deep as the definitions of number objects)
    if let (Node::Apply(f, arg), true, Some((c, depth))) = (
        b.node(i),
        expand,
        definitions.as_ref().map(|d| (d.c, d.depth)),
    ) {
        let (num_r, den_r) = side(b, arg, definitions, memo.as_deref_mut());
        let at = match den_r {
            None => num_r,
            Some(den_r) => b.push(Node::Bin(Bin::Div, num_r, den_r)),
        };
        if depth < MAX_DEFINITION_DEPTH && b.number_value(c, at).is_some() {
            if let Ok(body) = b.inline_function(c, f, at) {
                if let Some(definitions) = definitions.as_mut() {
                    definitions.depth += 1;
                }
                let parts = split_fraction_memo(b, body, expand, definitions, None);
                if let Some(definitions) = definitions.as_mut() {
                    definitions.depth -= 1;
                }
                return parts;
            }
        }
        return (Some(i), None);
    }
    let Node::Bin(op, left, right) = b.node(i) else {
        return (Some(i), None);
    };
    let (num_l, den_l) = side(b, left, definitions, memo.as_deref_mut());
    let (num_r, den_r) = side(b, right, definitions, memo);
    match op {
        Bin::Mul => {
            let num = b.push(Node::Bin(Bin::Mul, num_l, num_r));
            let den = multiply_check(b, den_r, den_l);
            (Some(num), den)
        }
        Bin::Div => {
            let num = multiply_check(b, den_r, Some(num_l));
            let den = multiply_check(b, den_l, Some(num_r));
            (num, den)
        }
        Bin::Pow | Bin::RootPow => {
            let exponent = b.constant_value(right);
            let power_check = |b: &mut Builder, base: Option<u32>, e: u32| -> Option<u32> {
                base.map(|base| b.push(Node::Bin(Bin::Pow, base, e)))
            };
            match exponent {
                Some(e) if e < 0.0 => {
                    // a negative exponent swaps the sides, negated
                    let neg = match b.node(right) {
                        Node::Num(v) => b.push(Node::Num(-v)),
                        _ => {
                            let m = b.push(Node::Num(-1.0));
                            b.push(Node::Bin(Bin::Mul, m, right))
                        }
                    };
                    let den = power_check(b, Some(num_l), neg);
                    let num = match den_l {
                        None => Some(b.push(Node::Num(1.0))),
                        Some(den_l) => power_check(b, Some(den_l), neg),
                    };
                    (num, den)
                }
                _ => {
                    let num = power_check(b, Some(num_l), right);
                    let den = power_check(b, den_l, right);
                    (num, den)
                }
            }
        }
        Bin::Add | Bin::Sub if expand => {
            let l = multiply_check(b, den_r, Some(num_l)).unwrap();
            let r = multiply_check(b, den_l, Some(num_r)).unwrap();
            let num = b.push(Node::Bin(op, l, r));
            let den = multiply_check(b, den_r, den_l);
            (Some(num), den)
        }
        _ => (Some(i), None),
    }
}

/// A coefficient of a polynomial the calculus commands print as GeoGebra
/// does: the reduced fraction `numerator / denominator`, a multiple of π
/// over it, or the number itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Coefficient {
    Number,
    Fraction(f64, f64),
    PiOver(f64, f64),
}

/// `SymbolicPolyFunction.getCoeff` with fractions kept, of the
/// coefficients `roots` of one polynomial: `ExpressionNode.asFraction` is
/// `Fractions.getResolution` allowing π and decimals, which answers a
/// fraction only when the numerator and the denominator it splits the
/// coefficient into are whole. The root `leaf` is read as the leaf the
/// expansion wrapped its coefficient in, where only a decimal literal of
/// its own splits. The numbers themselves are read once for all the parts.
pub(crate) fn coefficient_fractions(
    c: &Construction,
    b: &mut Builder,
    roots: &[u32],
    leaf: &Option<usize>,
) -> Vec<Coefficient> {
    let mut decimals = std::collections::HashMap::new();
    let mut parts = Vec::with_capacity(roots.len());
    let mut definitions = Some(Definitions {
        c,
        depth: 0,
        nodes: 0,
    });
    let mut memo = FractionMemo::new();
    for (k, &root) in roots.iter().enumerate() {
        let decimal = decimal_below(b, root, &mut decimals);
        let part = if decimal {
            (None, None)
        } else if *leaf == Some(k) {
            // `getFraction` of a leaf: only a decimal literal splits
            literal_fraction(b, root, true)
                .map_or((Some(root), None), |(num, den)| (Some(num), Some(den)))
        } else {
            split_fraction_memo(b, root, true, &mut definitions, Some(&mut memo))
        };
        parts.push(part);
    }
    let values = b.number_values(
        c,
        parts
            .iter()
            .flat_map(|(num, den)| [*num, *den].into_iter().flatten()),
    );
    let mut values = values.into_iter();
    let mut next = || values.next().flatten();
    parts
        .iter()
        .map(|(num, den)| {
            let Some(lt) = num.map(|_| next()).flatten() else {
                return Coefficient::Number;
            };
            let den = den.map(|_| next()).flatten();
            resolution(lt, den)
        })
        .collect()
}

/// Whether a decimal literal that is no fraction (`Fractions.isDecimal`)
/// is at or below `i` (`expr.any`), answered once per node of the DAG.
fn decimal_below(b: &Builder, i: u32, decimals: &mut std::collections::HashMap<u32, bool>) -> bool {
    if let Some(&known) = decimals.get(&i) {
        return known;
    }
    // the nodes not yet answered below `i`, in arena order, where the
    // children of a node come first
    let mut order = Vec::new();
    let mut stack = vec![i];
    while let Some(j) = stack.pop() {
        if decimals.contains_key(&j) {
            continue;
        }
        decimals.insert(j, false);
        order.push(j);
        stack.extend(super::children(&b.node(j)));
    }
    order.sort_unstable();
    for j in order {
        let node = b.node(j);
        let mut known = is_decimal(b.lit(j));
        for child in super::children(&node) {
            known |= decimals[&child];
        }
        decimals.insert(j, known);
    }
    decimals[&i]
}

/// The rest of `Fractions.getResolution` once the parts `lt / rt` are
/// known (`None` standing for the implicit denominator): a whole quotient
/// in lowest terms, a multiple of π when the numerator is one, else the
/// number.
fn resolution(lt: f64, den: Option<f64>) -> Coefficient {
    let mut pi = false;
    let mut lt = lt;
    let pi_div = lt / std::f64::consts::PI;
    let left_integer;
    if super::math::is_integer(pi_div) && !super::math::is_zero(pi_div) && pi_div.abs() < 1000.0 {
        // we just divided by π, some tolerance needed
        lt = pi_div;
        pi = true;
        left_integer = super::math::is_integer(lt);
    } else {
        // if no π is involved, all the computations must have been with integers only
        left_integer = lt == super::math::java_round(lt) as f64;
    }
    let Some(rt) = den else {
        // `fraction[1] == null`: a multiple of π counts its denominator as 1
        return if pi {
            Coefficient::PiOver(lt, 1.0)
        } else {
            Coefficient::Number
        };
    };
    let exact = |v: f64| v == super::math::java_round(v) as f64;
    if exact(rt) && left_integer && !super::math::is_zero(rt) && lt.abs() < 1e15 && rt.abs() < 1e15
    {
        let g = (java_gcd(super::math::java_round(lt), super::math::java_round(rt)).unsigned_abs()
            as f64)
            * rt.signum();
        return if pi {
            Coefficient::PiOver(lt / g, rt / g)
        } else {
            Coefficient::Fraction(lt / g, rt / g)
        };
    }
    Coefficient::Number
}

/// A number object's definition as `checkFraction` splits it.
enum Definition {
    /// The copied tree, still to be split.
    Tree(u32),
    /// The constant parts of a free number's definition.
    Parts(u32, Option<u32>),
}

impl Definitions<'_> {
    /// `GeoNumeric.getFraction` of the number object `id`, `None` for an
    /// object that is no number or has no definition.
    fn definition(&mut self, b: &mut Builder, id: Id) -> Option<Definition> {
        if self.depth >= MAX_DEFINITION_DEPTH || !matches!(self.c.value(id), Value::Number(_)) {
            return None;
        }
        let Some(definition) = super::cas::number_definition(self.c, id) else {
            let fraction = super::free_fraction(self.c, id)?;
            let num = b.push(Node::Num(fraction.num));
            let den = fraction.den.map(|den| b.push(Node::Num(den)));
            return Some(Definition::Parts(num, den));
        };
        // The output of a list selection holds the chosen number.
        // It has no fraction expression for the selection command itself.
        if matches!(
            definition.nodes[definition.root as usize],
            Node::ListOp(
                super::ListOp::Element(_)
                    | super::ListOp::ObjectIndex(_)
                    | super::ListOp::Index
                    | super::ListOp::SelectedElement(_),
                ..
            )
        ) {
            return None;
        }
        self.nodes = self.nodes.checked_add(definition.nodes.len())?;
        if self.nodes > MAX_DEFINITION_NODES {
            return None;
        }
        self.depth += 1;
        Some(Definition::Tree(b.append_tree(&definition)))
    }
}

/// What `Fractions.getResolution` reads of a definition: the values of the
/// numerator and denominator `getFraction` splits it into (`None` for the
/// implicit 1), and whether it has a decimal literal (`Fractions.isDecimal`)
/// that keeps it from resolving to a fraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FreeFraction {
    num: f64,
    den: Option<f64>,
    decimal: bool,
    /// What the symbolic mode reads of the definition's root.
    pub(crate) shape: Shape,
}

/// The root of a number's definition as the symbolic mode reads it
/// (`GeoNumeric.initSymbolicMode` and `toValueString`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Shape {
    /// `ExpressionNode.isLeaf`; `wrapped` for a decimal literal that
    /// `MySpecialDouble.isFraction` converts (`isWrappedFraction`).
    Leaf { wrapped: bool },
    /// `ExpressionNode.isSimpleFraction`: a quotient of two whole literals,
    /// negated or not.
    SimpleFraction,
    /// `sqrt` of a number (`Surds.getResolution`), with the argument's value.
    Sqrt(f64),
    #[default]
    Other,
}

/// What `Fractions.getResolution` resolves a definition to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Resolution {
    /// `num / den` in lowest terms with `den > 0`, `num π / den` with
    /// `pi`; a denominator of 1 leaves the numerator alone
    /// (`ExpressionNode.divide(double)`).
    Fraction { num: f64, den: f64, pi: bool },
    /// No fraction: a number.
    Number(f64),
}

impl Resolution {
    /// `resolve.isOperation(DIVIDE)`.
    pub(crate) fn is_quotient(self) -> bool {
        matches!(self, Self::Fraction { den, .. } if den != 1.0)
    }
}

impl FreeFraction {
    /// A definition that is a decimal literal `MySpecialDouble.isFraction`
    /// cannot convert.
    pub(crate) fn decimal_leaf(value: f64) -> Self {
        Self {
            num: value,
            den: None,
            decimal: true,
            shape: Shape::Leaf { wrapped: false },
        }
    }

    /// `Fractions.getResolution` with sums and decimals expanded; `value`
    /// is what the definition evaluates to.
    pub(crate) fn resolve(self, allow_pi: bool, value: f64) -> Resolution {
        if self.decimal {
            return Resolution::Number(value);
        }
        let exact = |v: f64| v == super::math::java_round(v) as f64;
        let mut lt = self.num;
        let mut pi = false;
        let quotient = lt / std::f64::consts::PI;
        let left_integer = if allow_pi
            && super::math::is_integer(quotient)
            && !super::math::is_zero(quotient)
            && quotient.abs() < 1000.0
        {
            // we just divided by π, some tolerance needed
            lt = quotient;
            pi = true;
            super::math::is_integer(lt)
        } else {
            // without π every step must have been whole
            exact(lt)
        };
        let rt = match self.den {
            Some(rt) => rt,
            // keeps the angle dimension: the numerator itself
            None if !pi => return Resolution::Number(self.num),
            None => 1.0,
        };
        if exact(rt)
            && left_integer
            && !super::math::is_zero(rt)
            && lt.abs() < 1e15
            && rt.abs() < 1e15
        {
            let g = (java_gcd(super::math::java_round(lt), super::math::java_round(rt))
                .unsigned_abs() as f64)
                * rt.signum();
            return Resolution::Fraction {
                num: lt / g,
                den: rt / g,
                pi,
            };
        }
        // `numericResolve`
        let ratio = lt / rt;
        if !ratio.is_finite() {
            return Resolution::Number(value);
        }
        Resolution::Number(if pi {
            std::f64::consts::PI * ratio
        } else {
            ratio
        })
    }

    /// `ExpressionNode.isFraction`: whether the resolution, allowing
    /// multiples of π, is a quotient.
    fn is_quotient(self) -> bool {
        if self.decimal {
            return false;
        }
        let exact = |v: f64| v == super::math::java_round(v) as f64;
        let quotient = self.num / std::f64::consts::PI;
        let (lt, pi, left_integer) = if super::math::is_integer(quotient)
            && !super::math::is_zero(quotient)
            && quotient.abs() < 1000.0
        {
            // a multiple of π below the limit, with some tolerance
            (quotient, true, super::math::is_integer(quotient))
        } else {
            (self.num, false, exact(self.num))
        };
        let rt = match self.den {
            Some(rt) => rt,
            // the value itself
            None if !pi => return false,
            None => 1.0,
        };
        const MAX_NUM_DENOMINATOR: f64 = 1e15;
        if !(exact(rt)
            && left_integer
            && !super::math::is_zero(rt)
            && lt.abs() < MAX_NUM_DENOMINATOR
            && rt.abs() < MAX_NUM_DENOMINATOR)
        {
            // `numericResolve` gives a plain number
            return false;
        }
        // `ExpressionNode.divide(double)` keeps the numerator alone when the
        // reduced denominator is 1, and negates it when that is -1
        let gcd = java_gcd(super::math::java_round(lt), super::math::java_round(rt));
        rt.abs() != gcd.unsigned_abs() as f64
    }
}

/// `MySpecialDouble.initFraction`: the power of ten that makes the literal
/// written as `spelling` whole, or `None` when the literal has more than
/// three decimals, a long mantissa or no decimals at all.
fn literal_denominator(spelling: &str) -> Option<f64> {
    let after_last_digit = spelling.strip_suffix('%').unwrap_or(spelling).len();
    let e_position = spelling.find('E').unwrap_or(after_last_digit);
    let mut shift = 0i64;
    if e_position < after_last_digit {
        shift = -spelling
            .get(e_position + 1..after_last_digit)?
            .parse::<i64>()
            .ok()?;
    }
    if after_last_digit < spelling.len() {
        shift += 2;
    }
    let decimals = spelling
        .find('.')
        .map_or(0, |dot| e_position as i64 - dot as i64 - 1);
    let zeros = decimals + shift.max(0);
    if decimals > 3 || e_position > 8 || zeros > 8 || zeros == 0 {
        return None;
    }
    Some(10f64.powi(zeros as i32))
}

/// `MySpecialDouble.asFraction`: the numerator and denominator of a
/// literal that `literal_denominator` turns whole.
fn literal_fraction(b: &mut Builder, i: u32, expand: bool) -> Option<(u32, u32)> {
    let Node::Num(value) = b.node(i) else {
        return None;
    };
    let Lit::Special(_, Some(spelling)) = b.lit(i) else {
        return None;
    };
    let (num, den) = match super::lex::recurring_fraction(spelling) {
        Some(parts) => parts,
        None if expand => {
            let den = literal_denominator(spelling)?;
            (super::math::java_round(den * value) as f64, den)
        }
        None => return None,
    };
    Some((b.push(Node::Num(num)), b.push(Node::Num(den))))
}

/// The fraction of a free number defined by the plain literal `text` of
/// value `value`, `None` when it has no denominator and so is the value.
pub(crate) fn literal_fraction_of(text: &str, value: f64) -> Option<FreeFraction> {
    let spelling = text.strip_prefix('-').unwrap_or(text);
    let den = literal_denominator(spelling)?;
    Some(FreeFraction {
        num: super::math::java_round(den * value) as f64,
        den: Some(den),
        decimal: false,
        shape: Shape::Leaf { wrapped: true },
    })
}

/// `Fractions.isDecimal`: a literal with a decimal point that
/// `MySpecialDouble.isFraction` cannot convert.
fn is_decimal(lit: &Lit) -> bool {
    matches!(lit, Lit::Special(_, Some(spelling))
        if spelling.contains('.') && !spelling.contains('\u{305}')
            && literal_denominator(spelling).is_none())
}

/// `StringTemplate.isSinglePowerArg` in value form fails for a number
/// object whose definition `isFraction`; an argument that is no object
/// stands for the auxiliary number GeoGebra defines by it.
pub(super) fn definition_is_fraction(c: &Construction, e: &Entry, i: u32) -> bool {
    let Node::Obj(id) = e.nodes[i as usize] else {
        return tree_fraction(c, e, i).is_some_and(FreeFraction::is_quotient);
    };
    if !matches!(c.value(id), Value::Number(_)) {
        return false;
    }
    match super::cas::number_definition(c, id) {
        Some(definition) => tree_fraction(c, &definition, definition.root),
        None => super::free_fraction(c, id),
    }
    .is_some_and(FreeFraction::is_quotient)
}

/// `Fractions.getResolution` up to the resolution: the tree at `i` split
/// with sums and decimals expanded, and its parts evaluated.
pub(crate) fn tree_fraction(c: &Construction, e: &Entry, i: u32) -> Option<FreeFraction> {
    let mut seen = vec![false; e.nodes.len()];
    let mut stack = vec![i];
    let mut decimal = false;
    while let Some(j) = stack.pop() {
        if std::mem::replace(&mut seen[j as usize], true) {
            continue;
        }
        if is_decimal(&e.lits[j as usize]) {
            decimal = true;
            break;
        }
        stack.extend(super::children(&e.nodes[j as usize]));
    }
    let mut b = Builder::function(e);
    let mut definitions = Some(Definitions {
        c,
        depth: 0,
        nodes: 0,
    });
    let (num, den) = split_fraction(&mut b, i, true, &mut definitions);
    let value = |part: u32| b.number_value(c, part).unwrap_or(f64::NAN);
    Some(FreeFraction {
        num: value(num?),
        den: den.map(value),
        decimal,
        shape: shape(c, e, i),
    })
}

/// The [`Shape`] of the definition rooted at `i`.
pub(super) fn shape(c: &Construction, e: &Entry, i: u32) -> Shape {
    let unsigned = |i: u32| match e.nodes[i as usize] {
        Node::Bin(Bin::Mul, m, x)
            if matches!(e.nodes[m as usize], Node::MinusOne)
                || e.nodes[m as usize] == Node::Num(-1.0) =>
        {
            x
        }
        _ => i,
    };
    match e.nodes[i as usize] {
        Node::Num(_) | Node::Obj(_) | Node::MinusOne => Shape::Leaf {
            wrapped: matches!(&e.lits[i as usize], Lit::Special(_, Some(spelling))
                if spelling.contains('\u{305}') || literal_denominator(spelling).is_some()),
        },
        Node::Un(super::Un::Sqrt, a) => match super::eval::subtree(c, e, a, 0.0) {
            Val::N(v) => Shape::Sqrt(v),
            _ => Shape::Other,
        },
        _ => match e.nodes[unsigned(i) as usize] {
            Node::Bin(Bin::Div, l, r) => match (e.nodes[unsigned(l) as usize], e.nodes[r as usize])
            {
                (Node::Num(_), Node::Num(_)) => {
                    let value = |j: u32| match super::eval::subtree(c, e, j, 0.0) {
                        Val::N(v) => v,
                        _ => f64::NAN,
                    };
                    if super::math::is_integer(value(l)) && super::math::is_integer(value(r)) {
                        Shape::SimpleFraction
                    } else {
                        Shape::Other
                    }
                }
                _ => Shape::Other,
            },
            _ => Shape::Other,
        },
    }
}

/// `Kernel.gcd`.
fn java_gcd(m: i64, n: i64) -> i64 {
    if m == 0 || n == 0 {
        return m.abs().max(n.abs());
    }
    let (mut p, mut q) = (m, n);
    while p % q != 0 {
        let r = p % q;
        p = q;
        q = r;
    }
    q
}

pub(crate) struct FunctionFraction<'a> {
    construction: &'a Construction,
    tree: Cow<'a, Entry>,
    numerator: u32,
    denominator: Option<u32>,
    budget: Lists,
    system: bool,
    symbolic: Option<&'a crate::cas::Quotient>,
}

impl<'a> FunctionFraction<'a> {
    pub(crate) fn new(construction: &'a Construction, id: Id) -> Option<Self> {
        let Def::Expr(def) = construction.def(id) else {
            return None;
        };
        let source = entry(construction, def);
        let (root, system) = match (construction.value(id), source.nodes[source.root as usize]) {
            (Value::Function, _) => (source.root, false),
            (Value::FunctionNVar, Node::SystemFunction(2, root)) => (root, true),
            (Value::FunctionNVar, Node::Cas(..)) => (source.root, false),
            _ => return None,
        };
        let symbolic = source.cas_quotient(root);
        let mut tree = Cow::Borrowed(source);
        let (numerator, denominator) = match source.nodes[root as usize] {
            Node::Bin(Bin::Mul | Bin::Div | Bin::Pow | Bin::RootPow, ..) => {
                split(construction, tree.to_mut(), root)
            }
            _ => (root, None),
        };
        Some(Self {
            construction,
            tree,
            numerator,
            denominator,
            budget: Lists::new(Vec::new()),
            system,
            symbolic,
        })
    }

    /// Whether the denominator depends on a coordinate.
    pub(crate) fn has_nonconstant_denominator(&self) -> bool {
        if let Some(rational) = self.symbolic {
            return rational.denominator.scalar().is_none();
        }
        let Some(denominator) = self.denominator else {
            return false;
        };
        let mut pending = vec![denominator];
        while let Some(i) = pending.pop() {
            if !self.budget.charge(1) {
                return true;
            }
            let node = self.tree.nodes[i as usize];
            if matches!(node, Node::Var | Node::VarY | Node::Local(..)) {
                return true;
            }
            pending.extend(super::children(&node));
        }
        false
    }

    pub(crate) fn exhausted(&self) -> bool {
        self.budget.over()
    }

    /// The numerator and denominator at the given point.
    pub(crate) fn evaluate(&self, x: f64, y: f64) -> (f64, f64) {
        if let Some(rational) = self.symbolic {
            let variables = [x, y, f64::NAN];
            if !self
                .budget
                .charge((rational.numerator.0.len() + rational.denominator.0.len()) as u64)
            {
                return (f64::NAN, f64::NAN);
            }
            return (
                rational.numerator.value(variables),
                rational.denominator.value(variables),
            );
        }
        let env = if self.tree.function_of_y {
            Env::Value(y)
        } else {
            Env::Pair(x, y)
        };
        let first = Local {
            depth: 0,
            value: Val::N(x),
            run: None,
            vector: false,
            text: None,
            object: None,
            up: None,
            position: 0,
        };
        let second = Local {
            depth: 1,
            value: Val::N(y),
            run: None,
            vector: false,
            text: None,
            object: None,
            up: Some(&first),
            position: 0,
        };
        let ctx = Ctx::<true> {
            meter: Some(&self.budget),
            locals: self.system.then_some(&second),
            ..Ctx::new(self.construction, &self.tree, &env)
        };
        let denominator = self.denominator.map_or(1.0, |i| ctx.fast(i));
        let numerator = ctx.fast(self.numerator);
        (numerator, denominator)
    }
}

fn split(c: &Construction, tree: &mut Entry, node: u32) -> (u32, Option<u32>) {
    match tree.nodes[node as usize] {
        Node::Bin(Bin::Mul, a, b) => {
            let (an, ad) = split(c, tree, a);
            let (bn, bd) = split(c, tree, b);
            (
                multiply(tree, an, bn),
                match (ad, bd) {
                    (Some(a), Some(b)) => Some(multiply(tree, a, b)),
                    _ => ad.or(bd),
                },
            )
        }
        Node::Bin(Bin::Div, a, b) => {
            let (an, ad) = split(c, tree, a);
            let (bn, bd) = split(c, tree, b);
            (
                bd.map_or(an, |d| multiply(tree, an, d)),
                Some(ad.map_or(bn, |d| multiply(tree, bn, d))),
            )
        }
        Node::Bin(Bin::Pow | Bin::RootPow, base, exponent) => {
            let (num, den) = split(c, tree, base);
            // A deep copy gives each FunctionVariable its initial value, 0.
            let value = sample_subtree(c, tree, exponent, 0.0);
            if value < 0.0 {
                let exponent = negate(tree, exponent);
                let numerator = match den {
                    Some(d) => power(tree, d, exponent),
                    None => constant(tree, 1.0),
                };
                (numerator, Some(power(tree, num, exponent)))
            } else {
                (
                    power(tree, num, exponent),
                    den.map(|d| power(tree, d, exponent)),
                )
            }
        }
        _ => (node, None),
    }
}

fn literal(tree: &Entry, i: u32) -> Option<f64> {
    match tree.nodes[i as usize] {
        Node::Num(v) => Some(v),
        Node::MinusOne => Some(-1.0),
        Node::Degree => Some(super::math::PI_180),
        Node::AngleLiteral(v) => Some(v),
        _ => None,
    }
}

fn multiply(tree: &mut Entry, a: u32, b: u32) -> u32 {
    match (literal(tree, a), literal(tree, b)) {
        (_, Some(0.0)) | (Some(1.0), _) => b,
        (_, Some(1.0)) | (Some(0.0), _) => a,
        // ExpressionNode.multiply puts its argument first.
        (_, Some(-1.0)) => {
            let minus_one = push(tree, Node::MinusOne, Ty::Num(0), Lit::default());
            binary(tree, Bin::Mul, minus_one, a)
        }
        _ => binary(tree, Bin::Mul, b, a),
    }
}

fn power(tree: &mut Entry, base: u32, exponent: u32) -> u32 {
    match literal(tree, exponent) {
        Some(0.0) => constant(tree, 1.0),
        Some(1.0) => base,
        _ => binary(tree, Bin::Pow, base, exponent),
    }
}

fn negate(tree: &mut Entry, i: u32) -> u32 {
    match tree.nodes[i as usize] {
        Node::Num(v) => {
            let lit = &tree.lits[i as usize];
            let negated = match lit {
                Lit::Special(decimal, spelling) => Lit::Special(
                    decimal.as_ref().map(super::decimal::Dec::negated),
                    spelling.clone(),
                ),
                _ => Lit::Plain,
            };
            push(tree, Node::Num(-v), tree.tys[i as usize], negated)
        }
        Node::MinusOne => constant(tree, 1.0),
        Node::Bin(Bin::Mul, a, b) if matches!(tree.nodes[b as usize], Node::Degree) => {
            let negative = negate(tree, a);
            binary(tree, Bin::Mul, negative, b)
        }
        _ => {
            let minus_one = push(tree, Node::MinusOne, Ty::Num(0), Lit::default());
            binary(tree, Bin::Mul, minus_one, i)
        }
    }
}

fn constant(tree: &mut Entry, value: f64) -> u32 {
    push(tree, Node::Num(value), Ty::Num(0), Lit::default())
}

fn binary(tree: &mut Entry, op: Bin, a: u32, b: u32) -> u32 {
    let ty = types::scalar_binary_type(op, tree.tys[a as usize], tree.tys[b as usize])
        .expect("a function fraction combines scalar or vector operands");
    push(tree, Node::Bin(op, a, b), ty, Lit::default())
}

fn push(tree: &mut Entry, node: Node, ty: Ty, lit: Lit) -> u32 {
    let i = tree.nodes.len() as u32;
    tree.nodes.push(node);
    tree.lits.push(lit);
    tree.tys.push(ty);
    i
}

#[cfg(test)]
mod tests {
    use super::{literal_denominator, FreeFraction};

    #[test]
    fn literal_denominators_follow_my_special_double() {
        assert_eq!(literal_denominator("2.5"), Some(10.0));
        assert_eq!(literal_denominator("0.125"), Some(1000.0));
        assert_eq!(literal_denominator("1.2345"), None);
        assert_eq!(literal_denominator("2.5000"), None);
        assert_eq!(literal_denominator("5"), None);
        assert_eq!(literal_denominator("50%"), Some(100.0));
        assert_eq!(literal_denominator("1.5E-7"), Some(1e8));
        assert_eq!(literal_denominator("123456789.5"), None);
    }

    #[test]
    fn quotients_need_a_reduced_denominator_other_than_one() {
        let fraction = |num, den| FreeFraction {
            num,
            den,
            decimal: false,
            shape: super::Shape::Other,
        };
        assert!(fraction(10.0, Some(4.0)).is_quotient());
        assert!(fraction(6.0, Some(-4.0)).is_quotient());
        assert!(!fraction(7.0, Some(7.0)).is_quotient());
        assert!(!fraction(-7.0, Some(7.0)).is_quotient());
        assert!(!fraction(2.5, None).is_quotient());
        assert!(fraction(std::f64::consts::PI, Some(2.0)).is_quotient());
        assert!(!fraction(3.0 * std::f64::consts::PI, None).is_quotient());
        assert!(!fraction(std::f64::consts::SQRT_2, None).is_quotient());
        assert!(!FreeFraction {
            num: 25.0,
            den: Some(10.0),
            decimal: true,
            shape: super::Shape::Other,
        }
        .is_quotient());
    }
}
