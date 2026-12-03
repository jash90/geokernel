//! The document as bytes and text. Loading takes a file's contents, not a
//! path, so a platform without plain file paths (Android's content URIs) only
//! has to hand over the bytes; the whole state comes out as a script for
//! saving it.

use super::Workbench;
use crate::scriptlog::{Log, Rejected};
use crate::views::ViewId;
use geo_import::export::{self, Definition, Presentation, View};
use geo_kernel::script::boundary_slot_owner;
use geo_kernel::{script, Kind};
use std::collections::BTreeMap;

/// The format of `snapshot_text`. Its first line is a script comment, so a
/// snapshot is also a plain script; `restore_text` reads exactly this
/// version and refuses any other.
pub const SNAPSHOT_VERSION: u32 = 1;
/// How many left-out lines the notice after a restore quotes.
const QUOTED: usize = 3;
const SNAPSHOT_HEADER: &str = "# geokernel snapshot ";

/// `$objectAppearance` accepts 32 KiB of encoded style; the whole line is
/// longer than that.
const APPEARANCE_LIMIT: usize = 32_768;

/// `$objectAppearance` refuses a style over 32 KiB: drop the opaque tags a
/// file saved rather than the whole line. False when it still does not fit.
pub(super) fn fit_appearance(
    label: &str,
    style: &mut geo_kernel::kernel::appearance::Appearance,
) -> bool {
    use geo_kernel::script::saved::Property;
    let fits = |style: &geo_kernel::kernel::appearance::Appearance| {
        let line = Property::Appearance {
            label: label.to_owned(),
            style: Box::new(style.clone()),
        };
        line.to_string().len() <= APPEARANCE_LIMIT
    };
    if fits(style) {
        return true;
    }
    style.saved_tags = None;
    fits(style)
}

impl Workbench {
    /// Replaces the whole document with a file's contents: a saved
    /// construction (zip or XML, found by its contents, not its name) or a
    /// script. `name` prefixes every error. On error the document is
    /// unchanged.
    pub fn load_bytes(&mut self, bytes: &[u8], name: &str) -> Result<(), String> {
        self.load_document(bytes, name, false)
    }

    /// Loads a source for conversion, requiring every object to import and agree.
    pub fn load_for_export(&mut self, bytes: &[u8], name: &str) -> Result<(), String> {
        self.load_document(bytes, name, true)
    }

    fn load_document(&mut self, bytes: &[u8], name: &str, complete: bool) -> Result<(), String> {
        if geo_import::looks_like_construction(bytes) {
            let imported =
                geo_import::import_for_replay(bytes).map_err(|e| format!("{name}: {e}"))?;
            if complete && (!imported.skipped.is_empty() || !imported.mismatched.is_empty()) {
                let detail = imported
                    .skipped
                    .first()
                    .map(|s| format!("{}: {}", s.label, s.reason))
                    .or_else(|| {
                        imported.mismatched.first().map(|m| {
                            format!("{}: saved {}, computed {}", m.label, m.saved, m.computed)
                        })
                    })
                    .unwrap_or_default();
                return Err(format!(
                    "{name}: {} skipped objects and {} saved value mismatches ({detail})",
                    imported.skipped.len(),
                    imported.mismatched.len()
                ));
            }
            let notice = import_notice(&imported);
            let assets = imported.assets();
            self.load_imported_with_conditions(
                &imported.script.join("\n"),
                &assets,
                &imported.hidden,
                &imported.conditions,
                notice,
            )
            .map_err(|e| format!("{name}: {e}"))?;
            self.cas = crate::cas::Table::from_file(&self.construction, imported.cas_rows);
            self.take_scripting_flags(
                imported.settings.scripting_blocked,
                imported.settings.scripting_disabled,
            );
            self.file_settings = imported.settings;
            self.file_import_losses = (imported.skipped.len(), imported.mismatched.len());
            self.file_object_styles = super::FileObjectStyles::new(
                imported
                    .object_styles
                    .into_iter()
                    .map(|(label, style)| (label.into(), style.into()))
                    .collect(),
            );
            self.file_slider_animation = imported.slider_animation;
            self.file_view = imported.view;
            self.file_cas_visible = imported.cas_visible;
            self.file_spreadsheet_view = imported.spreadsheet_view;
            self.take_options(std::sync::Arc::new(imported.options));
            let styles = self.file_object_styles.clone();
            self.load_views(
                imported.second_view,
                imported.layout,
                imported.toolbars,
                &styles,
            );
            if let Some(defaults) = imported.defaults {
                self.defaults = std::sync::Arc::new(defaults);
            }
            self.apply_options();
            self.label_offsets = imported.label_offsets;
            self.load_breakpoints();
            self.load_protocol(imported.protocol);
            let traces: std::collections::BTreeMap<_, _> = self
                .file_object_styles
                .iter()
                .filter_map(|(label, style)| {
                    let id = self.construction.id(label)?;
                    crate::spreadsheet::trace_mode(self, id)?;
                    Some((
                        label.to_string(),
                        geo_import::SpreadsheetTrace::saved(style)?,
                    ))
                })
                .collect();
            self.log.traces = std::sync::Arc::new(traces);
            self.journal_file_presentation();
            return Ok(());
        }
        let src = std::str::from_utf8(bytes).map_err(|e| format!("{name}: {e}"))?;
        self.load_script(src).map_err(|e| format!("{name}: {e}"))
    }

    /// Journals the saved trace, background of a widget, drawing order,
    /// algebra label, fixed size, the tags without fields of their own and the
    /// animation of an object that is no slider, so that a snapshot keeps
    /// them. Loading is no change.
    fn journal_file_presentation(&mut self) {
        use geo_kernel::kernel::appearance::SavedAnimation;
        use geo_kernel::script::saved::Property;
        let styles = self.file_object_styles.clone();
        for (label, style) in styles.iter() {
            let Some(id) = self.construction.id(label) else {
                continue;
            };
            let ordering = style.ordering.filter(|order| order.is_finite());
            let saved_tags = style.saved_tags();
            let animation = style
                .animation
                .as_deref()
                .filter(|_| !self.construction.has_slider_bounds(id));
            let widget = matches!(
                self.construction.kind(id),
                Kind::InputBox | Kind::Button | Kind::List
            );
            let background = style.background.filter(|_| widget);
            // the place of a button is its label offset (`getAbsoluteScreenLocX`),
            // which the kernel reads to draw and hit it
            let button_place = (self.construction.kind(id) == Kind::Button)
                .then(|| self.label_offsets.get(label.as_ref()).copied())
                .flatten();
            if style.trace.is_none()
                && background.is_none()
                && ordering.is_none()
                && saved_tags.is_none()
                && style.algebra_label.is_none()
                && style.fixed_size.is_none()
                && animation.is_none()
                && button_place.is_none()
            {
                continue;
            }
            let mut appearance = self.construction.appearance(id).clone();
            appearance.trace = appearance.trace.or(style.trace);
            appearance.text_background = appearance.text_background.or(background);
            appearance.ordering = ordering;
            appearance.saved_tags = saved_tags;
            appearance.algebra_label = style.algebra_label;
            appearance.fixed_size = style.fixed_size;
            appearance.saved_animation = animation.map(|a| SavedAnimation {
                step: a.step.clone(),
                speed: a.speed.clone(),
                mode: a.mode,
                playing: a.playing,
            });
            if let Some((x, y)) = button_place {
                appearance.label_offset = [x, y].map(|v| Some(v.round() as i32));
            }
            if !fit_appearance(label, &mut appearance) {
                continue;
            }
            let property = Property::Appearance {
                label: label.to_string(),
                style: Box::new(appearance),
            };
            if property.apply(&mut self.construction).is_ok() {
                self.log.record_saved_property(property);
                if button_place.is_some() {
                    self.label_offsets.remove(label.as_ref());
                }
            }
        }
    }

    /// The primary view saved by the document, when present.
    pub fn file_view(&self) -> Option<View> {
        self.file_view
    }

    /// Restores the file's CAS panel preference. Older files only have the rows.
    pub fn cas_visible_on_open(&self) -> bool {
        self.file_cas_visible
            .unwrap_or_else(|| !self.cas_rows().is_empty())
    }

    /// Skipped objects and mismatched values in the file used to open the document.
    pub fn file_import_losses(&self) -> (usize, usize) {
        self.file_import_losses
    }

    pub fn spreadsheet_view(&self) -> Option<&geo_import::SpreadsheetView> {
        self.file_spreadsheet_view.as_ref()
    }

    pub fn spreadsheet_grid(&self) -> &geo_import::SpreadsheetGrid {
        self.spreadsheet_view().map_or(
            &geo_import::SpreadsheetGrid::DEFAULT,
            geo_import::SpreadsheetView::grid,
        )
    }

    /// What the sheet shows in a cell: the value, or the definition of a cell
    /// that has one when the option says so. A description is a definition
    /// here, as in the algebra view (`SpreadsheetCellRendererD`).
    pub fn spreadsheet_cell_text(&self, address: geo_kernel::spreadsheet::Address) -> String {
        let c = self.construction();
        if !self.spreadsheet_shows_values() {
            let dependent = c
                .spreadsheet_cell(address)
                .filter(|&id| !c.def(id).is_free());
            if let Some(input) = dependent.and_then(|_| c.spreadsheet_input(address)) {
                return input.strip_prefix('=').unwrap_or(&input).to_owned();
            }
        }
        self.spreadsheet_display(address)
    }

    /// The cells show values; only then they have checkboxes.
    pub fn spreadsheet_shows_values(&self) -> bool {
        use crate::options::Opt;
        Opt::SpreadsheetStyle.code(self.options_at()) == 0
    }

    pub fn spreadsheet_display(&self, address: geo_kernel::spreadsheet::Address) -> String {
        self.construction.spreadsheet_display_with_angle_unit(
            address,
            self.file_settings.angle_unit.as_deref() == Some("radiant"),
        )
    }

