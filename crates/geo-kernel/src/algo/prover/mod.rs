// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/util/Prover.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoProve.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/AlgoProveDetails.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/ProverBotanasMethod.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/HilbertDimension.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/prover/polynomial/PPolynomial.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The symbolic prover of `Prove` and `ProveDetails`.
//!
//! A statement is decided by the algebraic method: every construction step
//! becomes polynomial equations in the coordinates of its points
//! ([`translate`]), the first two free points are fixed at (0, 0) and
//! (0, 1), and the elimination ideal of the hypotheses together with the
//! negated thesis is computed over the rationals ([`groebner`]). A nonzero
//! elimination ideal proves the statement under the nondegeneracy condition
//! that its generator does not vanish ([`conditions`] reads that generator as
//! geometric conditions). A zero ideal means the statement fails on a
//! component of the configuration space; it is false unless it also holds
//! on one, in which case the dimension of the hypotheses decides between
//! "true on components" and "unknown".
//!
//! The answer depends only on the construction, not on coordinates. Every
//! computation runs under a [`Budget`]; a construction or statement outside
//! the translated subset, or one that exhausts the budget, is
//! [`Outcome::Undecided`]: the kernel does not know what the reference
//! answers.

mod conditions;
mod formula;
mod groebner;
mod int;
mod poly;
mod translate;

use std::cell::Cell;

use crate::algo::{predicate::PredicateDef, Group};
use crate::expr::{Bin, Operand, Slot};
use crate::kernel::{Construction, Def, Id, Kind, Value};
use crate::language::Language;
/// The work allowance of one proof, in term operations weighted by the
/// size of the coefficients involved.
const PROOF_WORK: u64 = 30_000_000;

pub(crate) use groebner::basis as groebner_basis;
pub(crate) use int::Int;
pub(crate) use poly::{Mono, Order, Poly};

/// A work counter. Every operation charges it; an exhausted budget makes the
/// computation give up.
pub(crate) struct Budget {
    remaining: Cell<u64>,
}

impl Budget {
    pub(crate) fn new(units: u64) -> Self {
        Self {
            remaining: Cell::new(units),
        }
    }

    pub(crate) fn charge(&self, units: usize) -> Option<()> {
        let units = u64::try_from(units).ok()?;
        let left = self.remaining.get().checked_sub(units)?;
        self.remaining.set(left);
        Some(())
    }
}

/// The reference's proof results (`Prover.ProofResult`), and the kernel's
/// own "cannot tell".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// True; for `ProveDetails`, under these conditions, sorted as the
    /// reference lists them.
    True(Vec<String>),
    /// True under these conditions of a formula over segments. Those that
    /// are equations of quantities are the same in the relation tool, which
    /// localizes the geometric ones.
    TrueFormula {
        texts: Vec<String>,
        geometric: bool,
    },
    /// True, but a nondegeneracy condition has no geometric reading.
    TrueUnreadable,
    /// True on some components of the configuration only.
    TrueOnComponents,
    False,
    /// The reference gives no answer.
    Unknown,
    /// The kernel cannot reproduce the reference's answer.
    Undecided,
}

/// What `Prove` and `ProveDetails` are asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Question {
    Prove,
    Details,
}

pub(crate) use translate::IntersectionTranslations;
pub(crate) use translate::{shared_point, symbolic_intersection};

/// Decides `statement`, a Boolean object of `c`.
fn decide(
    c: &Construction,
    statement: Id,
    question: Question,
    intersections: &mut IntersectionTranslations,
) -> Outcome {
    if question == Question::Prove && recio_lines_through_origin(c, statement) {
        return Outcome::True(Vec::new());
    }
    let budget = Budget::new(PROOF_WORK);
    let system = match translate::System::build(c, statement, &budget, intersections) {
        Ok(system) => system,
        Err(outcome) => return outcome,
    };
    system
        .decide(c, question, &budget)
        .unwrap_or(Outcome::Undecided)
}

/// Recio fixes the first named free point at the origin. Its congruence
/// test uses the two homogeneous minors against the constant coefficient,
/// so both minors vanish when both lines go through that point.
fn recio_lines_through_origin(c: &Construction, statement: Id) -> bool {
    let (a, b) = match c.def(statement) {
        Def::Predicate(PredicateDef::Congruent(a, b)) => (a, b),
        _ => match crate::expr::comparison(c, statement) {
            Some((Bin::Equal, [Operand::Object(a), Operand::Object(b)])) => (a, b),
            _ => return false,
        },
    };
    let (Def::Line(a1, a2), Def::Line(b1, b2)) = (c.def(a), c.def(b)) else {
        return false;
    };
    let points = [a1, a2, b1, b2];
    if !points
        .iter()
        .all(|&id| matches!(c.def(id), Def::FreePoint { .. }) && !c.label(id).starts_with('\0'))
    {
        return false;
    }
    let origin = points
        .into_iter()
        .min_by(|&a, &b| c.label(a).encode_utf16().cmp(c.label(b).encode_utf16()))
        .expect("the lines have endpoints");
    [a1, a2].contains(&origin) && [b1, b2].contains(&origin)
}

impl translate::System {
    fn decide(&self, c: &Construction, question: Question, budget: &Budget) -> Option<Outcome> {
        let details = question == Question::Details;
        let substitutions = self.substitutions();
        let fixed_two = substitutions.len() == 4;
        // The hypotheses form a set: a thesis polynomial equal to a
        // hypothesis is the same element.
        let negated = self.negated_thesis(budget)?;
        let first = self.with(std::slice::from_ref(&negated));
        let elimination = self.eliminate(&first, &substitutions, budget)?;
        if elimination.is_empty() {
            let thesis = self.thesis_factors();
            let second = self.with(&thesis);
            if !self.eliminate(&second, &substitutions, budget)?.is_empty() {
                return Some(Outcome::False);
            }
            let hypotheses = remove_all(&second, &thesis);
            return Some(
                if self.dimension_exceeds(&hypotheses, &substitutions, budget)? {
                    Outcome::Unknown
                } else {
                    Outcome::TrueOnComponents
                },
            );
        }
        if !details {
            return Some(Outcome::True(Vec::new()));
        }
        let mut texts = Vec::new();
        if fixed_two {
            texts.push(conditions::equal_text(
                c,
                self.free_points[0],
                self.free_points[1],
            )?);
        }
        match self.best_reading(c, &elimination, &substitutions, budget)? {
            None => return Some(Outcome::TrueUnreadable),
            Some(found) => texts.extend(found),
        }
        // The reference words the conditions of a formula from the
        // factorization of its CAS's quotient and adds those of the
        // elimination ideal.
        if let Some(formula) = &self.formula {
            let thesis = self.thesis_factors();
            let [extended] = thesis.as_slice() else {
                return None;
            };
            let geometric = !texts.is_empty();
            texts.extend(formula.conditions(c, extended, budget)?);
            texts.sort_by(|a, b| condition_order(a, b));
            texts.dedup();
            return Some(Outcome::TrueFormula { texts, geometric });
        }
        texts.sort_by(|a, b| condition_order(a, b));
        texts.dedup();
        Some(Outcome::True(texts))
    }

