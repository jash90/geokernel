//! The styles of single bars and slices when their chart is defined again,
//! and the room an object's style has in the journal.

use super::file::APPEARANCE_LIMIT;
use super::Workbench;
use crate::chart_parts::{in_file, refer_to_file, replacement, saved_parts};
use crate::scriptlog::Log;
use geo_import::export::element_class;
use geo_import::SavedParts;
use geo_kernel::kernel::appearance::Appearance;
use geo_kernel::kernel::chart_redefinition::Redefined;
use geo_kernel::kernel::EquationForm;
use geo_kernel::script::saved::Property;
use geo_kernel::script::{assignment_target, writes_again, writes_other_constants};
use geo_kernel::{Construction, Def, Id, Kind};
use std::sync::Arc;

const TOO_LARGE: &str = "object appearance is too large";

fn fits(label: &str, style: &Appearance) -> bool {
    let line = Property::Appearance {
        label: label.to_owned(),
        style: Box::new(style.clone()),
    };
    line.to_string().len() <= APPEARANCE_LIMIT
}

impl Workbench {
    /// `$objectAppearance` refuses a style over 32 KiB: drop the opaque tags a
    /// file saved rather than the whole line, then the names of missing
    /// pictures the file holds for the same bars, which the parts refer to
    /// instead, or the styles of bars and slices the file still holds. False,
    /// with the style as it was, when it still does not fit.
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
        // With the opaque tags again, which a shorter record has room for.
        let fits_shorter = |style: &mut Appearance| {
            style.saved_tags.clone_from(&whole.saved_tags);
            fits(label, style) || {
                style.saved_tags = None;
                fits(label, style)
            }
        };
        // `ChartStyle.setBarImage` keeps the name of a picture a file lacks
        // whatever its length, and `barXML` writes it back. Such names can
        // be longer than the record: the parts then refer to the names the
        // file holds, and the other styles and later edits keep their room.
        let parts = style.parts.as_mut();
        if parts.is_some_and(|parts| refer_to_file(saved, class, parts)) && fits_shorter(style) {
            return true;
        }
        let held = |parts: &mut _| in_file(&self.construction, saved, class, parts);
        if style.parts.take_if(held).is_some() && fits_shorter(style) {
            return true;
        }
        *style = whole;
        false
    }

    /// What becomes of the chart `target` when `line` writes the definition
    /// its line in the journal has: nothing, but its random numbers are drawn
    /// again. The text decides, so no other line is taken for the old one.
    fn written_again(&self, target: Id, line: &str) -> Option<Redefined> {
        let c = &self.construction;
        let label = c.label(target);
        let old = self
            .log
            .rhs_of(label)
            .filter(|_| c.has_chart_parts(target))?;
        writes_again(c, &format!("{label} = {old}"), line).then(|| {
            if c.draws_inputs(target) {
                Redefined::Values
            } else {
                Redefined::Same
            }
        })
    }

    /// What `line`, which the construction just refused as the definition of
    /// `target`, makes of the parts of the chart `target`.
    fn redefined_chart(&self, target: Id, line: &str) -> Option<Redefined> {
        let change = self.construction.redefined_parts(target)?;
        self.written_again(target, line).or(Some(change))
    }

    /// The chart that has the definition `line` already, which was refused:
    /// `Construction.replace` leaves it alone. The line can hold
    /// an argument that only the reader of a file defines.
    pub(super) fn kept_chart(&self, line: &str) -> Option<Id> {
        let target = assignment_target(&self.construction, line)?;
        (self.written_again(target, line) == Some(Redefined::Same)).then_some(target)
    }

    /// Whether `line` only puts other constants into the command of `target`.
    pub(super) fn keeps_algorithm(&self, target: Id, line: &str) -> bool {
        let label = self.construction.label(target);
        self.log.rhs_of(label).is_some_and(|old| {
            writes_other_constants(&self.construction, &format!("{label} = {old}"), line)
        })
    }

    /// Builds the journal `next`, which gives the label of `target` the
    /// definition `line` the construction just refused. A chart that takes the
    /// place of another one gets the colours of its bars or slices alone;
    /// without room in the journal they stay with the styles of the document's
    /// file. On error the document is unchanged; the reason is given when it
    /// is the size of the styles. With `whole` the definition is refused when
    /// the formula of another cell cannot read it.
    pub(super) fn restore_redefined(
        &mut self,
        next: Log,
        target: Id,
        line: &str,
        whole: bool,
    ) -> Result<(), Option<String>> {
        self.restore_redefined_noting(next, target, line, whole, &mut false)
    }

    /// [`Self::restore_redefined`], which also sets `by_slider` when the
    /// refusal is that of `check_slider_inputs`: the only one after which
    /// the reference can restore another construction than it had
    /// (`root_detached_by_refusal`).
    pub(super) fn restore_redefined_noting(
        &mut self,
        mut next: Log,
        target: Id,
        line: &str,
        whole: bool,
        by_slider: &mut bool,
    ) -> Result<(), Option<String>> {
        let c = &self.construction;
        let command = c.label(c.output_owner(target).unwrap_or(target));
        let gone = [command.to_owned()].into();
        if self.log.line_labels.come_back(c, &gone) {
            return Err(None);
        }
        next.drop_labels(&self.lost_commands(target, line));
        let label = c.label(target).to_owned();
        let same_algorithm = self.keeps_algorithm(target, line);
        let is_locus = c.kind(target) == Kind::Locus;
        let old_kind = c.kind(target);
        let was_line = old_kind == Kind::Line;
        let old = self.log.rhs_of(&label);
        let same = old.is_some_and(|old| writes_again(c, &format!("{label} = {old}"), line));
        let change = self.redefined_chart(target, line);
        let count = c.chart(target).map(|chart| chart.parts());
        let mut held = None;
        match change {
            Some(Redefined::Chart(kind, count)) => {
                held = self
                    .record_new_chart(&mut next, target, element_class(kind), count)
                    .map_err(|()| Some(TOO_LARGE.to_owned()))?;
            }
            Some(Redefined::Other) => self.record_lost_parts(&mut next, target),
            Some(Redefined::Same | Redefined::Values) | None => {}
        }
        // A new chart has not seen the rows of the old one.
        let renamed = matches!(change, Some(Redefined::Chart(..))).then_some((&*label, ""));
        let notice = self.notice.clone();
        let edited = [(String::new(), label.clone())];
        self.restore_accepted(next, false, None, &edited, renamed, |wb, c, log| {
            wb.check_released_labels(c, log)?;
            // `Construction.replace` fails as a whole when the XML of a
            // slider that reads the object cannot be read with the new one.
            if let Err(refused) = wb.check_slider_inputs(target, c) {
                *by_slider = true;
                return Err(refused);
            }
            // A line keeps the form of its equation in another line and a
            // conic in another conic, but the two share none, and neither
            // does an implicit curve.
            if let Some(id) = c.id(&label).filter(|&id| {
                let changed = match c.def(id) {
                    Def::Equation(_) => (c.kind(id) == Kind::Line) != was_line,
                    Def::ImplicitCurve(_) => old_kind != Kind::ImplicitCurve,
                    _ => false,
                };
                changed && c.equation_form(id) != Some(&EquationForm::User)
            }) {
                let property = Property::EquationForm {
                    label: c.label(id).to_owned(),
                    form: EquationForm::User,
                };
                property.apply(c).map_err(|e| e.to_string())?;
                log.record_saved_property(property);
            }
            if whole {
                let readers = wb.dependents(&[target]);
                let mut formulas = wb.formula_cells();
                formulas.retain(|cell| readers.contains(&cell.label()));
                if wb.loses_a_formula(c, &formulas, |cell| cell.label() == label) {
                    return Err("a cell cannot read the new definition".into());
                }
            }
            if let Some(parts) = &held {
                c.carry_chart_parts_from(&wb.construction, renamed);
                wb.check_room(c, log, &label, parts)?;
            }
            if let Some(old) = wb.construction.tangents_before(target) {
                c.read_tangents_from(&old, same_algorithm);
            } else if let Some(id) = c.id(&label) {
                c.make_locus_again(id, same);
            }
            if let Some(id) = c.id(&label).filter(|_| same_algorithm) {
                c.update_locus_drivers(id);
                // A locus listens to the constants of a command and to no
                // other object with a definition.
                if same == is_locus {
                    c.recalculate_loci_over(id);
                }
            }
            Ok(())
        })
        .map_err(|error| {
            // The interval is part of the journal. If the new object
            // invalidates its lower bound, replay can stop there, before
            // check_slider_inputs can inspect the restored construction.
            *by_slider |= error == geo_kernel::kernel::INVALID_SLIDER_ENDPOINT;
            let too_large = error == TOO_LARGE;
            if too_large {
                self.notice = notice;
            }
            too_large.then_some(error)
        })?;
        if let Some(id) = self.construction.id(&label) {
            if let (Some(Redefined::Values), Some(count)) = (change, count) {
                self.construction.keep_chart_parts(id, count);
            }
            if let Some(parts) = held {
                self.hold_parts(id, &parts);
            }
        }
        Ok(())
    }

    /// Refuses the construction `next` with the journal `log` when a file of
    /// it has no room for the styles `parts` of the chart `label`, whatever
    /// else it holds. The writer decides, on this document with both in the
    /// place of its own, which it gets back.
    fn check_room(
        &mut self,
        next: &mut Construction,
        log: &mut Log,
        label: &str,
        parts: &SavedParts,
    ) -> Result<(), String> {
        let mut exchange = |wb: &mut Self| {
            std::mem::swap(&mut wb.construction, next);
            std::mem::swap(&mut wb.log, log);
        };
        let (sides, styles) = (
            std::mem::take(&mut self.sides),
            self.file_object_styles.clone(),
        );
        exchange(self);
        if let Some(id) = self.construction.id(label) {
            self.hold_parts(id, parts);
        }
        let written = self.export_ggb(None);
        exchange(self);
        (self.sides, self.file_object_styles) = (sides, styles);
        if written.is_err_and(|error| error.too_many_items()) {
            return Err(TOO_LARGE.to_owned());
        }
        Ok(())
    }

    /// Adds `parts` to what the document's file says about the chart `id`. If
    /// that is nothing, it says now what a save would.
    fn hold_parts(&mut self, id: Id, parts: &SavedParts) {
        let c = &self.construction;
        let (label, class) = (c.label(id), element_class(c.kind(id)));
        let count = c.chart(id).map_or(0, |chart| chart.parts());
        let mut style = self.saved_style(label).cloned().unwrap_or_else(|| {
            let color = self.palette().static_color(id);
            let opacity = crate::style::fill_opacity(c, id);
            self.made_style(id, Some([color.r, color.g, color.b]), opacity)
        });
        style.set_chart_parts(class, count, parts);
        let label = label.into();
        Arc::make_mut(&mut self.file_object_styles).insert(label, style.into());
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
    /// takes the label of the chart `id` copies of its parts. Returns it
    /// instead when the journal has no room.
    fn record_new_chart(
        &self,
        next: &mut Log,
        id: Id,
        class: &str,
        count: usize,
    ) -> Result<Option<SavedParts>, ()> {
        let c = &self.construction;
        let label = c.label(id);
        let Some(mut parts) = replacement(c, self.saved_style(label), id, class) else {
            return Ok(None);
        };
        // With a reader the reference builds the construction again from its
        // file text, which ends with the last part of the new chart.
        if c.direct_dependents(id).next().is_some() {
            parts.retain(|&part, _| part as usize <= count);
        }
        let mut style = c.appearance(id).clone();
        style.parts = Some(parts);
        let mut held = None;
        if !self.fit_appearance_as(class, label, &mut style) {
            held = style.parts.take().map(|parts| saved_parts(c, &parts));
            if !self.fit_appearance_as(class, label, &mut style) {
                return Err(());
            }
        }
        next.record_saved_property(Property::Appearance {
            label: label.to_owned(),
            style: Box::new(style),
        });
        Ok(held)
    }
}