    /// Presentation the document will write to a construction file.
    pub fn export_presentation(&self, view: Option<View>) -> Presentation<'_> {
        let c = self.construction();
        let palette = self.palette();
        let mut presentation = Presentation {
            view: view
                .filter(|_| self.view_at() == ViewId::First)
                .or_else(|| self.saved_view(ViewId::First))
                .unwrap_or_default(),
            second_view: view
                .filter(|_| self.view_at() == ViewId::Second)
                .or_else(|| self.saved_view(ViewId::Second)),
            settings: geo_import::Settings {
                scripting_blocked: self.scripting_flags().0,
                scripting_disabled: self.scripting_flags().1,
                ..self.file_settings.clone()
            },
            cas_visible: self.file_cas_visible,
            spreadsheet_view: self.file_spreadsheet_view.clone(),
            protocol: self.saved_protocol_settings(),
            breakpoints: Some(
                self.log
                    .protocol
                    .breakpoints
                    .iter()
                    .map(String::as_str)
                    .collect(),
            ),
            options: (*self.options).clone(),
            defaults: (*self.defaults).clone(),
            cas_rows: self
                .cas_rows()
                .iter()
                .map(|entry| {
                    entry
                        .saved
                        .clone()
                        .unwrap_or_else(|| geo_import::SavedCasRow {
                            input: entry.input.clone(),
                            output: Some(entry.output.exact.as_deref().unwrap_or("?").into()),
                            output_options: geo_import::CasOutputOptions {
                                command: Some("Evaluate".into()),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                })
                .collect(),
            object_styles: self
                .file_object_styles
                .iter()
                .map(|(label, style)| (label.as_ref(), style.as_ref()))
                .collect(),
            slider_animation: self
                .file_slider_animation
                .iter()
                .map(|(label, animation)| (label.as_str(), animation))
                .collect(),
            hidden: self.log.hidden.iter().map(String::as_str).collect(),
            slider_bounds: self.log.saved_slider_bounds(),
            traces: Some(self.traces().collect()),
            ..Presentation::default()
        };
        crate::options::complete_grid(&mut presentation.options, presentation.view.scale);
        for id in self.object_ids() {
            let label = c.label(id);
            // An object from a file keeps the colour and opacity saved there.
            if !self.file_object_styles.contains_key(label) {
                let color = palette.static_color(id);
                presentation
                    .colors
                    .insert(label, [color.r, color.g, color.b]);
                let opacity = crate::style::fill_opacity(c, id);
                if opacity != 0.0 {
                    presentation.opacity.insert(label, opacity);
                }
            }
            if let Some(views) = self.saved_views(label) {
                presentation.views.insert(label, views);
            }
            // what a tool shows is saved as it is now, as the reference does
            let of_tool = match c.tool_condition(id) {
                Some(true) => Some("true"),
                Some(false) => Some("false"),
                None => None,
            };
            if let Some(condition) = of_tool.or_else(|| self.log.condition_source(label)) {
                presentation.conditions.insert(label, condition);
            }
            if let Some((x, y)) = self.label_offset(id) {
                presentation
                    .label_offsets
                    .insert(label, (x as i32, y as i32));
            }
        }
        presentation
    }

    /// Exports the live document. The window can provide its current view.
    pub fn export_ggb(&self, view: Option<View>) -> Result<Vec<u8>, export::ExportError> {
        self.export_with(
            view,
            None,
            self.file_cas_visible,
            self.file_spreadsheet_view.clone(),
        )
    }

    /// Exports the live document with the window's current CAS visibility.
    pub fn export_ggb_with_cas_visibility(
        &self,
        view: Option<View>,
        visible: bool,
    ) -> Result<Vec<u8>, export::ExportError> {
        self.export_with(
            view,
            None,
            Some(visible),
            self.file_spreadsheet_view.clone(),
        )
    }

    pub fn export_ggb_with_spreadsheet(
        &self,
        view: Option<View>,
        cas_visible: bool,
        spreadsheet_visible: bool,
        selected: Option<geo_kernel::spreadsheet::Address>,
    ) -> Result<Vec<u8>, export::ExportError> {
        let mut sheet = self.file_spreadsheet_view.clone();
        if spreadsheet_visible || sheet.is_some() || selected.is_some() {
            let sheet = sheet.get_or_insert_with(Default::default);
            sheet.visible = Some(spreadsheet_visible);
            if let Some(cell) = selected {
                sheet.set_selected(cell);
            }
        }
        self.export_with(view, None, Some(cas_visible), sheet)
    }

    /// The export with the journal line that made `label` replaced by a form
    /// no writer knows. An object whose export is the same either way is
    /// written from its own stored data; the kind table is checked with this.
    #[doc(hidden)]
    pub fn export_ggb_without_definition(
        &self,
        view: Option<View>,
        label: &str,
    ) -> Result<Vec<u8>, export::ExportError> {
        self.export_with(
            view,
            Some(label),
            self.file_cas_visible,
            self.file_spreadsheet_view.clone(),
        )
    }

    fn export_with(
        &self,
        view: Option<View>,
        unlisted: Option<&str>,
        cas_visible: Option<bool>,
        spreadsheet_view: Option<geo_import::SpreadsheetView>,
    ) -> Result<Vec<u8>, export::ExportError> {
        let (skipped, mismatched) = self.file_import_losses;
        if skipped != 0 || mismatched != 0 {
            return Err(export::ExportError::incomplete_import(skipped, mismatched));
        }
        let c = self.construction();
        // GeoGebra saves slots that appeared after an edit on the original
        // curve intersection command, even when some are now undefined.
        let mut grown: BTreeMap<_, _> = self
            .log
            .grown_groups()
            .into_iter()
            .filter_map(|group| {
                let owner = c.id(group.labels.first()?)?;
                let point_rows = matches!(
                    c.def(owner),
                    geo_kernel::Def::Point(geo_kernel::algo::point::PointDef::Coordinates { .. })
                );
                (point_rows || c.inputs(owner).any(|id| c.kind(id) == Kind::Curve))
                    .then_some((c.label(owner), group.labels))
            })
            .collect();
        // A script can also supply replay slots explicitly. Keep the
        // exporter's refusal if their indices would change when grouped.
        for entry in self.log.entries() {
            let rhs = entry.rhs();
            let Some(owner) = boundary_slot_owner(rhs) else {
                continue;
            };
            let Some(outputs) = grown.get(owner) else {
                continue;
            };
            let saved_slot = script::split_call(rhs)
                .and_then(|(_, args)| args.get(1)?.parse::<usize>().ok())
                .and_then(|slot| slot.checked_sub(1))
                .and_then(|slot| outputs.get(slot));
            if saved_slot != entry.labels.first() {
                grown.remove(owner);
            }
        }
        let mut redefined = false;
        let mut assignments = BTreeMap::new();
        for entry in self.log.entries() {
            if let [label] = entry.labels.as_slice() {
                let label = label.as_str();
                redefined |= assignments.insert(label, entry).is_some();
            }
        }
        // The same names before the separator, and a form without a writer.
        let replaced = unlisted.and_then(|label| {
            let entry = self
                .log
                .entries_rev()
                .find(|entry| entry.labels.iter().any(|made| made == label))?;
            let names = &entry.line[..entry.line.find([':', '='])?];
            Some((entry, format!("{names}= $unlisted()")))
        });
        // A scripting fill may have created several cells in one journal
        // step, or replaced cells already named by other steps. Write their
        // current individual definitions, in dependency order.
        let has_fills = self
            .log
            .entries()
            .any(|entry| geo_kernel::spreadsheet::is_fill_line(&entry.line));
        let mut cell_sources = BTreeMap::new();
        if has_fills {
            for (_, id) in c.spreadsheet_cells() {
                if let Some(source) = c.construction_source(id) {
                    cell_sources.insert(c.label(id), source);
                }
            }
            for entry in self
                .log
                .entries()
                .filter(|entry| geo_kernel::spreadsheet::is_fill_line(&entry.line))
            {
                for label in &entry.labels {
                    if let Some(id) = c.id(label) {
                        if let Some(source) = c.construction_source(id) {
                            cell_sources.insert(c.label(id), source);
                        }
                    }
                }
            }
        }
        let cell_lines: Vec<_> = cell_sources
            .iter()
            .map(|(&label, &source)| (format!("{label} = {source}"), [label.to_owned()]))
            .collect();
        let mut filtered_outputs = Vec::new();
        let entries: Vec<_> = self.log.entries().collect();
        if has_fills {
            filtered_outputs = entries
                .iter()
                .map(|entry| {
                    entry
                        .labels
                        .iter()
                        .filter(|label| {
                            !cell_sources.contains_key(label.as_str())
                                && c.id(label).is_some_and(|id| !c.is_blank_cell(id))
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .collect();
        }
        let mut definitions: Vec<_> = entries
            .into_iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                if let [label] = entry.labels.as_slice() {
                    if !std::ptr::eq(entry, assignments[label.as_str()]) {
                        return None;
                    }
                }
                if boundary_slot_owner(entry.rhs()).is_some_and(|owner| grown.contains_key(owner)) {
                    return None;
                }
                let outputs = entry
                    .labels
                    .first()
                    .and_then(|label| grown.get(label.as_str()))
                    .unwrap_or_else(|| filtered_outputs.get(index).unwrap_or(&entry.labels));
                let line = match &replaced {
                    Some((changed, line)) if std::ptr::eq(*changed, entry) => line.as_str(),
                    _ => entry.line.as_str(),
                };
                Some(Definition { line, outputs })
            })
            .collect();
        definitions.extend(
            cell_lines
                .iter()
                .map(|(line, outputs)| Definition { line, outputs }),
        );
        if redefined || has_fills {
            definitions.sort_by_key(|definition| {
                definition
                    .outputs
                    .first()
                    .and_then(|label| c.id(label))
                    .map_or(usize::MAX, |id| c.evaluation_rank(id))
            });
        }
        if self.log.protocol.keeps_order() && c.protocol_can_be_read_in_order() {
            definitions.sort_by_key(|definition| {
                definition
                    .outputs
                    .first()
                    .and_then(|label| c.id(label).and_then(|id| c.protocol_index(id)))
                    .unwrap_or(usize::MAX)
            });
        }
        let mut presentation = Presentation {
            toolbars: self.toolbars().clone(),
            layout: self.saved_layout(
                cas_visible,
                spreadsheet_view.as_ref().and_then(|view| view.visible),
            ),
            cas_visible,
            spreadsheet_view,
            ..self.export_presentation(view)
        };
        let (edited_styles, edited_animation) = self.edited_file_styles(&presentation);
        presentation
            .object_styles
            .extend(edited_styles.iter().map(|(&label, style)| (label, style)));
        presentation.slider_animation.extend(
            edited_animation
                .iter()
                .map(|(&label, style)| (label, style)),
        );
        export::ggb(c, definitions, &presentation)
    }

    /// The style a saved file would give the object, the edits included.
    pub fn exported_style(&self, label: &str) -> Option<export::ObjectStyle> {
        let presentation = self.export_presentation(None);
        let (edited, _) = self.edited_file_styles(&presentation);
        edited
            .get(label)
            .cloned()
            .or_else(|| presentation.object_styles.get(label).map(|s| (*s).clone()))
    }

    fn edited_file_styles(
        &self,
        presentation: &Presentation<'_>,
    ) -> (
        BTreeMap<&str, export::ObjectStyle>,
        BTreeMap<&str, export::SliderAnimation>,
    ) {
        let c = self.construction();
        let mut styles = BTreeMap::new();
        let mut animations = BTreeMap::new();
        for (id, edited) in c.appearances() {
            let label = c.label(id);
            let drawing = c.drawing_style(id);
            let slider = c.slider_style(id);
            let original = presentation.object_styles.get(label);
            let mut style = original.map_or_else(
                || export::ObjectStyle {
                    color: presentation.colors.get(label).copied(),
                    alpha: Some(presentation.opacity.get(label).copied().unwrap_or_default()),
                    layer: Some(drawing.layer),
                    label_mode: Some(i32::from(c.has_slider_bounds(id))),
                    line: (!matches!(
                        c.kind(id),
                        Kind::Point
                            | Kind::Boolean
                            | Kind::Text
                            | Kind::Image
                            | Kind::InputBox
                            | Kind::Button
                    ))
                    .then_some(export::LineStyle {
                        thickness: Some(i32::from(drawing.line_thickness)),
                        hidden_kind: Some(1),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |s| (*s).clone(),
            );
            if let Some(caption) = &edited.caption {
                style.caption.clone_from(caption);
            }
            style.label_mode = edited.label_mode().or(style.label_mode);
            style.alpha = edited.fill_opacity.or(style.alpha);
            if let Some(fill) = &edited.fill {
                // A dialog edit holds the whole fill as it is in effect.
                // The symbol is written with a pattern of symbols only, inverse
                // filling only when it is on (`appendObjectColorXML`).
                let symbols = fill.pattern == crate::hatching::Pattern::Symbols.code();
                style.fill = Some(Box::new(export::Fill {
                    pattern: fill.pattern,
                    hatch: fill.hatch,
                    symbol: fill.symbol.clone().filter(|_| symbols),
                    inverse: fill.inverse.filter(|&on| on),
                    image: crate::fill::image(c, original.copied(), id),
                }));
                // `GeoButton` and `GeoTurtle` save the picture as a file too.
                let holds_icon = c.kind(id) == Kind::Button || c.turtle(id).is_some();
                if let Some(export::FillImage::Raster(asset)) =
                    style.fill.as_ref().and_then(|fill| fill.image.clone())
                {
                    if holds_icon && fill.image.is_some() {
                        style.widget_icon = Some((c.kind(id), asset));
                    }
                }
            }
            if let Some(saved) = &edited.saved_tags {
                style.restore_saved_tags(saved);
            }
            if let Some(index) = edited.selected_index {
                style.set_selected_index(index);
            }
            style.show_trimmed = edited.show_trimmed.or(style.show_trimmed);
            if let Some(arrows) = edited.draw_arrows {
                style.line.get_or_insert_with(Default::default).draw_arrow = Some(arrows);
            }
            // the window's caption text replaces the saved one; none removes it
            if edited.file_tags.contains_key(crate::style::DYNAMIC_CAPTION) {
                style.dynamic_caption =
                    crate::style::dynamic_caption(c, None, id).map(str::to_owned);
            }
            // tags of another kind are left out, as the writer does
            let class = export::element_class(c.kind(id));
            for (name, attributes) in &edited.file_tags {
                style.set_preserved_tag(class, name, attributes);
            }
            // The track of a slider is its background colour.
            let track = edited.slider_track_color.map(|[r, g, b]| [r, g, b, 255]);
            style.background = edited.text_background.or(track).or(style.background);
            style.tooltip_mode = edited.tooltip.or(style.tooltip_mode);
            style.fixed = edited.fixed.or(style.fixed);
            style.auxiliary = edited.auxiliary.or(style.auxiliary);
            style.selection_allowed = edited.selection_allowed.or(style.selection_allowed);
            style.arc_size = edited.angle_radius.or(style.arc_size);
            style.emphasize_right_angle = edited.right_angle.or(style.emphasize_right_angle);
            style.point_size = edited.point_size.or(style.point_size);
            if let Some(rounding) = edited.input_rounding {
                use geo_kernel::kernel::control::NumberRounding;
                style.rounding = Some(match rounding {
                    NumberRounding::Decimals(digits) => {
                        export::Rounding::Decimals(digits.min(15) as i32)
                    }
                    NumberRounding::SignificantFigures(digits) => {
                        export::Rounding::SignificantFigures(digits.clamp(1, 15) as i32)
                    }
                });
            }
            style.point_style = edited.point_style.or(style.point_style);
            style.decoration = edited.decoration.map(i32::from).or(style.decoration);
            style.trace = edited.trace.or(style.trace);
            style.ordering = edited.ordering.or(style.ordering);
            style.algebra_label = edited.algebra_label.or(style.algebra_label);
            style.fixed_size = edited.fixed_size.or(style.fixed_size);
            if let Some(saved) = &edited.saved_animation {
                style.animation = Some(Box::new(export::SliderAnimation {
                    step: saved.step.clone(),
                    speed: saved.speed.clone(),
                    mode: saved.mode,
                    playing: saved.playing,
                }));
            }
            style.head_style = edited.vector_arrow.map(u8::from).or(style.head_style);
            if edited.line_type.is_some()
                || edited.line_opacity.is_some()
                || edited.edited_thickness
            {
                let line = style.line.get_or_insert_with(Default::default);
                line.kind = edited.line_type.unwrap_or(line.kind);
                line.opacity = edited.line_opacity.or(line.opacity);
                line.thickness = Some(i32::from(drawing.line_thickness));
            }
            if edited.edited_layer {
                style.layer = Some(drawing.layer);
            }
            if edited.edited_checkbox {
                style.checkbox_fixed = Some(c.checkbox_style(id).fixed);
            }
            for (i, value) in edited.segment_ends.iter().enumerate() {
                if let Some(value) = value {
                    let names = [
                        "default",
                        "line",
                        "arrow",
                        "crows_foot",
                        "arrow_outline",
                        "arrow_filled",
                        "circle_outline",
                        "circle",
                        "square_outline",
                        "square",
                        "diamond_outline",
                        "diamond",
                    ];
                    style.ends[i] = names
                        .get(usize::from(*value))
                        .and_then(|name| export::SegmentEnd::from_xml(name));
                }
            }
            if edited.edited_slider {
                let (x, y) = c.slider_position(id, slider);
                let show_algebra = style
                    .slider
                    .as_ref()
                    .and_then(|s| s.flags)
                    .is_none_or(|f| f.show_algebra);
                style.slider = Some(Box::new(export::SliderLayout {
                    absolute: slider.absolute,
                    position: Some([x, y]),
                    width: Some(slider.width),
                    flags: Some(export::SliderFlags {
                        fixed: slider.fixed,
                        show_algebra,
                        horizontal: slider.horizontal,
                    }),
                }));
                style.knob_size = slider.knob_size;
            }
            if edited.playback.is_some() || edited.edited_slider {
                if let Some(animation) = c.animation(id) {
                    animations.insert(
                        label,
                        export::SliderAnimation {
                            // the step the window gave an object that is
                            // no slider
                            step: edited
                                .saved_animation
                                .as_ref()
                                .filter(|_| !c.has_slider_bounds(id))
                                .and_then(|saved| saved.step.clone())
                                .or_else(|| {
                                    (!animation.auto_step).then(|| animation.step.to_string())
                                }),
                            speed: Some(
                                c.animation_speed_source(id)
                                    .unwrap_or_else(|| animation.speed.to_string()),
                            ),
                            mode: animation.mode.code(),
                            playing: animation.playing,
                        },
                    );
                } else if let Some(step) = slider.step {
                    animations.insert(
                        label,
                        export::SliderAnimation {
                            step: Some(step.to_string()),
                            speed: None,
                            mode: 1,
                            playing: false,
                        },
                    );
                }
            }
            // A slider no file styled keeps the tag of an unstyled one: the
            // exporter reads a style without `<animation>` as a file slider
            // that had none.
            if original.is_none()
                && c.has_slider_bounds(id)
                && c.animation(id).is_none()
                && !animations.contains_key(label)
            {
                animations.insert(
                    label,
                    export::SliderAnimation {
                        step: Some(
                            slider
                                .step
                                .map_or_else(|| "0.1".to_owned(), |s| s.to_string()),
                        ),
                        speed: Some("1".to_owned()),
                        mode: 0,
                        playing: false,
                    },
                );
            }
            if edited.dynamic.edited {
                style.dynamic_color =
                    edited
                        .dynamic
                        .channels
                        .iter()
                        .any(Option::is_some)
                        .then(|| {
                            let fallback = edited
                                .dynamic
                                .components(drawing.color.or(style.color).unwrap_or([0; 3]));
                            let [red, green, blue] = std::array::from_fn(|i| {
                                edited.dynamic.channels[i]
                                    .clone()
                                    .unwrap_or_else(|| fallback[i].to_string())
                            });
                            Box::new(export::DynamicColor {
                                red,
                                green,
                                blue,
                                alpha: edited.dynamic.channels[3].clone(),
                                space: i32::from(edited.dynamic.space),
                            })
                        });
            }
            styles.insert(label, style);
        }
        for (id, channels, space) in c.tool_colors() {
            let label = c.label(id);
            let retained = presentation.object_styles.get(label);
            let Some(mut style) = styles
                .remove(label)
                .or_else(|| retained.map(|style| (*style).clone()))
            else {
                continue;
            };
            let value = |channel: Option<f64>| match channel {
                Some(value) if value.is_finite() => value.to_string(),
                _ => "?".to_owned(),
            };
            let [red, green, blue, alpha] = channels;
            style.dynamic_color = Some(Box::new(export::DynamicColor {
                red: value(red),
                green: value(green),
                blue: value(blue),
                alpha: alpha.map(|alpha| value(Some(alpha))),
                space: i32::from(space),
            }));
            styles.insert(label, style);
        }
        (styles, animations)
    }

    /// The whole document as a script that `restore_text` (or `load_bytes`)
    /// reads back to the same construction, moves and hidden objects. The
    /// selection, the undo steps and the input history are not part of it.
    ///
    /// A hook for a future autosave (for example when Android pauses the
    /// app). It walks the whole journal, so it is meant for such moments and
    /// never for every change; the desktop window calls neither function.
    pub fn snapshot_text(&self) -> String {
        format!(
            "{SNAPSHOT_HEADER}{SNAPSHOT_VERSION}\n{}",
            self.log.to_labelled_script()
        )
    }

    /// Replaces the document with a `snapshot_text`, keeping every line that
    /// loads: a kernel of another version may refuse some line, and the rest
    /// of the user's work must survive. The refused lines (and the lines
    /// that depend on them) are returned and quoted in `notice`, the way an
    /// import reports what it left out. The header may follow a byte order
    /// mark and blank lines; any version but `SNAPSHOT_VERSION` is an error,
    /// which leaves the document unchanged. Exhausting the reset work budget
    /// also aborts the restore. A text without the header (a
    /// plain script) loads the same way, without the check of the labels
    /// each line makes, which needs the snapshot's label lists.
    ///
    /// Files the user opens (`load_bytes`, `load_script`) stay strict: the
    /// first bad line is an error naming it, as desktop users know it.
    pub fn restore_text(&mut self, text: &str) -> Result<Vec<Rejected>, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let first = text.lines().map(str::trim).find(|l| !l.is_empty());
        let header = first.and_then(|l| l.strip_prefix(SNAPSHOT_HEADER.trim_end()));
        if let Some(v) = header {
            if v.trim() != SNAPSHOT_VERSION.to_string() {
                return Err(format!("Nieznana wersja zapisu: {}", v.trim()));
            }
        }
        let (mut c, mut log, rejected) = Log::load_tolerant(text, header.is_some())?;
        log.reset_distribution_caches(&mut c);
        log.reset_text_boxes(&mut c);
        self.replace(c, log);
        self.settle_kept_views();
        self.notice = rejected_notice(&rejected);
        Ok(rejected)
    }
}

/// The notice after a restore that left lines out. `None` when all loaded.
pub fn rejected_notice(rejected: &[Rejected]) -> Option<String> {
    if rejected.is_empty() {
        return None;
    }
    let dependents = rejected.iter().filter(|r| r.dependent).count();
    let direct = rejected.len() - dependents;
    let mut text = format!("Pominięte linie zapisu: {direct} (nie dały się wczytać)");
    if dependents > 0 {
        text.push_str(&format!(", zależne od nich: {dependents}"));
    }
    let quoted: Vec<String> = rejected
        .iter()
        .take(QUOTED)
        .map(|r| format!("linia {}: {}", r.line, r.text))
        .collect();
    text.push_str(&format!(". {}", quoted.join("; ")));
    if rejected.len() > QUOTED {
        text.push_str(&format!(" i {} więcej", rejected.len() - QUOTED));
    }
    Some(text)
}

/// The text to show after a file was imported: what was left out (objects the
/// kernel cannot make, objects that depend on them), objects whose value
/// differs from the one saved in the file, and the notes of the importer.
/// `None` when there is nothing to tell.
pub fn import_notice(imported: &geo_import::Imported) -> Option<String> {
    let dependents = imported
        .skipped
        .iter()
        .filter(|s| s.reason.starts_with("depends on"))
        .count();
    let direct = imported.skipped.len() - dependents;
    let mut parts = Vec::new();
    if !imported.mismatched.is_empty() {
        let labels = imported
            .mismatched
            .iter()
            .take(QUOTED)
            .map(|m| geo_import::convert::quote(&m.label))
            .collect::<Vec<_>>()
            .join(", ");
        let more = imported.mismatched.len().saturating_sub(QUOTED);
        let extra = if more > 0 {
            format!(" i {more} więcej")
        } else {
            String::new()
        };
        parts.push(format!(
            "Wartości różne od zapisanych w pliku: {} ({labels}{extra})",
            imported.mismatched.len()
        ));
    }
    if direct > 0 {
        parts.push(format!(
            "Pominięte obiekty: {direct} (jądro ich nie obsługuje)"
        ));
    }
    if dependents > 0 {
        parts.push(format!("zależne od nich: {dependents}"));
    }
    if parts.is_empty() && imported.notes.is_empty() {
        return None;
    }
    parts.push(format!("wczytane linie: {}", imported.script.len()));
    let mut text = parts.join(", ");
    if !imported.notes.is_empty() {
        text.push_str(&format!(". Uwagi: {}", imported.notes.join("; ")));
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::Consent;
    use geo_kernel::kernel::{Construction, Kind, Value};

    #[test]
    fn saved_controls_and_conditions_survive_restoring_a_snapshot() {
        let mut wb = Workbench::default();
        wb.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-controls-002.xml"),
            "controls.xml",
        )
        .unwrap();
        for (label, kind) in [
            ("run", "button"),
            ("field", "input box"),
            ("empty", "input box"),
        ] {
            let c = wb.construction();
            assert_eq!(c.kind(c.id(label).unwrap()).to_string(), kind);
        }
        for label in ["A", "s"] {
            assert!(!wb.is_visible(wb.construction().id(label).unwrap()));
        }
        let a = wb.construction().id("a").unwrap();
        assert_eq!(wb.construction().slider_interval(a), Some((0.0, 8.0)));
        let check = wb.construction().id("check").unwrap();
        let run = wb.construction().id("run").unwrap();
        let field = wb.construction().id("field").unwrap();
        assert_eq!(
            wb.construction().def(field),
            geo_kernel::Def::InputBox(Some(a))
        );
        let button = wb.construction().control(run).unwrap();
        assert_eq!(button.caption, "Apply");
        assert_eq!(button.scripts[0].text, "SetValue(a, 7)\nSetValue(a, 6)");
        assert_eq!(wb.construction().value(a), Value::Number(3.0));
        assert!(wb.set_boolean(check, true));
        let visible = |wb: &Workbench, label| wb.is_visible(wb.construction().id(label).unwrap());
        assert!(visible(&wb, "A"));
        assert!(visible(&wb, "s"));
        assert!(wb.undo());
        assert!(!visible(&wb, "A"));
        assert!(wb.redo());
        assert!(visible(&wb, "s"));
        assert!(visible(&wb, "B"));
        assert!(wb.set_number(wb.construction().id("a").unwrap(), 1.0));
        assert!(!visible(&wb, "B"));
        assert_round_trip(&mut wb, "imported controls");
    }

    #[test]
    fn review_inline_definition_is_visible_and_replayable() {
        let mut wb = Workbench::default();
        wb.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-inline-001.xml"),
            "inline.xml",
        )
        .unwrap();
        // the file asks for the values alone
        wb.set_option(crate::options::Opt::AlgebraStyle, "3")
            .unwrap();
        let check = |wb: &mut Workbench| {
            let row = wb.rows().iter().find(|row| row.label == "s").unwrap();
            assert_eq!(row.head, "s = Segment(A, A + (2, 0))");
            assert_eq!(wb.definition("s"), Some("Segment(A, A + (2, 0))"));
        };
        check(&mut wb);
        let snapshot = wb.snapshot_text();
        assert!(snapshot.contains("s = Segment(A, A + (2, 0))"));
        assert!(!snapshot.contains("$arg("));
        wb.load_script(&snapshot).unwrap();
        check(&mut wb);
        wb.run_line("definition = Text(s, false)").unwrap();
        let c = wb.construction();
        assert_eq!(
            c.text(c.id("definition").unwrap()),
            Some("Segment(A, A + (2, 0))")
        );
        let svg = geo_kernel::svg::render(c, geo_kernel::svg::View::fit(c), 800, 600);
        assert!(svg.contains("Segment(A, A + (2, 0))"));
    }

    #[test]
    fn svg_applies_the_imported_slider_label_offset() {
        let mut wb = Workbench::default();
        wb.load_for_export(
            br#"<geogebra format="5.0"><construction>
              <element type="numeric" label="a">
                <value val="2"/><show object="true" label="true"/>
                <slider min="0" max="8" x="100" y="100" width="40" horizontal="true"
                        absoluteScreenLocation="true"/>
                <labelOffset x="17" y="-8"/>
              </element>
            </construction></geogebra>"#,
            "slider-offset.xml",
        )
        .unwrap();
        let c = wb.construction();
        let svg = geo_kernel::svg::render_visible_with_label_offsets(
            c,
            geo_kernel::svg::View::fit(c),
            800,
            600,
            |_| true,
            |id| wb.label_offset(id),
        );
        assert!(svg.contains(r#"cx="110.00" cy="100.00""#), "{svg}");
        assert!(
            svg.contains(r#"<text x="118.00" y="81.50">a = 2</text>"#),
            "{svg}"
        );
    }

    #[test]
    fn a_later_imported_bound_clamps_the_slider_and_updates_its_dependents() {
        let mut wb = Workbench::default();
        wb.load_for_export(
            br#"<geogebra format="5.0"><construction>
              <element type="numeric" label="a">
                <value val="8"/><show object="true" label="true"/>
                <slider min="0" max="m" x="30" y="50" width="200"
                        horizontal="true" absoluteScreenLocation="true"/>
              </element>
              <element type="numeric" label="m"><value val="10"/></element>
              <expression label="b" exp="a + m"/>
              <element type="numeric" label="b"><value val="18"/></element>
            </construction></geogebra>"#,
            "live-slider.xml",
        )
        .unwrap();
        let m = wb.construction().id("m").unwrap();
        assert!(wb.set_number(m, 5.0));
        let value = |wb: &Workbench, label| {
            let c = wb.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&wb, "a"), Value::Number(5.0));
        assert_eq!(value(&wb, "b"), Value::Number(10.0));
        assert!(wb.undo());
        assert_eq!(value(&wb, "a"), Value::Number(8.0));
        assert!(wb.redo());
        assert_eq!(value(&wb, "b"), Value::Number(10.0));
        assert!(wb.set_number(wb.construction().id("m").unwrap(), 10.0));
        let restored = Workbench::from_script(&wb.snapshot_text()).unwrap();
        assert_eq!(value(&restored, "a"), Value::Number(5.0));
        assert_eq!(value(&restored, "b"), Value::Number(15.0));
    }

    #[test]
    fn review_saved_slider_bounds_use_later_objects_and_survive_replay() {
        let mut wb = Workbench::default();
        wb.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-slider-bounds-001.xml"),
            "slider-bounds.xml",
        )
        .unwrap();
        let id = |wb: &Workbench, label| wb.construction().id(label).unwrap();
        let value = |wb: &Workbench, label| wb.construction().value(id(wb, label));
        assert_eq!(value(&wb, "n"), Value::Number(5.0));
        assert_eq!(value(&wb, "m"), Value::Number(1.0));
        assert_eq!(value(&wb, "q"), Value::Number(10.0));
        assert!(wb
            .notice
            .as_deref()
            .unwrap_or("")
            .contains("slider `k` bounds: maximum"));
        assert!(wb.set_number(id(&wb, "k"), -4.0));
        assert_eq!(value(&wb, "k"), Value::Number(-3.0));
        assert!(wb.set_number(id(&wb, "a"), 4.0));
        assert!(wb.set_number(id(&wb, "n"), 99.0));
        assert_eq!(value(&wb, "n"), Value::Number(7.0));
        assert!(wb.set_number(id(&wb, "m"), -99.0));
        assert_eq!(value(&wb, "m"), Value::Number(3.0));
        assert_round_trip(&mut wb, "saved slider bounds");
        assert!(wb.set_number(id(&wb, "n"), -50.0));
        assert_eq!(value(&wb, "n"), Value::Number(-50.0));
        assert!(wb.set_number(id(&wb, "m"), 50.0));
        assert_eq!(value(&wb, "m"), Value::Number(50.0));

        let mut c = Construction::new();
        let slider = c.add_saved_slider("n", 9.0, 0.0, 5.0).unwrap();
        assert_eq!(c.value(slider), Value::Number(5.0));
    }

    #[test]
    fn review_point_scripts_survive_without_running() {
        let mut wb = Workbench::default();
        wb.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-object-scripts-001.xml"),
            "object-scripts.xml",
        )
        .unwrap();
        assert!(wb
            .notice
            .as_deref()
            .unwrap_or("")
            .contains("scripts stay off until you allow them"));
        let snapshot = wb.snapshot_text();
        for source in [
            "SetValue(a, 7)",
            "SetValue(a, 8)",
            r#"ggbApplet.setValue("a", 9);"#,
            r#"ggbApplet.setValue("a", 10);"#,
        ] {
            assert!(snapshot.contains(&geo_kernel::kernel::control::encode_text(source)));
        }
        assert_round_trip(&mut wb, "inert point scripts");
        let c = wb.construction();
        let scripts: Vec<_> = c
            .object_scripts("A")
            .iter()
            .map(|script| (script.language.as_str(), script.event.as_str()))
            .collect();
        assert_eq!(
            scripts,
            [
                ("ggbscript", "click"),
                ("ggbscript", "update"),
                ("javascript", "dragEnd"),
                ("javascript", "change")
            ]
        );
        {
            let c = wb.construction();
            assert_eq!(c.value(c.id("a").unwrap()), Value::Number(2.0));
        }
        // The scripts wait for the consent of the user; allowed, the click
        // and update scripts run and the JavaScript never does.
        assert_eq!(wb.script_consent(), Consent::Undecided);
        assert!(!wb.click("A", None).unwrap());
        wb.set_scripts_allowed(true);
        assert!(wb.click("A", None).unwrap());
        let point = wb.construction().id("A").unwrap();
        assert!(wb.move_point(point, 3.0, 3.0));
        let c = wb.construction();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(8.0));
        assert_eq!(
            wb.undo_depth(),
            (3, 0),
            "the round trip, the click and the move"
        );
        assert!(wb.undo());
        assert!(wb.undo());
        let c = wb.construction();
        assert_eq!(c.value(c.id("a").unwrap()), Value::Number(2.0));
        assert_round_trip(&mut wb, "scripts after consent");
    }

    #[test]
    fn inline_inputs_stay_anonymous_through_edits_and_replay() {
        let mut wb = Workbench::default();
        wb.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-inline-001.xml"),
            "inline.xml",
        )
        .unwrap();
        assert_eq!(wb.object_ids().count(), 13);
        let point = wb.construction().id("A").unwrap();
        assert!(wb.move_point(point, 4.0, 1.0));
        assert_round_trip(&mut wb, "inline command inputs");
        assert!(wb.undo());
        assert_eq!(wb.object_ids().count(), 13);
        assert!(wb.redo());
        assert_eq!(wb.object_ids().count(), 13);
    }

    /// Everything a reader of the document can see: each object's label,
    /// kind, value and visibility.
    fn state(wb: &Workbench) -> Vec<String> {
        let c: &Construction = wb.construction();
        c.ids()
            .map(|id| {
                format!(
                    "{} {:?} {:?} {}",
                    c.label(id),
                    c.kind(id),
                    c.value(id),
                    wb.is_visible(id)
                )
            })
            .collect()
    }

    /// The text of `wb` read back gives the same state and an equal journal,
    /// and the copy goes on like the original: after the same move (which
    /// reads the intersections' hints and `special` flags) both are again the
    /// same.
    fn assert_round_trip(wb: &mut Workbench, what: &str) {
        let text = wb.snapshot_text();
        let mut back = Workbench::default();
        let rejected = back
            .restore_text(&text)
            .unwrap_or_else(|e| panic!("{what}: {e}\n{text}"));
        assert!(rejected.is_empty(), "{what}: {rejected:?}");
        assert_eq!(back.notice, None, "{what}");
        // A snapshot is also a plain script that a strict load accepts.
        let mut strict = Workbench::default();
        strict.load_script(&text).unwrap();
        assert_eq!(strict.log, wb.log, "{what}");
        assert_eq!(back.log, wb.log, "{what}:\n{text}");
        assert_eq!(state(&back), state(wb), "{what}:\n{text}");
        // And the text of the copy is the same text.
        assert_eq!(back.snapshot_text(), text, "{what}");
        let c = wb.construction();
        let free: Vec<_> = c
            .ids()
            .filter(|&id| c.def(id).is_free() && c.kind(id) == Kind::Point)
            .take(3)
            .collect();
        for (k, id) in free.into_iter().enumerate() {
            let (x, y) = (0.75 - k as f64 / 3.0, k as f64 / 7.0 - 1.25);
            assert_eq!(wb.move_point(id, x, y), back.move_point(id, x, y), "{what}");
        }
        assert_eq!(state(&back), state(wb), "{what}: after a move:\n{text}");
        assert_eq!(back.snapshot_text(), wb.snapshot_text(), "{what}");
    }

    #[test]
    fn the_examples_round_trip_after_moves_and_hiding() {
        for (name, src) in [
            (
                "triangle",
                include_str!("../../../../examples/triangle.geo"),
            ),
            (
                "four-lines",
                include_str!("../../../../examples/four-lines.geo"),
            ),
        ] {
            let mut wb = Workbench::from_script(src).unwrap();
            assert_round_trip(&mut wb, name);
            let c = wb.construction();
            let points: Vec<_> = c.ids().filter(|&id| c.kind(id) == Kind::Point).collect();
            for (k, &id) in points.iter().enumerate() {
                wb.move_point(id, 0.1 * k as f64 + 1.0 / 3.0, -2.0 / 7.0);
            }
            if let Some(&last) = points.last() {
                wb.toggle_visible(last);
            }
            assert_round_trip(&mut wb, name);
        }
    }

    #[test]
    fn image_rows_and_assets_survive_editing_and_snapshot_restore() {
        let mut wb = Workbench::default();
        wb.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-images-001.ggb"),
            "raster",
        )
        .unwrap();
        assert_eq!(wb.notice, None);
        let row = wb
            .rows()
            .iter()
            .find(|row| row.label == "anchoredImage")
            .unwrap();
        assert_eq!(row.head, "anchoredImage");
        assert_eq!(row.value, None);

        let anchor = wb.construction().id("A").unwrap();
        assert!(wb.move_point(anchor, -3.0, 0.0));
        let image = wb.construction().id("anchoredImage").unwrap();
        let quad = wb.construction().image_quad(image, 50.0).unwrap();
        let asset = wb.construction().image(image).unwrap().asset.clone();
        assert_round_trip(&mut wb, "images");
        let mut copy = Workbench::default();
        copy.restore_text(&wb.snapshot_text()).unwrap();
        let image = copy.construction().id("anchoredImage").unwrap();
        assert_eq!(*copy.construction().image(image).unwrap().asset, *asset);
        let anchor = copy.construction().id("A").unwrap();
        assert!(copy.move_point(anchor, -3.0, 0.0));
        let d = copy.construction().id("D").unwrap();
        assert!(copy.move_point(d, -1.0, 2.0));
        let b = copy.construction().id("B").unwrap();
        assert!(copy.move_point(b, 1.0, 0.0));
        assert_eq!(copy.construction().image_quad(image, 50.0), Some(quad));
    }

    #[test]
    fn deleting_the_last_image_omits_its_asset_from_save_and_undo_restores_it() {
        let mut wb = Workbench::default();
        wb.load_bytes(
            include_bytes!("../../../../golden/ggb/saved/saved-images-001.ggb"),
            "raster",
        )
        .unwrap();
        let id = wb.construction().id("animatedImage").unwrap();
        let asset = wb.construction().image(id).unwrap().asset.clone();
        assert!(wb.delete(id));
        assert_eq!(wb.snapshot_text().matches("$imageAsset(").count(), 2);
        assert_eq!(wb.log.to_script().matches("$imageAsset(").count(), 2);
        assert!(wb.undo());
        let c = wb.construction();
        assert!(std::sync::Arc::ptr_eq(
            &c.image(c.id("animatedImage").unwrap()).unwrap().asset,
            &asset
        ));
    }

    /// The saved files of the golden set, and those of them that do not load.
    const GOLDEN_FILES: usize = 57;
    const GOLDEN_FILES_NOT_LOADED: &[&str] = &[];

    #[test]
    fn the_saved_files_of_the_golden_set_round_trip() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../golden/ggb");
        let mut files = Vec::new();
        let mut dirs = vec![root];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "ggb") {
                    files.push(path);
                }
            }
        }
        assert!(files.len() > 10, "the golden files are missing");
        files.sort();
        let mut skipped = Vec::new();
        for path in &files {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let mut wb = Workbench::default();
            match wb.load_bytes(&std::fs::read(path).unwrap(), &name) {
                Ok(()) => assert_round_trip(&mut wb, &name),
                Err(e) => skipped.push(format!("{name}: {e}")),
            }
        }
        // The files the kernel cannot load yet, by name: a file that starts
        // to load (or stops) shows up here instead of passing unnoticed.
        let names: Vec<&str> = skipped
            .iter()
            .map(|s| s.split(": ").next().unwrap())
            .collect();
        assert_eq!(names, GOLDEN_FILES_NOT_LOADED, "{skipped:#?}");
        assert_eq!(files.len(), GOLDEN_FILES);
    }

    /// A small deterministic generator (xorshift), so the generated cases
    /// are the same on every run.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
        /// A coordinate that is rarely a short decimal, and now and then one
        /// whose text is unusual: `-0`, a subnormal, a long integer, a small
        /// fraction.
        fn coord(&mut self) -> f64 {
            match self.below(16) {
                0 => -0.0,
                1 => 5e-324,
                2 => 1e21,
                3 => -1e-7,
                _ => (self.below(4001) as f64 - 2000.0) / 7.0,
            }
        }
    }

    /// The labels of the objects of `kind` in `wb`.
    fn of_kind(wb: &Workbench, kinds: &[Kind]) -> Vec<String> {
        let c = wb.construction();
        c.ids()
            .filter(|&id| kinds.contains(&c.kind(id)))
            .map(|id| c.label(id).to_owned())
            .collect()
    }

    /// The free objects of `kind` in `wb`.
    fn free_of_kind(wb: &Workbench, kind: Kind) -> Vec<String> {
        let c = wb.construction();
        c.ids()
            .filter(|&id| c.kind(id) == kind && c.def(id).is_free())
            .map(|id| c.label(id).to_owned())
            .collect()
    }

    /// What `generated` did, for the test to check that it covers its cases.
    #[derive(Default)]
    struct Done {
        deletes: usize,
        /// Bare definitions that made something.
        bare: usize,
    }

    /// Builds a construction from random edits, the way the window makes
    /// them: definitions (named, or bare so that they take the next free
    /// label, which a delete may have freed), commands with several
    /// outputs, expressions, moves, new values, hiding, deleting, undo and
    /// redo.
    fn generated(seed: u64, done: &mut Done) -> Workbench {
        let mut rng = Rng(seed);
        let mut wb = Workbench::default();
        for step in 0..48 {
            let points = of_kind(&wb, &[Kind::Point]);
            let curves = of_kind(&wb, &[Kind::Line, Kind::Segment, Kind::Circle]);
            let circles = of_kind(&wb, &[Kind::Circle]);
            let numbers = free_of_kind(&wb, Kind::Number);
            let pick = |rng: &mut Rng, from: &[String]| from[rng.below(from.len())].clone();
            let line = match rng.below(21) {
                0..=2 => Some(format!("P{step} = ({}, {})", rng.coord(), rng.coord())),
                3 => {
                    let literal = ["0.1", "2.5", "-3", "0.3"][rng.below(4)];
                    Some(format!("n{step} = {literal}"))
                }
                4..=5 if points.len() >= 2 => {
                    let (a, b) = (pick(&mut rng, &points), pick(&mut rng, &points));
                    let cmd = ["Segment", "Line", "Circle", "Midpoint"][rng.below(4)];
                    let label = if cmd == "Midpoint" { "M" } else { "f" };
                    Some(format!("{label}{step} = {cmd}({a}, {b})"))
                }
                6 if points.len() >= 2 => {
                    // A bare definition takes the next free label.
                    let (a, b) = (pick(&mut rng, &points), pick(&mut rng, &points));
                    let cmd = ["Segment", "Midpoint", "Line"][rng.below(3)];
                    Some(format!("{cmd}({a}, {b})"))
                }
                7..=9 if curves.len() >= 2 => {
                    let (a, b) = (pick(&mut rng, &curves), pick(&mut rng, &curves));
                    Some(match rng.below(2) {
                        0 => format!("I{step} = Intersect({a}, {b})"),
                        _ => format!("Intersect({a}, {b})"),
                    })
                }
                10 if points.len() >= 3 => {
                    let v: Vec<String> = (0..3).map(|_| pick(&mut rng, &points)).collect();
                    Some(match rng.below(2) {
                        0 => format!("q{step} = Polygon({}, {}, {})", v[0], v[1], v[2]),
                        _ => format!("Polygon({}, {}, {})", v[0], v[1], v[2]),
                    })
                }
                11 if !circles.is_empty() && !points.is_empty() => {
                    let (p, k) = (pick(&mut rng, &points), pick(&mut rng, &circles));
                    Some(format!("{{T{step}a, T{step}b}} = Tangent({p}, {k})"))
                }
                12 if points.len() >= 2 => {
                    let (a, b) = (pick(&mut rng, &points), pick(&mut rng, &points));
                    Some(format!("E{step} = ({a} + {b}) / 2"))
                }
                13 => Some(format!("w{step} = {}°", rng.below(360))),
                14 if !numbers.is_empty() => {
                    let n = pick(&mut rng, &numbers);
                    Some(match rng.below(2) {
                        0 => format!("g{step}(x) = x^2 + {n}"),
                        _ => format!("s{step} = {n} + 0.2"),
                    })
                }
                _ => None,
            };
            if let Some(line) = line {
                // Failing lines (parallel lines, a point with itself) are fine.
                let before = wb.construction().len();
                let made = wb.run_line(&line).is_ok() && wb.construction().len() > before;
                done.bare += usize::from(made && !line.contains('='));
                continue;
            }
            match rng.below(7) {
                0 | 1 if !points.is_empty() => {
                    let free = free_of_kind(&wb, Kind::Point);
                    if free.is_empty() {
                        continue;
                    }
                    let id = wb.construction().id(&pick(&mut rng, &free)).unwrap();
                    wb.begin_gesture();
                    for _ in 0..rng.below(3) + 1 {
                        wb.move_point(id, rng.coord(), rng.coord());
                    }
                    wb.end_gesture();
                }
                2 if !numbers.is_empty() => {
                    let id = wb.construction().id(&pick(&mut rng, &numbers)).unwrap();
                    // Now and then the value it has: that drops a typed
                    // decimal, and is a change only then.
                    let v = match (rng.below(4), wb.construction().value(id)) {
                        (0, Value::Number(old)) => old,
                        (1, _) => -0.0,
                        _ => rng.coord(),
                    };
                    wb.set_number(id, v);
                }
                3 if !wb.construction().is_empty() => {
                    let id = wb
                        .construction()
                        .ids()
                        .nth(rng.below(wb.construction().len()));
                    match rng.below(2) {
                        0 => wb.toggle_visible(id.unwrap()),
                        _ => {
                            let before = wb.construction().len();
                            if wb.delete(id.unwrap()) {
                                assert!(wb.construction().len() < before, "the delete deleted");
                                done.deletes += 1;
                            }
                        }
                    }
                }
                4 => {
                    wb.undo();
                }
                5 => {
                    wb.redo();
                }
                _ => {}
            }
        }
        wb
    }

    /// Whether an intersection's curves have a point that the text moves
    /// after the intersection was made.
    fn moves_a_parent_of_an_intersection(text: &str) -> bool {
        let lines: Vec<&str> = text.lines().collect();
        let args = |line: &str| -> Vec<String> {
            let inner = line.split_once('(').map_or("", |(_, r)| r);
            inner
                .trim_end_matches(|c: char| c == ')' || c.is_whitespace())
                .split(',')
                .map(|a| a.trim().to_owned())
                .collect()
        };
        let defining = |label: &str| {
            lines
                .iter()
                .find(|l| {
                    l.split(" #")
                        .next()
                        .unwrap()
                        .split_once(" = ")
                        .is_some_and(|(lhs, _)| lhs == label)
                })
                .copied()
        };
        lines.iter().enumerate().any(|(i, line)| {
            let body = line.split(" #").next().unwrap();
            if !body.contains("= Intersect(") {
                return false;
            }
            let points: Vec<String> = args(body.split_once(" = ").unwrap().1)
                .iter()
                .filter_map(|curve| defining(curve))
                .flat_map(|d| args(d.split(" #").next().unwrap().split_once(" = ").unwrap().1))
                .collect();
            lines[i + 1..].iter().any(|l| {
                l.strip_prefix("SetCoords(")
                    .and_then(|r| r.split(',').next())
                    .is_some_and(|p| points.iter().any(|q| q == p))
            })
        })
    }

    #[test]
    fn generated_constructions_round_trip() {
        let mut sizes = 0;
        let mut done = Done::default();
        let subnormal = format!("0.{}5", "0".repeat(323));
        type Check = Box<dyn Fn(&str) -> bool>;
        let checks: [(&str, Check); 16] = [
            ("SetCoords", Box::new(|t| t.contains("SetCoords("))),
            ("SetValue", Box::new(|t| t.contains("SetValue("))),
            (
                "SetVisibleInView",
                Box::new(|t| t.contains("SetVisibleInView(")),
            ),
            ("Intersect", Box::new(|t| t.contains("Intersect("))),
            ("Polygon", Box::new(|t| t.contains("Polygon("))),
            ("{a, b} = Tangent", Box::new(|t| t.contains("} = Tangent("))),
            ("label list", Box::new(|t| t.contains("# labels: "))),
            ("free angle", Box::new(|t| t.contains("°"))),
            ("function", Box::new(|t| t.contains("(x) = x^2 + "))),
            ("point sum", Box::new(|t| t.contains(") / 2"))),
            ("number sum", Box::new(|t| t.contains(" + 0.2"))),
            (
                "-0",
                Box::new(|t| t.contains("(-0, ") || t.contains(", -0)") || t.contains(", -0,")),
            ),
            ("subnormal", Box::new(move |t| t.contains(&subnormal))),
            ("1e21", Box::new(|t| t.contains("1000000000000000000000"))),
            ("-1e-7", Box::new(|t| t.contains("-0.0000001"))),
            (
                "typed decimal",
                Box::new(|t| t.contains(" = 0.1\n") || t.contains(" = 0.3\n")),
            ),
        ];
        let mut seen = [0; 16];
        let mut moved_parents = 0;
        for seed in 1..=200u64 {
            let mut wb = generated(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15), &mut done);
            sizes += wb.construction().len();
            let text = wb.snapshot_text();
            for (n, (_, check)) in checks.iter().enumerate() {
                seen[n] += usize::from(check(&text));
            }
            moved_parents += usize::from(moves_a_parent_of_an_intersection(&text));
            assert_round_trip(&mut wb, &format!("seed {seed}"));
        }
        // The generator makes real constructions with every kind of entry.
        assert!(sizes > 200 * 5, "{sizes}");
        let names: Vec<&str> = checks.iter().map(|(n, _)| *n).collect();
        assert!(seen.iter().all(|&n| n >= 10), "{names:?}\n{seen:?}");
        assert!(
            done.deletes >= 50 && done.bare >= 50,
            "{} {}",
            done.deletes,
            done.bare
        );
        assert!(moved_parents >= 10, "{moved_parents}");
    }

    #[test]
    fn a_set_to_minus_zero_or_of_a_typed_decimal_is_a_change() {
        let mut wb = Workbench::from_script("A = (0, 0)\nn = 4\nm = 0.1\ns = m + 0.2\n").unwrap();
        let id = |wb: &Workbench, l: &str| wb.construction().id(l).unwrap();
        let (a, n, m, sum) = (id(&wb, "A"), id(&wb, "n"), id(&wb, "m"), id(&wb, "s"));
        // `-0` is not `0`: the kernel takes it, so the journal must too.
        assert!(wb.move_point(a, -0.0, 0.0));
        assert!(!wb.move_point(a, -0.0, 0.0));
        assert!(wb.set_number(n, 0.0));
        assert!(wb.set_number(n, -0.0));
        assert!(!wb.set_number(n, -0.0));
        // `m` keeps the exact decimal it was typed with until it is set,
        // even to the same value; what reads it changes in the last bits.
        let exact = wb.construction().value(sum);
        assert_eq!(exact, Value::Number(0.3));
        assert!(wb.set_number(m, 0.1), "the decimal went: a change");
        assert_eq!(wb.construction().value(sum), Value::Number(0.1 + 0.2));
        assert!(!wb.set_number(m, 0.1));
        let text = wb.snapshot_text();
        assert!(text.contains("SetCoords(A, -0, 0)\n"), "{text}");
        assert!(
            text.contains("SetValue(n, -0)\nSetValue(m, 0.1)\n"),
            "{text}"
        );
        // Undo takes the set back, decimal and all.
        wb.undo();
        assert_eq!(wb.construction().value(sum), exact);
        wb.redo();
        assert_round_trip(&mut wb, "signed zeros and decimals");
    }

    #[test]
    fn a_free_angle_is_a_free_number_in_degrees_and_stays_an_angle() {
        let mut wb = Workbench::from_script("w = 30°\nA = (1, 0)\n").unwrap();
        let w = wb.construction().id("w").unwrap();
        let row = wb.rows()[0].clone();
        assert_eq!(row.head, "w =");
        assert!((row.free_number.unwrap() - 30f64.to_radians()).abs() < 1e-15);
        assert!(row.angle && !wb.rows()[1].angle);
        assert!(wb.set_number(w, 45f64.to_radians()));
        assert!(matches!(
            wb.construction().def(w),
            geo_kernel::kernel::Def::Angle(_)
        ));
        let text = wb.snapshot_text();
        assert!(text.contains("w = 30°\n"), "{text}");
        assert!(
            text.contains(&format!("SetValue(w, {})", 45f64.to_radians())),
            "{text}"
        );
        assert_round_trip(&mut wb, "angle");
    }

    #[test]
    fn a_function_has_a_row_with_its_definition_and_can_be_picked() {
        let mut wb = Workbench::from_script("A = (5, 5)\nf(x) = x^2\n").unwrap();
        let c = wb.construction();
        let f = c.id("f").unwrap();
        assert_eq!(c.kind(f), Kind::Function);
        assert!(
            crate::describe::is_known(&c.value(f)),
            "the window draws it"
        );
        let t = crate::interact::ViewTransform::fit(c, 400.0, 400.0);
        for (x, y) in [(0.0, 0.0), (1.0, 1.0), (2.0, 4.0)] {
            let at = t.world_to_screen(x, y);
            let reach = crate::hit::Reach::square(3.0);
            assert_eq!(
                crate::hit::pick(c, &t, at, &reach, None, |id| id == f),
                Some(f)
            );
        }
        let rows = wb.rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].label, "f");
        assert_eq!(rows[1].head, "f = x^2");
        assert_eq!(rows[1].value, None, "the definition is the value");
        assert_round_trip(&mut wb, "function");
    }

    #[test]
    fn unusual_number_texts_are_read_back_bit_for_bit() {
        let tiny = format!("0.{}5", "0".repeat(323));
        let mut wb = Workbench::default();
        wb.run_line(&format!("P = (-0, {tiny})")).unwrap();
        wb.run_line("Q = (1000000000000000000000, -0.0000001)")
            .unwrap();
        let c = wb.construction();
        let point = |l: &str| match c.value(c.id(l).unwrap()) {
            Value::Point { x, y } => (x.to_bits(), y.to_bits()),
            v => panic!("{v:?}"),
        };
        assert_eq!(point("P"), ((-0.0f64).to_bits(), 5e-324f64.to_bits()));
        assert_eq!(point("Q"), (1e21f64.to_bits(), (-1e-7f64).to_bits()));
        let p = wb.construction().id("P").unwrap();
        assert!(wb.move_point(p, 5e-324, -0.0));
        assert_round_trip(&mut wb, "unusual numbers");
    }

    #[test]
    fn a_snapshot_starts_with_its_version_and_a_newer_one_is_refused() {
        let wb = Workbench::from_script("A = (0, 0)\n").unwrap();
        let text = wb.snapshot_text();
        assert!(
            text.starts_with("# geokernel snapshot 1\nA = (0, 0)\n"),
            "{text}"
        );
        let mut other = Workbench::from_script("B = (1, 1)\n").unwrap();
        let err = other
            .restore_text("# geokernel snapshot 2\nA = (0, 0)\n")
            .unwrap_err();
        assert!(err.contains('2'), "{err}");
        assert!(
            other.construction().id("B").is_some(),
            "the document is unchanged"
        );
    }

    #[test]
    fn a_restore_keeps_the_lines_that_load_and_tells_about_the_rest() {
        let mut wb = Workbench::default();
        let rejected = wb
            .restore_text(
                "# geokernel snapshot 1\nA = (0, 0)\nQ = Nope(A)\nR = Midpoint(Q, A)\n\
                 SetVisibleInView(R, 1, false)\nB = (1, 1)\nSetVisibleInView(B, 1, false)\n",
            )
            .unwrap();
        assert_eq!(rejected.len(), 3);
        let c = wb.construction();
        assert!(c.id("A").is_some() && c.id("Q").is_none());
        assert!(!wb.is_visible(c.id("B").unwrap()));
        assert_eq!(
            wb.notice.as_deref(),
            Some(
                "Pominięte linie zapisu: 1 (nie dały się wczytać), zależne od nich: 2. \
                 linia 3: Q = Nope(A); linia 4: R = Midpoint(Q, A); \
                 linia 5: SetVisibleInView(R, 1, false)"
            )
        );
        // A user-opened file with the same lines fails at the first bad one.
        let err = wb
            .load_bytes(b"A = (0, 0)\nQ = Nope(A)\n", "x.geo")
            .unwrap_err();
        assert!(err.starts_with("x.geo: line 2:"), "{err}");
    }

    /// The snapshot of `lines` run one by one, with the line that starts
    /// with `refused` replaced by one the kernel refuses (the same label).
    fn snapshot_with_a_refused_line(lines: &[&str], refused: &str) -> String {
        let mut wb = Workbench::default();
        for line in lines {
            wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        let text = wb.snapshot_text();
        let mut found = false;
        let out: Vec<String> = text
            .lines()
            .map(|l| match l.strip_prefix(refused) {
                Some(_) if !found => {
                    found = true;
                    format!("{refused}Nope(A)")
                }
                _ => l.to_owned(),
            })
            .collect();
        assert!(found, "no line starts with {refused}:\n{text}");
        out.join("\n")
    }

    fn rejected_lines(rejected: &[Rejected]) -> Vec<(String, bool)> {
        rejected
            .iter()
            .map(|r| (r.text.clone(), r.dependent))
            .collect()
    }

    #[test]
    fn a_line_that_makes_other_labels_than_saved_is_left_out_with_what_uses_it() {
        // In the session `a` was a segment, so the polygon named its first
        // side `a_1`. Restored with `a` refused, the polygon would take `a`
        // for that side and the directive would hide the wrong object.
        let text = snapshot_with_a_refused_line(
            &[
                "A = (0, 0)",
                "B = (1, 0)",
                "C = (0, 1)",
                "a = Segment(B, C)",
                "p = Polygon(A, B, C)",
                "n = Length(a_1)",
            ],
            "a = ",
        );
        let text =
            format!("{text}\nSetVisibleInView(a, 1, false)\nSetVisibleInView(A, 1, false)\n");
        assert!(
            text.contains("p = Polygon(A, B, C) # labels: p, c, a_1, b"),
            "{text}"
        );
        let mut wb = Workbench::default();
        let rejected = wb.restore_text(&text).unwrap();
        let polygon = text.lines().find(|l| l.starts_with("p = ")).unwrap();
        let polygon = polygon.split(" #").next().unwrap();
        assert_eq!(
            rejected_lines(&rejected),
            [
                ("a = Nope(A)".to_owned(), false),
                (polygon.to_owned(), false),
                ("n = Length(a_1)".to_owned(), true),
                ("SetVisibleInView(a, 1, false)".to_owned(), true),
            ]
        );
        assert!(rejected[1].reason.contains("a_1"), "{}", rejected[1].reason);
        let c = wb.construction();
        let labels: Vec<&str> = c.ids().map(|id| c.label(id)).collect();
        assert_eq!(labels, ["A", "B", "C"], "nothing of the polygon stays");
        assert!(!wb.is_visible(c.id("A").unwrap()));
        // A label list is checked wherever it comes; without the header
        // and the lists the text is a plain script: the polygon takes `a`.
        let plain = text.split_once('\n').unwrap().1;
        let mut wb = Workbench::default();
        assert_eq!(wb.restore_text(plain).unwrap().len(), 4);
        let bare: String = plain
            .lines()
            .map(|l| format!("{}\n", l.split(" #").next().unwrap()))
            .collect();
        let rejected = wb.restore_text(&bare).unwrap();
        assert_eq!(rejected[0].text, "a = Nope(A)");
        let c = wb.construction();
        assert_eq!(c.kind(c.id("a").unwrap()), Kind::Segment);
    }

    #[test]
    fn a_refused_line_in_a_chain_leaves_out_what_follows_from_it_only() {
        let lines = [
            "A = (0, 0)",
            "B = (2, 0)",
            "C = (0, 2)",
            "P = (5, 5)",
            "k = Circle(A, B)",
            "{t_{1}, t_{2}} = Tangent(P, k)",
            "q = Polygon(A, B, C)",
            "g = Line(A, C)",
            "I = Intersect(t_{1}, k)",
            "J = Intersect(t_{2}, g)",
            "r = Polygon(P, I, C)",
            "Midpoint(B, C)",
        ];
        let text = snapshot_with_a_refused_line(&lines, "k = ");
        let mut wb = Workbench::default();
        let rejected = wb.restore_text(&text).unwrap();
        let texts: Vec<&str> = rejected.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts.len(), 5, "{texts:?}");
        assert_eq!(texts[0], "k = Nope(A)");
        assert!(texts[1].starts_with("{t_{1}, t_{2}} = Tangent"));
        assert!(texts[2].starts_with("I = ") && texts[3].starts_with("J = "));
        assert!(texts[4].starts_with("r = Polygon(P, I, C)"));
        assert!(rejected[1..].iter().all(|r| r.dependent));
        // What does not follow from `k` stays, with the labels it had.
        let mut full = Workbench::default();
        for line in lines {
            full.run_line(line).unwrap();
        }
        let (c, f) = (wb.construction(), full.construction());
        let left_out = ["k", "t_{1}", "t_{2}", "I", "J", "r"];
        let kept: Vec<&str> = f
            .ids()
            .map(|id| f.label(id))
            .filter(|l| {
                !left_out.contains(l)
                    && !full
                        .log
                        .multi_output()
                        .any(|g| g[0] == "r" && g.iter().any(|x| x == l))
            })
            .collect();
        let restored: Vec<&str> = c.ids().map(|id| c.label(id)).collect();
        assert_eq!(restored, kept, "{text}");
        for &label in &restored {
            assert_eq!(
                c.value(c.id(label).unwrap()),
                f.value(f.id(label).unwrap()),
                "{label}"
            );
        }
    }

    #[test]
    fn the_header_may_follow_a_byte_order_mark_and_blank_lines() {
        let body = "A = (0, 0)\nB = (1, 1)\n";
        let mut wb = Workbench::default();
        // No header: a plain script, read without the label checks.
        assert!(wb.restore_text(body).unwrap().is_empty());
        assert_eq!(wb.construction().len(), 2);
        for text in [
            format!("# geokernel snapshot 2\n{body}"),
            format!("\u{feff}# geokernel snapshot 2\n{body}"),
            format!("\u{feff}\n  \n# geokernel snapshot 2\n{body}"),
            format!("# geokernel snapshot 0\n{body}"),
            format!("# geokernel snapshot\n{body}"),
        ] {
            let mut other = Workbench::from_script("Q = (5, 5)\n").unwrap();
            let err = other.restore_text(&text).unwrap_err();
            assert!(err.starts_with("Nieznana wersja zapisu"), "{err}");
            assert!(other.construction().id("Q").is_some(), "unchanged");
        }
        let text = "\u{feff}\n# geokernel snapshot 1\nA = (0, 0)\nb = Nope(A)\n";
        let rejected = wb.restore_text(text).unwrap();
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0].line, 4, "lines count from the top of the text");
        // A script the user opens may start with a byte order mark too.
        wb.load_bytes("\u{feff}A = (1, 2)\n".as_bytes(), "bom.geo")
            .unwrap();
        assert_eq!(wb.construction().len(), 1);
    }

    #[test]
    fn the_notice_quotes_the_first_left_out_lines_and_counts_the_rest() {
        let mut wb = Workbench::default();
        let text = "# geokernel snapshot 1\nA = (0, 0)\nP = Nope(A)\nQ = Nope(A)\n\
                    R = Nope(A)\nS = Nope(A)\nT = Midpoint(S, A)\n";
        let rejected = wb.restore_text(text).unwrap();
        assert_eq!(rejected.len(), 5);
        assert_eq!(
            wb.notice.as_deref(),
            Some(
                "Pominięte linie zapisu: 4 (nie dały się wczytać), zależne od nich: 1. \
                 linia 3: P = Nope(A); linia 4: Q = Nope(A); linia 5: R = Nope(A) i 2 więcej"
            )
        );
    }

    #[test]
    fn the_directive_names_name_no_object() {
        for line in [
            "SetCoords = (1, 2)",
            "SetValue: 3",
            "{SetVisibleInView, B} = Intersect(f, g)",
            "SetValue(x) = x^2",
            "f = SetCoords(A, 1, 2)",
        ] {
            let mut wb = Workbench::from_script("A = (0, 0)\n").unwrap();
            let err = wb.run_line(line).unwrap_err();
            assert!(err.contains("file directive"), "{line}: {err}");
            assert_eq!(wb.construction().len(), 1, "{line}");
            // An opened file names the line.
            let src = format!("A = (0, 0)\n{line}\n");
            let err = wb.load_bytes(src.as_bytes(), "x.geo").unwrap_err();
            assert!(err.starts_with("x.geo: line 2: "), "{line}: {err}");
            assert!(err.contains("file directive"), "{line}: {err}");
        }
        // Typed in the input bar, the line is the scripting command: it
        // moves the point as one undo step.
        let mut wb = Workbench::from_script("A = (0, 0)\n").unwrap();
        wb.run_line("SetCoords(A, 1, 2)").unwrap();
        let a = wb.construction().id("A").unwrap();
        assert_eq!(wb.construction().value(a), Value::Point { x: 1.0, y: 2.0 });
        assert!(wb.undo());
        assert_eq!(wb.construction().value(a), Value::Point { x: 0.0, y: 0.0 });
        let err = wb.run_line("SetValue = 3").unwrap_err();
        assert!(
            crate::errors::polish(&err).contains("nie może być nazwą obiektu"),
            "{err}"
        );
    }

    #[test]
    fn load_bytes_tells_a_script_from_a_saved_construction() {
        let mut wb = Workbench::default();
        wb.load_bytes(b"A = (1, 2)\nB = (3, 4)\n", "x.xml").unwrap();
        assert_eq!(wb.construction().len(), 2);
        let xml = "<geogebra><construction>\
            <element type=\"point\" label=\"A\"><show object=\"false\"/><coords x=\"1\" y=\"2\" z=\"1\"/></element>\
            <element type=\"point\" label=\"B\"><show object=\"true\"/><coords x=\"3\" y=\"4\" z=\"1\"/></element>\
            <element type=\"text\" label=\"T\"/>\
            </construction></geogebra>";
        wb.load_bytes(xml.as_bytes(), "saved.dat").unwrap();
        let c = wb.construction();
        let (a, b) = (c.id("A").unwrap(), c.id("B").unwrap());
        assert!(!wb.is_visible(a) && wb.is_visible(b));
        assert!(wb
            .notice
            .as_deref()
            .unwrap()
            .starts_with("Pominięte obiekty: 1"));
        // Hidden imported objects survive the text round trip.
        assert_round_trip(&mut wb, "imported");
        // Damaged contents leave the document alone and name the file.
        let err = wb.load_bytes(b"<geogebra>", "a.ggb").unwrap_err();
        assert!(err.starts_with("a.ggb: "), "{err}");
        let err = wb.load_bytes(&[b'A', 0xff, b'\n'], "b.geo").unwrap_err();
        assert!(err.starts_with("b.geo: "), "{err}");
        let err = wb
            .load_bytes(b"A = (1, 2)\nQ = Nope(A)\n", "c.geo")
            .unwrap_err();
        assert!(err.starts_with("c.geo: line 2:"), "{err}");
        assert_eq!(wb.construction().len(), 2);
    }

    #[test]
    fn imported_path_coordinates_and_angle_styles_survive_a_workbench_snapshot() {
        let cases = [
            include_bytes!("../../../../golden/ggb/saved/saved-paths-001.xml").as_slice(),
            include_bytes!("../../../../golden/ggb/saved/saved-review-001.xml").as_slice(),
        ];
        for xml in cases {
            let mut wb = Workbench::default();
            wb.load_bytes(xml, "construction.xml").unwrap();
            assert!(!wb
                .notice
                .as_deref()
                .unwrap_or_default()
                .starts_with("Wartości różne od zapisanych w pliku"));
            let c = wb.construction();
            if let Some(angle) = c.id("reflex") {
                assert_eq!(
                    c.angle_style(angle),
                    Some(geo_kernel::kernel::angle::AngleStyle::Reflex)
                );
                assert_eq!(wb.log.rhs_of("A"), Some("(sqrt(2), 1)"));
            } else {
                assert!(c.path_state(c.id("F").unwrap()).is_some());
            }
            assert_round_trip(&mut wb, "imported construction");
        }
    }

    #[test]
    fn latex_text_keeps_source_face_and_placement_after_save_and_load() {
        use geo_kernel::kernel::text::TextPosition;
        use geo_kernel::script::text::literal;

        let latex = "\\begin{bmatrix}a&\\sqrt[3]{b}\\\\c&\\frac{1}{2}\\end{bmatrix}\n\\text{units}";
        let source = format!(
            "t = {}\n$textProperties(t, true, 1.5, 6, -, -, screen, 25, 80)\n",
            literal(latex),
        );
        let mut wb = Workbench::from_script(&source).unwrap();
        assert_round_trip(&mut wb, "LaTeX text");
        let snapshot = wb.snapshot_text();
        let mut back = Workbench::default();
        back.load_bytes(snapshot.as_bytes(), "formula.geo").unwrap();
        let c = back.construction();
        let id = c.id("t").unwrap();
        assert_eq!(c.text(id), Some(latex));
        let style = c.text_presentation(id).unwrap();
        assert!(style.latex && style.bold && style.italic);
        assert_eq!(style.size, 1.5);
        assert_eq!(style.position, TextPosition::Screen { x: 25.0, y: 80.0 });
    }

    #[test]
    fn saved_texts_have_free_and_dependent_rows_and_follow_edits() {
        use geo_kernel::kernel::text::TextPosition;

        let mut wb = Workbench::default();
        let mut reference = Workbench::default();
        for (w, bytes) in [
            (
                &mut wb,
                include_bytes!("../../../../golden/ggb/saved/saved-texts-001.ggb").as_slice(),
            ),
            (
                &mut reference,
                include_bytes!("../../../../golden/ggb/saved/saved-texts-002.ggb").as_slice(),
            ),
        ] {
            w.load_bytes(bytes, "text.ggb").unwrap();
            w.set_option(crate::options::Opt::AlgebraStyle, "3")
                .unwrap();
            let hidden = w.construction().id("hiddenText").unwrap();
            assert!(!w.is_visible(hidden));
            let rows = w.rows();
            assert!(rows.iter().find(|r| r.label == "marker").unwrap().free);
            assert!(!rows.iter().find(|r| r.label == "readout").unwrap().free);
        }
        let p = wb.construction().id("P").unwrap();
        let a = wb.construction().id("a").unwrap();
        let c = reference.construction();
        let Value::Point { x, y } = c.value(c.id("P").unwrap()) else {
            panic!("expected a point");
        };
        let Value::Number(n) = c.value(c.id("a").unwrap()) else {
            panic!("expected a number");
        };
        let readout = |w: &mut Workbench| {
            w.rows()
                .iter()
                .find(|r| r.label == "readout")
                .unwrap()
                .value
                .clone()
        };
        let before = readout(&mut wb);
        assert!(wb.move_point(p, x, y));
        assert!(wb.set_number(a, n));
        assert_ne!(readout(&mut wb), before);
        assert_eq!(readout(&mut wb), readout(&mut reference));
        assert_round_trip(&mut wb, "saved texts");

        let Value::Point { x, y } = wb.construction().value(p) else {
            panic!("expected the point after the round trip move");
        };
        assert!(wb.delete(p));
        let c = wb.construction();
        assert!(c.id("readout").is_none());
        assert_eq!(
            c.text_position(c.id("marker").unwrap()),
            Some(TextPosition::World { x, y })
        );
        assert!(wb.undo());
        let c = wb.construction();
        assert_eq!(
            c.text_position(c.id("marker").unwrap()),
            Some(TextPosition::Point(c.id("P").unwrap()))
        );
    }

    #[test]
    fn a_saved_value_mismatch_is_named_first_in_the_file_notice() {
        let mut wb = Workbench::default();
        // P_{2} is the tangent duplicate of P_{1} at (3, 4); move its saved
        // point away so that the reloaded value differs from it.
        let xml = include_str!("../../../../golden/ggb/saved/saved-doubletangent-001.xml");
        let saved = r#"<coords x="3" y="4" z="1"/>"#;
        let at = xml.rfind(saved).unwrap();
        let xml = format!(
            "{}{}{}",
            &xml[..at],
            r#"<coords x="9" y="9" z="1"/>"#,
            &xml[at + saved.len()..]
        );
        wb.load_bytes(xml.as_bytes(), "construction.xml").unwrap();
        assert!(wb
            .notice
            .as_deref()
            .unwrap()
            .starts_with("Wartości różne od zapisanych w pliku: 1 (P_{2})"));
        assert!(wb.construction().id("P_{2}").is_some());
    }

    #[test]
    fn the_notice_counts_skipped_dependents_mismatches_and_notes() {
        use geo_import::{Imported, Mismatch, Skipped};
        let skipped = |label: &str, reason: &str| Skipped {
            label: label.into(),
            kind: "Ray".into(),
            reason: reason.into(),
        };
        let none = Imported::default();
        assert_eq!(import_notice(&none), None);
        let imported = Imported {
            script: vec!["A = (0, 0)".into(); 7],
            skipped: vec![
                skipped("a", "an expression"),
                skipped("b", "depends on the skipped object `a`"),
                skipped("c", "depends on the skipped object `a`"),
            ],
            mismatched: vec![Mismatch {
                label: "d".into(),
                saved: String::new(),
                computed: String::new(),
            }],
            notes: vec!["continuity".into()],
            ..Imported::default()
        };
        assert_eq!(
            import_notice(&imported).unwrap(),
            "Wartości różne od zapisanych w pliku: 1 (d), Pominięte obiekty: 1 (jądro ich nie obsługuje), \
             zależne od nich: 2, wczytane linie: 7. Uwagi: continuity"
        );
    }
}

