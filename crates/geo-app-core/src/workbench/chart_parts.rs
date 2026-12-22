//! The styles of single bars and slices when their chart is defined again,
//! and the room an object's style has in the journal.

use super::file::APPEARANCE_LIMIT;
use super::{FileObjectStyles, Workbench};
use crate::chart_parts::{in_file, replacement, saved_parts};
use crate::scriptlog::Log;
use geo_import::export::element_class;
use geo_kernel::kernel::appearance::Appearance;
use geo_kernel::kernel::chart_parts::Redefined;
use geo_kernel::script::saved::Property;
use geo_kernel::Id;
use std::sync::Arc;

fn fits(label: &str, style: &Appearance) -> bool {
    let line = Property::Appearance {
        label: label.to_owned(),
        style: Box::new(style.clone()),
    };
    line.to_string().len() <= APPEARANCE_LIMIT
}

impl Workbench {
    /// `$objectAppearance` refuses a style over 32 KiB: drop the opaque tags a
    /// file saved rather than the whole line, or the styles of bars and slices
    /// the file still holds. False, with the style as it was, when it still
    /// does not fit.
    pub(super) fn fit_appearance(&self, label: &str, style: &mut Appearance) -> bool {
        let c = &self.construction;
        let class = c.id(label).map_or("", |id| element_class(c.kind(id)));
        self.fit_appearance_as(class, label, style)
    }

    /// The same where `label` is about to be an object of the class `class`.
    fn fit_appearance_as(&self, class: &str, label: &str, style: &mut Appearance) -> bool {
        if fits(label, style) {
            return true;
        }
        let whole = style.clone();
        style.saved_tags = None;
        if fits(label, style) {
            return true;
        }
        let saved = self.saved_style(label);
        let held = |parts: &mut _| in_file(&self.construction, saved, class, parts);
        if style.parts.take_if(held).is_some() {
            style.saved_tags.clone_from(&whole.saved_tags);
            if fits(label, style) {
                return true;
            }
            style.saved_tags = None;
            if fits(label, style) {
                return true;
            }
        }
        *style = whole;
        false
    }

    /// Whether the definition the chart `id` was just refused is the one it
    /// has: `Construction.replace` leaves the object alone then.
    pub(super) fn keeps_chart(&self, id: Id) -> bool {
        self.construction.redefined_parts(id) == Some(Redefined::Same)
    }

    /// Builds the journal `next`, which gives the label of `target` the
    /// definition the construction just refused. A chart that takes the place
    /// of another one gets the colours of its bars or slices alone; without
    /// room in the journal they stay with the styles of the document's file.
    /// On error the document is unchanged; the reason is given when it is the
    /// size of the styles.
    pub(super) fn restore_redefined(
        &mut self,
        mut next: Log,
        target: Id,
    ) -> Result<(), Option<String>> {
        let mut styles = None;
        match self.construction.redefined_parts(target) {
            Some(Redefined::Chart(kind, count)) => {
                let refused = |()| Some("object appearance is too large".to_owned());
                styles = self
                    .record_new_chart(&mut next, target, element_class(kind), count)
                    .map_err(refused)?;
            }
            Some(Redefined::Other) => self.record_lost_parts(&mut next, target),
            Some(Redefined::Same | Redefined::Values) | None => {}
        }
        self.restore_state(next, false, styles).map_err(|_| None)
    }

    /// The tags of an older snapshot do not come back with a later chart that
    /// has the label of the chart `id`. The replay drops a record.
    fn record_lost_parts(&self, next: &mut Log, id: Id) {
        let mut style = self.construction.appearance(id).clone();
        let Some(saved) = &mut style.saved_tags else {
            return;
        };
        let count = saved.tags.len();
        saved.tags.retain(|tag| tag.name != "tags");
        if saved.tags.len() == count {
            return;
        }
        if saved.tags.is_empty() {
            style.saved_tags = None;
        }
        style.parts = None;
        next.record_saved_property(Property::Appearance {
            label: self.construction.label(id).to_owned(),
            style: Box::new(style),
        });
    }

    /// Records what the chart of the class `class` with `count` parts that
    /// takes the label of the chart `id` copies of its parts, and gives the
    /// styles of the file when they have to hold it.
    fn record_new_chart(
        &self,
        next: &mut Log,
        id: Id,
        class: &str,
        count: usize,
    ) -> Result<Option<FileObjectStyles>, ()> {
        let c = &self.construction;
        let label = c.label(id);
        let Some(mut parts) = replacement(c, self.saved_style(label), id) else {
            return Ok(None);
        };
        // With a reader the reference builds the construction again from its
        // file text, which ends with the last part of the new chart.
        if c.direct_dependents(id).next().is_some() {
            parts.retain(|&part, _| part as usize <= count);
        }
        let mut style = c.appearance(id).clone();
        style.parts = Some(parts);
        let mut styles = None;
        if !self.fit_appearance_as(class, label, &mut style) {
            let parts = style.parts.take().expect("the colours of the parts");
            let mut all = FileObjectStyles::clone(&self.file_object_styles);
            let file = Arc::make_mut(&mut all).entry(label.into()).or_default();
            Arc::make_mut(file).set_chart_parts(class, count, &saved_parts(c, &parts));
            styles = Some(all);
            if !self.fit_appearance_as(class, label, &mut style) {
                return Err(());
            }
        }
        next.record_saved_property(Property::Appearance {
            label: label.to_owned(),
            style: Box::new(style),
        });
        Ok(styles)
    }
}
