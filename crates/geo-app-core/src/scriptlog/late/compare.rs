//! Whether a replay of rewritten lines makes the document that is there.

use super::*;
use std::collections::HashMap;

/// The objects of a construction beside those of another one that should be
/// the same. Objects without a label of their own are told apart by who
/// reads them: their labels differ from one replay to the next.
struct Pairs<'a> {
    c: &'a Construction,
    made: &'a Construction,
    internal: HashMap<Id, Id>,
    pending: Vec<(Id, Id)>,
}

impl<'a> Pairs<'a> {
    fn new(c: &'a Construction, made: &'a Construction) -> Self {
        Pairs {
            c,
            made,
            internal: HashMap::new(),
            pending: Vec::new(),
        }
    }

    fn same(&mut self, id: Id, other: Id) -> bool {
        let labels = (public_label(self.c, id), public_label(self.made, other));
        match labels {
            (Some(label), Some(other)) => label == other,
            (None, None) => match self.internal.insert(id, other) {
                Some(known) => known == other,
                None => {
                    self.pending.push((id, other));
                    true
                }
            },
            _ => false,
        }
    }

    fn same_rule(&mut self, id: Id, other: Id) -> bool {
        let inputs = (self.c.reads(id), self.made.reads(other));
        self.c.kind(id) == self.made.kind(other)
            && inputs.0.len() == inputs.1.len()
            && std::iter::zip(inputs.0, inputs.1).all(|(id, other)| self.same(id, other))
    }

    /// Whether the objects without a label that were met on the way are the
    /// same too.
    fn finish(mut self) -> bool {
        while let Some((id, other)) = self.pending.pop() {
            if !self.same_rule(id, other) {
                return false;
            }
        }
        true
    }
}

/// Whether `made` has the objects of `c`: the same labels, each on an object
/// of the same kind that reads the same ones, the same dynamic colours and
/// conditions to show them, and the same labels for the outputs that still
/// wait for one. The values may differ: a random number draws again.
pub(super) fn same_document(
    (c, log): (&Construction, &Log),
    (made, kept): (&Construction, &Log),
) -> bool {
    if object_ids(c).count() != object_ids(made).count()
        || c.unlabelled_outputs().count() != made.unlabelled_outputs().count()
        || log.conditions.len() != kept.conditions.len()
    {
        return false;
    }
    let mut pairs = Pairs::new(c, made);
    let mut commands = BTreeSet::new();
    for id in object_ids(c) {
        let Some(other) = made.id(c.label(id)).filter(|&id| !made.is_blank_cell(id)) else {
            return false;
        };
        let (colours, others) = (&c.appearance(id).dynamic, &made.appearance(other).dynamic);
        if !pairs.same_rule(id, other) || colours.channels != others.channels {
            return false;
        }
        let owner = c.output_owner(id).unwrap_or(id);
        if commands.insert(owner)
            && c.output_slots(owner).is_some()
            && !same_outputs(c, made, owner, &str::to_owned)
        {
            return false;
        }
    }
    for (label, condition) in log.conditions.iter() {
        let boolean = kept.condition(label).and_then(|label| made.id(label));
        let same = match (c.id(&condition.boolean), boolean) {
            (Some(id), Some(other)) => pairs.same(id, other),
            (id, other) => id == other,
        };
        if !same {
            return false;
        }
    }
    pairs.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONIC: &str = "k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)";
    const POINTS: &str = "a = 1\nb = 2\nA = (0, 0)\nB = (1, 1)\nt = true\nu = true\n";

    fn same(one: &(Construction, Log), other: &(Construction, Log)) -> bool {
        let (there, back) = (
            same_document((&one.0, &one.1), (&other.0, &other.1)),
            same_document((&other.0, &other.1), (&one.0, &one.1)),
        );
        assert_eq!(there, back);
        there
    }

    #[test]
    fn documents_differ_by_kind_input_condition_and_awaited_name() {
        let load = |lines: &str| Log::load(&format!("{POINTS}{lines}")).unwrap();
        for (lines, others) in [
            ("q = 1", "q = (1, 1)"),
            ("q = 1", "q = 1\nr = 2"),
            ("q = 1", "r = 1"),
            ("q = a + 1", "q = b + 1"),
            ("q = a + 1", "q = 2"),
            ("M = Midpoint(A, B)", "M = Midpoint(B, A)"),
            // The second point has no label of its own.
            ("M = Midpoint(A, B + (1, 0))", "M = Midpoint(A, A + (1, 0))"),
        ] {
            assert!(same(&load(lines), &load(lines)), "{lines}");
            assert!(!same(&load(lines), &load(others)), "{lines}: {others}");
        }
        let shown = |source: &str| {
            let (mut c, mut log) = load("q = 1");
            log.set_condition(&mut c, "A", source).unwrap();
            (c, log)
        };
        assert!(same(&shown("a > 1"), &shown("a > 1")));
        assert!(!same(&shown("a > 1"), &shown("b > 1")));
        assert!(!same(&shown("t"), &shown("u")));
        assert!(!same(&shown("a > 1"), &load("q = 1")));
        let mut named = Log::load(CONIC).unwrap();
        assert!(same(&named, &Log::load(CONIC).unwrap()));
        named.0.restore_empty_output_labels();
        assert!(!same(&named, &Log::load(CONIC).unwrap()));
        // A random number draws again.
        let random = "r = RandomBetween(1, 1000)";
        assert!(same(&load(random), &load(random)));
    }
}
