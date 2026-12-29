// Follows GeoGebra's EUPL 1.2 RelativeCopy, CmdFillCells and
// GeoElementSpreadsheet.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! The look of the objects in cells: every one is auxiliary, a new text is
//! hidden, and a copy looks like its source.

use std::collections::BTreeSet;

use super::Workbench;
use crate::defaults;
use crate::properties::Field;
use crate::scriptlog::is_internal;
use geo_kernel::kernel::{Construction, DrawingStyle, Id, Kind};
use geo_kernel::script::saved::Property;
use geo_kernel::spreadsheet::{Address, FillLook, FillWrite};

/// What a copy takes of the look of its source.
#[derive(Clone, Debug, PartialEq)]
pub struct CellLook {
    kind: Kind,
    shown: bool,
    /// A number, no angle, that can be drawn (`GeoNumeric.isDrawable`).
    drawn: bool,
    auxiliary: bool,
    style: DrawingStyle,
    /// The colour it is drawn with, whoever chose it.
    color: [u8; 3],
    /// The graphics views it is in.
    views: u8,
    /// Where the checkbox of a truth value is.
    checkbox: Option<[i32; 2]>,
}

/// What a cell holds before a definition is typed into it.
pub(super) struct UsedCell {
    look: CellLook,
    locked: bool,
    /// It is an object and not only kept for a range or a lookup.
    object: bool,
}

/// Where a copy takes its look from.
#[derive(Clone, Debug, PartialEq)]
pub enum LookSource {
    /// The object in the cell.
    Cell(Address),
    /// The object that was copied and is no longer in its cell.
    Copied(Box<CellLook>),
}

/// The labels of all objects.
pub(super) fn labels(c: &Construction) -> BTreeSet<String> {
    c.ids().map(|id| c.label(id).to_owned()).collect()
}

/// How much of a look a copy takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Takes {
    /// `setAllVisualProperties`.
    All,
    /// `setVisualStyle`: all but the show flag.
    Style,
    /// `setAllVisualProperties` of the old object of the same cell.
    Redefinition,
}

impl Workbench {
    pub(crate) fn cell_look(&self, id: Id) -> CellLook {
        let c = &self.construction;
        let color = self.palette().static_color(id);
        CellLook {
            kind: c.kind(id),
            shown: self.show_flag(id),
            drawn: c.kind(id) == Kind::Number
                && (c.has_slider_bounds(id) || c.is_drawn_number(id) && !c.number_off_drawing(id)),
            auxiliary: self.auxiliary_object(id),
            style: c.drawing_style(id),
            color: [color.r, color.g, color.b],
            views: self.log.views.get(c.label(id)),
            checkbox: c
                .checkbox_position(id)
                .and_then(|_| c.checkbox_style(id).position),
        }
    }

    fn look_of(&self, source: &LookSource) -> Option<CellLook> {
        match source {
            LookSource::Cell(cell) => {
                let id = self.construction.spreadsheet_cell(*cell)?;
                Some(self.cell_look(id))
            }
            LookSource::Copied(look) => Some((**look).clone()),
        }
    }

    /// Whether the source of a copy is a number that can be drawn.
    pub(super) fn source_is_drawn(&self, source: &LookSource) -> bool {
        self.look_of(source).is_some_and(|look| look.drawn)
    }

    /// Whether the source of a copy has its show flag set.
    pub(super) fn source_is_shown(&self, source: &LookSource) -> bool {
        self.look_of(source).is_some_and(|look| look.shown)
    }

    /// Gives the copies the look of their sources, in their order: a series
    /// looks like the cell before.
    pub(super) fn carry_looks(&mut self, looks: &[(LookSource, Address)], takes: Takes) {
        for (source, to) in looks {
            let Some(look) = self.look_of(source) else {
                continue;
            };
            if let Some(to) = self.construction.spreadsheet_cell(*to) {
                self.take_look(to, &look, takes);
            }
        }
    }

    pub(super) fn take_look(&mut self, to: Id, look: &CellLook, takes: Takes) {
        let c = &self.construction;
        let label = c.label(to).to_owned();
        if takes != Takes::Style {
            if look.shown {
                self.log.hidden.remove(&label);
                self.show_copy(to, look, takes);
            } else {
                self.log.hidden.insert(label.clone());
            }
            self.log.views.set(&label, look.views);
        }
        // A copy is auxiliary whatever its source is (`setAuxiliaryObject`),
        // the next cell of a series is what the one before is.
        let auxiliary = takes == Takes::All || look.auxiliary;
        self.set_auxiliary(to, auxiliary);
        self.take_drawing_style(to, look);
        self.settle_scalar(to);
    }

