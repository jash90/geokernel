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

/// Which of the operations after the object go before it.
pub(crate) struct InputsFirst {
    pub(crate) log: Log,
    /// Whether definitions moved, not only values.
    pub(crate) reorders: bool,
}

/// How an operation is split between the inputs and the rest.
enum Part {
    Rest,
    Moved,
    /// The points of one move that go with their definitions.
    Split(Vec<Position<String>>, Vec<Position<String>>),
}

impl Log {
    /// The journal with the lines of `inputs`, and of what they read, before
    /// the first line of `label`, each with the values that its objects got
    /// later. With `values` those of earlier objects go there too, as the
    /// file has only the last ones. `None` when nothing has to move, or when
    /// a line that would move reads `label`.
    pub(crate) fn with_inputs_first(
        &self,
        label: &str,
        inputs: &BTreeSet<String>,
        values: bool,
    ) -> Option<InputsFirst> {
        let ops = self.ops.items();
        let entry = |at: usize| match ops[at] {
            Op::Define(entry) => Some(entry),
            _ => None,
        };
        let made = |entry: &Entry, label: &str| entry.labels.iter().any(|own| own == label);
        let at = (0..ops.len()).find(|&i| entry(i).is_some_and(|e| made(e, label)))?;
        // The lines that define each object.
        let mut lines: HashMap<String, Vec<usize>> = HashMap::new();
        for i in (0..ops.len()).filter(|&i| i != at) {
            for own in entry(i).into_iter().flat_map(|e| &e.labels) {
                if own != label {
                    lines.entry(word(own)).or_default().push(i);
                }
            }
        }
        let own = word(label);
        let mut moved = BTreeSet::new();
        // From which operation on the values of an object go with it.
        let mut since: HashMap<String, usize> = HashMap::new();
        let mut dropped = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut open: Vec<String> = inputs.iter().map(|label| word(label)).collect();
        while let Some(name) = open.pop() {
            let earlier = lines.get(&name).is_none_or(|lines| lines[0] < at);
            if name == own || earlier && !values || !seen.insert(name.clone()) {
                continue;
            }
            let Some(lines) = lines.get(&name) else {
                continue;
            };
            let (&last, before) = lines.split_last()?;
            // Only the last definition is read again; an earlier one can
            // read what the object does not read any more.
            let reads_own = |&i: &usize| entry(i).is_some_and(|e| words(e.rhs()).contains(&own));
            let mut kept = vec![last];
            if before.iter().any(reads_own) {
                dropped.extend(before.iter().copied());
                since.insert(name.clone(), last);
            } else {
                kept.extend(before);
                since.insert(name.clone(), at);
            }
            for i in kept {
                let entry = entry(i)?;
                let names = words(entry.rhs());
                if names.contains(&own) {
                    return None;
                }
                open.extend(names);
                open.extend(entry.labels.iter().map(|label| word(label)));
                if i > at {
                    moved.insert(i);
                }
            }
        }
        let since = |label: &str| since.get(&word(label)).copied();
        let last = |label: &str| lines.get(&word(label)).and_then(|lines| lines.last());
        // A value that the last definition replaced is gone with the lines
        // before it.
        let part = |i: usize| match ops[i] {
            Op::Define(_) if moved.contains(&i) => Some(Part::Moved),
            Op::Define(_) => (!dropped.contains(&i)).then_some(Part::Rest),
            Op::Set { label, .. } | Op::EquationStyle { label, .. } => match since(label) {
                Some(from) if i < from => None,
                Some(_) => Some(Part::Moved),
                None => Some(Part::Rest),
            },
            Op::MovePoints(points) => {
                let (gone, rest): (Vec<_>, Vec<_>) = points
                    .iter()
                    .cloned()
                    .partition(|point| since(&point.0).is_some());
                let gone = gone
                    .into_iter()
                    .filter(|point| since(&point.0).is_some_and(|from| i > from))
                    .collect();
                Some(Part::Split(gone, rest))
            }
            // Any other property of the object applies to its last definition
            // too, and can name an object that stays behind.
            Op::SavedProperty(property)
                if goes_with_definition(property)
                    || matches!(**property, Property::EquationForm { .. }) =>
            {
                match property
                    .label()
                    .and_then(|label| Some((since(label)?, last(label)?)))
                {
                    Some((from, _)) if i < from => None,
                    Some((_, &last)) if i < last => Some(Part::Moved),
                    _ => Some(Part::Rest),
                }
            }
            _ => Some(Part::Rest),
        };
        let mut first = Vec::new();
        let mut rest = vec![ops[at].clone()];
        for (i, &op) in ops.iter().enumerate().skip(at + 1) {
            match part(i) {
                Some(Part::Moved) => first.push(op.clone()),
                Some(Part::Rest) => rest.push(op.clone()),
                Some(Part::Split(gone, stays)) => {
                    let points = |points: Vec<_>| (!points.is_empty()).then_some(points);
                    first.extend(points(gone).map(Op::MovePoints));
                    rest.extend(points(stays).map(Op::MovePoints));
                }
                None => {}
            }
        }
        if first.is_empty() {
            return None;
        }
        let mut log = self.clone();
        log.ops = self.ops.prefix(at);
        for op in first.into_iter().chain(rest) {
            log.ops.push(op);
        }
        Some(InputsFirst {
            log,
            reorders: !moved.is_empty(),
        })
    }
}

