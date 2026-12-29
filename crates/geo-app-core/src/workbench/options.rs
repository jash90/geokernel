//! The options of the document and of the program: how they change, how an
//! undo step brings them back, and what they change outside the drawing.

use super::*;
use crate::describe;
use crate::options::Opt;
use crate::properties::EditError;
use geo_import::options::{Options, Section};
use geo_kernel::kernel::control::NumberRounding;

/// Where the size of the eraser is read, the one of the program last.
const ERASER_TAGS: [(&str, &str); 2] = [("eraserSize", "val"), ("evSettings", "deleteToolSize")];

impl Workbench {
    /// The options of the document.
    pub fn options(&self) -> &Options {
        self.options_at()
    }

    /// The options of the program. No document keeps them.
    pub fn program_options(&self) -> &Options {
        &self.program
    }

    /// Where `option` is read: a document that brings an option of the
    /// program along decides it, as in the reference.
    pub fn options_for(&self, option: Opt) -> &Options {
        if option.is_of_program() && !option.is_set(self.options()) {
            &self.program
        } else {
            self.options()
        }
    }

    pub fn option_value(&self, option: Opt) -> String {
        option.value(self.options_for(option))
    }

    /// Changes one option. An option of the document is one undo step: the
    /// undo states hold the settings of the views and of the kernel.
    pub fn set_option(&mut self, option: Opt, raw: &str) -> Result<(), EditError> {
        if self.option_value(option) == raw.trim() {
            return Ok(());
        }
        if option.is_of_program() {
            let mut program = (*self.program).clone();
            if !option.set(&mut program, raw) {
                return Err(EditError::InvalidValue);
            }
            // what the document brought along no longer decides
            let mut options = self.options().clone();
            option.remove(&mut options);
            self.program = Arc::new(program);
            self.take_options_at(options);
            self.version += 1;
            return Ok(());
        }
        let mut options = self.options().clone();
        if !option.set(&mut options, raw) {
            return Err(EditError::InvalidValue);
        }
        if matches!(option, Opt::GridX | Opt::GridY) {
            let scales = self
                .camera
                .map_or([50.0; 2], |camera| [camera.xscale, camera.yscale]);
            crate::options::pair_grid_distances(&mut options, raw.trim().is_empty(), scales);
        }
        if self.tool_use.is_some() {
            self.cancel_tool_use();
        }
        // the labeling of new objects is no part of an undo state
        if option == Opt::Labeling || option == Opt::FontSize {
            self.take_options_at(options);
        } else {
            let mut before = self.state(self.copy(&self.log));
            before.cas_only = true;
            if matches!(option, Opt::XShow | Opt::YShow) {
                let axes = crate::options::Plane::of(&options)
                    .shown_axes()
                    .into_iter()
                    .any(|shown| shown);
                self.restore_decor(Some(crate::app::Decor {
                    axes,
                    ..self.decor()
                }));
            }
            self.take_options_at(options);
            self.record_undo(before);
            // `OptionsAdvancedD` calls no `setUnsaved` for the coordinates:
            // the document is marked when the options close.
            if option == Opt::Coordinates {
                self.undo.unstore_last();
            }
        }
        self.apply_options();
        // the options whose dialogs call `updateConstruction(false)`
        if matches!(
            option,
            Opt::Rounding
                | Opt::AngleUnit
                | Opt::Coordinates
                | Opt::Continuity
                | Opt::AlgebraStyle
                | Opt::SpreadsheetStyle
        ) {
            self.update_unsettled();
        }
        self.version += 1;
        Ok(())
    }

    pub(super) fn set_axes_options(&mut self, shown: bool) {
        let mut options = self.options().clone();
        let raw = if shown { "true" } else { "false" };
        Opt::XShow.set(&mut options, raw);
        Opt::YShow.set(&mut options, raw);
        self.take_options_at(options);
    }

    /// Changes an option of the document in the undo step of the last change.
    pub(crate) fn follow_option(&mut self, option: Opt, raw: &str) {
        let mut options = self.options().clone();
        if option.set(&mut options, raw) {
            self.take_options_at(options);
            self.apply_options();
            self.version += 1;
        }
    }

    /// Changes an option of the document inside the undo step of a script.
    pub(super) fn script_option(&mut self, option: Opt, raw: &str) {
        let mut options = (*self.options).clone();
        if self.option_value(option) == raw || !option.set(&mut options, raw) {
            return;
        }
        self.note_change();
        self.options = Arc::new(options);
        self.apply_options();
        self.version += 1;
    }