#[cfg(test)]
mod presentation_tests {
    use super::*;

    fn xml(bytes: &[u8]) -> String {
        geo_import::archive::extract_xml(bytes)
            .unwrap()
            .into_owned()
    }

    #[test]
    fn saved_presentation_without_live_fields_survives_a_snapshot() {
        let cases = [
            include_bytes!("../../../../golden/ggb/saved/saved-styles-001.xml").as_slice(),
            include_bytes!("../../../../golden/ggb/saved/saved-styles-007.xml").as_slice(),
            include_bytes!("../../../../golden/ggb/saved/saved-element-properties-001.xml")
                .as_slice(),
            include_bytes!("../../../../golden/ggb/saved/saved-element-properties-002.xml")
                .as_slice(),
            include_bytes!("../../../../golden/ggb/saved/saved-element-properties-003.xml")
                .as_slice(),
            include_bytes!("../../../../golden/ggb/saved/saved-element-properties-004.xml")
                .as_slice(),
            include_bytes!("../../../../golden/ggb/saved/saved-element-properties-005.xml")
                .as_slice(),
            include_bytes!("../../../../golden/ggb/saved/saved-element-properties-extra-001.xml")
                .as_slice(),
        ];
        let tags = [
            "<trace ",
            "<bgColor ",
            "<font ",
            "<textAlign ",
            "<dimensions ",
            "<fixedSize ",
            "<ordering ",
            "<tableview column",
            "<animation ",
            "<algebra ",
            "<keepTypeOnTransform ",
            "<isMask ",
            "<parentLabel ",
            "<listType ",
            "<selectedIndex ",
            "<comboBox ",
            "<tempUserInput ",
            "<symbolic ",
            "<slopeTriangleSize ",
            "<showOnAxis ",
            "<eigenvectors ",
            "<levelOfDetailQuality ",
            "<tag ",
        ];
        let mut seen = vec![0; tags.len()];
        for source in cases {
            let mut wb = Workbench::default();
            wb.load_bytes(source, "construction.xml").unwrap();
            let direct = xml(&wb.export_ggb(None).unwrap());
            let mut back = Workbench::default();
            assert!(back.restore_text(&wb.snapshot_text()).unwrap().is_empty());
            let restored = xml(&back.export_ggb(None).unwrap());
            for (tag, seen) in tags.iter().zip(&mut seen) {
                // only the objects; view settings are not journaled
                let lines = |x: &str| -> Vec<String> {
                    let objects = x.split_once("<construction").map_or(x, |(_, rest)| rest);
                    objects
                        .lines()
                        .filter(|l| l.contains(tag))
                        // a slider journals the default speed
                        .map(|l| l.trim().replace(" speed=\"1\"", ""))
                        .collect()
                };
                let expected = lines(&direct);
                *seen += expected.len();
                assert_eq!(lines(&restored), expected, "{tag}");
            }
            // Loading is no change, and the journal reads back the same.
            assert_eq!(back.snapshot_text(), wb.snapshot_text());
        }
        for (tag, seen) in tags.iter().zip(seen) {
            assert!(seen > 0, "no fixture has {tag}");
        }
    }

