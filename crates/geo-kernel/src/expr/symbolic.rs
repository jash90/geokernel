// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoNumeric.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoText.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/algos/AlgoLaTeX.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/StringTemplate.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoList.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/ExpressionNode.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/arithmetic/Surds.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The symbolic mode of numbers and lists (`HasSymbolicMode`): a number in
//! it prints its definition as a fraction or a surd
//! (`GeoNumeric.toValueString`, `ExpressionNode.toFractionString`).

use super::eval::{Ctx, Env, Lists};
use super::fraction::{FreeFraction, Resolution, Shape};
use super::list::Element;
use super::{IfMode, Node};
use crate::kernel::text::ValueTemplate;
use crate::kernel::{Construction, Def, Error, Id, Kind, Value};
use std::sync::Arc;

mod rationalize;

/// What `GeoNumeric.initSymbolicMode` leaves in the definition's `resolve`
/// cache, which the printer reads until the number is computed again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Cached {
    /// `isFraction` resolved the definition, allowing multiples of π.
    Fraction(Resolution),
    /// `isSimplifiableSurd`: `outer √(inner)`.
    Surd {
        outer: u32,
        inner: u32,
    },
    Rationalized(Arc<rationalize::Fraction>),
}

/// The templates a symbolic number prints in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Template {
    /// `defaultTemplate`: the Algebra view, multiples of π allowed.
    Default,
    /// A dependent LaTeX text whose template supports fractions.
    Latex,
    /// `algebraTemplate`: `√`, no multiples of π (`allowPiHack`).
    Algebra,
    /// `xmlTemplate` and `testTemplate`: full precision, no multiples of π.
    Xml,
}

/// The definition of a number as `Fractions` reads it; `None` for a number
/// without one (`getDefinition() == null`: a slider, a set value).
fn definition(c: &Construction, id: Id) -> Option<FreeFraction> {
    match c.def(id) {
        Def::Expr(_) => {
            let e = super::cas::number_definition(c, id)?;
            let mut root = e.root;
            if matches!(e.nodes[root as usize], Node::If(IfMode::Algo, ..)) {
                let meter = Lists::new(Vec::new());
                let ctx = Ctx::<true> {
                    meter: Some(&meter),
                    ..Ctx::new(c, &e, &Env::None)
                };
                // `AlgoIf.setResult` copies the selected value's definition.
                while matches!(e.nodes[root as usize], Node::If(IfMode::Algo, ..)) {
                    root = ctx.if_alternative(root)?;
                }
            }
            super::fraction::tree_fraction(c, &e, root)
        }
        Def::Number(v) | Def::Angle(v) => super::free_fraction(c, id)
            .or_else(|| super::free_decimal(c, id).map(|_| FreeFraction::decimal_leaf(v))),
        _ => None,
    }
}

/// `Surds.getSimplifiedSurd`: `√v` as `outer √(inner)`, `None` when either
/// part is 1.
fn surd(v: f64) -> Option<(u32, u32)> {
    let (outer, inner) = square_root_parts(v)?;
    (outer != 1 && inner != 1).then_some((outer, inner))
}

fn square_root_parts(v: f64) -> Option<(u32, u32)> {
    if v % 1.0 != 0.0 || v < 0.0 || v >= i32::MAX as f64 {
        return None;
    }
    if v == 0.0 {
        return Some((0, 1));
    }
    let mut rest = v as u32;
    let (mut outer, mut inner) = (1u32, 1u32);
    let mut factor = 2u32;
    while factor <= rest / factor {
        let mut count = 0;
        while rest.is_multiple_of(factor) {
            rest /= factor;
            count += 1;
        }
        // a pair of equal factors moves out of the root
        outer *= factor.pow(count / 2);
        if count % 2 == 1 {
            inner *= factor;
        }
        factor += 1;
    }
    if rest > 1 {
        inner *= rest;
    }
    Some((outer, inner))
}

fn number_value(c: &Construction, id: Id) -> f64 {
    match c.value(id) {
        Value::Number(v) => v,
        _ => f64::NAN,
    }
}