    /// Takes the options an undo state holds. Those that the states of the
    /// reference leave out stay as they are.
    pub(super) fn restore_options(&mut self, options: Arc<Options>) {
        if Arc::ptr_eq(&self.options, &options) || *self.options == *options {
            return;
        }
        let kept: Vec<_> = [Opt::Labeling, Opt::FontSize]
            .map(|option| (option, self.option_value(option)))
            .into();
        let mut options = (*options).clone();
        for (option, value) in kept {
            if option.value(&options) != value {
                option.set(&mut options, &value);
            }
        }
        for (tag, key) in ERASER_TAGS {
            let now = self.options.get(Section::View, tag, None, key);
            options.set(Section::View, tag, None, key, now.map(str::to_owned));
        }
        self.take_options(Arc::new(options));
        self.apply_options();
        self.version += 1;
    }

    /// Hands the options to the construction and the settings of the file,
    /// after a change and after the construction was made anew.
    pub(super) fn apply_options(&mut self) {
        let sheet = self
            .options
            .section(Section::Spreadsheet)
            .tag("layout", None);
        if self.file_spreadsheet_view.is_some() || sheet.is_some() {
            self.file_spreadsheet_view
                .get_or_insert_with(Default::default)
                .set_layout_options(sheet);
        }
        let kernel = |tag| self.options.get(Section::Kernel, tag, None, "val");
        let digits = |tag| kernel(tag)?.parse::<u32>().ok();
        let settings = &mut self.file_settings;
        settings.significant_figures = digits("significantfigures");
        settings.decimals = digits("decimals");
        settings.angle_unit = kernel("angleUnit").map(str::to_owned);
        settings.continuous = kernel("continuous") == Some("true");
        settings.gui_font_size = self
            .options
            .get(Section::Gui, "font", None, "size")
            .and_then(|size| size.parse().ok());
        self.row_order_at = None;
        self.view_ids = None;
        let format = self.number_format();
        // a script may have set it without an option
        if format.rounding != self.rows_format.rounding || format.rounding != Default::default() {
            self.construction.set_number_rounding(format.rounding);
        }
        self.construction
            .set_conic_intersections_continuous(self.file_settings.continuous);
        self.options.apply_path_parameters(&mut self.construction);
        self.options.apply_grid_spacing(&mut self.construction);
        // every row may read differently now
        if self.rows_format != format {
            self.rows_format = format;
            self.rows.clear();
            self.row_values.clear();
            self.rows_at = None;
        }
    }

    /// How numbers, angles and points are written.
    pub fn number_format(&self) -> describe::Format {
        let settings = &self.file_settings;
        describe::Format {
            rounding: match (settings.significant_figures, settings.decimals) {
                (Some(figures), _) => NumberRounding::SignificantFigures(figures),
                (None, Some(decimals)) => NumberRounding::Decimals(decimals),
                (None, None) => NumberRounding::default(),
            },
            angle_unit: Opt::AngleUnit.code(&self.options) as u8,
            coordinates: Opt::Coordinates.code(&self.options) as u8,
            algebra: Opt::AlgebraStyle.code(&self.options) as u8,
            right_angle: Opt::RightAngle.code(&self.options) as u8,
            font_size: Opt::FontSize.size(&self.options),
        }
    }

    /// The side of the square of the delete tool in pixels
    /// (`PenToolsSettings.getDeleteToolSize`), an option of the program. A
    /// document that brings it along decides it (`MyXMLHandler`).
    pub fn eraser_size(&self) -> f64 {
        let size = |options: &Options, (tag, key)| {
            let size = options.get(Section::View, tag, None, key)?;
            size.parse::<u16>().ok().filter(|&size| size > 0)
        };
        let [.., own] = ERASER_TAGS;
        ERASER_TAGS
            .into_iter()
            .find_map(|tag| size(self.options(), tag))
            .or_else(|| size(&self.program, own))
            .unwrap_or(crate::toolpress::ERASER_SIZE)
            .into()
    }

    /// Picks the size of that square in the style bar
    /// (`EuclidianStyleBarD.setDelSize`), which is no undo step.
    pub fn set_eraser_size(&mut self, size: u16) {
        let mut options = self.options().clone();
        for (tag, key) in ERASER_TAGS {
            options.set(Section::View, tag, None, key, None);
        }
        if options != *self.options() {
            self.take_options_at(options);
        }
        let [.., (tag, key)] = ERASER_TAGS;
        let program = Arc::make_mut(&mut self.program);
        program.set(Section::View, tag, None, key, Some(size.to_string()));
        self.version += 1;
    }