    /// A shown number or angle gets the default interval when a number was
    /// drawn before it, whose `GeoNumeric.isDrawable` goes along with the
    /// look. A checkbox stands where that of its source does.
    fn show_copy(&mut self, id: Id, look: &CellLook, takes: Takes) {
        let c = &self.construction;
        let label = c.label(id).to_owned();
        match c.kind(id) {
            Kind::Number | Kind::Angle if look.drawn && c.def(id).free_scalar().is_some() => {
                self.show_slider(&label);
            }
            Kind::Boolean if takes == Takes::All && look.checkbox.is_some() => {
                let mut style = c.checkbox_style(id);
                style.position = look.checkbox;
                let property = Property::CheckboxStyle { label, style };
                if property.apply(&mut self.construction).is_ok() {
                    self.log.record_saved_property(property);
                }
            }
            _ => {}
        }
    }

    /// `setBasicVisualStyle`: the label flag, the colour and the thickness.
    /// An object of another kind takes the colour that the old one had by
    /// default as well.
    fn take_drawing_style(&mut self, to: Id, look: &CellLook) {
        let c = &self.construction;
        let mut style = look.style;
        if c.kind(to) != look.kind {
            let color = self.palette().static_color(to);
            if style.color.is_none() && look.color != [color.r, color.g, color.b] {
                style.color = Some(look.color);
            }
            let lines = |kind| !matches!(kind, Kind::Point | Kind::Text | Kind::Image);
            if !lines(look.kind) || !lines(c.kind(to)) {
                style.line_thickness = c.drawing_style(to).line_thickness;
            }
        }
        self.record_drawing_style(to, style);
    }

    fn record_drawing_style(&mut self, id: Id, style: DrawingStyle) {
        let c = &self.construction;
        if style == c.drawing_style(id) {
            return;
        }
        let label = c.label(id).to_owned();
        self.construction.set_drawing_style(id, style);
        self.log
            .record_saved_property(Property::DrawingStyle { label, style });
    }

    /// A number or an angle whose show flag comes from another object has no
    /// interval, so that it is not drawn before a file is read
    /// (`GeoNumeric.isDrawable`).
    fn settle_scalar(&mut self, id: Id) {
        let c = &self.construction;
        if c.def(id).free_scalar().is_some() {
            let waits = self.show_flag(id) && !c.has_slider_bounds(id);
            self.set_look(id, |look| look.off_drawing = waits);
        }
    }

    pub(super) fn used_cell(&self, cell: Address) -> Option<UsedCell> {
        let c = &self.construction;
        // An empty cell too.
        let id = c.id(&cell.label())?;
        Some(UsedCell {
            look: self.cell_look(id),
            locked: self.fixed(id),
            object: !c.is_blank_cell(id) || c.is_named_blank_cell(id),
        })
    }

    /// The look of the object that the input `typed` left in the used cell
    /// `cell`: a new definition keeps the one of the old object
    /// (`RelativeCopy.updateOldValue`, `setAllVisualProperties`), but the text
    /// of an input that cannot be read is another object.
    pub(super) fn keep_cell_look(&mut self, cell: Address, old: &UsedCell, typed: &str) {
        let c = &self.construction;
        let Some(id) = c.spreadsheet_cell(cell) else {
            return;
        };
        let text = c.kind(id) == Kind::Text;
        let unread = text && c.is_unread_input(id, typed);
        if !old.object || unread && old.look.kind != Kind::Text {
            self.log.forget_look(&mut self.construction, id);
            self.style_as_new(vec![id]);
            if text {
                self.log.hidden.insert(cell.label());
            }
            self.set_auxiliary(id, old.object || !unread);
            return;
        }
        let command = typed.trim().trim_start_matches('=').trim();
        let slider = old.look.kind == Kind::Number
            && c.has_slider_bounds(id)
            && geo_kernel::script::split_call(command).is_some_and(|(name, _)| name == "Slider");
        let mut look = old.look.clone();
        look.shown |= slider;
        // The other outputs of the command are new.
        let entry = self.log.define_entry(&cell.label());
        let outputs = entry.map_or(&[][..], |(_, labels)| labels);
        let ids = outputs.iter().filter_map(|label| c.id(label));
        let others: Vec<Id> = ids.filter(|&other| other != id).collect();
        // A number takes `isDrawable` from the number before it, so an area
        // over it is drawn when a file is read.
        let undrawn = old.look.kind == Kind::Number && !old.look.drawn;
        if undrawn && c.is_drawn_number(id) && !c.number_off_drawing(id) {
            self.set_look(id, |look| look.off_drawing = true);
        }
        self.take_look(id, &look, Takes::Redefinition);
        self.keep_lock(cell, old.locked);
        for &other in &others {
            self.log.hide_undrawn(&self.construction, other);
        }
        self.style_as_new(others);
    }