/// The kinds with a symbolic mode (`HasSymbolicMode`).
const SYMBOLIC_KINDS: &[Kind] = &[
    Kind::Number,
    Kind::Angle,
    Kind::List,
    Kind::Text,
    Kind::InputBox,
];

fn takes_symbolic_mode(c: &Construction, id: Id) -> bool {
    SYMBOLIC_KINDS.contains(&c.kind(id))
}

impl Construction {
    /// Whether the object is in symbolic mode (`isSymbolicMode`). A nonempty
    /// list reads the mode of its first element (`GeoList.isSymbolicMode`).
    pub fn symbolic_mode(&self, id: Id) -> bool {
        let mut mode = self.symbolic.contains_key(&id);
        if self.kind(id) != Kind::List {
            return mode;
        }
        let Some(mut list) = self.elements(id) else {
            return false;
        };
        loop {
            // GeoList.setSymbolicMode skips labelled children. The getter
            // still consults the first child, including a named one.
            if let Some(first) = list.object(0) {
                mode = self.symbolic.contains_key(&first);
            }
            match list.get(0) {
                None | Some(Element::Value(Kind::Number | Kind::Angle, _) | Element::Text(_)) => {
                    return mode
                }
                Some(Element::List(nested)) => list = nested,
                _ => return false,
            }
        }
    }

    /// The mode assigned to a list's anonymous children. A named first
    /// element can make the displayed checkbox differ from this setting.
    pub fn list_symbolic_setting(&self, id: Id) -> bool {
        self.kind(id) == Kind::List && self.symbolic.contains_key(&id)
    }

    /// The anonymous numbers that print as fractions in a literal list.
    /// Paths are zero-based, including nested literals. Resolve the visible
    /// prefix in one pass so that each item shares the same expression arena
    /// and definition expansion limit.
    pub fn symbolic_list_numbers(
        &self,
        id: Id,
        limit: usize,
    ) -> std::collections::BTreeMap<Vec<usize>, String> {
        use super::fraction::{coefficient_fractions, Coefficient};
        let mut result = std::collections::BTreeMap::new();
        if !self.list_symbolic_setting(id) {
            return result;
        }
        let Def::Expr(def) = self.def(id) else {
            return result;
        };
        let e = super::entry(self, def);
        let mut paths = Vec::new();
        let mut roots = Vec::new();
        let mut left = limit;
        collect_numbers(
            e,
            e.root,
            &mut left,
            &mut Vec::new(),
            &mut paths,
            &mut roots,
        );
        if roots.is_empty() {
            return result;
        }
        let mut builder = super::equation::Builder::function(e);
        let fractions = coefficient_fractions(self, &mut builder, &roots, &None);
        for (path, fraction) in paths.into_iter().zip(fractions) {
            let (num, den, pi) = match fraction {
                Coefficient::Fraction(n, d) => (n, d, false),
                Coefficient::PiOver(n, d) => (n, d, true),
                Coefficient::Number => continue,
            };
            result.insert(path, format_fraction(self, Template::Default, num, den, pi));
        }
        result
    }

    /// Sets the symbolic mode, as the properties dialog and a saved file do
    /// (`setSymbolicMode`); an object that has no such mode is refused.
    /// A dependent text rebuilds its template and prints its content again.
    pub fn set_symbolic_mode(&mut self, id: Id, on: bool) -> Result<usize, Error> {
        if !takes_symbolic_mode(self, id) {
            return Err(Error::WrongKind {
                label: self.label(id).to_owned(),
                expected: SYMBOLIC_KINDS,
                found: self.kind(id),
            });
        }
        let changed = self.symbolic.contains_key(&id) != on;
        if on {
            self.symbolic.entry(id).or_insert(None);
        } else {
            self.symbolic.remove(&id);
        }
        if changed {
            match self.kind(id) {
                Kind::Text => self.refresh_text_rounding(id),
                Kind::Number => return Ok(self.refresh_symbolic_texts(id)),
                _ => {}
            }
        }
        Ok(0)
    }

