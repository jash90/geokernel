//! GeoGebra reads a fold from the current members of its list. A sum
//! created over numbers stays numeric while a selector changes. Rebuilding
//! the XML can instead make it a function (and conversely).

use super::{BTreeSet, Construction, Entry, Kind, Log, Op, Setting};
use geo_kernel::expr;

pub(super) struct Read<'a> {
    previous: &'a Construction,
    affected: BTreeSet<&'a str>,
}

impl Read<'_> {
    fn changed(&self, c: &Construction, label: &str) -> Option<Kind> {
        if !self.affected.contains(label) {
            return None;
        }
        let old = self.previous.kind(self.previous.id(label)?);
        let new = c.kind(c.id(label)?);
        (old != new).then_some(new)
    }

    pub(super) fn reader(&self, c: &Construction, entry: &Entry) -> Option<Entry> {
        let [label] = entry.labels.as_slice() else {
            return None;
        };
        let id = self.previous.id(label)?;
        if !matches!(self.previous.kind(id), Kind::Number | Kind::Function) {
            return None;
        }
        let mut sources = self.previous.reads(id).into_iter().filter_map(|input| {
            let name = self.previous.label(input);
            // Prime notation reads an anonymous derivative, which in
            // turn reads the fold or its preceding derivative.
            let label = name
                .strip_prefix('\0')
                .filter(|s| s.ends_with('\''))
                .map_or(name, |s| s.trim_end_matches('\''));
            self.changed(c, label)?;
            c.id(label)
        });
        let changed = sources.next()?;
        let variable = self
            .previous
            .function_variable(id)
            .or_else(|| c.function_variable(changed))
            .unwrap_or("x");
        let line = expr::saved_fold_product(self.previous, id, entry.rhs(), variable, |name| {
            self.changed(c, name)
        })?;
        Some(Entry {
            labels: entry.labels.clone(),
            line,
        })
    }
}

impl Log {
    pub(crate) fn reread_fold_types(&self, c: &Construction) -> Option<(Construction, Log)> {
        if let Some((copy, log)) = self.reread_fold_headers(c) {
            return log.reread_selectors(&copy).or(Some((copy, log)));
        }
        self.reread_selectors(c)
    }

    /// The live f(k) = 2 Sum({g,k}) binds k in the list. Desktop
    /// writes f(x) with the original right hand side. If the file
    /// also contains a number k, the list now reads that number.
    fn reread_fold_headers(&self, c: &Construction) -> Option<(Construction, Log)> {
        if !c
            .ids()
            .any(|id| expr::takes_fold_variable(c, id) || expr::invalid_embedded_fold(c, id))
        {
            return None;
        }
        let header = |entry: &Entry| {
            let [label] = entry.labels.as_slice() else {
                return None;
            };
            let id = c.id(label)?;
            let (lhs, rhs) = entry.line.split_once('=')?;
            // During an XML read, a failed expression leaves the
            // undefined GeoFunction from its element tag. Adjusting
            // the limit later no longer restores the dependency.
            if expr::invalid_embedded_fold(c, id) {
                let variable = c.function_variable(id)?;
                return Some(format!("{label}({variable}) = ?"));
            }
            let (name, args) =
                geo_kernel::script::split_call(lhs.trim().trim_end_matches(':').trim_end())?;
            let [formal] = args.as_slice() else {
                return None;
            };
            if name != label || *formal == "x" {
                return None;
            }
            if !expr::takes_fold_variable(c, id) || c.function_variable(id) != Some("x") {
                return None;
            }
            // The reader can only bind a number already present when
            // it reaches f(x). A later definition cannot repair the
            // failed expression, even if it precedes the first edit.
            let in_scope = c.id(formal).is_some_and(|source| {
                match (c.protocol_index(source), c.protocol_index(id)) {
                    (Some(a), Some(b)) => a < b,
                    _ => source.index() < id.index(),
                }
            });
            let unresolved = !matches!(*formal, "t" | "z")
                && !in_scope
                && expr::expression_names(rhs).contains(formal);
            Some(if unresolved {
                format!("{label}(x) = ?")
            } else {
                format!("{label}(x) ={rhs}")
            })
        };
        let mut journal = None;
        for (i, &op) in self.ops.items().iter().enumerate() {
            if let Op::Define(entry) = op {
                if let Some(line) = header(entry) {
                    let log = journal.get_or_insert_with(|| {
                        let mut log = self.clone();
                        log.ops = self.ops.prefix(i);
                        log
                    });
                    log.ops.push(Op::Define(Entry {
                        labels: entry.labels.clone(),
                        line,
                    }));
                    continue;
                }
            }
            if let Some(log) = &mut journal {
                log.ops.push(op.clone());
            }
        }
        let mut log = journal?;
        log.record_random_values(c);
        log.rebuild_with_text_anchors(Some(c)).ok()
    }

