//! An anonymous vertical increment stays attached to its point when
//! another object is removed. Desktop keeps the last value until the
//! next XML read. Only the expression is part of the saved appearance.

use super::{BTreeMap, Construction, Kind, Log, Property, Workbench};
use geo_kernel::expr::{self, point_increment_value};

impl Workbench {
    pub(super) fn restore_after_removal(&mut self, log: Log) -> Result<(), String> {
        self.restore_accepted(log, false, None, &[], None, |w, c, kept| {
            c.keep_function_calls_on_delete(&w.construction);
            expr::with_evaluation_budget(expr::MAX_EVALUATION_WORK, || {
                w.detach_point_steps(c, kept)
            });
            Ok(())
        })
    }

    fn detach_point_steps(&mut self, c: &mut Construction, kept: &mut Log) {
        let old = &self.construction;
        let sources: Vec<_> = old
            .ids()
            .filter(|&id| old.kind(id) == Kind::Point)
            .filter_map(|id| {
                let label = old.label(id);
                let next = c.id(label).filter(|&p| c.kind(p) == Kind::Point)?;
                let text = self.file_tag(id, "incrementY", "val")?;
                Some((label, next, text))
            })
            .collect();
        if sources.is_empty() {
            return;
        }
        let mut removed = BTreeMap::new();
        for entry in self.log.entries() {
            for label in &entry.labels {
                if c.id(label).is_some() {
                    continue;
                }
                let parameter = entry
                    .line
                    .split_once('=')
                    .and_then(|(head, _)| head.trim().strip_suffix(')')?.split_once('('))
                    .map(|(_, var)| var.trim());
                removed.insert(label.as_str(), (entry.rhs(), parameter));
            }
        }
        if removed.is_empty() {
            return;
        }
        let mut frozen = Vec::new();
        for (label, id, text) in sources {
            let Some(source) = expr::detached_point_step(old, c, text, &removed) else {
                continue;
            };
            let Some(value) = self
                .detached_steps
                .get(label)
                .copied()
                .or_else(|| old.vertical_increment(old.id(label)?, text))
            else {
                continue;
            };
            if !value.is_finite() || point_increment_value(c, &source).is_none() {
                continue;
            }
            let mut style = c.appearance(id).clone();
            style
                .file_tags
                .insert("incrementY".to_owned(), vec![("val".to_owned(), source)]);
            if !self.fit_appearance(label, &mut style)
                || c.set_appearance(id, style.clone()).is_err()
            {
                continue;
            }
            kept.record_saved_property(Property::Appearance {
                label: label.to_owned(),
                style: Box::new(style),
            });
            frozen.push((label.to_owned(), value));
        }
        self.detached_steps.extend(frozen);
    }
}