    #[test]
    fn a_huge_saved_tag_does_not_lose_the_rest_of_the_presentation() {
        let typed = "1".repeat(40_000);
        let file = format!(
            r#"<geogebra format="5.0"><construction>
<expression label="a" exp="1"/>
<element type="numeric" label="a"><value val="1"/></element>
<element type="textfield" label="field">
  <linkedGeo exp="a"/><tempUserInput display="{typed}" eval="{typed}"/>
  <trace val="true"/><ordering val="3.5"/>
</element>
</construction></geogebra>"#
        );
        let mut wb = Workbench::default();
        wb.load_bytes(file.as_bytes(), "construction.xml").unwrap();
        let mut back = Workbench::default();
        assert!(back.restore_text(&wb.snapshot_text()).unwrap().is_empty());
        let id = back.construction.id("field").unwrap();
        let kept = back.construction.appearance(id);
        assert_eq!(kept.ordering, Some(3.5));
        assert!(kept.saved_tags.is_none());
    }

    /// An input box with a font and an alignment the file saved.
    fn styled_field() -> Workbench {
        let file = r#"<geogebra format="5.0"><construction>
<expression label="a" exp="1"/>
<element type="numeric" label="a"><value val="1"/></element>
<command name="InputBox"><input a0="a"/><output a0="field"/></command>
<element type="textfield" label="field">
  <show object="true" label="true"/><length val="10"/>
  <font serif="false" sizeM="1.5" size="6" style="0"/><textAlign val="center"/>
</element>
</construction></geogebra>"#;
        let mut wb = Workbench::default();
        wb.load_bytes(file.as_bytes(), "construction.xml").unwrap();
        wb
    }