    /// The conditions of the generator with the most readable reading
    /// (`ProverBotanasMethod.prove`): `Some(None)` when no generator has a
    /// readable one, `None` when the reference's choice is not derivable.
    fn best_reading(
        &self,
        c: &Construction,
        elimination: &[Poly],
        substitutions: &[(usize, i64)],
        budget: &Budget,
    ) -> Option<Option<Vec<String>>> {
        if elimination.len() > 1 {
            // A reduced basis whose elements use disjoint variables is the
            // reduced basis for every term order; otherwise which basis the
            // reference's elimination returns is not derivable.
            for (i, p) in elimination.iter().enumerate() {
                for q in &elimination[i + 1..] {
                    if (0..self.total_vars()).any(|v| p.uses_var(v) && q.uses_var(v)) {
                        return None;
                    }
                }
            }
        }
        let mut readings = Vec::new();
        for generator in elimination {
            readings.push(conditions::read(c, self, generator, substitutions, budget)?);
        }
        // With two generators the reference rewrites a pair of equal first
        // and second coordinates of the same points into point equality.
        if readings.len() == 2 {
            let hidden: Vec<(bool, (usize, usize))> = readings
                .iter()
                .flat_map(|r| r.iter().flatten())
                .filter_map(|m| match m {
                    conditions::Meaning::Hidden { second, pair } => Some((*second, *pair)),
                    _ => None,
                })
                .collect();
            if hidden
                .iter()
                .any(|&(second, pair)| hidden.contains(&(!second, pair)))
            {
                // Two single factors, equal first and equal second
                // coordinates of the same two points: the one read second
                // becomes their equality, with readability one half.
                let single = |r: &Option<Vec<conditions::Meaning>>| {
                    r.as_ref().filter(|m| m.len() == 1).map(|m| m[0].clone())
                };
                return match (single(&readings[0]), single(&readings[1])) {
                    (
                        Some(conditions::Meaning::Hidden {
                            second: s1,
                            pair: p1,
                        }),
                        Some(conditions::Meaning::Hidden {
                            second: s2,
                            pair: p2,
                        }),
                    ) if s1 != s2 && p1 == p2 => {
                        let point = |var: usize| {
                            self.point_vars
                                .iter()
                                .find(|(_, v)| v[0] == var)
                                .map(|(&id, _)| id)
                        };
                        let text = conditions::equal_text(c, point(p1.0)?, point(p1.1)?)?;
                        Some(Some(vec![text]))
                    }
                    _ => None,
                };
            }
        }
        // Readabilities in quarters: collinear 4, equal 2, lines 3; a
        // coordinate equality is never chosen.
        let scored: Vec<(u32, &Vec<conditions::Meaning>)> = readings
            .iter()
            .flatten()
            .filter_map(|meanings| {
                let mut score = 0;
                for m in meanings {
                    score += match m {
                        conditions::Meaning::Text { score, .. } => *score,
                        conditions::Meaning::Lines { .. } | conditions::Meaning::Unnamed => 3,
                        conditions::Meaning::Hidden { .. } => return None,
                    };
                }
                Some((score, meanings))
            })
            .collect();
        let Some(best) = scored.iter().map(|(score, _)| *score).min() else {
            return Some(None);
        };
        let chosen: Vec<&Vec<conditions::Meaning>> = scored
            .iter()
            .filter(|(score, _)| *score == best)
            .map(|(_, meanings)| *meanings)
            .collect();
        let first = conditions::texts(c, chosen[0], self.replay_rank, budget)?;
        // Among equally readable generators the reference keeps the first
        // in an unordered iteration.
        for other in &chosen[1..] {
            let mut a = conditions::texts(c, other, self.replay_rank, budget)?;
            let mut b = first.clone();
            a.sort();
            b.sort();
            if a != b {
                return None;
            }
        }
        Some(Some(first))
    }

    /// The hypotheses with `extra` added as set elements.
    fn with(&self, extra: &[Poly]) -> Vec<Poly> {
        let mut polys = self.hypotheses.clone();
        for p in extra {
            let p = p.clone().canonical();
            if !polys.contains(&p) {
                polys.push(p);
            }
        }
        polys
    }

    /// The generators of the elimination ideal onto the free variables, each
    /// in canonical order; empty for the zero ideal.
    fn eliminate(
        &self,
        polys: &[Poly],
        substitutions: &[(usize, i64)],
        budget: &Budget,
    ) -> Option<Vec<Poly>> {
        let polys = polys
            .iter()
            .map(|p| p.substitute(substitutions, budget))
            .collect::<Option<Vec<_>>>()?;
        let used = self.used_vars(&polys);
        let (renamed, order) = self.renumber(&polys, &used, true);
        let basis = groebner::kept_basis(&renamed, &order, budget)?;
        let inverse = self.inverse_numbering(&used, true);
        Some(
            basis
                .into_iter()
                .filter(|p| !p.terms[0].0.uses_any(0..order.split))
                .map(|p| p.rename(&inverse))
                .collect(),
        )
    }

    /// Variables in use renumbered: those to eliminate first (when
    /// `eliminate`), then the free ones.
    fn used_vars(&self, polys: &[Poly]) -> Vec<usize> {
        (0..self.total_vars())
            .filter(|&v| polys.iter().any(|p| p.uses_var(v)))
            .collect()
    }

    fn numbering(&self, used: &[usize], eliminate: bool) -> (Vec<usize>, usize) {
        let (dependent, free): (Vec<usize>, Vec<usize>) = used
            .iter()
            .copied()
            .partition(|&v| eliminate && !self.is_free(v));
        let split = dependent.len();
        (dependent.into_iter().chain(free).collect(), split)
    }

    fn renumber(&self, polys: &[Poly], used: &[usize], eliminate: bool) -> (Vec<Poly>, Order) {
        let (list, split) = self.numbering(used, eliminate);
        let mut map = vec![0; poly::MAX_VARS];
        for (new, &old) in list.iter().enumerate() {
            map[old] = new;
        }
        let order = Order {
            split,
            vars: list.len(),
        };
        let renamed = polys.iter().map(|p| p.rename(&map)).collect();
        (renamed, order)
    }

    fn inverse_numbering(&self, used: &[usize], eliminate: bool) -> Vec<usize> {
        let (list, _) = self.numbering(used, eliminate);
        let mut map = vec![0; poly::MAX_VARS];
        for (new, &old) in list.iter().enumerate() {
            map[new] = old;
        }
        map
    }

    /// Whether the hypotheses have Hilbert dimension above the naive one
    /// (free variables minus fixed coordinates), counted in the variables
    /// they use (`HilbertDimension.isDimGreaterThan2`).
    fn dimension_exceeds(
        &self,
        hypotheses: &[Poly],
        substitutions: &[(usize, i64)],
        budget: &Budget,
    ) -> Option<bool> {
        // The ring has every variable of the hypotheses before the
        // substitution, except the substituted ones.
        let used: Vec<usize> = self
            .used_vars(hypotheses)
            .into_iter()
            .filter(|v| substitutions.iter().all(|(s, _)| s != v))
            .collect();
        let polys = hypotheses
            .iter()
            .map(|p| p.substitute(substitutions, budget))
            .collect::<Option<Vec<_>>>()?;
        let naive = self.free_vars.iter().filter(|&&f| f).count() - substitutions.len();
        let (renamed, order) = self.renumber(&polys, &used, false);
        let basis = groebner::kept_basis(&renamed, &order, budget)?;
        let leads: Vec<u64> = basis
            .iter()
            .map(|p| {
                (0..order.vars)
                    .filter(|&v| p.terms[0].0 .0[v] != 0)
                    .fold(0u64, |set, v| set | (1 << v))
            })
            .collect();
        let size = naive + 1;
        if size > order.vars {
            return Some(false);
        }
        // Search the subsets of the given size for one that contains the
        // variables of no leading monomial.
        let mut subset: Vec<usize> = (0..size).collect();
        loop {
            budget.charge(leads.len() + 1)?;
            let mask = subset.iter().fold(0u64, |set, &v| set | (1 << v));
            if leads.iter().all(|&lead| lead & !mask != 0) {
                return Some(true);
            }
            // Next combination in lexicographic order.
            let mut i = size;
            loop {
                if i == 0 {
                    return Some(false);
                }
                i -= 1;
                if subset[i] < order.vars - size + i {
                    break;
                }
            }
            subset[i] += 1;
            for k in i + 1..size {
                subset[k] = subset[k - 1] + 1;
            }
        }
    }
}

/// The order of `GeoText.getComparator`, as `Sort` of texts uses it.
fn condition_order(a: &str, b: &str) -> std::cmp::Ordering {
    crate::expr::text_order(a, b)
}

fn remove_all(polys: &[Poly], removed: &[Poly]) -> Vec<Poly> {
    let removed: Vec<Poly> = removed.iter().map(|p| p.clone().canonical()).collect();
    polys
        .iter()
        .filter(|p| !removed.contains(p))
        .cloned()
        .collect()
}

/// `Prove(statement)`, `ProveDetails(statement)` and
/// `ProveDetails(statement, relation)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProveDef {
    pub statement: Id,
    /// `ProveDetails`, a list; `Prove` otherwise, a Boolean.
    pub details: bool,
    /// The relation-tool form of `ProveDetails`, which words its conditions
    /// as sentences.
    pub relation: bool,
}

/// The result of a proof, decided once when the object is made: the
/// reference decides again only when the text of the statement changes,
/// which moving points never does.
#[derive(Clone, Debug)]
pub struct ProofData {
    pub(crate) revision: u64,
    pub(crate) value: Value,
    pub(crate) slots: Vec<Slot>,
    outcome: Outcome,
}

impl ProofData {
    /// The prover's answer.
    pub fn outcome(&self) -> &Outcome {
        &self.outcome
    }
}

impl ProveDef {
    pub(crate) fn kind(&self) -> Kind {
        if self.details {
            Kind::List
        } else {
            Kind::Boolean
        }
    }

    pub(crate) fn check(&self, c: &Construction) -> Result<(), crate::kernel::Error> {
        c.expect(self.statement, &[Kind::Boolean])
    }

    pub(crate) fn record(
        &self,
        c: &Construction,
        intersections: &mut IntersectionTranslations,
    ) -> ProofData {
        let question = if self.details {
            Question::Details
        } else {
            Question::Prove
        };
        let outcome = decide(c, self.statement, question, intersections);
        let (value, slots) = if self.details {
            self.details_value(&outcome)
        } else {
            let value = match outcome {
                Outcome::True(_)
                | Outcome::TrueFormula { .. }
                | Outcome::TrueUnreadable
                | Outcome::TrueOnComponents => Value::Bool(true),
                Outcome::False => Value::Bool(false),
                Outcome::Unknown | Outcome::Undecided => Value::Undefined,
            };
            (value, Vec::new())
        };
        ProofData {
            revision: crate::expr::new_list_value_revision(),
            value,
            slots,
            outcome,
        }
    }

