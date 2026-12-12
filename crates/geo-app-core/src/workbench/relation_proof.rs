//! The symbolic check of the Relation tool (`Relation.getNDGConditions`):
//! the reference makes `ProveDetails(statement, true)` as a temporary
//! object, reads it and removes it. The construction does the same between
//! a checkpoint and a rollback, so the proof leaves no object, undo step or
//! journal entry.

use super::Workbench;
use geo_kernel::algo::prover::Outcome;
use geo_kernel::Kind;

/// The answer of the symbolic check, `None` when it gives no list.
pub struct RelationProof {
    pub outcome: Outcome,
    /// Whether the list of `ProveDetails` is defined; the relation form is
    /// undefined when a condition has no sentence.
    pub defined: bool,
}

impl Workbench {
    /// Proves the relation `check` between the objects `labels`
    /// (`Relation.getProvableExpression`), or `None` when the check has no
    /// provable statement for these objects.
    pub fn relation_proof(&mut self, check: &str, labels: &[String]) -> Option<RelationProof> {
        let statement = self.provable_statement(check, labels)?;
        let c = &mut self.construction;
        let mut name = String::from("relationProof");
        let mut index = 1u32;
        while c.id(&name).is_some() {
            index += 1;
            name = format!("relationProof{index}");
        }
        let len = c.len();
        let checkpoint = c.checkpoint();
        let made =
            geo_kernel::script::exec(c, &format!("{name} = ProveDetails({statement}, true)"));
        let proof = made.ok().flatten().and_then(|id| {
            c.proof(id).map(|data| RelationProof {
                outcome: data.outcome().clone(),
                defined: c.value(id).is_defined(),
            })
        });
        // The checkpoint is stale only when the construction rolled back
        // on its own, which removed what the line added.
        if c.rollback(checkpoint).is_err() && c.len() != len {
            return None;
        }
        proof
    }

    fn provable_statement(&self, check: &str, labels: &[String]) -> Option<String> {
        let c = &self.construction;
        let kind = |label: &String| c.id(label).map(|id| c.kind(id));
        let point = |label: &String| kind(label) == Some(Kind::Point);
        let line = |label: &String| matches!(kind(label), Some(Kind::Line));
        let conic = |label: &String| matches!(kind(label), Some(Kind::Conic | Kind::Circle));
        Some(match (check, labels) {
            ("AreCongruent" | "AreEqual" | "AreParallel" | "ArePerpendicular", [a, b, ..]) => {
                format!("{check}({a}, {b})")
            }
            ("IsOnPath", [a, b, ..]) if point(a) => format!("{a} ∈ {b}"),
            ("IsOnPath", [a, b, ..]) if point(b) => format!("{b} ∈ {a}"),
            ("AreConcyclic", [a, b, cc, d, ..]) => format!("{check}({a}, {b}, {cc}, {d})"),
            ("AreCollinear" | "AreConcurrent", [a, b, cc, ..]) => {
                format!("{check}({a}, {b}, {cc})")
            }
            ("IsTangent", [a, b, ..]) if line(a) && conic(b) => format!("{check}({a}, {b})"),
            ("IsTangent", [a, b, ..]) if conic(a) && line(b) => format!("{check}({b}, {a})"),
            _ => return None,
        })
    }
}