    fn reread_selectors(&self, c: &Construction) -> Option<(Construction, Log)> {
        let mut waiting: Vec<_> = c.ids().filter(|&id| expr::is_list_fold(c, id)).collect();
        let folds = waiting.clone();
        if waiting.is_empty() {
            return None;
        }
        let mut controls = Vec::new();
        let mut seen = BTreeSet::new();
        let mut affected = Vec::new();
        while let Some(id) = waiting.pop() {
            if seen.insert(id) {
                let sources = expr::list_selectors(c, id);
                if !sources.is_empty() {
                    affected.push(id);
                    controls.extend(sources);
                }
                waiting.extend(
                    c.reads(id)
                        .into_iter()
                        .filter(|&input| c.kind(input) == Kind::List),
                );
            }
        }
        if controls.is_empty() {
            return None;
        }
        seen.clear();
        while let Some(id) = controls.pop() {
            if seen.insert(id) {
                controls.extend(c.reads(id));
            }
        }
        let control = |label: &str| c.id(label).is_some_and(|id| seen.contains(&id));
        let ops = self.ops.items();
        let last = ops.iter().rposition(|op| match op {
            Op::Set {
                label,
                to: Setting::Number(_) | Setting::Boolean(_) | Setting::Point(..),
                ..
            } => control(label),
            Op::MovePoints(points) => points.iter().any(|(label, ..)| control(label)),
            _ => false,
        })?;
        // Delay just the selected list, its fold and readers until the
        // controls have their final values. Changing a free control at
        // creation instead also changes unrelated paths and polygons.
        let mut delayed = BTreeSet::new();
        while let Some(id) = affected.pop() {
            if delayed.insert(c.label(id)) {
                affected.extend(c.direct_dependents(id));
            }
        }
        let mut log = self.clone();
        log.ops = self.ops.prefix(0);
        let mut moved = Vec::new();
        for &op in &ops[..=last] {
            let later = match op {
                Op::Define(entry) => entry.labels.iter().any(|l| delayed.contains(l.as_str())),
                Op::Set { label, .. }
                | Op::Freeze { label, .. }
                | Op::EquationStyle { label, .. } => delayed.contains(label.as_str()),
                Op::MovePoints(points) => points.iter().any(|(l, ..)| delayed.contains(l.as_str())),
                Op::SavedProperty(p) if Log::flags_any(p, |l| delayed.contains(l)) => {
                    log.ops.push(op.clone());
                    true
                }
                Op::SavedProperty(p) => p.label().is_some_and(|l| delayed.contains(l)),
                Op::TextProperties(text) => expr::expression_names(text)
                    .iter()
                    .any(|l| delayed.contains(l)),
                Op::KeptLabels | Op::ResetInequalityHelpers(_) => false,
            };
            if later {
                moved.push(op);
            } else {
                log.ops.push(op.clone());
            }
        }
        if moved.is_empty() {
            return None;
        }
        for op in moved.into_iter().chain(ops[last + 1..].iter().copied()) {
            log.ops.push(op.clone());
        }
        log.protocol.keep_order(c);
        log.record_random_values(c);
        // An unsupported reordering leaves a valid journal intact.
        // The normal saved value comparison still checks the result.
        // The entire chain can change class. For example, u = f(2)
        // and v = u(3) were both products when f was a number.
        let read = Read {
            previous: c,
            affected: delayed,
        };
        let (mut copy, mut journal) = log
            .replayed_with(Some(c), false, Some(&read), &mut 0)
            .ok()?;
        if !folds
            .iter()
            .any(|&id| read.changed(&copy, c.label(id)).is_some())
        {
            return None;
        }
        journal.settle_replayed_labels(&mut copy);
        journal.prune_image_assets(&mut copy);
        Some((copy, journal))
    }
}