    /// Puts a number the input bar made in symbolic mode when its definition
    /// reads as a fraction or a surd (`GeoNumeric.initSymbolicMode`); a list
    /// always goes in (`GeoList.initSymbolicMode`). Whether it went in.
    pub fn init_symbolic_mode(&mut self, id: Id) -> bool {
        let (on, cached) = match self.kind(id) {
            Kind::Number | Kind::Angle => init_number(self, id),
            Kind::List if literal_list(self, id) => (true, None),
            _ => return false,
        };
        if on {
            self.symbolic.insert(id, cached);
        } else {
            self.symbolic.remove(&id);
        }
        on
    }

    /// What decides how a number in symbolic mode prints, beside its value:
    /// 0 when it is in no symbolic mode; a key for caches of its text.
    pub fn symbolic_key(&self, id: Id) -> u64 {
        match self.symbolic.get(&id) {
            None => 0,
            Some(None) => 1,
            Some(Some(Cached::Fraction(_))) => 2,
            Some(Some(Cached::Surd { .. })) => 3,
            Some(Some(Cached::Rationalized(_))) => 4,
        }
    }

    /// Forgets what `initSymbolicMode` cached once the number is computed
    /// again (`ExpressionNode.evaluate` resets `resolve`).
    pub(crate) fn forget_symbolic_resolution(&mut self, id: Id) {
        if let Some(cached) = self.symbolic.get_mut(&id) {
            *cached = None;
        }
    }

    /// The value string of a number in symbolic mode, as the template
    /// prints it (`toFractionString`); `None` when it prints its value as
    /// usual. Only the Algebra and XML templates print fractions here.
    pub fn symbolic_value_string(&self, id: Id, template: ValueTemplate) -> Option<String> {
        let template = match template {
            ValueTemplate::Algebra => Template::Algebra,
            ValueTemplate::Xml | ValueTemplate::Test => Template::Xml,
        };
        symbolic_string(self, id, template)
    }

    /// The Algebra view's value of a number in symbolic mode
    /// (`defaultTemplate`); `None` when it shows its value as usual.
    pub fn symbolic_display_string(&self, id: Id) -> Option<String> {
        symbolic_string(self, id, Template::Default)
    }
}

fn collect_numbers(
    e: &super::Entry,
    root: u32,
    left: &mut usize,
    path: &mut Vec<usize>,
    paths: &mut Vec<Vec<usize>>,
    roots: &mut Vec<u32>,
) {
    let Node::List(first, len) = e.nodes[root as usize] else {
        return;
    };
    for i in 0..len {
        if *left == 0 {
            break;
        }
        *left -= 1;
        let Node::Item(item) = e.nodes[(first + i) as usize] else {
            continue;
        };
        path.push(i as usize);
        match e.nodes[item as usize] {
            Node::List(..) => collect_numbers(e, item, left, path, paths, roots),
            Node::Obj(_) => {}
            Node::Num(n) if n.fract() == 0.0 => {}
            _ if e.tys[item as usize] == super::Ty::Num(0) => {
                paths.push(path.clone());
                roots.push(item);
            }
            _ => {}
        }
        path.pop();
    }
}

/// A list that `AlgebraProcessor.processList` makes as a literal: one with
/// no operations, or a constant one (`{a, b, 7}`, `{2, 3} + {1}`).
fn literal_list(c: &Construction, id: Id) -> bool {
    let Def::Expr(def) = c.def(id) else {
        return false;
    };
    let e = super::entry(c, def);
    let leaf = |i: u32| {
        matches!(
            e.nodes[i as usize],
            Node::Num(_) | Node::Obj(_) | Node::MinusOne
        )
    };
    e.inputs.is_empty()
        || matches!(e.nodes[e.root as usize], Node::List(..))
            && super::children(&e.nodes[e.root as usize]).all(leaf)
}