/// Whether a new definition of its object always takes the property away.
pub(super) fn goes_with_definition(property: &Property) -> bool {
    matches!(
        property,
        Property::RandomValues { .. }
            | Property::FunctionValue { .. }
            | Property::CellInput { .. }
            | Property::ReadFrequencyTable { .. }
            | Property::EquationType { .. }
            | Property::ReadSliderDefinition { .. }
            | Property::RetainedSliderDefinition { .. }
            | Property::RetainedSliderValue { .. }
            | Property::UndefinedValue { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(script: &str, label: &str, inputs: &[&str]) -> Option<Vec<String>> {
        let (_, log) = Log::load(script).unwrap();
        let inputs = inputs.iter().map(|&label| label.to_owned()).collect();
        let next = log.with_inputs_first(label, &inputs, false)?;
        assert!(next.reorders);
        Some(
            next.log
                .ops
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

    /// The operations of `script` with those that `with_inputs_first` moves.
    fn written(script: &str, label: &str, inputs: &[&str], values: bool) -> Option<String> {
        let (_, log) = Log::load(script).unwrap();
        let inputs = inputs.iter().map(|&label| label.to_owned()).collect();
        let first = log.with_inputs_first(label, &inputs, values)?;
        first.log.rebuild().unwrap();
        Some(first.log.to_script())
    }

    /// `other-moved-point` and the cases after it in the recording of the
    /// redefinitions.
    #[test]
    fn the_values_of_an_input_stay_between_its_definitions() {
        let script = "A = 2\nm = 5\nSetValue(m, 7)\nm = 6\nq = 1\nSetValue(q, 3)";
        assert_eq!(
            written(script, "A", &["m"], false).unwrap(),
            "m = 5\nSetValue(m, 7)\nm = 6\nA = 2\nq = 1\nSetValue(q, 3)\n"
        );
        // a value before a definition that read the object is gone with it
        let script = "A = 2\nm = 5\nSetValue(m, 7)\nm = A + 1\nm = 6\nSetValue(m, 8)";
        assert_eq!(
            written(script, "A", &["m"], false).unwrap(),
            "m = 6\nSetValue(m, 8)\nA = 2\n"
        );
    }

    #[test]
    fn a_move_of_several_points_is_split() {
        let script = "A = 2\nP = (1, 1)\nQ = (2, 2)\n$movePoints(P, 3, 3, Q, 4, 4)\nP = (5, 5)";
        assert_eq!(
            written(script, "A", &["P"], false).unwrap(),
            "P = (1, 1)\n$movePoints(P, 3, 3)\nP = (5, 5)\nA = 2\nQ = (2, 2)\n$movePoints(Q, 4, 4)\n"
        );
    }

    #[test]
    fn earlier_inputs_can_get_their_last_values_first() {
        let script = "m = 5\nn = m + 1\nA = 2\nq = 1\nSetValue(m, 7)";
        // A dependent number is hidden in the drawing. Moving the value
        // must preserve the visibility command emitted by the script writer.
        let visibility = "SetVisibleInView(n, 1, false)\n";
        let (_, original) = Log::load(script).unwrap();
        assert_eq!(original.to_script(), format!("{script}\n{visibility}"));
        assert_eq!(written(script, "A", &["n"], false), None);
        assert_eq!(
            written(script, "A", &["n"], true).unwrap(),
            format!("m = 5\nn = m + 1\nSetValue(m, 7)\nA = 2\nq = 1\n{visibility}")
        );
    }
}