#[cfg(test)]
mod tests {
    use crate::workbench::Workbench;
    use geo_kernel::Value;

    const FOLDS: [(&str, f64, f64, f64); 2] = [("Sum", 5.0, 1.0, 2.0), ("Product", 6.0, 3.0, -3.0)];

    fn fold_bench(m: u8, command: &str, extra: &str) -> Workbench {
        Workbench::from_script(&format!(
            "m = {m}\nk = 3\ng(x) = x - 1\nl = If(m > 1, {{g,k}}, {{k,2}})\nf = {command}(l)\nu = f(2){extra}"
        ))
        .unwrap()
    }

    fn set_m(w: &mut Workbench, value: f64) {
        let m = w.construction().id("m").unwrap();
        assert!(w.set_number(m, value));
    }

    fn reopened(w: &Workbench) -> Workbench {
        let state = || {
            let c = w.construction();
            c.ids()
                .map(|id| {
                    (
                        c.label(id).to_string(),
                        c.kind(id),
                        c.value(id),
                        c.function_value(id, 2.0),
                    )
                })
                .collect::<Vec<_>>()
        };
        let before = state();
        let history = w.undo_depth();
        let bytes = w.export_ggb(None).unwrap();
        assert_eq!(w.undo_depth(), history);
        assert_eq!(state(), before, "export changed the live document");
        let mut copy = Workbench::default();
        copy.load_for_export(&bytes, "fold.ggb").unwrap();
        copy
    }

    fn same_kind(w: &Workbench, a: &str, b: &str) -> bool {
        let c = w.construction();
        c.kind(c.id(a).unwrap()) == c.kind(c.id(b).unwrap())
    }

    fn value(w: &Workbench, name: &str) -> Value {
        let c = w.construction();
        c.value(c.id(name).unwrap())
    }

    #[test]
    fn only_a_parameter_confined_to_a_fold_changes_on_reopen() {
        let live = Workbench::from_script(
            "k = 3\ng(x) = x^2\nf(k) = 2 Sum({g,k})\nh(k) = k + Sum({g,k})\nu = f(2)\nv = h(2)",
        )
        .unwrap();
        let mut copy = reopened(&live);
        assert_eq!(value(&live, "u"), Value::Number(12.0));
        assert_eq!(value(&copy, "u"), Value::Number(14.0));
        let k = copy.construction().id("k").unwrap();
        assert!(copy.set_number(k, 5.0));
        assert_eq!(value(&copy, "u"), Value::Number(18.0));
        assert_eq!(value(&copy, "v"), Value::Number(8.0));
        let again = reopened(&copy);
        assert_eq!(value(&again, "u"), Value::Number(18.0));
        assert_eq!(value(&again, "v"), Value::Number(8.0));
    }

    #[test]
    fn a_reader_of_a_changed_reader_stays_a_product() {
        for (command, total, slope, shift) in FOLDS {
            let mut w = fold_bench(1, command, "\nv = u(3)");
            assert_eq!(value(&w, "v"), Value::Number(6.0 * total));
            set_m(&mut w, 2.0);
            let opened = reopened(&w);
            assert!(same_kind(&opened, "u", "g"), "{command} u");
            assert!(same_kind(&opened, "v", "g"), "{command} v");
            let c = opened.construction();
            for x in [-2.0, 0.0, 3.0] {
                assert_eq!(
                    c.function_value(c.id("v").unwrap(), x),
                    Some(6.0 * (slope * x + shift))
                );
            }
        }
    }