    /// The list `AlgoProveDetails` makes: empty for an unknown answer,
    /// `{false}`, or `true` followed by the conditions (when there are any)
    /// and the text "c" for a statement true on components only.
    fn details_value(&self, outcome: &Outcome) -> (Value, Vec<Slot>) {
        const ELLIPSIS: &str = "\u{2026}";
        let (head, conditions, components): (Vec<Slot>, Vec<String>, bool) = match outcome {
            Outcome::Undecided => return (Value::Undefined, Vec::new()),
            Outcome::Unknown => (Vec::new(), Vec::new(), false),
            Outcome::False => (vec![Slot::boolean(false)], Vec::new(), false),
            Outcome::True(texts) | Outcome::TrueFormula { texts, .. } => {
                let language = crate::language::interface_language();
                let texts = worded_conditions(texts, self.relation, language);
                (vec![Slot::boolean(true)], texts, false)
            }
            Outcome::TrueUnreadable => (vec![Slot::boolean(true)], vec![ELLIPSIS.into()], false),
            Outcome::TrueOnComponents => (vec![Slot::boolean(true)], vec![ELLIPSIS.into()], true),
        };
        let mut top = head;
        let has_list = !conditions.is_empty();
        let top_len = top.len() + usize::from(has_list) + usize::from(components);
        let mut nested = Vec::new();
        if has_list {
            top.push(Slot::list(top_len as u32, conditions.len() as u32));
            nested.extend(conditions.into_iter().map(|t| Slot::text(t, None)));
        }
        if components {
            top.push(Slot::text("c", None));
        }
        let len = top.len() as u32;
        top.extend(nested);
        (Value::List { len }, top)
    }
}

/// The conditions in the interface language, sorted again as texts
/// (`AlgoProveDetails`). A condition `Name[A,B]` is written with the
/// language's command name (`getCommand`); with `relation`, the relation
/// tool's sentence (`RelationNumerical`), the labels in `<strong>` with
/// their indices in HTML, and `not Name[A,B]` for a kind it has none for.
/// A condition of quantities keeps its text.
fn worded_conditions(texts: &[String], relation: bool, language: Language) -> Vec<String> {
    let mut worded: Vec<String> = texts
        .iter()
        .map(|text| {
            let Some((name, labels)) = text
                .split_once('[')
                .and_then(|(name, rest)| Some((name, rest.strip_suffix(']')?)))
            else {
                return text.clone();
            };
            let labels: Vec<&str> = labels.split(',').collect();
            let strong = |label: &str| {
                format!(
                    "<strong>{}</strong>",
                    crate::language::indices_to_html(label)
                )
            };
            let plain = |key: &str, args: &[&str]| crate::language::plain(language, key, args);
            let sentence = match (relation, name, labels.as_slice()) {
                (true, "AreEqual", [a, b]) => {
                    Some(plain("AandBareNotEqual", &[&strong(a), &strong(b)]))
                }
                (true, "AreCollinear", [a, b, c]) => {
                    let triangle = format!("{}{}{}", strong(a), strong(b), strong(c));
                    Some(plain("TriangleABCnonDegenerate", &[&triangle]))
                }
                // non-parallel lines of the plane intersect
                (true, "AreParallel", [a, b]) => {
                    Some(plain("AIntersectsWithB", &[&strong(a), &strong(b)]))
                }
                (true, "ArePerpendicular", [a, b]) => {
                    Some(plain("AandBareNotPerpendicular", &[&strong(a), &strong(b)]))
                }
                (true, "AreCongruent", [a, b]) => Some(plain(
                    "AdoesNothaveTheSameLengthAsB",
                    &[&strong(a), &strong(b)],
                )),
                _ => None,
            };
            sentence.unwrap_or_else(|| {
                let command = crate::language::command(language, name);
                let text = format!("{command}[{}]", labels.join(","));
                // `getMenu("not")`, a key without a translation
                if relation {
                    format!("{} {text}", plain("not", &[]))
                } else {
                    text
                }
            })
        })
        .collect();
    worded.sort_by(|a, b| condition_order(a, b));
    worded.dedup();
    worded
}

/// `label = Prove(b)`, `ProveDetails(b)` or `ProveDetails(b, flag)`.
pub(crate) fn define(c: &mut Construction, label: &str, input: &str) -> Option<Result<Id, String>> {
    if !input.starts_with("Prove") {
        return None;
    }
    let (name @ ("Prove" | "ProveDetails"), args) = crate::script::split_call(input)? else {
        return None;
    };
    // An object named like the command keeps its own meaning, such as the
    // element lookup of a list.
    if c.id(name).is_some() {
        return None;
    }
    let details = name == "ProveDetails";
    let start = c.checkpoint();
    let result = (|| {
        let (statement, relation) = match (details, args.as_slice()) {
            (_, [statement]) => (*statement, None),
            (true, [statement, relation]) => (*statement, Some(*relation)),
            _ => return Err(format!("`{name}` does not take {} argument(s)", args.len())),
        };
        let statement = boolean_argument(c, statement)?;
        let relation = match relation {
            None => false,
            Some(flag) => {
                let flag = boolean_argument(c, flag)?;
                c.value(flag) == Value::Bool(true)
            }
        };
        let id = c
            .add(
                label,
                crate::kernel::Def::Prove(ProveDef {
                    statement,
                    details,
                    relation,
                }),
            )
            .map_err(|e| e.to_string())?;
        c.rewrite_proof_statement(statement);
        Ok(id)
    })();
    if result.is_err() {
        c.discard_since(start);
    }
    Some(result)
}

/// A Boolean expression is eligible for the distance-operand rewrite once
/// its hypotheses can be translated (`DependentBooleanAdapter`).
pub(crate) fn can_rewrite_statement(
    c: &Construction,
    statement: Id,
    intersections: &mut IntersectionTranslations,
) -> bool {
    let checkpoint = intersections.checkpoint();
    let can_rewrite =
        translate::System::hypotheses(c, statement, &Budget::new(PROOF_WORK), intersections)
            .is_ok();
    intersections.truncate(checkpoint);
    can_rewrite
}