    /// Gives the object `named`, which was typed in another case (`a1`), the
    /// label of the empty cell. It is an object of the sheet from then on
    /// (`RelativeCopy.setVisibilityFlags`).
    pub(super) fn move_into_cell(&mut self, named: &str, cell: Address) -> Result<(), String> {
        let label = cell.label();
        self.rename_object(named, &label)?;
        // The new name stored the undo step, which these belong to.
        if let Some(id) = self.construction.id(&label) {
            self.set_auxiliary(id, true);
            if self.construction.kind(id) == Kind::Text {
                self.log.hidden.insert(label);
            }
        }
        Ok(())
    }

    /// What a file leaves out of the look of an object that cannot be drawn
    /// (`XMLBuilder.getXMLVisualTags`) is that of a new object once the file
    /// of an undo step is read. A number or an angle that was shown without
    /// an interval gets one then.
    pub(super) fn read_untagged_looks(&mut self) {
        let ids = self.construction.ids();
        let ids: Vec<Id> = ids
            .filter(|&id| !is_internal(&self.construction, id))
            .collect();
        for id in ids {
            let c = &self.construction;
            let waits = c.appearance(id).off_drawing && c.def(id).free_scalar().is_some();
            if waits {
                self.set_look(id, |look| look.off_drawing = false);
            }
            if self.is_untagged(id) {
                // A formula can have been shown in the file of the step
                // (`restored_formula_shows`).
                let c = &self.construction;
                if c.is_independent_list(id) || self.is_compound_number(id) {
                    self.log.hidden.insert(c.label(id).to_owned());
                }
                self.show_label_by_default(id);
            } else if waits && self.show_flag(id) {
                let label = self.construction.label(id).to_owned();
                self.show_slider(&label);
            }
        }
    }

    /// The label flags of the lists for which the opened file has no tag.
    pub(super) fn read_untagged_lists(&mut self) {
        let untagged = |id| {
            let saved = self.file_object_styles.get(self.construction.label(id));
            saved.is_some_and(|style| style.show_label.is_none()) && self.list_omits_show(id)
        };
        let lists: Vec<Id> = self.construction.ids().filter(|&id| untagged(id)).collect();
        for id in lists {
            self.show_label_by_default(id);
        }
    }

    /// A number without a slider that is the result of a calculation
    /// (`=1+3`) has no tag for its flags either.
    fn is_compound_number(&self, id: Id) -> bool {
        let c = &self.construction;
        c.def(id).free_scalar().is_some()
            && !c.has_slider_bounds(id)
            && (c.construction_source(id))
                .is_some_and(|source| !geo_import::export::is_simple_number(source))
    }

    /// Whether a file says nothing about the flags of the object.
    fn is_untagged(&self, id: Id) -> bool {
        self.list_omits_show(id)
            || self.construction.is_undrawn_scalar_formula(id)
            || self.is_compound_number(id)
    }

    fn show_label_by_default(&mut self, id: Id) {
        let c = &self.construction;
        let mut style = c.drawing_style(id);
        let own = c.default_drawing_style(id).show_label;
        style.show_label = self.labeling().shows(c, id).unwrap_or(own);
        self.record_drawing_style(id, style);
    }

    /// The labels of the objects without tags that read `target`, directly or
    /// not: `Construction.replace` reads them again from its file.
    pub(super) fn untagged_readers(&self, target: Id) -> Vec<String> {
        let c = &self.construction;
        let readers = self.dependents(&[target]);
        let ids = readers.iter().filter_map(|label| c.id(label));
        ids.filter(|&id| self.is_untagged(id))
            .map(|id| c.label(id).to_owned())
            .collect()
    }

    /// The locks of the objects that read `target`, directly or not.
    pub(super) fn reader_locks(&self, target: Id) -> Vec<(String, bool)> {
        let readers = self.dependents(&[target]);
        let lock = |label: String| {
            let locked = self.fixed(self.construction.id(&label)?);
            Some((label, locked))
        };
        readers.into_iter().filter_map(lock).collect()
    }