    #[test]
    fn a_numeric_fold_becomes_a_function_only_after_reopening() {
        for (command, total, slope, shift) in FOLDS {
            let mut w = fold_bench(1, command, "");
            assert_eq!(value(&w, "f"), Value::Number(total));
            assert_eq!(value(&w, "u"), Value::Number(2.0 * total));
            set_m(&mut w, 2.0);
            for name in ["f", "u"] {
                assert!(same_kind(&w, name, "k"), "{command} {name}");
                assert_eq!(value(&w, name), Value::Undefined);
            }
            let opened = reopened(&w);
            let c = opened.construction();
            for (name, factor) in [("f", 1.0), ("u", 2.0)] {
                assert!(same_kind(&opened, name, "g"), "{command} {name}");
                for x in [-2.0, 0.0, 3.0] {
                    assert_eq!(
                        c.function_value(c.id(name).unwrap(), x),
                        Some(factor * (slope * x + shift))
                    );
                }
            }
        }
    }

    #[test]
    fn a_function_fold_becomes_numeric_only_after_reopening() {
        for (command, total, slope, shift) in FOLDS {
            let mut w = fold_bench(2, command, "\nd = f'(1)");
            assert_eq!(value(&w, "u"), Value::Number(2.0 * slope + shift));
            assert_eq!(value(&w, "d"), Value::Number(slope));
            set_m(&mut w, 1.0);
            assert!(same_kind(&w, "f", "g"));
            assert_eq!(value(&w, "u"), Value::Number(total));
            assert_eq!(value(&w, "d"), Value::Number(0.0));
            let opened = reopened(&w);
            assert!(same_kind(&opened, "f", "k"));
            assert_eq!(value(&opened, "f"), Value::Number(total));
            assert_eq!(value(&opened, "u"), Value::Number(2.0 * total));
            assert_eq!(value(&opened, "d"), Value::Number(0.0));
        }
    }

    #[test]
    fn undo_and_reopen_agree_on_a_rebound_fold_parameter() {
        let mut w = Workbench::from_script(
            "g(x) = x^2\nm = 3\nf(m) = 2 Sum({g, m})\nh(x) = f(x) + 1\na = f(2)\nb = h(2)",
        )
        .unwrap();
        let check = |w: &Workbench, expected: f64| {
            assert_eq!(value(w, "a"), Value::Number(expected));
            assert_eq!(value(w, "b"), Value::Number(expected + 1.0));
        };
        check(&w, 12.0);
        let mut file = reopened(&w);
        check(&file, 14.0);
        set_m(&mut w, 4.0);
        check(&w, 12.0);
        assert!(w.undo());
        check(&w, 14.0);
        check(&reopened(&w), 14.0);
        for w in [&mut w, &mut file] {
            set_m(w, 4.0);
            check(w, 16.0);
        }
    }

    #[test]
    fn a_later_number_cannot_bind_a_saved_fold_parameter() {
        let mut w = Workbench::from_script(
            "g(x) = x^2\nf(m) = 2 Sum({g, m})\nm = 3\nh(x) = f(x) + 1\na = f(2)\nb = h(2)",
        )
        .unwrap();
        assert_eq!(value(&w, "a"), Value::Number(12.0));
        let mut file = reopened(&w);
        set_m(&mut w, 4.0);
        assert!(w.undo());
        for w in [&mut w, &mut file] {
            for n in [3.0, 4.0] {
                if n != 3.0 {
                    set_m(w, n);
                }
                for name in ["f", "h", "a", "b"] {
                    assert!(!value(w, name).is_defined(), "{name} at m={n}");
                }
            }
        }
    }
}