fn boolean_argument(c: &mut Construction, text: &str) -> Result<Id, String> {
    if let Some(id) = c.id(text).filter(|&id| c.kind(id) == Kind::Boolean) {
        return Ok(id);
    }
    let hidden = format!("\0arg{}", c.len());
    if let Some((name, args)) = crate::script::split_call(text) {
        if c.id(name).is_none() {
            if let Some(predicate) = PredicateDef::parse(c, name, &args) {
                return c
                    .add(&hidden, crate::kernel::Def::Predicate(predicate?))
                    .map_err(|error| error.to_string());
            }
        }
    }
    if crate::expr::argument_object(c, text, &hidden, Kind::Boolean) {
        return Ok(c.id(&hidden).expect("argument object was just added"));
    }
    Err(format!("expected a Boolean, got `{text}`"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Element;

    fn outcome(script: &str, question: Question) -> Outcome {
        let c = crate::script::load(script).unwrap();
        decide(
            &c,
            c.id("b").unwrap(),
            question,
            &mut IntersectionTranslations::default(),
        )
    }

    const MIDLINE: &str = "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nD = Midpoint(A, B)\n\
        E = Midpoint(A, C)\nf = Line(D, E)\ng = Line(B, C)\nb = AreParallel(f, g)";

    #[test]
    fn proves_the_midline_theorem_with_its_condition() {
        assert_eq!(
            outcome(MIDLINE, Question::Details),
            Outcome::True(vec!["AreEqual[A,B]".into()])
        );
        assert_eq!(
            outcome(
                "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nb = AreCollinear(A, B, C)",
                Question::Prove
            ),
            Outcome::False
        );
    }

    #[test]
    fn reads_both_outputs_of_an_unindexed_line_circle_intersection() {
        // The second output of `P = Intersect(g, c)` is translated like the
        // indexed `Intersect(g, c, 2)`: the statement over the chord's
        // midpoint is decided, and the same way.
        const CHORD: &str = "O = (0, 0)\nA = (3, 1)\nB = (1, 4)\nC = (0, 5)\n\
            c = Circle(O, C)\ng = Line(A, B)\n";
        const STATEMENT: &str = "h = Line(O, M)\nb = ArePerpendicular(h, g)";
        let unindexed = outcome(
            &format!("{CHORD}P = Intersect(g, c)\nM = Midpoint(P_{{1}}, P_{{2}})\n{STATEMENT}"),
            Question::Prove,
        );
        let indexed = outcome(
            &format!(
                "{CHORD}P = Intersect(g, c, 1)\nQ = Intersect(g, c, 2)\n\
                 M = Midpoint(P, Q)\n{STATEMENT}"
            ),
            Question::Prove,
        );
        assert_eq!(unindexed, indexed);
        assert!(matches!(unindexed, Outcome::True(_)), "{unindexed:?}");
    }

    #[test]
    fn proves_a_diameter_when_the_line_is_constructed_through_the_center() {
        const CIRCLE: &str = "A = (0, 0)\nr = 2\nk = Circle(A, r)\nB = (2, 0)\nC = (-2, 0)";
        for outputs in [
            "{P, Q} = Intersect(l, k)",
            "P = Intersect(l, k, 1)\nQ = Intersect(l, k, 2)",
        ] {
            let proof = |line| {
                outcome(
                    &format!(
                        "{CIRCLE}\nl = {line}\n{outputs}\nM = Midpoint(P, Q)\nb = AreEqual(M, A)"
                    ),
                    Question::Prove,
                )
            };
            // The starting coordinates put A on Line(B, C), but the free
            // endpoints do not constrain the line to pass through A.
            assert_eq!(proof("Line(B, C)"), Outcome::False, "{outputs}");
            assert_eq!(proof("Line(A, B)"), Outcome::True(Vec::new()), "{outputs}");
        }
    }

    #[test]
    fn a_shared_point_and_two_hidden_outputs_leave_the_proof_unknown() {
        for (construction, pair, statement) in [
            (
                "O = (0, 0)\nA = (4, 0)\nc = Circle(O, A)\ng = Line(O, A)",
                "g, c",
                "M = Midpoint(P, Q)\nb = AreEqual(M, A)",
            ),
            (
                "A = (0, 0)\nB = (4, 1)\nC = (1, 3)\nc = Circle(A, B)\nd = Circle(C, B)",
                "c, d",
                "b = AreEqual(P, Q)",
            ),
        ] {
            let script = format!(
                "{construction}\nP = Intersect({pair}, 1)\nQ = Intersect({pair}, 2)\n{statement}"
            );
            let c = crate::script::load(&format!("{script}\np = Prove(b)\nq = ProveDetails(b)"))
                .unwrap();
            assert_eq!(c.value(c.id("p").unwrap()), Value::Undefined);
            assert_eq!(c.elements(c.id("q").unwrap()).unwrap().len(), 0);
        }
    }

    #[test]
    fn a_later_proof_sees_the_hidden_intersection_outputs_already_translated() {
        const SCRIPT: &str = "O = (0, 0)\nA = (4, 0)\nc = Circle(O, A)\ng = Line(O, A)\n\
             Q = Intersect(g, c, 1)\nM = Midpoint(A, Q)\nb = AreEqual(M, O)";
        let later = [
            "R = Intersect(g, c, 2)",
            "b_{2} = AreEqual(A, R)",
            "p_{2} = Prove(b_{2})",
            "q_{2} = ProveDetails(b_{2})",
        ];
        let first = ["p = Prove(b)", "q = ProveDetails(b)"];
        let assert_later_unknown = |c: &mut Construction| {
            for line in later {
                crate::script::exec(c, line).unwrap();
            }
            assert_eq!(c.value(c.id("p_{2}").unwrap()), Value::Undefined);
            assert_eq!(c.elements(c.id("q_{2}").unwrap()).unwrap().len(), 0);
        };
        let mut c = crate::script::load(SCRIPT).unwrap();
        for line in first {
            crate::script::exec(&mut c, line).unwrap();
        }
        assert_eq!(c.value(c.id("p").unwrap()), Value::Bool(true));
        let after_first_proof = c.checkpoint();
        assert_later_unknown(&mut c);
        c.rollback(after_first_proof).unwrap();
        assert_later_unknown(&mut c);

        let mut c = crate::script::load(SCRIPT).unwrap();
        let before_first_proof = c.checkpoint();
        for line in first {
            crate::script::exec(&mut c, line).unwrap();
        }
        assert_later_unknown(&mut c);
        c.rollback(before_first_proof).unwrap();
        for line in later {
            crate::script::exec(&mut c, line).unwrap();
        }
        assert_eq!(c.value(c.id("p_{2}").unwrap()), Value::Bool(false));
    }

    #[test]
    fn redefining_an_intersection_input_rebuilds_its_proof_translation() {
        let mut c = crate::script::load(
            "O = (0, 0)\nB = (4, 0)\ng = Line(O, B)\nA = Point(g, 0.25)\nc = Circle(O, A)\n\
             P = Intersect(g, c, 1)\nQ = Intersect(g, c, 2)\nb = AreCollinear(O, P, Q)\n\
             p = Prove(b)",
        )
        .unwrap();
        let p = c.id("p").unwrap();
        assert_eq!(c.value(p), Value::Undefined);
        crate::script::exec(&mut c, "A = (2, 0)").unwrap();
        assert_eq!(c.value(p), Value::Bool(true));

        // A newer direct dependency must be translated before the old point.
        for line in ["D = (0, 4)", "h = Line(O, D)", "A = Point(h, 0.25)"] {
            crate::script::exec(&mut c, line).unwrap();
        }
        assert_eq!(c.value(p), Value::Bool(true));
    }

    const INDEXED_DIAMETER: &str =
        "O = (0, 0)\nA = (4, 0)\nc = Circle(O, A)\ng = Line(O, A)\nQ = Intersect(g, c, 1)";

    #[test]
    fn leaf_redefinition_preserves_an_earlier_intersection_proof() {
        let mut c = crate::script::load(&format!(
            "{INDEXED_DIAMETER}\nb = A == Q\np = Prove(b)\nunused = 1"
        ))
        .unwrap();
        for line in [
            "unused = x(A)",
            "S = Intersect(g, c)",
            "p_2 = Prove(AreEqual(A, Q))",
        ] {
            crate::script::exec(&mut c, line).unwrap();
        }
        assert_eq!(c.value(c.id("p_2").unwrap()), Value::Bool(false));
    }

    #[test]
    fn reordering_dependencies_keeps_the_earlier_proof_before_the_labelled_pair() {
        let mut c = crate::script::load(&format!(
            "{INDEXED_DIAMETER}\nM = Midpoint(A, Q)\nB = (3, 5)\nr = Prove(AreCollinear(O, M, B))\n\
             S = Intersect(g, c)\nU = (1, 2)\nV = (4, 3)\nh = Line(U, V)"
        ))
        .unwrap();
        for line in ["B = Point(h, 0.25)", "p_2 = Prove(AreEqual(A, Q))"] {
            crate::script::exec(&mut c, line).unwrap();
        }
        assert_eq!(c.value(c.id("r").unwrap()), Value::Bool(true));
        assert_eq!(c.value(c.id("p_2").unwrap()), Value::Bool(false));
    }

    #[test]
    fn a_rebuilt_undefined_radius_circle_has_no_symbolic_type() {
        let mut c = crate::script::load(
            "O = (0, 0)\nA = (-3, 0)\nB = (3, 0)\nn = 2\nc = Circle(O, n)\n\
             Q = Intersect(Line(A, B), c, 1)\nb = A == B\np = Prove(b)",
        )
        .unwrap();
        let circle = c.id("c").unwrap();
        crate::script::exec(&mut c, "n = -1").unwrap();
        assert!(c.circle_record(circle).is_some());
        crate::script::exec(&mut c, "b = false").unwrap();
        assert!(c.circle_record(circle).is_none());
        crate::script::exec(&mut c, "p_2 = Prove(AreCollinear(A, B, Q))").unwrap();
        assert_eq!(c.value(c.id("p_2").unwrap()), Value::Undefined);
    }

    #[test]
    fn a_conditional_selector_makes_the_proof_unknown() {
        let c = crate::script::load(
            "D = (-3, -1)\nE = (3, -1)\nd = Line(D, E)\nF = (0, 1)\nk = Parabola(F, d)\n\
             A = (-4, 1)\nB = (4, 1)\ns = Line(A, B)\nn = If(x(B) > 0, 1, 2)\n\
             P = Intersect(s, k, n)\nb = AreCollinear(A, B, P)\np = Prove(b)\nq = ProveDetails(b)",
        )
        .unwrap();
        assert_eq!(c.value(c.id("p").unwrap()), Value::Undefined);
        assert_eq!(c.elements(c.id("q").unwrap()).unwrap().len(), 0);
    }

    #[test]
    fn followup_inline_circle_intersections_lose_the_rebuilt_through_circle_type() {
        let script = "O = (0, 0)\nA = (-3, 0)\nB = (3, 0)\nC = (1, 0)\nD = (1, 2)\n\
                      g = Line(A, B)\nh = Line(C, D)\nH = Intersect(g, h)\nc = Circle(O, H)\n\
                      Q = Intersect(Line(A, B), c, 1)\nb = A == B\np = Prove(b)";
        for (extra, statement) in [
            ("", "AreCollinear(A, B, Q)"),
            ("\nR = Intersect(Line(A, Q), c, 1)", "AreCollinear(A, Q, R)"),
        ] {
            let mut c = crate::script::load(&format!("{script}{extra}")).unwrap();
            crate::script::exec(&mut c, "D = (2, 0)").unwrap();
            crate::script::exec(&mut c, "b = false").unwrap();
            let proof = crate::script::exec(&mut c, &format!("p_2 = Prove({statement})"))
                .unwrap()
                .unwrap();
            assert_eq!(c.value(proof), Value::Undefined, "{statement}");
        }
    }

    const ROUND2_THROUGH_CIRCLE: &str =
        "O = (0, 0)\nA = (-3, 0)\nB = (3, 0)\nC = (1, 0)\nD = (1, 2)\n\
        g = Line(A, B)\nh = Line(C, D)\nH = Intersect(g, h)\nc = Circle(O, H)";

    #[test]
    fn round2_identical_line_redefinition_keeps_the_retained_circle_type() {
        let mut c = crate::script::load(&format!(
            "{ROUND2_THROUGH_CIRCLE}\nQ = Intersect(Line(A, B), c, 1)\nb = A == B\np = Prove(b)"
        ))
        .unwrap();
        for line in [
            "D = (2, 0)",
            "h = Line(C, D)",
            "p_2 = Prove(AreCollinear(A, B, Q))",
        ] {
            crate::script::exec(&mut c, line).unwrap();
        }
        assert_eq!(c.value(c.id("p_2").unwrap()), Value::Bool(true));
    }

    #[test]
    fn round2_typed_radius_recovery_keeps_the_existing_unknown_proof() {
        for line in ["g", "Line(A, B)"] {
            let mut c = crate::script::load(&format!(
                "{ROUND2_THROUGH_CIRCLE}\nQ = Intersect({line}, c, 1)\nb = A == B\np = Prove(b)"
            ))
            .unwrap();
            for edit in [
                "D = (2, 0)",
                "b = false",
                "p_2 = Prove(AreCollinear(A, B, Q))",
            ] {
                crate::script::exec(&mut c, edit).unwrap();
            }
            let p = c.id("p_2").unwrap();
            assert_eq!(c.value(p), Value::Undefined);
            crate::script::exec(&mut c, "D = (1, 2)").unwrap();
            assert_eq!(c.value(p), Value::Undefined);
            let fresh = crate::script::exec(&mut c, "p_3 = Prove(AreCollinear(A, B, Q))")
                .unwrap()
                .unwrap();
            assert_eq!(c.value(fresh), Value::Bool(true));
        }
    }

    #[test]
    fn round2_zero_radius_circle_has_empty_proof_details() {
        let c = crate::script::load(
            "O = (0, 0)\nH = (0, 0)\nA = (-3, 0)\nB = (3, 0)\nc = Circle(O, H)\n\
             Q = Intersect(Line(A, B), c, 1)\nq = ProveDetails(AreCollinear(A, B, Q))",
        )
        .unwrap();
        assert_eq!(c.elements(c.id("q").unwrap()).unwrap().len(), 0);
    }

    #[test]
    fn round2_named_conditional_point_has_empty_proof_details() {
        let c = crate::script::load(
            "D = (-3, -1)\nE = (3, -1)\nd = Line(D, E)\nF = (0, 1)\nk = Parabola(F, d)\n\
             A = (-4, 1)\nB = (4, 1)\ns = Line(A, B)\nU = If(x(B) > 0, (1, 0), (2, 0))\n\
             n = x(U)\nP = Intersect(s, k, n)\nb = AreCollinear(A, B, P)\nq = ProveDetails(b)",
        )
        .unwrap();
        assert_eq!(c.elements(c.id("q").unwrap()).unwrap().len(), 0);
    }

    const FOLLOWUP_RADIUS: &str = "O = (0, 0)\nA = (-3, 0)\nB = (3, 0)\nn = 2\nc = Circle(O, n)\n\
         Q = Intersect(Line(A, B), c, 1)\nb = A == B\np = Prove(b)";

    #[test]
    fn followup_childless_redefinition_keeps_the_retained_circle_type() {
        let mut c = crate::script::load(FOLLOWUP_RADIUS).unwrap();
        for line in ["n = -1", "unused = 1", "unused = x(A)"] {
            crate::script::exec(&mut c, line).unwrap();
        }
        let proof = crate::script::exec(&mut c, "p_2 = Prove(AreCollinear(A, B, Q))")
            .unwrap()
            .unwrap();
        assert_eq!(c.value(proof), Value::Bool(true));
    }

    #[test]
    fn followup_a_wrapped_conditional_selector_makes_the_proof_unknown() {
        let script = "D = (-3, -1)\nE = (3, -1)\nd = Line(D, E)\nF = (0, 1)\nk = Parabola(F, d)\n\
             A = (-4, 1)\nB = (4, 1)\ns = Line(A, B)\nn = If(x(B) > 0, 1, 2) + 0\n\
             P = Intersect(s, k, n)\nb = AreCollinear(A, B, P)";
        assert_eq!(outcome(script, Question::Prove), Outcome::Unknown);
        assert_eq!(outcome(script, Question::Details), Outcome::Unknown);
    }

    #[test]
    fn followup_details_for_a_rebuilt_undefined_radius_circle_are_empty() {
        let mut c = crate::script::load(FOLLOWUP_RADIUS).unwrap();
        for line in [
            "n = -1",
            "b = false",
            "p_2 = Prove(AreCollinear(A, B, Q))",
            "q_2 = ProveDetails(AreCollinear(A, B, Q))",
        ] {
            crate::script::exec(&mut c, line).unwrap();
        }
        assert_eq!(c.elements(c.id("q_2").unwrap()).unwrap().len(), 0);
    }

    #[test]
    fn keeps_the_result_while_points_move() {
        let mut c =
            crate::script::load(&format!("{MIDLINE}\np = Prove(b)\nq = ProveDetails(b)")).unwrap();
        let (a, p, q) = (c.id("A").unwrap(), c.id("p").unwrap(), c.id("q").unwrap());
        for (x, y) in [(5.0, 1.0), (1.0, 1.0)] {
            c.move_point(a, x, y).unwrap();
            assert_eq!(c.value(p), Value::Bool(true));
            let list = c.elements(q).unwrap();
            assert_eq!(list.len(), 2);
            let Some(Element::List(conditions)) = list.get(1) else {
                panic!("expected the condition list");
            };
            assert!(matches!(
                conditions.get(0),
                Some(Element::Text("AreEqual[A,B]"))
            ));
        }
    }

    #[test]
    fn a_redefinition_onto_a_path_proves_again() {
        let mut c = crate::script::load(
            "B = (1, 0)\nC = (2, 0)\nf = Line(B, C)\nA = (5, 5)\n\
             b = AreCollinear(A, B, C)\np = Prove(b)",
        )
        .unwrap();
        let p = c.id("p").unwrap();
        assert_eq!(c.value(p), Value::Bool(false));
        crate::script::exec(&mut c, "A = Point(f)").unwrap();
        assert_eq!(c.value(p), Value::Bool(true));
    }

    #[test]
    fn proves_a_statement_on_an_intersection_with_a_focal_conic() {
        // The statement's polynomial is a hypothesis of the intersection;
        // the elimination ideal is the unit ideal, under the condition that
        // the two fixed foci differ.
        for (conic, point) in [("Ellipse", "(0, 2)"), ("Hyperbola", "(1.5, 0)")] {
            let script = format!(
                "F = (-2, 0)\nG = (2, 0)\nT = {point}\nk = {conic}(F, G, T)\nA = (-4, 1)\n\
                 B = (4, 1)\ns = Line(A, B)\nP = Intersect(s, k, 1)\nb = AreCollinear(A, B, P)"
            );
            assert_eq!(
                outcome(&script, Question::Prove),
                Outcome::True(Vec::new()),
                "{conic}"
            );
            assert_eq!(
                outcome(&script, Question::Details),
                Outcome::True(vec!["AreEqual[F,G]".into()]),
                "{conic}"
            );
        }
    }

    #[test]
    fn a_focal_conic_of_another_current_type_leaves_the_proof_unknown() {
        // T on the focal segment makes the ellipse a double line, and a
        // point through T on it lies on the focal line: the hyperbola is
        // empty.
        for (conic, point) in [("Ellipse", "(-1, 0)"), ("Hyperbola", "(0, 3)")] {
            let script = format!(
                "F = (-2, 0)\nG = (2, 0)\nT = {point}\nk = {conic}(F, G, T)\nA = (-4, 1)\n\
                 B = (4, 1)\ns = Line(A, B)\nP = Intersect(s, k, 1)\nb = AreCollinear(A, B, P)"
            );
            assert_eq!(
                outcome(&script, Question::Prove),
                Outcome::Unknown,
                "{conic}"
            );
            assert_eq!(
                outcome(&script, Question::Details),
                Outcome::Unknown,
                "{conic}"
            );
        }
    }

    #[test]
    fn proves_formulas_over_segments_without_their_conditions() {
        let tri = "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nM = Midpoint(A, B)\n\
            s = Segment(A, M)\nt = Segment(A, B)";
        assert_eq!(
            outcome(&format!("{tri}\nb = 2s == t"), Question::Prove),
            Outcome::True(Vec::new())
        );
        assert_eq!(
            outcome(&format!("{tri}\nb = s == 2t"), Question::Prove),
            Outcome::False
        );
        assert_eq!(
            outcome(&format!("{tri}\nb = 2s == t"), Question::Details),
            formula_conditions(&[])
        );
    }

    fn formula_conditions(texts: &[&str]) -> Outcome {
        Outcome::TrueFormula {
            texts: texts.iter().map(|text| (*text).into()).collect(),
            geometric: false,
        }
    }

    #[test]
    fn a_formula_keeps_the_conditions_of_the_elimination_ideal() {
        let centroid = "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nD = Midpoint(B, C)\n\
                        E = Midpoint(A, C)\nf = Line(A, D)\ng = Line(B, E)\n\
                        G = Intersect(f, g)\ns = Segment(G, D)\nt = Segment(A, G)\n";
        for (formula, texts) in [
            ("2s == t", vec!["AreCollinear[A,B,C]"]),
            ("2s + t == 0", vec!["AreCollinear[A,B,C]", "s * 2 = t"]),
        ] {
            assert_eq!(
                outcome(&format!("{centroid}b = {formula}"), Question::Details),
                Outcome::TrueFormula {
                    texts: texts.into_iter().map(String::from).collect(),
                    geometric: true,
                },
                "{formula}"
            );
        }
        // The relation tool words the geometric condition and keeps the
        // condition of quantities.
        let c = crate::script::load(&format!("{centroid}b = 2s == t\nr = ProveDetails(b, true)"))
            .unwrap();
        assert_eq!(c.value(c.id("r").unwrap()), Value::List { len: 2 });
        let texts = ["AreCollinear[A,B,C]", "s * 2 = t"].map(String::from);
        assert_eq!(
            worded_conditions(&texts, true, Language::English),
            [
                "s * 2 = t",
                "Triangle <strong>A</strong><strong>B</strong><strong>C</strong> is non-degenerate",
            ]
        );
    }

    #[test]
    fn the_relation_tool_words_the_conditions_it_covers() {
        let words = |texts: &[&str], relation: bool, language: Language| {
            let texts: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
            worded_conditions(&texts, relation, language)
        };
        assert_eq!(
            words(&["AreEqual[A,B]"], true, Language::English),
            ["<strong>A</strong> and <strong>B</strong> are not equal"]
        );
        // indices in HTML, as the harness's reference writes them
        assert_eq!(
            words(&["AreEqual[A_1,B_{12}]"], true, Language::English),
            [
                "<strong>A<sub><font size=\"-1\">1</font></sub></strong> and \
              <strong>B<sub><font size=\"-1\">12</font></sub></strong> are not equal"
            ]
        );
        assert_eq!(
            words(&["AreCollinear[A,B,C]", "AreEqual[A,B]"], true, Language::Polish),
            [
                "<strong>A</strong> i <strong>B</strong> nie są równe",
                "Trójkąt <strong>A</strong><strong>B</strong><strong>C</strong> jest niezdegenerowany",
            ]
        );
        // the other kinds of `RelationNumerical`, and `not` with the command
        // for a kind without a sentence
        assert_eq!(
            words(&["AreParallel[f,g]"], true, Language::English),
            ["<strong>f</strong> intersects with <strong>g</strong>"]
        );
        assert_eq!(
            words(&["AreConcyclic[A,B,C,D]"], true, Language::English),
            ["not AreConcyclic[A,B,C,D]"]
        );
        // without the relation tool only the command name is translated
        assert_eq!(
            words(&["AreCollinear[A,B,C]"], false, Language::English),
            ["AreCollinear[A,B,C]"]
        );
        assert_ne!(
            words(&["AreCollinear[A,B,C]"], false, Language::Polish),
            ["AreCollinear[A,B,C]"]
        );
    }

    #[test]
    fn a_segment_that_cancels_out_does_not_stop_the_proof() {
        for (statement, expected) in [
            ("s + t - s == 2u", Outcome::True(Vec::new())),
            ("s + t - s == u", Outcome::False),
            ("s - s == 0", Outcome::True(Vec::new())),
            ("s t == 0", Outcome::False),
            // One segment alone that is zero.
            ("s + t == s", Outcome::Unknown),
            ("t / 2 == 0", Outcome::Unknown),
        ] {
            assert_eq!(half(statement), expected, "{statement}");
        }
    }

    #[test]
    fn a_focal_ellipse_that_is_a_circle_is_translated_as_one() {
        let same = "F = (0, 0)\nT = (0, 2)\nk = Ellipse(F, F, T)\nA = (-4, 1)\nB = (4, 1)\n\
                    s = Line(A, B)\nP = Intersect(s, k, 1)\nQ = Intersect(s, k, 2)\n\
                    M = Midpoint(P, Q)\nh = Line(F, M)\nR = Point(k)\nc = Circle(F, T)\n\
                    d = Circle(F, R)\n";
        for (statement, expected) in [
            ("ArePerpendicular(h, s)", true),
            ("AreEqual(c, d)", true),
            ("T ∈ k", true),
            ("AreEqual(T, R)", false),
            ("A ∈ k", false),
        ] {
            let proved = outcome(&format!("{same}b = {statement}"), Question::Prove);
            assert_eq!(matches!(proved, Outcome::True(_)), expected, "{statement}");
            assert_eq!(proved == Outcome::False, !expected, "{statement}");
        }
        // Foci that are two points at one place.
        let script = "F = (-2, 0)\nG = (-2, 0)\nT = (0, 2)\nk = Ellipse(F, G, T)\nA = (-4, 1)\n\
                      B = (4, 1)\ns = Line(A, B)\nP = Intersect(s, k, 1)\nb = AreCollinear(A, B, P)";
        assert_eq!(
            outcome(script, Question::Details),
            Outcome::True(vec!["AreEqual[F,G]".into()])
        );
    }

    #[test]
    fn an_object_without_polynomials_leaves_the_proof_unknown() {
        let tri = "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nc = Circle(A, B)\nl = {A, B}\n\
                   F = (-2, 0)\nk = Ellipse(F, C, B)\n";
        for (object, statement) in [
            ("f: x + y = 3\nD = Point(f)", "AreEqual(D, A)"),
            ("g(x) = x^2\nD = Point(g)", "AreEqual(D, A)"),
            ("D = Center(c)", "AreEqual(D, A)"),
            ("D = Center(k)", "AreEqual(D, A)"),
            ("D = Centroid(Polygon(A, B, C))", "AreEqual(D, A)"),
            ("D = Dilate(A, 2, B)", "AreCollinear(A, B, D)"),
            ("D = ClosestPoint(Line(B, C), A)", "AreCollinear(B, C, D)"),
            ("D = Element(l, 1)", "AreEqual(D, A)"),
            ("D = Intersect(k, c, 1)", "D ∈ c"),
        ] {
            for question in [Question::Prove, Question::Details] {
                let script = format!("{tri}{object}\nb = {statement}");
                assert_eq!(outcome(&script, question), Outcome::Unknown, "{object}");
            }
        }
    }

    #[test]
    fn a_circle_with_equations_beside_an_ellipse_is_only_undecided() {
        for (circle, expected) in [
            ("Circle(S, F)", Outcome::Unknown),
            ("Circle(F, G, S)", Outcome::Undecided),
            ("Circle(S, 3)", Outcome::Undecided),
            ("Circle(S, Segment(F, G))", Outcome::Undecided),
        ] {
            let script = format!(
                "F = (-2, 0)\nG = (2, 0)\nT = (0, 2)\nk = Ellipse(F, G, T)\nS = (0, 1)\n\
                 c = {circle}\nP = Intersect(k, c, 1)\nb = P ∈ c"
            );
            assert_eq!(outcome(&script, Question::Details), expected, "{circle}");
        }
    }

    #[test]
    fn a_midpoint_or_bisector_of_a_segment_has_the_equations_of_its_ends() {
        let script = "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nd = Segment(A, B)\ne = Segment(A, C)\n\
                      D = Midpoint(d)\nE = Midpoint(e)\nf = Line(D, E)\ng = Line(B, C)\n\
                      k = PerpendicularBisector(d)\nl = PerpendicularBisector(e)\n\
                      m = PerpendicularBisector(B, C)\n";
        for (statement, expected) in [
            ("AreParallel(f, g)", true),
            ("ArePerpendicular(f, g)", false),
            ("AreConcurrent(k, l, m)", true),
            ("AreParallel(k, l)", false),
        ] {
            let proved = outcome(&format!("{script}b = {statement}"), Question::Prove);
            assert_eq!(matches!(proved, Outcome::True(_)), expected, "{statement}");
            assert_eq!(proved == Outcome::False, !expected, "{statement}");
        }
    }

    /// Segments of a halved segment: `2s == t` and `2u == t`.
    const HALF: &str = "A = (0, 0)\nB = (5, 1)\nM = Midpoint(A, B)\ns = Segment(A, M)\n\
                        t = Segment(A, B)\nu = Segment(M, B)\n";

    fn half(statement: &str) -> Outcome {
        outcome(&format!("{HALF}b = {statement}"), Question::Prove)
    }

    #[test]
    fn a_formula_takes_quotients_and_decimals() {
        for statement in [
            "s == t / 2",
            "s == 0.5t",
            "s / t == 1 / 2",
            "1 / s == 2 / t",
            "(s / t)^2 == 1 / 4",
            "s == 2^(-1) t",
            "0.000001t == 0.000002s",
        ] {
            assert_eq!(half(statement), Outcome::True(Vec::new()), "{statement}");
        }
        for statement in [
            "s == t / 3",
            "s == 0.4t",
            "s^2 / 2 == t^2",
            "s / t == t / s",
            // a common denominator that is zero proves nothing
            "s / (t - 2s) == t / (t - 2s)",
        ] {
            assert_eq!(half(statement), Outcome::False, "{statement}");
        }
        for statement in ["s == t / 0", "s / (t - t) == 1", "1 / t == 0"] {
            assert_eq!(half(statement), Outcome::Unknown, "{statement}");
        }
        for statement in ["s == pi t", "s == 0.12345678901234567t"] {
            assert_eq!(half(statement), Outcome::Undecided, "{statement}");
        }
    }

    #[test]
    fn powers_of_powers_stay_within_the_bounds() {
        let mut tower = String::from("(2 / 3)");
        for _ in 0..20 {
            tower = format!("({tower}^8)");
        }
        assert_eq!(half(&format!("s == {tower} t")), Outcome::Undecided);
        let sum = "1 / (s + t) + ".repeat(60);
        assert_eq!(half(&format!("{sum} s == t")), Outcome::Undecided);
        assert_eq!(half("((s + t + u)^8)^8 == 0"), Outcome::Undecided);
        // Numbers of numbers grow in the same way: this one is refused by
        // the bound on reading, long before the proof is out of work.
        let mut numbers = String::new();
        let mut last = String::from("s");
        for name in ["k", "d", "c", "b_1", "a"] {
            let mut sum = last;
            for _ in 0..4 {
                sum = format!("({sum} + {sum})");
            }
            numbers += &format!("{name} = {sum}\n");
            last = name.into();
        }
        let sum = format!("{HALF}{numbers}b = a + b_1 + c + d + k == t");
        assert_eq!(outcome(&sum, Question::Prove), Outcome::Undecided);
    }

    #[test]
    fn a_formula_that_the_reference_cannot_read_back_has_no_answer() {
        for (statement, expected) in [
            // a segment or a power beside two sums
            ("s (t + u) == 3 s^2", Outcome::Unknown),
            ("s (s + u) == 0", Outcome::True(Vec::new())),
            // the sign of a lone segment
            ("s + t^3 == s", Outcome::Unknown),
            ("s == s + t^3", Outcome::False),
            ("s (t^2 - 4 s^2) == 0", Outcome::True(Vec::new())),
            // a quotient that the kernel does not factor
            ("(s - t)^2 (s - u) (s + 2u) / 2 == 0", Outcome::Undecided),
            ("1 / s + 1 / t == 1 / u", Outcome::False),
            ("1 / s + 1 / u == 4 / t", Outcome::True(Vec::new())),
            // a fraction in one length
            ("2s == 1", Outcome::False),
            ("1 / s == 2", Outcome::Unknown),
            // a number before a segment, and an exponent that is a quotient
            ("2.5 == s", Outcome::Unknown),
            ("2.5 == 1s", Outcome::False),
            ("s^(4/2) == u^2", Outcome::Unknown),
            ("s^(8/4) == t^(1/2)", Outcome::Unknown),
            ("s == t^(1/2)", Outcome::Undecided),
        ] {
            assert_eq!(half(statement), expected, "{statement}");
        }
    }

    #[test]
    fn the_operators_for_parallel_and_perpendicular_lines_are_the_predicates() {
        let script = "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nD = Midpoint(A, B)\n\
                      E = Midpoint(A, C)\nf = Line(D, E)\ng = Line(B, C)\nr = Ray(D, E)\n\
                      s = Segment(B, C)\nh = PerpendicularLine(A, g)\n";
        for (statement, expected) in [
            ("f ∥ g", true),
            ("r ∥ s", true),
            ("f ∥ Line(B, C)", true),
            ("h ⟂ f", true),
            ("f ⟂ g", false),
            ("h ∥ s", false),
        ] {
            let proved = outcome(&format!("{script}b = {statement}"), Question::Prove);
            assert_eq!(matches!(proved, Outcome::True(_)), expected, "{statement}");
            assert_eq!(proved == Outcome::False, !expected, "{statement}");
        }
        assert_eq!(
            outcome(&format!("{script}b = f ∥ g && h ⟂ f"), Question::Prove),
            Outcome::Unknown
        );
    }

    #[test]
    fn a_formula_puts_in_the_expressions_of_its_numbers() {
        let of = |numbers: &str, statement: &str| {
            outcome(
                &format!("{HALF}{numbers}\nb = {statement}"),
                Question::Prove,
            )
        };
        for (numbers, statement) in [
            ("a = 2s", "t == a"),
            ("a = 2s", "a - t == 0"),
            ("a = 2s\nc = 2a", "2t == c"),
            // a distance on one side is the segment between its points
            ("d = Distance(B, A)", "2s == d"),
            ("", "Distance(A, B) == 2s"),
        ] {
            assert_eq!(
                of(numbers, statement),
                Outcome::True(Vec::new()),
                "{statement}"
            );
        }
        assert_eq!(of("a = 3s", "t == a"), Outcome::False);
        for (numbers, statement) in [
            // a free number, a labelled distance, a number of no object
            ("a = 2.5", "s == a"),
            ("a = 2.5", "s + a == t"),
            ("d = Distance(A, B)", "2d == 4s"),
            ("a = 2 * 3", "s == a"),
            ("C = (2, 4)\nd = Distance(A, C)", "2s == d"),
            // the numbers are put in once, in the order of their labels
            ("a = 1s\nc = 2a", "t + a == 1c"),
            ("a = 1s\nc = 2a", "t + t == 2c"),
        ] {
            assert_eq!(of(numbers, statement), Outcome::Unknown, "{statement}");
        }
    }

    #[test]
    fn numbers_of_numbers_stay_within_the_bounds() {
        // each number reads the next one twice
        let mut script = format!("{HALF}n39 = 2s\n");
        let mut sum = String::from("s + n39");
        for k in (10..39).rev() {
            script.push_str(&format!("n{k} = n{next} + n{next}\n", next = k + 1));
            sum.push_str(&format!(" + n{k}"));
        }
        assert_eq!(
            outcome(&format!("{script}b = {sum} == t"), Question::Prove),
            Outcome::Undecided
        );
    }

    #[test]
    fn words_the_conditions_of_a_formula() {
        // The quotient of the extended polynomial by the formula is a
        // constant, or has terms of one sign only.
        let perpendicular = "A = (0, 0)\nB = (5, 1)\nf = Line(A, B)\n\
                             g = PerpendicularLine(A, f)\nC = Point(g)\na = Segment(B, C)\n\
                             b1 = Segment(A, C)\nc1 = Segment(A, B)\n";
        assert_eq!(
            outcome(
                &format!("{perpendicular}b = a^2 == b1^2 + c1^2"),
                Question::Details
            ),
            formula_conditions(&[])
        );
        // The lengths are squared: s + t == 0 and s == -t hold where s = t,
        // the condition the reference words from the quotient.
        let iso = "A = (0, 0)\nB = (4, 0)\nf = PerpendicularBisector(A, B)\nP = Point(f)\n\
                   s = Segment(P, A)\nt = Segment(P, B)\n";
        for formula in ["s + t == 0", "s == -t"] {
            assert_eq!(
                outcome(&format!("{iso}b = {formula}"), Question::Details),
                formula_conditions(&["s = t"]),
                "{formula}"
            );
        }
        assert_eq!(
            outcome(&format!("{iso}b = s - t == 0"), Question::Details),
            formula_conditions(&[])
        );
        // The relation tool does not localize an equation of quantities.
        let c = crate::script::load(&format!(
            "{iso}b = s + t == 0\nq = ProveDetails(b)\nr = ProveDetails(b, true)"
        ))
        .unwrap();
        assert_eq!(c.value(c.id("q").unwrap()), c.value(c.id("r").unwrap()));
        assert_eq!(c.value(c.id("q").unwrap()), Value::List { len: 2 });
    }

    #[test]
    fn words_conditions_on_two_lines() {
        const POINTS: &str = "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nD = (-1, 3)\nE = (4, -2)\n";
        let details = |script: &str| outcome(&format!("{POINTS}{script}"), Question::Details);
        let texts = |texts: &[&str]| Outcome::True(texts.iter().map(|&t| t.into()).collect());
        // The two lines have names, or get the next free ones.
        for (lines, names) in [
            ("n = Line(A, C)\nm = Segment(D, B)\n", ["n", "m"]),
            ("", ["Line(A, C)", "Line(B, D)"]),
        ] {
            let labels = if lines.is_empty() { "f,g" } else { "m,n" };
            for (command, relation) in [
                ("Line", "AreParallel"),
                ("PerpendicularLine", "ArePerpendicular"),
            ] {
                assert_eq!(
                    details(&format!(
                        "{lines}h = Line(E, {})\nk = {command}(E, {})\n\
                         X = Intersect(h, k)\nb = AreEqual(X, E)",
                        names[0], names[1]
                    )),
                    texts(&["AreEqual[A,B]", &format!("{relation}[{labels}]")])
                );
            }
        }
        // Which of three new lines gets which name depends on a hash set.
        assert_eq!(
            details(
                "h = Line(E, Line(A, C))\nk = Line(E, Line(B, D))\n\
                 l = PerpendicularLine(E, Line(C, D))\nX = Intersect(h, k)\n\
                 Y = Intersect(h, l)\nN = Midpoint(X, Y)\nb = AreEqual(N, E)"
            ),
            Outcome::Undecided
        );
        assert_eq!(
            details("h = Line(E, Line(A, C))\nX = Point(h)\nb = AreEqual(X, E)"),
            Outcome::False
        );
    }

    #[test]
    fn the_names_of_lines_do_not_follow_later_objects() {
        for later in ["f = 3", "m = Line(A, C)", "i = Line(A, D)\nj = Line(B, E)"] {
            let mut c = crate::script::load(&format!(
                "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nD = (-1, 3)\nE = (4, -2)\n\
                 h = Line(E, Line(A, C))\nk = Line(E, Line(B, D))\nX = Intersect(h, k)\n\
                 b = AreEqual(X, E)\nq = ProveDetails(b)\n{later}"
            ))
            .unwrap();
            let expected = ["AreEqual[A,B]", "AreParallel[f,g]"].map(String::from);
            for _ in 0..2 {
                let proof = c.proof(c.id("q").unwrap()).unwrap();
                assert_eq!(proof.outcome, Outcome::True(expected.to_vec()), "{later}");
                c.decide_proofs_again();
            }
        }
    }

    /// Building a document again, as a step of undo does, decides its proofs
    /// from the same polynomials: the long eliminations are not repeated.
    #[test]
    fn a_proof_built_again_repeats_no_long_elimination() {
        let runs = || groebner::LONG_RUNS.get();
        let script = |statement: &str| {
            format!(
                "D = (-3, -1)\nE = (3, -1)\nd = Line(D, E)\nF = (0, 1)\nk = Parabola(F, d)\n\
                 T = Point(k)\nM = Midpoint(F, T)\ns = Segment(F, M)\nt = Segment(F, T)\n\
                 b = {statement}\np = Prove(b)\nq = ProveDetails(b)"
            )
        };
        let undecided = |c: &Construction| {
            ["p", "q"].map(|name| c.proof(c.id(name).unwrap()).unwrap().outcome.clone())
                == [Outcome::Undecided, Outcome::Undecided]
        };
        let mut c = crate::script::load(&script("s == 0.4t")).unwrap();
        assert!(undecided(&c));
        let first = runs();
        assert!(first > 0);
        c.decide_proofs_again();
        let mut again = crate::script::load(&script("s == 0.4t")).unwrap();
        again.decide_proofs_again();
        assert!(undecided(&c) && undecided(&again));
        assert_eq!(runs(), first);
        // Another statement is another computation.
        let other = crate::script::load(&script("s == 0.3t")).unwrap();
        assert!(undecided(&other));
        assert!(runs() > first);
    }

    #[test]
    fn a_formula_past_the_variable_limit_is_undecided() {
        // Two points, but 21 segment objects: each needs two variables.
        let mut script = String::from("A = (0, 0)\nB = (3, 4)");
        let mut sum = Vec::new();
        for i in 1..=21 {
            script.push_str(&format!("\ns{i} = Segment(A, B)"));
            sum.push(format!("s{i}"));
        }
        script.push_str(&format!("\nb = {} == 1", sum.join(" + ")));
        assert_eq!(outcome(&script, Question::Prove), Outcome::Undecided);
    }

    #[test]
    fn a_proof_rewrites_the_distances_of_its_statement() {
        let mut c = crate::script::load(
            "A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nd = Distance(A, B)\nr = Distance(A, C)\n\
             b = d == r\np = Prove(b)",
        )
        .unwrap();
        let (b, p, c_id) = (c.id("b").unwrap(), c.id("p").unwrap(), c.id("C").unwrap());
        assert_eq!(c.value(p), Value::Bool(false));
        assert_eq!(c.value(b), Value::Bool(false));
        // Both distances now read segments of length 0.
        c.move_point(c_id, 1.0, 5.0).unwrap();
        assert_eq!(c.value(b), Value::Bool(true));
        assert_eq!(c.value(p), Value::Bool(false));
    }

    #[test]
    fn conditions_sort_like_texts() {
        use std::cmp::Ordering::Less;
        assert_eq!(condition_order("AreEqual[\u{c9},F]", "AreEqual[f,G]"), Less);
        assert_eq!(condition_order("a", "B"), Less);
        assert_eq!(condition_order("B", "b"), Less);
    }

    #[test]
    fn a_large_construction_is_undecided() {
        // Every midpoint adds two variables; the system outgrows the limit.
        let mut script = String::from("A = (0, 0)\nB = (5, 1)\nC = (2, 4)\nM0 = Midpoint(A, B)");
        for i in 1..30 {
            script.push_str(&format!("\nM{i} = Midpoint(M{}, C)", i - 1));
        }
        script.push_str("\nb = AreCollinear(A, M29, C)");
        assert_eq!(outcome(&script, Question::Prove), Outcome::Undecided);
    }

    #[test]
    fn an_exhausted_budget_gives_up() {
        let c = crate::script::load(MIDLINE).unwrap();
        let tiny = Budget::new(10);
        let system = translate::System::build(
            &c,
            c.id("b").unwrap(),
            &Budget::new(PROOF_WORK),
            &mut IntersectionTranslations::default(),
        )
        .ok()
        .unwrap();
        assert_eq!(system.decide(&c, Question::Prove, &tiny), None);
    }

    #[test]
    fn conditions_sort_without_regard_to_case_first() {
        let mut texts = vec![
            "AreCollinear[A,B,CZ]".to_string(),
            "AreEqual[A,B]".to_string(),
            "AreCollinear[A,B,Ca]".to_string(),
        ];
        texts.sort_by(|a, b| condition_order(a, b));
        assert_eq!(
            texts,
            [
                "AreCollinear[A,B,Ca]",
                "AreCollinear[A,B,CZ]",
                "AreEqual[A,B]"
            ]
        );
    }

    #[test]
    fn lists_for_each_outcome() {
        let def = ProveDef {
            statement: Id(0),
            details: true,
            relation: false,
        };
        let len = |o: Outcome| def.details_value(&o).0;
        assert_eq!(len(Outcome::Unknown), Value::List { len: 0 });
        assert_eq!(len(Outcome::False), Value::List { len: 1 });
        assert_eq!(len(Outcome::True(Vec::new())), Value::List { len: 1 });
        assert_eq!(len(Outcome::TrueUnreadable), Value::List { len: 2 });
        assert_eq!(len(Outcome::TrueOnComponents), Value::List { len: 3 });
        assert_eq!(len(Outcome::Undecided), Value::Undefined);
        let (_, slots) = def.details_value(&Outcome::TrueOnComponents);
        assert_eq!(slots[1].run(), Some((3, 1)));
        assert_eq!(slots[2].text_value(), Some("c"));
        assert_eq!(slots[3].text_value(), Some("\u{2026}"));
        let relation = ProveDef {
            relation: true,
            ..def
        };
        let (value, slots) = relation.details_value(&Outcome::True(vec!["AreEqual[A,B]".into()]));
        assert_eq!(value, Value::List { len: 2 });
        assert_eq!(
            slots[2].text_value(),
            Some("<strong>A</strong> and <strong>B</strong> are not equal")
        );
        let (_, slots) = relation.details_value(&Outcome::True(vec!["AreParallel[f,g]".into()]));
        assert_eq!(
            slots[2].text_value(),
            Some("<strong>f</strong> intersects with <strong>g</strong>")
        );
        assert_eq!(
            relation.details_value(&Outcome::False).0,
            Value::List { len: 1 }
        );
    }
}
