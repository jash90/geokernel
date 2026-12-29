//! The journal of a new definition that reads later objects.
//!
//! `Construction.updateConstructionOrder` moves everything that the new
//! definition reads before the replaced object, and the construction is read
//! again in that order.

use super::*;

/// The names in `line` in one spelling, as whole words.
fn words(line: &str) -> BTreeSet<String> {
    let line = line.replace('$', "").replace("_{", "_");
    line.split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn word(label: &str) -> String {
    label.replace("_{", "_").trim_end_matches('}').to_owned()
}

impl Log {
    /// The journal with the lines of `inputs`, and of what they read, before
    /// the first line of `label`. `None` when nothing has to move, or when a
    /// line that would move reads `label`.
    pub(crate) fn with_inputs_first(&self, label: &str, inputs: &BTreeSet<String>) -> Option<Log> {
        let ops = self.ops.items();
        let entry = |at: usize| match ops[at] {
            Op::Define(entry) => Some(entry),
            _ => None,
        };
        let made = |entry: &Entry, label: &str| entry.labels.iter().any(|own| own == label);
        let at = (0..ops.len()).find(|&i| entry(i).is_some_and(|e| made(e, label)))?;
        let before: HashSet<String> = (0..at)
            .filter_map(entry)
            .flat_map(|e| e.labels.iter().map(|label| word(label)))
            .collect();
        // What is made after `label`, with the lines that define it.
        let mut later: HashMap<String, Vec<usize>> = HashMap::new();
        for i in at + 1..ops.len() {
            for own in entry(i).into_iter().flat_map(|e| &e.labels) {
                if own != label && !before.contains(&word(own)) {
                    later.entry(word(own)).or_default().push(i);
                }
            }
        }
        let own = word(label);
        let mut moved = BTreeSet::new();
        let mut dropped = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut open: Vec<String> = inputs.iter().map(|label| word(label)).collect();
        while let Some(name) = open.pop() {
            let Some(lines) = later.get(&name).filter(|_| seen.insert(name.clone())) else {
                continue;
            };
            let (&last, earlier) = lines.split_last()?;
            // Only the last definition is read again; an earlier one can
            // read what the object does not read any more.
            let reads_own = |&i: &usize| entry(i).is_some_and(|e| words(e.rhs()).contains(&own));
            let mut kept = vec![last];
            if earlier.iter().any(reads_own) {
                dropped.extend(earlier.iter().copied());
                dropped.extend((earlier[0]..last).filter(|&i| match ops[i] {
                    Op::Set { label, .. } => word(label) == name,
                    Op::MovePoints(points) => points.iter().all(|p| word(&p.0) == name),
                    _ => false,
                }));
            } else {
                kept.extend(earlier);
            }
            for i in kept {
                let entry = entry(i)?;
                let names = words(entry.rhs());
                if names.contains(&own) {
                    return None;
                }
                open.extend(names);
                open.extend(entry.labels.iter().map(|label| word(label)));
                moved.insert(i);
            }
        }
        if moved.is_empty() {
            return None;
        }
        let mut next = self.clone();
        next.ops = self.ops.prefix(at);
        for &i in &moved {
            next.ops.push(ops[i].clone());
        }
        for (i, &op) in ops.iter().enumerate().skip(at) {
            if !moved.contains(&i) && !dropped.contains(&i) {
                next.ops.push(op.clone());
            }
        }
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(script: &str, label: &str, inputs: &[&str]) -> Option<Vec<String>> {
        let (_, log) = Log::load(script).unwrap();
        let inputs = inputs.iter().map(|&label| label.to_owned()).collect();
        let next = log.with_inputs_first(label, &inputs)?;
        Some(
            next.ops
                .items()
                .iter()
                .filter_map(|op| match op {
                    Op::Define(entry) => Some(entry.line.clone()),
                    _ => None,
                })
                .collect(),
        )
    }

    #[test]
    fn later_inputs_and_what_they_read_go_before_the_object() {
        assert_eq!(
            moved(
                "P = (0, 0)\nA = 2\nr = A + 1\nm = 5\nq = 7\nn = m + 1",
                "A",
                &["n"]
            )
            .unwrap(),
            [
                "P = (0, 0)",
                "m = 5",
                "n = m + 1",
                "A = 2",
                "r = A + 1",
                "q = 7"
            ]
        );
        // an earlier one stays
        assert_eq!(moved("m = 5\nA = 2\nq = 7", "A", &["m"]), None);
    }

    #[test]
    fn an_input_that_read_the_object_once_moves_with_its_last_definition() {
        assert_eq!(
            moved("A = 2\nm = A + 1\nq = 7\nm = q + 1", "A", &["m"]).unwrap(),
            ["q = 7", "m = q + 1", "A = 2"]
        );
        assert_eq!(moved("A = 2\nm = A + 1", "A", &["m"]), None);
    }
}