    /// The readers keep their locks when `Construction.replace` reads them
    /// again, whatever a new object of their kind has: the file says which
    /// are locked (`ConsElementXMLHandler.init`).
    pub(super) fn keep_reader_locks(&mut self, locks: Vec<(String, bool)>) {
        for (label, locked) in locks {
            if let Some(id) = self.construction.id(&label) {
                if self.fixed(id) != locked {
                    self.set_look(id, |look| look.fixed = Some(locked));
                }
            }
        }
    }

    /// Gives objects that had no tags and now are of another kind the flags
    /// of new ones.
    pub(super) fn read_again_by_default(&mut self, labels: &[String]) {
        for label in labels {
            let c = &self.construction;
            let Some(id) = c.id(label).filter(|&id| !self.is_untagged(id)) else {
                continue;
            };
            self.log.hidden.remove(label);
            self.log.hide_undrawn(c, id);
            self.show_label_by_default(id);
        }
    }

    pub(super) fn set_auxiliary(&mut self, id: Id, auxiliary: bool) {
        if self.auxiliary_object(id) == auxiliary {
            return;
        }
        if auxiliary {
            let label = self.construction.label(id).to_owned();
            self.log.make_auxiliary(&mut self.construction, vec![label]);
        } else {
            self.set_look(id, |look| look.auxiliary = Some(false));
        }
    }

    /// Makes the objects auxiliary that a change of cells made, with every
    /// output of a command, and those in the cells `written`.
    pub(super) fn flag_new_cells(
        &mut self,
        before: &BTreeSet<String>,
        written: impl Iterator<Item = Address>,
    ) {
        let c = &self.construction;
        let written: BTreeSet<Id> = written.filter_map(|at| c.spreadsheet_cell(at)).collect();
        let made: Vec<Id> = c
            .ids()
            .filter(|&id| written.contains(&id) || !before.contains(c.label(id)))
            .filter(|&id| !is_internal(c, id) && !c.is_blank_cell(id))
            .collect();
        let made = made.iter().map(|&id| c.label(id).to_owned()).collect();
        self.log.make_auxiliary(&mut self.construction, made);
    }

    /// Gives the cells of a fill command their look. `before` are the labels
    /// from before it, without those that it removed first.
    pub(super) fn look_like_filled(&mut self, writes: &[FillWrite], before: &BTreeSet<String>) {
        let c = &self.construction;
        let new: Vec<Id> = c
            .ids()
            .filter(|&id| !before.contains(c.label(id)) && !is_internal(c, id))
            .collect();
        for &id in &new {
            self.log.hide_undrawn(c, id);
        }
        self.style_as_new(new);
        for write in writes {
            let c = &self.construction;
            let Some(to) = c.id(&write.label) else {
                continue;
            };
            let cell = Address::parse(&write.label);
            match &write.look {
                FillLook::New if before.contains(&write.label) => self.restyle_cell(to),
                FillLook::New => {}
                FillLook::Copy(source) | FillLook::Element(Some(source)) => {
                    let Some(source) = c.id(source) else {
                        continue;
                    };
                    let takes = match write.look {
                        FillLook::Copy(_) => Takes::All,
                        _ => Takes::Style,
                    };
                    let (look, locked) = (self.cell_look(source), self.fixed(source));
                    self.take_look(to, &look, takes);
                    if let Some(cell) = cell {
                        self.copy_lock(cell, locked);
                    }
                }
                FillLook::Element(None) => self.color_as_list(to),
            }
            if let Some(to) = self.construction.id(&write.label) {
                self.set_auxiliary(to, true);
            }
        }
    }

    /// The element of a list without a name has the colour of the list.
    fn color_as_list(&mut self, id: Id) {
        let color = (self.defaults.style(defaults::LIST))
            .and_then(|style| defaults::value(style, Field::Color))
            .and_then(|color| defaults::hex(&color));
        let c = &self.construction;
        let style = DrawingStyle {
            color: color.or(c.drawing_style(id).color),
            ..c.drawing_style(id)
        };
        self.record_drawing_style(id, style);
    }

    /// `setVisualStyle` with the copy of an element: a new object of the
    /// class, which gives no caption and no layer.
    fn restyle_cell(&mut self, id: Id) {
        let c = &self.construction;
        let style = DrawingStyle {
            layer: c.drawing_style(id).layer,
            ..c.default_drawing_style(id)
        };
        self.record_drawing_style(id, style);
        self.style_as_new(vec![id]);
        self.settle_scalar(id);
    }
}