/// `GeoNumeric.initSymbolicMode`.
fn init_number(c: &Construction, id: Id) -> (bool, Option<Cached>) {
    let Some(definition) = definition(c, id) else {
        return (true, None);
    };
    let mut cached = None;
    if definition.shape != Shape::SimpleFraction {
        // `isFractionNoPi`: `isFraction` caches its resolution
        let resolution = definition.resolve(true, number_value(c, id));
        cached = Some(Cached::Fraction(resolution));
        if matches!(resolution, Resolution::Fraction { pi: false, .. }) && resolution.is_quotient()
        {
            return (true, cached);
        }
    }
    // `isSimplifiableSurd` replaces the cache
    if let Shape::Sqrt(v) = definition.shape {
        if let Some((outer, inner)) = surd(v) {
            return (true, Some(Cached::Surd { outer, inner }));
        }
    }
    if definition.shape == Shape::Other {
        if let Some(rationalized) = rationalize::resolve(c, id) {
            return (true, Some(Cached::Rationalized(Arc::new(rationalized))));
        }
    }
    (false, cached)
}

pub(super) fn formula_inherits_mode(c: &Construction, e: &super::Entry) -> bool {
    let Node::TextCmd(super::TextOp::Formula, first, _) = e.nodes[e.root as usize] else {
        return false;
    };
    let Node::Item(input) = e.nodes[first as usize] else {
        return false;
    };
    matches!(e.nodes[input as usize], Node::Obj(id) if c.kind(id) == Kind::Number && c.symbolic_mode(id))
}

impl<const M: bool> Ctx<'_, M> {
    /// GeoText derives support for fractions from its own symbolic mode.
    /// The numeric object independently controls whether it prints one.
    pub(super) fn symbolic_text_value(&self, id: Id, latex: bool) -> Option<String> {
        if !self.text_symbolic || self.c.kind(id) != Kind::Number || !self.c.symbolic_mode(id) {
            return None;
        }
        if let Def::Expr(def) = self.c.def(id) {
            if self
                .meter
                .is_some_and(|meter| !meter.charge(super::entry(self.c, def).nodes.len() as u64))
            {
                return None;
            }
        }
        symbolic_string(
            self.c,
            id,
            if latex {
                Template::Latex
            } else {
                Template::Default
            },
        )
    }
}

/// The `toValueString` branch that prints `toFractionString`.
fn symbolic_string(c: &Construction, id: Id, template: Template) -> Option<String> {
    let cached = c.symbolic.get(&id)?.as_ref();
    // an angle prints as an angle (`GeoAngle.toValueString`)
    if c.kind(id) != Kind::Number {
        return None;
    }
    let definition = definition(c, id)?;
    // a leaf prints its own rounding (`MySpecialDouble`)
    if definition.shape == (Shape::Leaf { wrapped: false }) {
        return None;
    }
    let value = number_value(c, id);
    let resolution = match cached {
        Some(Cached::Surd { outer, inner }) => {
            return match template {
                Template::Algebra => Some(format!("{outer}\u{221a}({inner})")),
                Template::Default => Some(format!("{outer}sqrt({inner})")),
                Template::Latex => Some(format!(r"{outer} \; \sqrt{{{inner}}}")),
                Template::Xml => None,
            };
        }
        Some(Cached::Fraction(resolution)) => *resolution,
        Some(Cached::Rationalized(fraction)) => return Some(fraction.format(template)),
        None => definition.resolve(
            matches!(template, Template::Default | Template::Latex),
            value,
        ),
    };
    let Resolution::Fraction { num, den, pi } = resolution else {
        return None;
    };
    Some(format_fraction(c, template, num, den, pi))
}

fn format_fraction(c: &Construction, template: Template, num: f64, den: f64, pi: bool) -> String {
    let number = |v: f64| match template {
        Template::Xml => super::commands::text::xml_number(v),
        _ => c.format_display_number(v),
    };
    // `toFractionStringFlat`
    let numerator = if pi {
        let pi = match template {
            Template::Xml => "pi",
            Template::Latex => r"\pi ",
            _ => "\u{3c0}",
        };
        if num == 1.0 {
            pi.to_owned()
        } else if num == -1.0 {
            format!("-{pi}")
        } else {
            let space = if template == Template::Latex {
                r" \; "
            } else {
                ""
            };
            format!("{}{space}{pi}", number(num))
        }
    } else {
        number(num)
    };
    if den == 1.0 {
        numerator
    } else if template == Template::Latex {
        let (sign, top) = numerator
            .strip_prefix('-')
            .map_or(("", numerator.as_str()), |n| ("-", n));
        format!(r"{sign}\frac{{{top}}}{{{}}}", number(den))
    } else {
        format!("{numerator} / {}", number(den))
    }
}

