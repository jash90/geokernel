//! The document as the text of a `.geo` file.
//!
//! `snapshot_text` writes the journal. What an opened archive says of the
//! look of its objects stays beside the journal for the whole session
//! (`file_object_styles`, `label_presentation`), so a script file states it
//! after the journal, in the records that a native edit of the same field
//! makes. `edited_file_styles` turns such a record into the tags again.

use super::Workbench;
use geo_kernel::kernel::appearance::{default_label_mode, FillStyle};
use geo_kernel::script::saved::Property;
use geo_kernel::{Construction, Id, Kind, Value};

/// The document as the text of a `.geo` file.
#[derive(Clone, Debug)]
pub struct ScriptFile {
    pub text: String,
    /// The objects that are not the same when the text is opened: another
    /// value (the document has a setting that a script has not), or a look
    /// too long for its record.
    pub changed: Vec<String>,
}

impl Workbench {
    /// The whole document as a script that `load_bytes` reads back to the
    /// same objects with the same look. The view, the settings of the
    /// document, the traces to the spreadsheet and the rows of the CAS view
    /// are not part of a script.
    ///
    /// The text is read before it is returned: a file that does not open
    /// again must not replace anything. The error names what fails.
    pub fn script_file(&self) -> Result<ScriptFile, String> {
        let c = &self.construction;
        let unseen = self.log.unseen_labels(c);
        let ids: Vec<Id> = self
            .object_ids()
            .filter(|&id| {
                let label = c.label(id);
                !crate::scriptlog::is_internal_label(label) && !unseen.contains(label)
            })
            .collect();
        let mut text = self.snapshot_text();
        let mut changed = Vec::new();
        for &id in &ids {
            let (records, whole) = self.file_look(id);
            if !whole {
                changed.push(c.label(id).to_owned());
            }
            for record in records {
                text.push_str(&format!("{record}\n"));
            }
        }
        let mut again = Workbench::from_script(&text)?;
        // The journal does not have the frames of an animation.
        let moved = self.moved_since(&again, &ids);
        if !moved.is_empty() {
            text.push_str(&moved);
            again = Workbench::from_script(&text)?;
        }
        let mut different = Vec::new();
        for &id in &ids {
            let label = c.label(id);
            let read = again.construction.id(label);
            if !same_object(c, id, &again.construction, read.ok_or(label)?) {
                different.push(label);
            }
        }
        if !different.is_empty() {
            // What a random command draws is new in every opened document.
            let other = Workbench::from_script(&text)?;
            different.retain(|&label| {
                let [a, b] =
                    [&again, &other].map(|wb| (&wb.construction, wb.construction.id(label)));
                matches!((a.1, b.1), (Some(x), Some(y)) if same_object(a.0, x, b.0, y))
            });
        }
        for label in different {
            if !changed.iter().any(|known| known == label) {
                changed.push(label.to_owned());
            }
        }
        Ok(ScriptFile { text, changed })
    }

    /// The lines that put the free objects of `read` where they are here.
    fn moved_since(&self, read: &Workbench, ids: &[Id]) -> String {
        let c = &self.construction;
        let mut lines = String::new();
        for &id in ids {
            let label = c.label(id);
            let there = read.construction.id(label);
            if there.is_none_or(|there| same_object(c, id, &read.construction, there)) {
                continue;
            }
            match c.value(id) {
                Value::Number(v) if c.is_free_scalar(id) && v.is_finite() => {
                    lines.push_str(&format!("SetValue({label}, {v})\n"));
                }
                Value::Point { x, y } if c.is_movable(id) && x.is_finite() && y.is_finite() => {
                    lines.push_str(&format!("SetCoords({label}, {x}, {y})\n"));
                }
                _ => {}
            }
        }
        lines
    }