    /// The document itself, reopened from its snapshot, where the file's
    /// tags are the ones the snapshot kept.
    fn and_reopened(wb: Workbench) -> [Workbench; 2] {
        let mut back = Workbench::default();
        assert!(back.restore_text(&wb.snapshot_text()).unwrap().is_empty());
        [wb, back]
    }

    fn edit(wb: &mut Workbench, field: crate::properties::Field, value: &str) {
        wb.edit_property(&["field".to_owned()], field, value, None)
            .unwrap();
    }

    /// The `<tag` lines the archive writes for the input box.
    fn field_tags(wb: &Workbench, tag: &str) -> Vec<String> {
        let saved = xml(&wb.export_ggb(None).unwrap());
        let (_, field) = saved.split_once(r#"label="field""#).unwrap();
        let field = field.split("</element>").next().unwrap();
        field
            .lines()
            .filter(|line| line.contains(&format!("<{tag} ")))
            .map(|line| line.trim().to_owned())
            .collect()
    }

    /// The tags of an object at the limit of an appearance record give way
    /// to an edit, as they do when a file is loaded.
    #[test]
    fn an_edit_of_a_record_at_its_limit_leaves_the_kept_tags_out() {
        use crate::properties::Field::{TextAlign, TextSize};
        use geo_kernel::script::saved::Property;
        let load = |typed: usize| {
            let typed = "1".repeat(typed);
            let file = format!(
                r#"<geogebra format="5.0"><construction>
<expression label="a" exp="1"/>
<element type="numeric" label="a"><value val="1"/></element>
<command name="InputBox"><input a0="a"/><output a0="field"/></command>
<element type="textfield" label="field">
  <length val="10"/><tempUserInput display="{typed}" eval="{typed}"/><trace val="true"/>
</element>
</construction></geogebra>"#
            );
            let mut wb = Workbench::default();
            wb.load_bytes(file.as_bytes(), "construction.xml").unwrap();
            let id = wb.construction.id("field").unwrap();
            let style = wb.construction.appearance(id).clone();
            let line = Property::Appearance {
                label: "field".to_owned(),
                style: Box::new(style),
            };
            (wb, line.to_string().len())
        };
        let (_, short) = load(1000);
        let (_, long) = load(2000);
        let typed = 1000 + (APPEARANCE_LIMIT - 4 - short) * 1000 / (long - short);
        let (mut wb, length) = load(typed);
        assert!(
            (APPEARANCE_LIMIT - 8..=APPEARANCE_LIMIT).contains(&length),
            "{length}"
        );
        let id = wb.construction.id("field").unwrap();
        assert!(wb.construction.appearance(id).saved_tags.is_some());
        edit(&mut wb, TextAlign, "2");
        edit(&mut wb, TextSize, "200");
        assert!(wb.construction.appearance(id).saved_tags.is_none());
        // the session still writes the file's tags
        assert_eq!(field_tags(&wb, "tempUserInput").len(), 1);
        let mut back = Workbench::default();
        assert!(back.restore_text(&wb.snapshot_text()).unwrap().is_empty());
        let id = back.construction.id("field").unwrap();
        assert_eq!(back.property_value(id, TextAlign), "2");
        assert_eq!(back.property_value(id, TextSize), "200");
        assert_eq!(back.construction.appearance(id).trace, Some(true));
    }

    #[test]
    fn an_edited_file_tag_is_written_once() {
        use crate::properties::Field::TextAlign;
        let mut edited = styled_field();
        edit(&mut edited, TextAlign, "2");
        for wb in [styled_field(), edited].into_iter().flat_map(and_reopened) {
            assert_eq!(field_tags(&wb, "textAlign").len(), 1);
            assert_eq!(field_tags(&wb, "font").len(), 1);
        }
        // an edit made after the snapshot reopened
        let [_, mut back] = and_reopened(styled_field());
        edit(&mut back, TextAlign, "2");
        assert_eq!(
            field_tags(&back, "textAlign"),
            [r#"<textAlign val="right"/>"#]
        );
    }

    #[test]
    fn an_edit_wins_over_the_tag_the_file_saved() {
        use crate::properties::Field::{TextAlign, TextSize};
        let mut wb = styled_field();
        let id = wb.construction.id("field").unwrap();
        assert_eq!(wb.property_value(id, TextAlign), "1");
        assert_eq!(wb.property_value(id, TextSize), "150");
        edit(&mut wb, TextAlign, "2");
        edit(&mut wb, TextSize, "200");
        for wb in and_reopened(wb) {
            let id = wb.construction.id("field").unwrap();
            assert_eq!(wb.property_value(id, TextAlign), "2");
            assert_eq!(wb.property_value(id, TextSize), "200");
            assert_eq!(
                field_tags(&wb, "textAlign"),
                [r#"<textAlign val="right"/>"#]
            );
            let font = field_tags(&wb, "font");
            assert!(
                matches!(&font[..], [font] if font.contains(r#"sizeM="2""#)),
                "{font:?}"
            );
        }
    }

    #[test]
    fn a_tag_the_window_removes_leaves_the_file() {
        use crate::properties::Field::TextAlign;
        let mut wb = styled_field();
        // left is the default, which the reference leaves out
        edit(&mut wb, TextAlign, "0");
        for wb in and_reopened(wb) {
            let id = wb.construction.id("field").unwrap();
            assert_eq!(wb.property_value(id, TextAlign), "0");
            assert!(field_tags(&wb, "textAlign").is_empty());
            assert_eq!(field_tags(&wb, "font").len(), 1);
        }
        let [_, mut back] = and_reopened(styled_field());
        edit(&mut back, TextAlign, "0");
        assert!(field_tags(&back, "textAlign").is_empty());
    }

    #[test]
    fn a_saved_file_reopens_with_its_loaded_and_its_edited_tags() {
        use crate::properties::Field::{TextAlign, TextSize};
        let mut wb = styled_field();
        edit(&mut wb, TextAlign, "2");
        for saved in and_reopened(wb) {
            let mut reloaded = Workbench::default();
            reloaded
                .load_bytes(&saved.export_ggb(None).unwrap(), "saved.ggb")
                .unwrap();
            for wb in and_reopened(reloaded) {
                let id = wb.construction.id("field").unwrap();
                // the font as loaded, the alignment as edited
                assert_eq!(wb.property_value(id, TextSize), "150");
                assert_eq!(wb.property_value(id, TextAlign), "2");
                assert_eq!(
                    field_tags(&wb, "textAlign"),
                    [r#"<textAlign val="right"/>"#]
                );
                assert_eq!(
                    field_tags(&wb, "font"),
                    [r#"<font serif="false" sizeM="1.5" size="6" style="0"/>"#]
                );
            }
        }
    }
}