#[cfg(test)]
mod tests {
    use super::surd;
    use crate::kernel::text::ValueTemplate;
    use crate::script::{exec, exec_symbolic};
    use crate::Construction;

    fn symbolic(c: &mut Construction, line: &str) -> bool {
        !exec_symbolic(c, line).expect(line).1.is_empty()
    }

    fn algebra(c: &Construction, label: &str) -> Option<String> {
        c.symbolic_value_string(c.id(label).expect(label), ValueTemplate::Algebra)
    }

    #[test]
    fn fractions_read_the_values_of_selected_numbers() {
        let c = crate::script::load(
            "L = {2, 4}\nk = 1\na = Element(L, k)\nb = RandomElement({5})\nn = (a + b) / 3 / 2\n$symbolic(n, true)",
        )
        .unwrap();
        assert_eq!(algebra(&c, "n").as_deref(), Some("7 / 6"));
    }

    #[test]
    fn symbolic_text_and_formula_recompute_their_fraction_template() {
        let mut c = crate::script::load(
            "n = -1 / 3\n$symbolic(n, true)\nt = Text(n)\nf = FormulaText(n)\ns = \"x = \" + n",
        )
        .unwrap();
        for (name, exact) in [("t", "-1 / 3"), ("f", r"-\frac{1}{3}"), ("s", "x = -1 / 3")] {
            let id = c.id(name).unwrap();
            if name == "f" {
                assert!(c.symbolic_mode(id));
                assert_eq!(c.text(id), Some(exact));
                c.set_symbolic_mode(id, false).unwrap();
            }
            let rounded = c.text(id).unwrap().to_owned();
            assert!(rounded.contains("-0.33"), "{rounded}");
            c.set_symbolic_mode(id, true).unwrap();
            assert_eq!(c.text(id), Some(exact));
            let n = c.id("n").unwrap();
            c.set_symbolic_mode(n, false).unwrap();
            assert_eq!(c.text(id), Some(rounded.as_str()));
            c.set_symbolic_mode(n, true).unwrap();
            assert_eq!(c.text(id), Some(exact));
            c.set_symbolic_mode(id, false).unwrap();
            assert_eq!(c.text(id), Some(rounded.as_str()));
        }
    }

    #[test]
    fn symbolic_list_items_follow_edits_and_the_first_named_child_keeps_its_mode() {
        let mut c = Construction::new();
        exec(&mut c, "n = 2").unwrap();
        exec(&mut c, "L = {n, n/3, 1/2+1/3, pi/2}").unwrap();
        let n = c.id("n").unwrap();
        let list = c.id("L").unwrap();
        c.set_symbolic_mode(list, true).unwrap();
        assert!(!c.symbolic_mode(list));
        assert!(!c.symbolic_mode(n));
        let displayed = c.symbolic_list_numbers(list, 4);
        assert_eq!(displayed.len(), 3);
        assert_eq!(displayed[&vec![1]], "2 / 3");
        assert_eq!(displayed[&vec![2]], "5 / 6");
        assert_eq!(displayed[&vec![3]], "π / 2");
        c.set_number(n, 4.0).unwrap();
        let prefix = c.symbolic_list_numbers(list, 2);
        assert_eq!(prefix.len(), 1);
        assert_eq!(prefix[&vec![1]], "4 / 3");
        c.set_symbolic_mode(n, true).unwrap();
        c.set_symbolic_mode(list, false).unwrap();
        assert!(c.symbolic_mode(list));
        assert!(c.symbolic_list_numbers(list, 4).is_empty());
    }