    /// The records of the look that only the opened file states, and whether
    /// they hold all of it.
    fn file_look(&self, id: Id) -> (Vec<Property>, bool) {
        let c = &self.construction;
        let label = c.label(id);
        let offset = self.label_presentation.offsets.get(label);
        let style = self.file_object_styles.get(label).map(AsRef::as_ref);
        if label.starts_with('\0') || (offset.is_none() && style.is_none()) {
            return (Vec::new(), true);
        }
        let mut look = c.appearance(id).clone();
        let mut drawing = c.drawing_style(id);
        if let Some(&(x, y)) = offset {
            for (slot, value) in look.label_offset.iter_mut().zip([x, y]) {
                slot.get_or_insert(value.round() as i32);
            }
        }
        if let Some(style) = style {
            if look.caption.is_none() && !style.caption.is_empty() {
                look.caption = Some(style.caption.clone());
            }
            // The writer states the default of the kind itself.
            let mode = style
                .label_mode
                .filter(|&mode| mode != default_label_mode(c, id));
            look.label_mode = look.label_mode.or(mode);
            // A tool of the document gives its outputs a look without a
            // record; an opened archive has these in the journal.
            look.saved_foreground = look.saved_foreground.or(style.color);
            look.fixed = look.fixed.or(self.file_lock(id));
            look.angle_radius = look
                .angle_radius
                .or(style.arc_size.filter(|_| c.kind(id) == Kind::Angle));
            look.right_angle = look.right_angle.or(style.emphasize_right_angle);
            if c.kind(id) == Kind::Vector {
                let arrow = style.head_style.map(|head| head == 1);
                look.vector_arrow = look.vector_arrow.or(arrow);
            }
            look.tooltip = look.tooltip.or(style.tooltip_mode);
            look.auxiliary = look.auxiliary.or(style.auxiliary);
            look.selection_allowed = look.selection_allowed.or(style.selection_allowed);
            look.point_size = look.point_size.or(style.point_size);
            look.point_style = look.point_style.or(style.point_style);
            if let Some(line) = style.line {
                look.line_type = look.line_type.or(Some(line.kind));
                look.line_opacity = look.line_opacity.or(line.opacity);
                look.hidden_line_type = look.hidden_line_type.or(line.hidden_kind);
                look.draw_arrows = look.draw_arrows.or(line.draw_arrow);
            }
            if c.has_slider_bounds(id) {
                let track = style.background.map(|[r, g, b, _]| [r, g, b]);
                look.slider_track_color = look.slider_track_color.or(track);
            } else {
                look.text_background = look.text_background.or(style.background);
            }
            look.decoration = look
                .decoration
                .or(style.decoration.and_then(|kind| u8::try_from(kind).ok()));
            for (slot, end) in look.segment_ends.iter_mut().zip(style.ends) {
                *slot = slot.or(end.map(|end| end as u8));
            }
            if !look.default_rounding {
                look.input_rounding = look
                    .input_rounding
                    .or_else(|| super::properties::saved_number_rounding(style.rounding?));
            }
            // The journal holds the fill of the kinds that need it to be hit.
            if look.saved_fill.is_none() && c.kind(id) != Kind::Image {
                look.fill_opacity = look.fill_opacity.or(style.alpha);
                if look.fill.is_none() {
                    look.fill = style.fill.as_deref().map(|fill| FillStyle {
                        pattern: fill.pattern,
                        hatch: fill.hatch,
                        symbol: fill.symbol.clone(),
                        inverse: fill.inverse,
                        image: None,
                    });
                }
            }
            if let Some(layer) = style.layer.filter(|_| !look.edited_layer) {
                look.edited_layer = layer != drawing.layer;
                drawing.layer = layer;
            }
            // The box of a dependent boolean has no record of its own.
            look.edited_checkbox |= style.checkbox_fixed == Some(c.checkbox_style(id).fixed);
        }
        let mut records = Vec::new();
        if drawing != c.drawing_style(id) {
            records.push(Property::DrawingStyle {
                label: label.to_owned(),
                style: drawing,
            });
        }
        // The bars and slices of the file whose record was too long.
        let class = geo_import::export::element_class(c.kind(id));
        let mut whole = look.parts.is_some()
            || geo_import::FileTags::saved(class, style)
                .chart_parts()
                .is_none_or(|parts| geo_import::SavedParts::is_empty(&parts));
        if look != *c.appearance(id) {
            let mut fitted = look.clone();
            let fits = self.fit_appearance(label, &mut fitted);
            whole &= fits && fitted == look;
            if fits {
                records.push(Property::Appearance {
                    label: label.to_owned(),
                    style: Box::new(fitted),
                });
            }
        }
        (records, whole)
    }
}

/// Whether an object has the same value in two constructions, but for the
/// last digits that another order of the updates changes.
fn same_object(a: &Construction, x: Id, b: &Construction, y: Id) -> bool {
    let close = |x: f64, y: f64| {
        x == y
            || (x.is_nan() && y.is_nan())
            || (x - y).abs() <= 1e-8 * x.abs().max(y.abs()).max(1.0)
    };
    if a.kind(x) != b.kind(y) || a.text(x) != b.text(y) {
        return false;
    }
    let (v, w) = (a.value(x), b.value(y));
    match (v, w) {
        (Value::Number(v), Value::Number(w)) => close(v, w),
        (Value::Point { x, y }, Value::Point { x: u, y: v })
        | (Value::Vector { x, y }, Value::Vector { x: u, y: v }) => close(x, u) && close(y, v),
        (
            Value::Segment { x1, y1, x2, y2 },
            Value::Segment {
                x1: u1,
                y1: v1,
                x2: u2,
                y2: v2,
            },
        ) => close(x1, u1) && close(y1, v1) && close(x2, u2) && close(y2, v2),
        (Value::Circle { cx, cy, r }, Value::Circle { cx: u, cy: v, r: s }) => {
            close(cx, u) && close(cy, v) && close(r, s)
        }
        (Value::Undefined, Value::Undefined) => true,
        (Value::Undefined, _) | (_, Value::Undefined) => false,
        (Value::Bool(v), Value::Bool(w)) => v == w,
        // The eraser cuts the copy of a stroke, and its command does not. A
        // cut at an end leaves as many points as there were.
        (Value::PenStroke { .. }, Value::PenStroke { .. }) => a
            .stroke(x)
            .zip(b.stroke(y))
            .is_some_and(|(x, y)| x.has_lines_of(y, close)),
        // The other kinds have their numbers outside the value, and what
        // decides them is compared above.
        _ => true,
    }
}