    /// The options and default styles a new document starts with and the
    /// options of the program (`GeoGebraPreferences`).
    pub fn set_preferences(&mut self, preferences: crate::preferences::Preferences) {
        self.program = Arc::new(preferences.program);
        self.preferred = Arc::new(preferences.document);
        self.window.preferred = preferences.window;
        self.preferred_toolbars = Arc::new(self.window.preferred.toolbars.clone());
        self.defaults = Arc::new(preferences.defaults);
        self.preferred_tools = Arc::new(preferences.tools);
        self.version += 1;
    }

    /// The preferences "Save settings" keeps: the options as they are now.
    pub fn preferences(&self) -> crate::preferences::Preferences {
        crate::preferences::Preferences {
            program: (*self.program).clone(),
            document: (*self.options).clone(),
            defaults: (*self.defaults).clone(),
            window: self.preferred_window(),
            tools: self.preferred_tools_file(),
        }
    }

    /// The `.ggt` file of all custom tools "Save settings" keeps
    /// (`AppD.getMacroFileAsByteArray`); empty without tools.
    fn preferred_tools_file(&self) -> Vec<u8> {
        let tools = self.custom_tools();
        if tools.is_empty() {
            return Vec::new();
        }
        geo_import::export::tools::ggt(tools).unwrap_or_default()
    }

    /// Gives an empty document the options new documents have.
    pub fn take_preferred_options(&mut self) {
        self.take_options(self.preferred.clone());
        self.take_preferred_window();
        self.take_preferred_panels();
        self.take_preferred_graphics();
        self.set_toolbars((*self.preferred_toolbars).clone());
        self.take_preferred_tools();
        self.apply_options();
        self.version += 1;
    }

    fn take_preferred_tools(&mut self) {
        // `loadXMLPreferences` adds the saved tools to the new window.
        if self.custom_tools().is_empty() && !self.preferred_tools.is_empty() {
            let tools = self.preferred_tools.clone();
            let _ = self.open_custom_tools(&tools);
        }
    }

    /// File > New clears the construction and reloads the saved settings
    /// (`AppD.fileNew`).
    pub fn new_document(&mut self) -> Result<(), String> {
        self.load_script("")?;
        if !self.ignores_layout() {
            self.take_preferred_panels();
        }
        self.take_preferred_tools();
        Ok(())
    }

    /// "Restore defaults": the document, the program and the default styles
    /// as the program has them.
    pub fn restore_options_to_factory(&mut self) {
        if self.tool_use.is_some() {
            self.cancel_tool_use();
        }
        let first = crate::views::ViewId::First;
        let axes = self.with_view(first, |wb| {
            if wb.decor().axes {
                crate::options::Plane::of(wb.options()).shown_axes()
            } else {
                [false; 2]
            }
        });
        let mut before = self.state(self.copy(&self.log));
        self.stamp_decor(&mut before);
        before.cas_only = !self.restore_sliders();
        let mut options = Options::default();
        for (option, shown) in [Opt::XShow, Opt::YShow].into_iter().zip(axes) {
            if !shown {
                option.set(&mut options, "false");
            }
        }
        self.take_options(Arc::new(options));
        for view in crate::views::ViewId::ALL {
            self.with_view(view, |wb| {
                wb.restore_decor(Some(crate::app::Decor {
                    axes: view != first || axes.into_iter().any(|shown| shown),
                    // `resetNoFire` hides the grid. The factory preferences
                    // show it again in the first view.
                    grid: view == first,
                }));
            });
        }
        self.program = Arc::default();
        self.preferred = Arc::default();
        self.preferred_toolbars = Arc::default();
        self.preferred_tools = Arc::default();
        self.set_toolbars(Default::default());
        self.defaults = Arc::default();
        self.restore_window();
        self.file_settings = geo_import::Settings {
            start_animation: self.file_settings.start_animation,
            ..Default::default()
        };
        // `Settings.resetSettings` drops the spreadsheet settings; the
        // construction defaults are made anew, not the view's camera.
        self.file_spreadsheet_view = None;
        self.record_undo(before);
        self.apply_options();
        self.version += 1;
    }
}