    #[test]
    fn the_input_bar_puts_fractions_and_surds_in_symbolic_mode() {
        let mut c = Construction::new();
        assert!(symbolic(&mut c, "a = sqrt(8)"));
        assert_eq!(algebra(&c, "a").as_deref(), Some("2\u{221a}(2)"));
        let a = c.id("a").unwrap();
        assert_eq!(c.symbolic_display_string(a).as_deref(), Some("2sqrt(2)"));
        assert!(symbolic(&mut c, "b = 1/2 + 1/3"));
        assert_eq!(algebra(&c, "b").as_deref(), Some("5 / 6"));
        assert!(symbolic(&mut c, "d = 19.69"));
        assert_eq!(algebra(&c, "d").as_deref(), Some("1969 / 100"));
        // a quotient of two whole literals, a decimal, a prime under the
        // root and a multiple of π stay as they are
        assert!(!symbolic(&mut c, "e = 9/4"));
        assert!(!symbolic(&mut c, "g = 0.5 log(10, 0.8)"));
        assert!(!symbolic(&mut c, "h = sqrt(17)"));
        assert!(!symbolic(&mut c, "k = 3pi/2"));
        // a command's result is not initialized
        assert!(!symbolic(&mut c, "m = Length({1/2, 1/3})"));
        // a literal list is
        assert!(symbolic(&mut c, "l = {1/2, 1/3}"));
        assert!(c.symbolic_mode(c.id("l").unwrap()));
    }

    #[test]
    fn a_number_set_symbolic_prints_its_fraction_in_each_template() {
        let mut c = Construction::new();
        exec(&mut c, "f = -13pi/9").unwrap();
        exec(&mut c, "$symbolic(f, true)").unwrap();
        let f = c.id("f").unwrap();
        assert!(c.symbolic_mode(f));
        assert_eq!(
            c.symbolic_display_string(f).as_deref(),
            Some("-13\u{3c0} / 9")
        );
        // the Algebra and XML templates allow no multiples of π
        assert_eq!(algebra(&c, "f"), None);
        exec(&mut c, "$symbolic(f, false)").unwrap();
        assert!(!c.symbolic_mode(f));
        assert_eq!(c.symbolic_display_string(f), None);
        // a point has no symbolic mode
        exec(&mut c, "A = (1, 2)").unwrap();
        assert!(exec(&mut c, "$symbolic(A, true)").is_err());
    }

    #[test]
    fn a_symbolic_conditional_writes_the_selected_fraction() {
        let mut c = Construction::new();
        exec(&mut c, "a = 4").unwrap();
        exec(&mut c, "b = 1").unwrap();
        exec(&mut c, "n = If(b > 0, a / 3, a / 5)").unwrap();
        exec(&mut c, "$symbolic(n, true)").unwrap();
        let n = c.id("n").unwrap();
        assert_eq!(c.symbolic_display_string(n).as_deref(), Some("4 / 3"));
        c.set_number(c.id("b").unwrap(), 0.0).unwrap();
        assert_eq!(c.symbolic_display_string(n).as_deref(), Some("4 / 5"));
    }

    #[test]
    fn a_surd_prints_as_one_until_the_number_is_computed_again() {
        let mut c = Construction::new();
        exec(&mut c, "n = 8").unwrap();
        assert!(symbolic(&mut c, "s = sqrt(n)"));
        assert_eq!(algebra(&c, "s").as_deref(), Some("2\u{221a}(2)"));
        let n = c.id("n").unwrap();
        c.set_number(n, 8.0).unwrap();
        // `ExpressionNode.evaluate` dropped the surd: no fraction either
        assert!(c.symbolic_mode(c.id("s").unwrap()));
        assert_eq!(algebra(&c, "s"), None);
    }

    #[test]
    fn surds_split_off_pairs_of_prime_factors() {
        assert_eq!(surd(8.0), Some((2, 2)));
        assert_eq!(surd(6144.0), Some((32, 6)));
        assert_eq!(surd(72.0), Some((6, 2)));
        // a square or a square-free number has no surd
        assert_eq!(surd(4.0), None);
        assert_eq!(surd(17.0), None);
        assert_eq!(surd(1.0), None);
        assert_eq!(surd(1.3), None);
        assert_eq!(surd(-8.0), None);
    }
}
