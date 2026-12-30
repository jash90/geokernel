//! The document the window edits: construction, the script lines that built
//! it, selection, visibility, undo and the cached object list. No UI types.

#[cfg(test)]
use crate::describe;
use crate::history::History;
use crate::interact::TextMove;
use crate::labels::{equation_label, next_greek, next_label, next_numbered, polygon_label};
use crate::properties::Field;
use crate::scriptlog::{exec_definition, normalize, Log, Setting};
use crate::snap::check_decimal_fraction;
use crate::style::{ImportedStyles, Palette, Sides};
use crate::undo::{Redo, Undo};
use crate::view::Camera;
pub use cell_looks::{CellLook, LookSource};
pub use drag::{RubMode, Rubbed, PEN_SIZE};
pub use file::{import_notice, rejected_notice, SNAPSHOT_VERSION};
pub use geo_import::export::View as FileView;
use geo_kernel::algo::conic_parts::ConicPartDef;
use geo_kernel::algo::point::CoordMode;
use geo_kernel::algo::stroke::StrokeData;
use geo_kernel::kernel::text::{TextOverrides, TextPosition};
use geo_kernel::kernel::{ConicIntersectionOrder, Construction, Def, Id, Kind, Value};
use geo_kernel::script::saved::Property;
use geo_kernel::script::text::Properties as TextProperties;
use geo_kernel::script::{find_top_level, BoundaryOutputs, SlotChange, Unlabelled};
pub use sheet::{SheetChange, SheetLine};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

/// What the algebra list shows for one object.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: Id,
    pub label: String,
    pub kind: Kind,
    /// Free objects take one line: `A = (-5.64, 4.44)`.
    pub free: bool,
    /// First line: `A = (1, 2)` or `f = Line(A, B)`. A free number's head
    /// ends at the `=`; its value is edited in place.
    pub head: String,
    /// Second line of a dependent object, without the leading `=`.
    pub value: Option<String>,
    /// Typeset definition (functions) or value (matrices), when available.
    pub formula: Option<Box<str>>,
    pub free_number: Option<f64>,
    /// The free number is an angle: kept in radians, shown and set in
    /// degrees.
    pub angle: bool,
}

// Keep imported presentation shared across journal snapshots. Only an edit
// that removes an owner or an anchor needs a new copy of the map.
type FileObjectStyles = Arc<ImportedStyles>;
type ConicOrders = Option<Arc<[(String, ConicIntersectionOrder)]>>;

#[derive(Clone, Debug, Default)]
struct LabelPresentation {
    offsets: BTreeMap<String, (f64, f64)>,
    slider_animation: BTreeMap<String, geo_import::export::SliderAnimation>,
}

/// A drag in progress: all moves of it are one undo step.
struct Gesture {
    snapshot: Log,
    conic_order: ConicOrders,
    file_object_styles: FileObjectStyles,
    label_presentation: Arc<LabelPresentation>,
    committed: bool,
    /// What a drag with the mouse holds and has moved.
    drag: Option<drag::Drag>,
    /// The redo steps from before the first change.
    redo: Option<Redo<UndoState>>,
    /// The cuts of the copies of strokes, which no journal has.
    stroke_cuts: Vec<(String, StrokeData)>,
}

/// A construction tool in use: the state before its first pick
/// (`Kernel.storeStateForModeStarting`). The points it places stay in the
/// construction as pending points with no undo step of their own; the
/// completed use is one step (`storeUndoInfoAndStateForModeStarting`), and
/// a use that ends unfinished takes its points away again
/// (`restoreStateForModeStarting`).
struct ToolUse {
    snapshot: Log,
    conic_order: ConicOrders,
    file_object_styles: FileObjectStyles,
    label_presentation: Arc<LabelPresentation>,
    changed: bool,
}

/// One undo state: the journal, and with it the camera of the drawing
/// before the change — the reference app's undo state carries the view
/// settings next to the construction (`AppState`, spec F3), so undoing a
/// step also puts the view back. A `view_only` step changed no object:
/// the journal it holds is the document's very one and is not replayed.
#[derive(Clone, Debug)]
struct UndoState {
    log: Log,
    conic_order: ConicOrders,
    /// Free points whose saved coordinates are read against a moving circle.
    locus_points: Vec<geo_kernel::kernel::LocusReader>,
    /// Dependent numbers for which this undo file had a show tag,
    /// even though saving the resulting formula again would omit it.
    shown_formulas: Vec<String>,
    /// Where the animations stopped, which the journal does not have.
    stopped: geo_kernel::kernel::animation::StoppedValues,
    file_object_styles: FileObjectStyles,
    label_presentation: Arc<LabelPresentation>,
    cas: crate::cas::Table,
    cas_only: bool,
    camera: Option<Camera>,
    view_only: bool,
    /// The axes and the grid before the step, when a script changed them.
    decor: Option<crate::app::Decor>,
    /// The view the camera and the decor are of, and those of the other.
    view: crate::views::ViewId,
    other: (Option<Camera>, Option<crate::app::Decor>),
    options: Arc<geo_import::options::Options>,
    /// The default styles, held only by a step that replaced them (a
    /// template). A change in the options window is no undo step.
    defaults: Option<Arc<geo_import::defaults::Defaults>>,
    /// What a drag moved, when the step is one: undo and redo set these
    /// places on the document as it is and load nothing.
    drag: Option<Arc<drag::Drag>>,
    /// The first graphics window when the state was stored: the loci and the
    /// implicit curves of a file are read in the window it has.
    window: Option<[f64; 6]>,
}

/// Draws the icon of a tool as a PNG image.
pub type ToolPicture = fn(crate::toolbar::Item) -> Option<Vec<u8>>;
type ToolPictureRenderer = fn(crate::toolbar::Item, usize) -> Option<Vec<u8>>;

#[derive(Default)]
pub struct Workbench {
    construction: Construction,
    cas: crate::cas::Table,
    log: Log,
    /// The objects made in the first view since the document was opened or
    /// undone, whose list of views the reference has not made yet
    /// (`viewFlags` is null): putting them into a view or taking them out
    /// starts from no view (`GeoElement.setVisibility`).
    fresh_in_first_view: std::collections::BTreeSet<String>,
    /// Last values of point steps whose anonymous inputs were removed.
    detached_steps: BTreeMap<String, f64>,
    boundary_outputs: BoundaryOutputs,
    file_settings: geo_import::Settings,
    file_import_losses: (usize, usize),
    partial_source: Option<file::PartialSource>,
    /// The straight pieces of earlier freehand strokes that a later one can
    /// close into a polygon.
    freehand_edges: crate::tools::freehand::Edges,
    file_object_styles: FileObjectStyles,
    label_presentation: Arc<LabelPresentation>,
    file_view: Option<geo_import::export::View>,
    pub(crate) scale_limits: crate::view::ScaleLimits,
    file_cas_visible: Option<bool>,
    file_spreadsheet_view: Option<geo_import::SpreadsheetView>,
    protocol_settings: geo_import::protocol::ProtocolSettings,
    /// The options of the document outside its construction.
    options: Arc<geo_import::options::Options>,
    /// The options of the program, and those a new document starts with.
    program: Arc<geo_import::options::Options>,
    preferred: Arc<geo_import::options::Options>,
    /// What the window keeps beside the document.
    window: crate::window::Session,
    preferred_toolbars: Arc<geo_import::toolbar::Toolbars>,
    /// The custom tools a new document starts with: a `.ggt` file.
    preferred_tools: Arc<Vec<u8>>,
    /// Tool UIDs still used by algorithms of a removed tool.
    used_by_removed_tools: BTreeSet<u32>,
    /// How the algebra rows write their numbers.
    rows_format: crate::describe::Format,
    /// The rows the algebra view shows, when they are not all of them in
    /// the order of the construction, and what that was made from.
    row_order: Option<Vec<u32>>,
    row_order_at: Option<(usize, u64)>,
    styles_changed: u64,
    /// The default styles of new objects. They outlive the document, until
    /// a file brings its own.
    defaults: Arc<geo_import::defaults::Defaults>,
    /// The place in the turn of the colours of functions. It outlives the
    /// document and undo.
    auto_color: usize,
    auto_surface_color: usize,
    /// The sizes the default styles grow from with the font (Ctrl+1, 2, 3).
    default_sizes: fonts::DefaultSizes,
    /// New objects are black and not filled (Ctrl+3).
    black_white: bool,
    version: u64,
    /// Counts the changes that store no undo step but leave the document
    /// unsaved (`App.setUnsaved`).
    unsaved_marks: u64,
    /// Changes when a new document replaces the current one.
    pub(crate) document_generation: u64,
    /// Counts the times the construction was rebuilt or replaced. Object ids
    /// are only valid within one such period.
    rebuilds: u64,
    pub selected: Option<Id>,
    /// Draws the icon of a tool as a PNG image, where there is a window.
    pub tool_pictures: Option<ToolPicture>,
    tool_picture_renderer: Option<ToolPictureRenderer>,
    tool_pictures_hidpi: bool,
    /// The pictures of a view scripts asked for (`ExportImage`), for the
    /// window to draw.
    picture_requests: Vec<script::PictureRequest>,
    pub history: History,
    undo: Undo<UndoState>,
    /// The first graphics window at the last step, or as it was shown first.
    stored_window: Option<[f64; 6]>,
    /// A step reached again by undo or redo reads the same coordinates
    /// each time, even if the file read itself moved a point.
    restored_locus_points: Option<(u64, Vec<geo_kernel::kernel::LocusReader>)>,
    restored_formula_shows: Option<(u64, Vec<String>)>,
    gesture: Option<Gesture>,
    style_before: Option<UndoState>,
    show_hide: Option<show_hide::ShowHideUse>,
    /// The document before a change that stored no undo point (the
    /// selection the show/hide tool took over, `initNewMode`): the next
    /// step starts there, and undo and redo come back to it, as the
    /// reference's next checkpoint holds that change.
    unstored_before: Option<UndoState>,
    /// The newest undo step starts at `unstored_before`: when it is dropped
    /// again, that state goes back to wait for the next step.
    unstored_step: bool,
    /// The last change that [`Self::reporting_exceptions`] refused was an
    /// exception of a spline.
    update_failed: bool,
    tool_use: Option<ToolUse>,
    /// The frame positions in the last undo step, before playback
    /// changed them. Captured once per step, never once per frame.
    frame_origin: Option<(u64, geo_kernel::kernel::animation::StoppedValues)>,
    /// The journal before the rows that animation frames traced.
    trace_base: Option<Log>,
    /// The point or number moved last.
    trace_moved: Option<String>,
    /// The camera of the drawing, as the window last reported it for the
    /// undo steps (see `set_camera`).
    camera: Option<Camera>,
    /// The camera an undo or redo step restored, for the window to take
    /// over (see `take_restored_view`).
    restored_view: Option<Camera>,
    /// The axes and the grid of both views when the last undo state was
    /// stored or restored: every undo state carries them, as the
    /// reference's undo XML holds the view settings of its time.
    step_decor: Option<[(crate::views::ViewId, crate::app::Decor); 2]>,
    /// What scripts change of the view (see `script/view.rs`).
    script_view: script::view::ScriptView,
    /// The two graphics views and the panels (see `views.rs`).
    views: views::Views,
    /// A problem to tell the user (for example a failed rebuild).
    pub notice: Option<String>,
    /// `SetPerspective("customize:")` asked for the toolbar dialog.
    toolbar_dialog_asked: bool,
    /// The algebra rows, the values each was made from, and the state they
    /// were brought up to date with (see `rows.rs`).
    rows: Vec<Row>,
    row_values: Vec<rows::RowKey>,
    rows_at: Option<(u64, u64)>,
    rows_built: u64,
    rows_formatted: u64,
    /// The sides of the polygons, for the colours; made on first use after
    /// the objects changed (see `objects_changed`).
    sides: OnceLock<Sides>,
    /// Construction order after moving an element. Reset when objects or
    /// their places change, like the polygon sides above.
    protocol_ids: OnceLock<Vec<Id>>,
    /// The construction order that the algebra view was made with, after a
    /// move in the construction protocol that it was not told of. An object
    /// that is not here was added since.
    view_ids: Option<Vec<Id>>,
    /// Tests make every rebuild fail with this message while it is set.
    #[cfg(test)]
    pub fail_rebuilds: Option<String>,
    /// Tests make every replay run a journal whose last definition is
    /// broken (see `Log::broken`), so it fails inside `rebuild`.
    #[cfg(test)]
    pub break_replay: Option<bool>,
    /// Tests make every undo step a full copy of the journal, and every
    /// rebuild record its lines anew, as before the journal shared its
    /// storage, to compare the two.
    #[cfg(test)]
    pub(crate) unshared: bool,
    #[cfg(test)]
    conic_snapshots: std::cell::Cell<usize>,
    /// A change and everything it triggers are one undo step
    /// (`script::Workbench::begin_group`).
    in_script_group: bool,
    /// The scripts of the document (`script`).
    scripting: script::Scripting,
    /// The window does not show the algebra view (`defaults::labeling`).
    algebra_hidden: bool,
}

impl Workbench {
    pub fn from_script(src: &str) -> Result<Self, String> {
        let mut w = Workbench::default();
        w.load_script(src)?;
        Ok(w)
    }

    pub fn cas_rows(&self) -> &[std::sync::Arc<crate::cas::Entry>] {
        self.cas.rows()
    }

    /// Submits a CAS row at a zero-based index, including the next empty row.
    pub fn submit_cas(&mut self, index: usize, input: &str) -> bool {
        let mut before = self.state(self.copy(&self.log));
        before.cas_only = true;
        if !self.cas.submit(&self.construction, index, input) {
            return false;
        }
        self.record_undo(before);
        true
    }

    /// Deletes a CAS row and its dependents.
    pub fn delete_cas(&mut self, index: usize) -> bool {
        let mut before = self.state(self.copy(&self.log));
        before.cas_only = true;
        if !self.cas.delete(index) {
            return false;
        }
        self.record_undo(before);
        true
    }

    /// Whether the input bar runs `input` as a scripting command or as a
    /// construction only the application makes (a control, a free copy),
    /// rather than handing it to the kernel.
    pub fn is_app_line(input: &str) -> bool {
        script::typed_line(&normalize(input))
    }

    /// Supplies the desktop toolbar renderer and its display scaling.
    pub fn set_tool_picture_renderer(&mut self, renderer: ToolPictureRenderer, hidpi: bool) {
        self.tool_picture_renderer = Some(renderer);
        self.tool_pictures_hidpi = hidpi;
    }

    pub fn construction(&self) -> &Construction {
        &self.construction
    }

    pub fn set_locus_view(&mut self, view: crate::interact::ViewTransform) {
        let v = view.view();
        let changed = self.construction.set_locus_view(
            v.xmin,
            v.xmax,
            v.ymin,
            v.ymax,
            view.xscale(),
            view.yscale(),
        );
        if changed {
            self.grow_after_sampling_view();
        }
    }

    fn grow_after_sampling_view(&mut self) {
        let log = &mut self.log;
        if log.grow_after_sampling_view(&mut self.construction, &mut self.boundary_outputs) {
            self.objects_changed();
            self.version += 1;
        }
    }

    /// Publishes the current graphics view for the objects that read it
    /// (`Corner`, `AxisStepX`, `AxisStepY`), recomputing their dependents
    /// when the window or scale changed. Updating view readers bumps the version,
    /// so the algebra rows of the view-dependent objects (and of whatever
    /// reads them) are formatted anew on the next refresh, both after a
    /// pan or zoom and after a rebuild restored the view.
    pub fn set_view(&mut self, view: crate::interact::ViewTransform) {
        self.sync_density_plot_views();
        let v = view.view();
        let window = [v.xmin, v.xmax, v.ymin, v.ymax, view.xscale(), view.yscale()];
        self.stored_window.get_or_insert(window);
        if self
            .construction
            .set_view(v.xmin, v.xmax, v.ymin, v.ymax, view.xscale(), view.yscale())
        {
            self.settle_output_labels();
            self.version += 1;
        }
    }

    pub fn set_text_layout_font(&mut self, font: f32) {
        if self.construction.set_text_layout_font(font) {
            self.version += 1;
        }
    }

    pub fn set_window_size(&mut self, size: [u32; 2]) {
        if self.construction.set_window_size(size) {
            self.settle_output_labels();
            self.version += 1;
        }
    }

    /// Objects in the order of `getGeoSetConstructionOrder()`. A change to
    /// the construction protocol can move an object without changing its id,
    /// and a point that a root command got later stands beside the others
    /// once the construction was read again (`ids_in_construction_order`).
    pub fn object_ids(&self) -> impl Iterator<Item = Id> + '_ {
        let c = &self.construction;
        self.ids_in_construction_order().filter(move |&id| {
            !crate::scriptlog::is_internal(c, id)
                && !c.is_blank_cell(id)
                && !c.awaits_first_label(id)
        })
    }

    /// The colours of the objects. The sides of the polygons they need are
    /// made once after objects were added or the construction replaced,
    /// and are read only while the document is in the state they were made
    /// for (`rebuilds` and the number of objects), so a frame colours every
    /// object in linear time and never from a stale cache.
    pub fn palette(&self) -> Palette<'_> {
        let key = (self.rebuilds, self.construction.len());
        let sides = self
            .sides
            .get_or_init(|| Sides::of(&self.construction, key));
        Palette::new(&self.construction, sides, key).with_file_styles(&self.file_object_styles)
    }

    /// A copy of `log` for an undo step: shares its storage (see
    /// `scriptlog`), so it costs a pointer.
    fn copy(&self, log: &Log) -> Log {
        #[cfg(test)]
        if self.unshared {
            return log.deep_copy();
        }
        let mut copy = log.clone();
        if std::ptr::eq(log, &self.log) {
            self.record_points_left_behind(&mut copy);
        }
        copy
    }

    /// The undo state of a journal snapshot: the journal and the camera
    /// as it was when the change began.
    fn state(&self, log: Log) -> UndoState {
        let order = self.gesture.as_ref().map_or_else(
            || self.current_conic_order(),
            |gesture| gesture.conic_order.clone(),
        );
        self.state_with_conic_order(log, order)
    }

    fn state_with_conic_order(&self, log: Log, conic_order: ConicOrders) -> UndoState {
        UndoState {
            window: self.stored_window,
            log,
            conic_order,
            locus_points: self
                .restored_locus_points
                .as_ref()
                .filter(|(position, _)| *position == self.undo.position())
                .map_or_else(
                    || self.construction.locus_reader_positions(|_| None),
                    |(_, points)| points.clone(),
                ),
            shown_formulas: self
                .restored_formula_shows
                .as_ref()
                .filter(|(position, _)| *position == self.undo.position())
                .map_or_else(Vec::new, |(_, names)| names.clone()),
            stopped: self
                .frame_origin
                .as_ref()
                .filter(|(at, _)| *at == self.undo.position())
                .map_or_else(
                    || self.construction.animation_undo_values(),
                    |(_, values)| values.clone(),
                ),
            file_object_styles: self.file_object_styles.clone(),
            label_presentation: self.label_presentation.clone(),
            cas: self.cas.clone(),
            cas_only: false,
            camera: self.camera,
            view_only: false,
            decor: None,
            view: self.view_at(),
            other: (self.other_camera(), None),
            options: self.options.clone(),
            defaults: None,
            drag: None,
        }
    }

    fn current_conic_order(&self) -> ConicOrders {
        #[cfg(test)]
        self.conic_snapshots.set(self.conic_snapshots.get() + 1);
        let order = self.construction.conic_intersection_order();
        // Steps that move no pair hold one copy.
        let last = self.undo.last().and_then(|step| step.conic_order.as_ref());
        let same = |last: &&Arc<[(String, ConicIntersectionOrder)]>| {
            let last = last.iter().map(|(label, order)| (&**label, *order));
            last.eq(order.iter().copied())
        };
        if let Some(last) = last.filter(same) {
            return Some(last.clone());
        }
        let owned = order
            .iter()
            .map(|&(label, order)| (label.to_owned(), order));
        (!order.is_empty()).then(|| owned.collect())
    }

    fn before_geometry_change(&self) -> ConicOrders {
        if self.gesture.is_some() || self.in_script_group {
            None
        } else {
            self.current_conic_order()
        }
    }

    fn note_geometry_change(&mut self, order: ConicOrders) -> Option<script::Group> {
        let group = self
            .begin_event_group_with(|w| w.state_with_conic_order(w.copy(&w.log), order.clone()));
        self.note_change_with(|w| w.state_with_conic_order(w.copy(&w.log), order));
        group
    }

    /// `log` replayed (see `Log::rebuild`).
    fn replay(&self, log: &Log) -> Result<(Construction, Log), String> {
        #[cfg(test)]
        if self.break_replay.is_some() || self.unshared {
            let log = match self.break_replay {
                Some(wrong_label) => log.broken(wrong_label),
                None => log.clone(),
            };
            return if self.unshared {
                log.rebuild_reference(&self.construction)
            } else {
                log.rebuild_with_text_anchors(Some(&self.construction))
            };
        }
        log.rebuild_with_text_anchors(Some(&self.construction))
    }

    /// See the field of the same name.
    #[cfg(test)]
    pub(crate) fn set_unshared(&mut self, on: bool) {
        self.unshared = on;
    }

    /// The journal entries the document holds with its undo history:
    /// `(stored, listed)`, where `stored` counts each shared entry once and
    /// `listed` counts every entry of every state, as full copies took.
    #[cfg(test)]
    pub(crate) fn history_entries(&self) -> (usize, usize) {
        let logs: Vec<&Log> = std::iter::once(&self.log)
            .chain(self.undo.states().map(|s| &s.log))
            .chain(self.gesture.as_ref().map(|g| &g.snapshot))
            .chain(self.tool_use.as_ref().map(|t| &t.snapshot))
            .collect();
        let listed = logs.iter().map(|l| l.len()).sum();
        (Log::distinct_entries(logs), listed)
    }

    /// Forgets what is derived from the set of objects (not their values):
    /// called whenever objects were added, or the construction replaced.
    fn objects_changed(&mut self) {
        self.sides = OnceLock::new();
        self.protocol_ids.take();
        self.styles_changed += 1;
    }

    /// Revision of the construction and its edited properties.
    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    /// The definition of the line that created `label`.
    pub fn definition(&self, label: &str) -> Option<&str> {
        self.log.rhs_of(label)
    }

    /// The head of the function `label` (`f(t)`), when its line names one.
    pub(crate) fn function_head(&self, label: &str) -> Option<&str> {
        self.log.function_head(label)
    }

    /// The left side of the line that created `label`, with its `=` or
    /// `:` (`f(x) =`, `a:`), to put before a new definition.
    pub fn redefinition_head(&self, label: &str) -> Option<String> {
        self.log.head_of(label)
    }

    /// The definition of `label` as the algebra view and the properties
    /// show it: [`Self::definition`], except that a side the polygon
    /// command made prints as `Segment(A, B, poly)`, as the reference's
    /// `AlgoJoinPointsSegment` does.
    pub fn shown_definition(&self, label: &str) -> Option<String> {
        let c = &self.construction;
        let id = c.id(label)?;
        let source = if c.is_free_scalar(id) {
            if let Some(source) = c.construction_source(id) {
                if source == "NaN" {
                    return Some("?".to_owned());
                }
                rows::public_definition(c, id, source).into_owned()
            } else if c.has_exact_scalar_definition(id) {
                rows::shown_definition(&self.log, c, id)?
            } else {
                return Some(self.numeric_definition_value(id));
            }
        } else {
            rows::shown_definition(&self.log, c, id)?
        };
        if c.kind(id).is_number() {
            if let Some(text) = c.edit_scalar_definition(&source) {
                return Some(text);
            }
        }
        Some(source)
    }

    /// When GeoElement.getDefinitionForInputBar has no expression,
    /// its edit template formats the current value of the object.
    fn numeric_definition_value(&self, id: Id) -> String {
        let c = &self.construction;
        let Value::Number(value) = c.value(id) else {
            return "?".to_owned();
        };
        let edit = c.number_rounding().for_editing();
        if c.kind(id) == Kind::Angle && value.is_finite() {
            let _editing = crate::describe::in_format(crate::describe::Format {
                rounding: edit,
                ..self.number_format()
            });
            crate::describe::degrees(value)
        } else {
            edit.text(value)
        }
    }

    /// See the field of the same name.
    pub fn rebuilds(&self) -> u64 {
        self.rebuilds
    }

    /// Counts the documents opened or replaced.
    pub fn document_generation(&self) -> u64 {
        self.document_generation
    }

    /// Replaces the whole document. On error the document is unchanged.
    pub fn load_script(&mut self, src: &str) -> Result<(), String> {
        // A byte order mark (from a Windows editor) is not part of line 1.
        let src = src.strip_prefix('\u{feff}').unwrap_or(src);
        file::is_readable_snapshot(src)?;
        let (c, log) = Log::load(src)?;
        self.replace(c, log);
        self.settle_kept_views();
        self.sync_density_plot_views();
        // A saved script states the colours after the tables that show them.
        self.construction.refresh_table_text_colors();
        // The scripts of another document need their own consent.
        self.scripting = script::Scripting::default();
        Ok(())
    }

    /// Makes `c` and `log` the whole document.
    fn replace(&mut self, mut c: Construction, log: Log) {
        // A line that waits must not be named by a window of no size.
        if c.holds_outputs() {
            c.set_window_size(self.construction.window_size());
        }
        self.document_generation += 1;
        self.used_by_removed_tools.clear();
        self.fresh_in_first_view.clear();
        self.boundary_outputs = log.boundary_outputs(&c);
        self.construction = c;
        // the exceptions of a replay were reported when they happened
        self.construction.replace_update_exception(None);
        self.cas = crate::cas::Table::default();
        self.objects_changed();
        self.log = log;
        self.label_presentation = Arc::default();
        self.file_settings = geo_import::Settings::default();
        self.file_import_losses = (0, 0);
        self.partial_source = None;
        self.freehand_edges = Default::default();
        self.style_before = None;
        self.show_hide = None;
        self.unstored_before = None;
        self.unstored_step = false;
        self.file_object_styles = Arc::default();
        self.detached_steps.clear();
        self.file_view = None;
        self.file_cas_visible = None;
        self.file_spreadsheet_view = None;
        self.reset_views();
        self.take_preferred_window();
        self.take_preferred_graphics();
        self.set_toolbars((*self.preferred_toolbars).clone());
        self.take_options(self.preferred.clone());
        self.apply_options();
        self.selected = None;
        self.undo.clear();
        self.stored_window = None;
        self.step_decor = None;
        self.gesture = None;
        self.tool_use = None;
        self.frame_origin = None;
        self.trace_base = None;
        self.trace_moved = None;
        self.camera = None;
        self.restored_view = None;
        self.script_view = Default::default();
        self.notice = None;
        self.in_script_group = false;
        self.version += 1;
        self.rebuilds += 1;
        self.reset_undrawn_turtles();
        self.release_outputs();
        if !self.construction.at_last_step() {
            self.note_protocol_order(true);
        }
    }

    /// Replaces the whole document with an imported file: its script, the
    /// labels it hides, and a notice to show (for what was left out).
    pub fn load_imported(
        &mut self,
        src: &str,
        hidden: &[String],
        notice: Option<String>,
    ) -> Result<(), String> {
        self.load_imported_with_conditions(src, &[], hidden, &[], notice)?;
        self.settle_kept_views();
        Ok(())
    }

    fn load_imported_with_conditions(
        &mut self,
        src: &str,
        assets: &[geo_kernel::script::saved::Property],
        hidden: &[String],
        conditions: &[(String, String)],
        notice: Option<String>,
    ) -> Result<(), String> {
        let c = self.construction.empty_with_same_random();
        let (mut c, mut log) = Log::load_with_assets(c, src, assets, true)?;
        for label in hidden {
            if c.id(label).is_some() {
                log.hidden.insert(label.clone());
            }
        }
        for (target, source) in conditions {
            log.set_condition(&mut c, target, source)?;
        }
        self.replace(c, log);
        self.scripting = script::Scripting::default();
        self.notice = notice;
        Ok(())
    }

    /// Runs what the user typed: `f = Line(A, B)`, `f: Line(A, B)`, or just a
    /// definition, which gets the next free label of its kind.
    pub fn run_line(&mut self, input: &str) -> Result<(), String> {
        // A colon between cell names starts a range even when the first
        // cell already exists. The redefine dialog instead supplies a
        // label after parsing the equation (AlgebraProcessor.changeGeoElement).
        if let Some(cell) = geo_kernel::script::typed_cell_range_start(input) {
            return Err(format!(
                "a cell range starts at {cell}. Put the next cell name in parentheses to define {cell}"
            ));
        }
        if geo_kernel::script::is_construction_step_command(&normalize(input)) {
            // The step is no part of the undo file, but the typed line is an
            // undo step like every other one: its undo only shows the last
            // step (the recording `step-command-undo`). The navigation of
            // the protocol (`set_construction_step`) stores none.
            return self.outside_tool_use(|w| {
                w.show_hide_before_step();
                let waiting = w.unstored_before.is_some();
                let result = w.without_checkpoint(|w| w.run_typed_line(input));
                if result.is_ok() {
                    w.store_typed_checkpoint();
                } else if !waiting {
                    // nothing happened that the next step has to take back
                    w.unstored_before = None;
                }
                result
            });
        }
        if !self.construction.has_splines() {
            return self.run_typed_line(input);
        }
        // The exception of a spline leaves `AlgebraProcessor` before it
        // stores the checkpoint: what the line changed stays, and goes with
        // the next step.
        let position = self.undo.position();
        let redo = self.undo.take_redo();
        self.update_failed = false;
        let error = self.exception_of(&normalize(input));
        let result = self.reporting_exceptions(error, |w| w.run_typed_line(input));
        let stored = self.undo.position() != position;
        if result.is_err() && self.update_failed && stored {
            self.unstored_before = self.undo.discard_last();
            self.unstored_step = false;
        }
        self.undo.put_redo(redo);
        if result.is_ok() && !stored && self.unstored_before.is_some() {
            // The checkpoint of a line that changed no input takes up what
            // an exception left before it.
            self.store_undo_point();
        }
        result
    }

    /// The error of `line` when a spline ends its update with an exception:
    /// `AlgebraProcessor.processReplace` makes its own of it for an
    /// assignment to an object, and `ErrorHelper.handleException` shows that
    /// of any other line.
    pub(crate) fn exception_of(&self, line: &str) -> &'static str {
        if geo_kernel::script::assignment_target(&self.construction, line).is_some() {
            crate::errors::REPLACE_FAILED
        } else {
            crate::errors::INVALID_INPUT
        }
    }

    /// Runs `change` and reports the exception of a spline that ended one of
    /// its updates as `error`. The exception of a change around this one is
    /// left for that one.
    pub(crate) fn reporting_exceptions(
        &mut self,
        error: &str,
        change: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let outer = self.construction.replace_update_exception(None);
        let result = change(self);
        let exception = self.construction.replace_update_exception(outer);
        result?;
        if exception.is_some() {
            self.update_failed = true;
            return Err(error.into());
        }
        Ok(())
    }

    fn run_typed_line(&mut self, input: &str) -> Result<(), String> {
        let line = normalize(input);
        if self.construction.id(&line).is_some() {
            self.check_step(&line)?;
            self.store_typed_checkpoint();
            return Ok(());
        }
        let line = self.name_at_step(line);
        if script::attaches_copy(&line) {
            self.outside_tool_use(|w| w.attach_copy(&line))?;
            self.history.push(input.trim());
            return Ok(());
        }
        let line = self.with_time(line)?;
        let line = geo_kernel::script::parametric_definition(&mut self.construction, &line)
            .unwrap_or(line);
        if let Some(result) = self.typed_command(&line) {
            result?;
            self.history.push(input.trim());
            return Ok(());
        }
        if let Some(result) = self.typed_fill(&line) {
            result?;
            self.history.push(input.trim());
            return Ok(());
        }
        // A literal typed again for the object that has it already
        // (`k = false`, `k = 2`, the value of a slider) is no special case.
        // AlgebraInputD (112919f) evaluates with storeUndo = true, and the
        // desktop UndoManagerD stores a FileAppState, whose equalsTo is
        // always false: the checkpoint is kept although the XML is the
        // same. The line below is redefined in place, fires its update
        // event once and records its step like any other assignment.
        //
        // The label is chosen once the open tool use is taken back, so that
        // it does not skip the labels of its points.
        let line = self.outside_tool_use(|w| {
            let before = w.construction.len();
            if geo_kernel::script::reserve_macro_cell_assignment(&mut w.construction, &line)? {
                if w.construction.len() != before {
                    w.log.apply_look_requests(&mut w.construction);
                    w.objects_changed();
                    w.version += 1;
                }
                return Err("a custom tool cannot be assigned to a list of cells".into());
            }
            if let Some(taken) = w.type_own_value(&line) {
                return taken.map(|()| line);
            }
            let bare = w.is_bare(&line);
            let line = w.with_label(line);
            let line = w.unread_root_redefinition(&line).unwrap_or(line);
            let replaced = w.replaced_with_dependents(&line);
            match w.exec_lines_for_control(std::slice::from_ref(&line), false, None, bare) {
                Ok(()) => Ok(line),
                Err(error) => {
                    w.redefine_by_replay(&line, error)?;
                    w.after_replace(replaced);
                    Ok(line)
                }
            }
        })?;
        if !line.is_empty() {
            let input = input.trim();
            let public = input.split_once('=').and_then(|(label, source)| {
                let source = source.trim();
                if !source.contains('$') {
                    return None;
                }
                let id = self.construction.id(label.trim())?;
                let definition = rows::public_definition(&self.construction, id, source);
                (definition != source).then(|| format!("{} = {definition}", label.trim()))
            });
            self.history.push(public.as_deref().unwrap_or(input));
        }
        Ok(())
    }

    /// Runs a line of the input bar, which evaluates symbolically
    /// (`AlgebraInputD`): a number or a list the line makes from an
    /// expression shows as a fraction or a surd when it reads as one.
    pub fn run_input_line(&mut self, input: &str) -> Result<(), String> {
        let first_new = self.construction.len();
        self.run_line(input)?;
        self.mark_symbolic_outputs(input, first_new);
        Ok(())
    }

    /// The dialog has already supplied the object's label.
    pub(crate) fn run_redefinition(&mut self, input: &str) -> Result<(), String> {
        let first_new = self.construction.len();
        self.run_typed_line(input)?;
        self.mark_symbolic_outputs(input, first_new);
        Ok(())
    }

    fn mark_symbolic_outputs(&mut self, input: &str, first_new: usize) {
        let line = normalize(input);
        let symbolic =
            geo_kernel::script::init_symbolic_outputs(&mut self.construction, &line, first_new);
        for &id in &symbolic {
            let label = self.construction.label(id).to_owned();
            self.log
                .record_style(&label, crate::scriptlog::Setting::Symbolic(true));
        }
        if !symbolic.is_empty() {
            self.version += 1;
        }
    }

    // The existing object's type is supplied by the redefine dialog and
    // algebra editor (AlgebraProcessor.changeGeoElementNoExceptionHandling).
    pub(crate) fn point_redefinition(&self, input: &str) -> Option<String> {
        let c = &self.construction;
        let (label, rhs) = input.split_once('=')?;
        let label = label.trim();
        let rhs = geo_kernel::script::split_comment(rhs).0.trim();
        let kind = c.kind(c.id(label)?);
        if kind == Kind::Point && geo_kernel::expr::needs_point_context(c, rhs) {
            return Some(format!("{label} = $point({rhs})"));
        }
        let name_makes_vector = geo_kernel::script::is_vector_label(label);
        let form = match kind {
            Kind::Point if name_makes_vector => "$point",
            Kind::Vector if !name_makes_vector => "$vector",
            _ => return None,
        };
        let pair = rhs.strip_prefix('(')?.strip_suffix(')')?;
        find_top_level(pair, ',')?;
        Some(format!("{label} = {form}{rhs}"))
    }

    /// Desktop 112919f. A free point typed for a root point that the
    /// reference lists twice since the last XML read
    /// (`Construction::is_twice_listed_root`): `Construction.replace`
    /// rebuilds the construction from XML that still has the second element
    /// of the old point behind the new one, and its coordinates are read
    /// last. The free point has the value the root has now: none while the
    /// root is lost, as after `SetValue(C, ?)`, or the root that returned. A
    /// dependent point (`C = P`, `C = (k, 2)`) is computed again after the
    /// read, and is left as typed.
    ///
    /// Measured as well: beside a lower end or a speed of a slider that
    /// names an object made behind the root command (`k x(C)` with a late
    /// `k`), `C = (3, 2)` is (3, 2). `prepareReplace` has moved the command
    /// behind the second entry then (`later_input_moves_root`), and the line
    /// is left as typed.
    fn unread_root_redefinition(&self, line: &str) -> Option<String> {
        let c = &self.construction;
        let (label, rhs) = line.split_once('=')?;
        let label = label.trim();
        let id = c.id(label)?;
        if !c.is_twice_listed_root(id) || self.later_input_moves_root(id) {
            return None;
        }
        let rhs = geo_kernel::script::split_comment(rhs).0.trim();
        let pair = rhs.strip_prefix('(')?.strip_suffix(')')?;
        let (x, y) = pair.split_at(find_top_level(pair, ',')?);
        // `AlgebraProcessor`: coordinates without objects make a free point.
        if !c.constant_numeric_argument(x.trim()) || !c.constant_numeric_argument(y[1..].trim()) {
            return None;
        }
        Some(match c.value(id) {
            Value::Point { x, y } if x.is_finite() && y.is_finite() => {
                format!("{label} = $point({x}, {y})")
            }
            _ => format!("{label} = $point(?, ?)"),
        })
    }

    pub(crate) fn run_relation_input(
        &mut self,
        input: &str,
        args: &[&str],
    ) -> Result<
        (
            Vec<geo_kernel::algo::predicate::RelationReport>,
            Vec<String>,
        ),
        String,
    > {
        let report = self.outside_tool_use(|w| w.construction.evaluate_relation(args))?;
        self.store_typed_checkpoint();
        self.history.push(input.trim());
        Ok(report)
    }

    /// The label, freeness and definition of an object with dependents that
    /// `line` redefines: `Construction.replace` of the reference rebuilds
    /// the construction then (`buildConstruction`). `None` when it puts other
    /// constants into the command of the object instead (`softRedefine`).
    fn replaced_with_dependents(&self, line: &str) -> Option<(String, Option<Kind>, String)> {
        let c = &self.construction;
        let target = geo_kernel::script::assignment_target(c, line)?;
        c.direct_dependents(target).next()?;
        if self.keeps_algorithm(target, line) {
            return None;
        }
        let label = c.label(target).to_owned();
        let definition = self.definition(&label).unwrap_or_default().to_owned();
        let free =
            (c.def(target).is_free() || c.is_independent_list(target)).then(|| c.kind(target));
        Some((label, free, definition))
    }

    /// `clearConstruction` of a redefinition that rebuilt the reference's
    /// construction: not a free object given another free value (set in
    /// place), nor the same definition again (updated in place). It stops
    /// the playing objects without a label. Returns whether the reference
    /// rebuilt its construction.
    fn after_replace(&mut self, replaced: Option<(String, Option<Kind>, String)>) -> bool {
        let Some((label, was_free, definition)) = replaced else {
            return false;
        };
        let Some(id) = self.construction.id(&label) else {
            return false;
        };
        // `AlgebraProcessor`: both independent and of compatible types
        let c = &self.construction;
        let in_place = was_free.is_some_and(|kind| {
            (c.def(id).is_free() || c.is_independent_list(id)) && c.kind(id) == kind
        });
        let rebuilt = !in_place && self.definition(&label) != Some(definition.as_str());
        if rebuilt {
            // Construction.replace reads the new algorithm's XML
            // immediately for a value with dependents. Unlike a
            // number, an angle has no drawable bit to pass along.
            if was_free == Some(Kind::Angle) && self.construction.is_undrawn_scalar_formula(id) {
                self.log.hidden.insert(label);
            }
            self.construction.clear_unlabelled_animations();
            // a deletion or a saved script replays the updates before this
            self.log.reset_distribution_caches(&mut self.construction);
            self.read_strokes_again();
        }
        rebuilt
    }

    /// Whether `line` defines an object without naming it.
    fn is_bare(&self, line: &str) -> bool {
        find_top_level(line, '=').is_none()
            || geo_kernel::script::is_unlabelled_comparison(line)
            || geo_kernel::script::unlabelled_equation(&self.construction, line).is_some()
    }

    /// Adds `label = ` to a bare definition such as `Midpoint(A, B)` or
    /// `(1, 2)`. An equation (`y = x^2`) gets `label: `, named by its form.
    fn with_label(&self, line: String) -> String {
        match geo_kernel::script::unlabelled_equation(&self.construction, &line) {
            Some(Unlabelled::Equation(names)) => {
                let is_taken = |label: &str| self.construction.id(label).is_some();
                return format!("{}: {line}", equation_label(names, is_taken));
            }
            // `x` is a lower-case name: coordinates make a vector
            Some(Unlabelled::Value(value)) => {
                return self.with_default_label(value.to_owned(), "probe_");
            }
            None => {}
        }
        let named = find_top_level(&line, '=').is_some()
            && !geo_kernel::script::is_unlabelled_comparison(&line);
        if line.is_empty()
            || named
            || geo_kernel::script::is_construction_step_command(&line)
            || geo_kernel::spreadsheet::is_fill_line(&line)
        {
            return line;
        }
        self.with_default_label(line, "Probe_")
    }

    /// `with_label` for a definition without an `=`. The label class follows
    /// the kind of the result, found by running the line under the name
    /// `probe` on a scratch copy.
    fn with_default_label(&self, line: String, probe: &str) -> String {
        if geo_kernel::script::tools::is_call(&self.construction, &line) {
            return self.with_tool_labels(line);
        }
        let made = self.log.rebuild().ok().and_then(|(mut scratch, _)| {
            self.carry_view(&mut scratch);
            // The journal has no frames of an animation.
            scratch.carry_animations_from(&self.construction);
            let id = exec_definition(&mut scratch, &format!("{probe} = {line}")).ok()??;
            self.carry_root_view(&mut scratch, id);
            Some((scratch, id))
        });
        let names = |(c, id): &(Construction, Id)| self.output_names(c, *id, &line);
        if let Some(names) = made.as_ref().and_then(names) {
            return format!("{{{names}}} = {line}");
        }
        let shape = made.map(|(scratch, id)| {
            let id = scratch.id(probe).unwrap_or(id);
            let matrix = scratch.elements(id).is_some_and(|list| list.is_matrix());
            // `x > 3` is no `isGeoFunction`: it is named like `y > x`
            let kind = match scratch.kind(id) {
                Kind::Function if scratch.is_boolean_function(id) => Kind::FunctionNVar,
                kind => kind,
            };
            (kind, matrix, scratch.turtle(id).is_some())
        });
        let is_taken = |label: &str| self.construction.id(label).is_some();
        let label = match shape {
            Some((Kind::List, true, _)) => next_numbered("m", is_taken),
            Some((_, _, true)) => self.construction.next_turtle_label(),
            Some((kind, ..)) => next_label(kind, is_taken),
            None => next_label(Kind::Line, is_taken),
        };
        format!("{label} = {line}")
    }

    /// The names of the outputs of `line`, the command that made `id` in
    /// `made`: `LabelManager.setLabels` gives them default ones when the
    /// command has no name. An output that is not defined waits for its name,
    /// and so does a line after the first defined one: the kernel gives it as
    /// soon as the output is defined. Without a defined line all names are in
    /// quotes, and the command is not listed. `None` when the command has no
    /// fixed number of outputs.
    fn output_names(&self, made: &Construction, id: Id, line: &str) -> Option<String> {
        // `AlgoRootsPolynomial.setLabels` and the algorithms like it give a
        // command without a name no label array: each point it has takes the
        // next free letter. Only a typed name makes indexed ones.
        let points = Self::root_points(made, id);
        // The points of `ComplexRoot` are complex numbers before they get
        // their names (`AlgoComplexRootsPolynomial.setRootPoints`).
        let complex = made.coordinate_mode(id) == Some(CoordMode::Complex);
        if complex && matches!(made.def(id), Def::Analysis(_)) {
            let mut names: Vec<String> = Vec::with_capacity(points);
            for _ in 0..points {
                names.push(crate::labels::complex_label(|name| {
                    self.construction.id(name).is_some() || names.iter().any(|n| n == name)
                }));
            }
            return Some(names.join(", "));
        }
        // One point too: a typed name comes back to it, a default one need not.
        if points > 1 || geo_kernel::script::slot_outputs(made, id).is_some() {
            let is_taken = |name: &str| self.construction.id(name).is_some();
            let free = crate::labels::free_point_labels(is_taken);
            return Some(free.take(points).collect::<Vec<_>>().join(", "));
        }
        geo_kernel::script::retained_output_index(made.def(id))?;
        let slots = made.output_slots(id).filter(|slots| slots.len() > 1)?;
        let kind = made.kind(id);
        let public = |&id: &Id| !crate::scriptlog::is_internal(made, id);
        // Random numbers are other ones in the replay.
        let defined = geo_kernel::script::initial_output_slots(&self.construction, line)
            .unwrap_or_else(|| slots.iter().map(public).collect());
        // At a point of the circle the command makes one line of the two.
        let defined = |&at: &usize| defined.get(at) == Some(&true);
        let mut defined: Vec<_> = (0..slots.len()).filter(defined).collect();
        // `AlgoDirectrix` labels its second line first.
        if matches!(made.def(id), Def::ConicPart(ConicPartDef::Directrix { .. })) {
            defined.reverse();
        }
        // The kernel names a line that waits as soon as it is defined.
        if kind == Kind::Line {
            defined.truncate(1);
        }
        let mut names = vec!["\"\"".to_owned(); slots.len()];
        for at in defined {
            names[at] = next_label(kind, |label| {
                self.construction.id(label).is_some() || names.iter().any(|name| name == label)
            });
        }
        if geo_kernel::script::has_no_defined_line(&self.construction, line) {
            names[0] = format!("\"{}\"", names[0]);
        }
        Some(names.join(", "))
    }

    /// `with_label` for a call of a tool with several outputs.
    pub(crate) fn with_tool_labels(&self, line: String) -> String {
        let outputs = self.log.rebuild().ok().and_then(|(mut scratch, _)| {
            let from = scratch.len();
            exec_definition(&mut scratch, &format!("Probe_ = {line}")).ok()?;
            let first = scratch
                .ids_from(from)
                .find(|&id| !crate::scriptlog::is_internal(&scratch, id))?;
            let shapes = scratch.tool_outputs(first)?.iter().map(|&id| {
                let matrix = scratch.elements(id).is_some_and(|list| list.is_matrix());
                (scratch.kind(id), matrix, scratch.vertices(id).count())
            });
            Some(shapes.collect::<Vec<_>>())
        });
        let mut labels: Vec<String> = Vec::new();
        for shape in outputs.unwrap_or_default() {
            let is_taken = |label: &str| {
                self.construction.id(label).is_some() || labels.iter().any(|taken| taken == label)
            };
            labels.push(match shape {
                (Kind::List, true, _) => next_numbered("m", is_taken),
                (Kind::Polygon, _, vertices) => polygon_label(vertices, is_taken),
                (Kind::Angle, ..) => next_greek(is_taken),
                (kind, ..) => next_label(kind, is_taken),
            });
        }
        if let [label] = labels.as_slice() {
            return format!("{label} = {line}");
        }
        if labels.is_empty() {
            return format!(
                "{} = {line}",
                next_label(Kind::Line, |label| {
                    self.construction.id(label).is_some()
                })
            );
        }
        format!("{{{}}} = {line}", labels.join(", "))
    }

    /// Runs several script lines as one undo step. If one fails, nothing of
    /// the whole group stays. A tool use in progress does not finish: its
    /// points go first (see `outside_tool_use`).
    pub fn run_lines(&mut self, lines: &[String]) -> Result<(), String> {
        if lines.iter().all(|line| {
            let line = normalize(line);
            line.is_empty() || self.construction.id(&line).is_some()
        }) {
            return Ok(());
        }
        self.outside_tool_use(|w| w.exec_lines(lines, false))
    }

    /// Runs `change`, a change that does not come from the open tool use
    /// (typed input, a row's delete or show/hide), after taking that use
    /// back: a tool use that does not finish removes its points and records
    /// no undo step (the rule of `restoreStateForModeStarting`; the
    /// reference stores such a change with the pending points in it,
    /// `AlgebraProcessor` / `DefaultDeletionExecutor` calling
    /// `storeUndoInfo`, while the mode's own undo point would still remove
    /// them, which leaves no consistent state to follow). When `change`
    /// fails, nothing happened: the use and its points are put back as
    /// they were.
    fn outside_tool_use<T>(
        &mut self,
        change: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        self.finish_style_edits();
        let Some(t) = self.tool_use.take() else {
            return change(self);
        };
        if !t.changed {
            return change(self);
        }
        let step = self.construction.step();
        let pending = self.copy(&self.log);
        let pending_styles = self.file_object_styles.clone();
        let pending_presentation = self.label_presentation.clone();
        if let Err(why) = self.restore_presentation(
            self.copy(&t.snapshot),
            false,
            t.file_object_styles.clone(),
            t.label_presentation.clone(),
        ) {
            self.keep_unrevertable(&why);
            return change(self);
        }
        change(self).inspect_err(|_| {
            match self.restore_presentation(pending, false, pending_styles, pending_presentation) {
                Ok(()) => {
                    self.construction.go_to_step(step);
                    self.tool_use = Some(t);
                }
                Err(why) => self.keep_unrevertable(&why),
            }
        })
    }

    /// Runs the lines of a construction tool's pick inside its tool use
    /// (opened here if it is not): they become part of the one undo step of
    /// the completed use, or go with it when it is cancelled. If one fails,
    /// nothing of these lines stays (what earlier picks placed does).
    pub fn run_tool_lines(&mut self, lines: &[String]) -> Result<(), String> {
        self.finish_style_edits();
        self.begin_tool_use();
        self.exec_lines(lines, true)?;
        // the user wrote the script of a new button
        self.allow_present_scripts();
        Ok(())
    }

    /// Opens a tool use when none is open (see `ToolUse`).
    pub fn begin_tool_use(&mut self) {
        if self.tool_use.is_none() {
            self.tool_use = Some(ToolUse {
                snapshot: self.copy(&self.log),
                conic_order: self.current_conic_order(),
                file_object_styles: self.file_object_styles.clone(),
                label_presentation: self.label_presentation.clone(),
                changed: false,
            });
        }
    }

    /// The open tool use placed something that is not an undo step yet.
    pub fn tool_use_pending(&self) -> bool {
        self.tool_use.as_ref().is_some_and(|t| t.changed)
    }

    /// Completes the open tool use: what it made is one undo step
    /// (`EuclidianController.storeUndoInfo` after `processMode`). A use that
    /// changed nothing records nothing.
    pub fn end_tool_use(&mut self) {
        if let Some(t) = self.tool_use.take() {
            if t.changed {
                let mut state = self.state_with_conic_order(t.snapshot, t.conic_order);
                state.file_object_styles = t.file_object_styles;
                state.label_presentation = t.label_presentation;
                self.record_undo(state);
            }
        }
    }

    /// Stores the drag of a point that the open tool use has placed: the
    /// reference has a step for it (`wrapMouseReleasedND`: `labeledGeoMoved`)
    /// and shows there what was there before the tool.
    pub fn store_tool_drag(&mut self) {
        let Some(t) = &self.tool_use else {
            return;
        };
        let snapshot = self.copy(&t.snapshot);
        let mut state = self.state_with_conic_order(snapshot, t.conic_order.clone());
        state.file_object_styles = t.file_object_styles.clone();
        state.label_presentation = t.label_presentation.clone();
        self.record_undo(state);
    }

    /// Ends the open tool use unfinished: the points it placed go, and no
    /// undo step is recorded (`Kernel.restoreStateForInitNewMode`, Escape or
    /// a tool switch; `Kernel.undo` in the middle of a tool). Returns
    /// whether anything was taken away.
    pub fn cancel_tool_use(&mut self) -> bool {
        let Some(t) = self.tool_use.take() else {
            return false;
        };
        if !t.changed {
            return false;
        }
        if let Err(why) = self.restore_presentation(
            t.snapshot,
            false,
            t.file_object_styles,
            t.label_presentation,
        ) {
            self.keep_unrevertable(&why);
        }
        true
    }

    fn exec_lines(&mut self, lines: &[String], in_tool: bool) -> Result<(), String> {
        self.exec_lines_for_control(lines, in_tool, None, in_tool)
    }

    /// `own_names`: the program wrote the names in the lines, so they can say
    /// that a command is not listed (`Construction::with_unseen_names`).
    fn exec_lines_for_control(
        &mut self,
        lines: &[String],
        in_tool: bool,
        input_box: Option<Id>,
        own_names: bool,
    ) -> Result<(), String> {
        let snapshot = self.copy(&self.log);
        let file_object_styles = self.file_object_styles.clone();
        let label_presentation = self.label_presentation.clone();
        let order = if in_tool {
            None
        } else {
            self.before_geometry_change()
        };
        let group = (!in_tool)
            .then(|| {
                self.begin_event_group_with(|w| {
                    w.state_with_conic_order(w.copy(&w.log), order.clone())
                })
            })
            .flatten();
        let n0 = self.construction.len();
        let mut updated = false;
        let mut redefined = false;
        let mut failure = None;
        let start_step = self.construction.step();
        let mid_step = !self.construction.at_last_step();
        // The objects a line set or defined again: their update events follow.
        let mut targets: Vec<String> = Vec::new();
        for raw in lines {
            let line = normalize(raw);
            let line = self.plain_fill_line(&line).unwrap_or(line);
            if line.is_empty() {
                continue;
            }
            if let Err(e) =
                crate::scriptlog::check_names(&line).and_then(|()| self.check_step(&line))
            {
                failure = Some(e);
                break;
            }
            if in_tool {
                if let Some(result) = self.log.apply_tool_placement(&mut self.construction, &line) {
                    match result {
                        Ok(()) => updated = true,
                        Err(error) => {
                            failure = Some(error);
                            break;
                        }
                    }
                    continue;
                }
                if let Some(result) = self.condition_line_in_tool(&line) {
                    match result {
                        Ok(()) => updated = true,
                        Err(error) => {
                            failure = Some(error);
                            break;
                        }
                    }
                    continue;
                }
                use geo_kernel::script::saved;
                if let Some(property) = saved::parse(&line) {
                    match property.and_then(|property| {
                        property.apply(&mut self.construction)?;
                        Ok(property)
                    }) {
                        Ok(property) => {
                            self.log.record_saved_property(property);
                            updated = true;
                        }
                        Err(error) => {
                            failure = Some(error);
                            break;
                        }
                    }
                    continue;
                }
            }
            let before = self.construction.len();
            let fills_cells = geo_kernel::spreadsheet::is_fill_line(&line);
            let step_before = self.construction.step();
            let target = geo_kernel::script::assignment_target(&self.construction, &line);
            let formula = target.filter(|&id| {
                self.construction.kind(id).is_number() && !self.construction.is_free_scalar(id)
            });
            // The input box replaces its linked object without the
            // algebra view's request to make the new slider visible.
            let shown_formula = formula.filter(|&id| {
                let c = &self.construction;
                input_box.is_none()
                    && self.is_visible(id)
                    && (c.has_slider_bounds(id)
                        || c.kind(id) == Kind::Number
                            && c.inherited_scalar_drawing(id) == Some(true)
                        || c.is_undrawn_scalar_formula(id)
                            && c.direct_dependents(id).next().is_some())
            });
            let numeric_step = shown_formula
                .is_some_and(|id| self.construction.inherited_scalar_drawing(id) == Some(true));
            let formula_step = shown_formula
                .filter(|&id| self.construction.direct_dependents(id).next().is_none())
                .and_then(|id| self.construction.fixed_slider_step(id))
                .filter(|step| step.is_finite());
            let previous_inputs = target.and_then(|id| self.slider_inputs_before_replacement(id));
            let target_was_point =
                target.is_some_and(|id| self.construction.kind(id) == Kind::Point);
            let slider = geo_kernel::script::slider_assignment_target(&self.construction, &line);
            let restores_slider = slider.filter(|&id| {
                self.construction.is_free_scalar(id)
                    && self.construction.has_slider_track(id)
                    && !self.construction.value(id).is_defined()
                    && self.is_visible(id)
            });
            let assigns_slider = slider.is_some();
            let redefinition = self.redefinition(target);
            let rebuilds = self.replaced_with_dependents(&line);
            // whether the object only takes the value of the new one
            let mut sets = false;
            let form = target.and_then(|id| self.construction.equation_form(id).cloned());
            let path_points = target
                .filter(|_| rebuilds.is_some())
                .map(|target| self.path_points_over(target));
            let tangents = target
                .filter(|_| !in_tool)
                .filter(|_| {
                    self.construction.has_locus_copies() || self.construction.has_tangents()
                })
                .filter(|&id| !self.keeps_algorithm(id, &line))
                .and_then(|id| self.construction.tangents_before(id));
            let lost = target.map(|target| self.lost_commands(target, &line));
            let named = |id: Option<Id>| id.map(|id| self.construction.label(id).to_owned());
            let (target_name, slider_name) = (named(target), named(slider));
            self.construction.take_look_requests();
            // Only lines that succeeded go into the log: a failed one would
            // fail again on every replay.
            // A statistic of a freehand function keeps the samples of
            // this moment, in the log and in a saved file.
            let line =
                geo_kernel::script::frozen_freehand_line(&self.construction, &line).unwrap_or(line);
            let mut filled = None;
            if fills_cells {
                geo_kernel::spreadsheet::take_fill_writes();
                filled = Some(cell_looks::labels(&self.construction));
            }
            let run = |c: &mut Construction| {
                geo_kernel::script::exec_new(c, |c| exec_definition(c, &line))
            };
            let result = if let Some(field) = input_box {
                self.construction.with_input_box_replacement(field, run)
            } else {
                self.construction.with_unseen_names(own_names, run)
            };
            match result {
                // An unlabelled fill keeps the cells it wrote, one line each.
                Ok(None) if fills_cells && find_top_level(&line, '=').is_none() => {
                    let writes = geo_kernel::spreadsheet::take_fill_writes();
                    self.log.record_fill_writes(writes.clone());
                    self.log.apply_look_requests(&mut self.construction);
                    self.look_like_filled(&writes, &filled.unwrap_or_default());
                    updated = true;
                }
                Ok(first) => {
                    let added = self.construction.len() > before;
                    let mutated = !added
                        && (assigns_slider
                            || fills_cells
                            || self.construction.step() != step_before);
                    let replaced = target.is_some() && first == target;
                    if let Some(old) = tangents.filter(|_| replaced) {
                        self.construction.read_tangents_from(&old, false);
                    }
                    if replaced || assigns_slider && mutated {
                        targets.extend(target_name.or(slider_name));
                    }
                    if replaced
                        && target_was_point
                        && first.is_some_and(|id| self.construction.kind(id) != Kind::Point)
                    {
                        Self::prune_file_object_styles(
                            &mut self.file_object_styles,
                            &self.construction,
                        );
                    }
                    if added || mutated || replaced {
                        // A stroke keeps the points of its creation: the
                        // journal replays them, not the smoothing in
                        // another view.
                        let line = first
                            .and_then(|id| {
                                geo_kernel::script::frozen_stroke_line(
                                    &self.construction,
                                    id,
                                    &line,
                                )
                            })
                            .unwrap_or(line);
                        self.log.record_new_definition(
                            &mut self.construction,
                            before,
                            first,
                            &line,
                        );
                        if let Some(id) = target.filter(|&id| {
                            self.construction.has_slider_bounds(id)
                                && (replaced && formula.is_none()
                                    || !self.construction.is_free_scalar(id))
                                && line
                                    .split_once('=')
                                    .and_then(|(_, rhs)| geo_kernel::script::split_call(rhs.trim()))
                                    .is_some_and(|(cmd, _)| cmd == "Slider")
                        }) {
                            self.log.hidden.remove(self.construction.label(id));
                        }
                        // A former formula had no show tag. When it
                        // becomes independent the new numeric object
                        // keeps an explicit hidden flag, including in
                        // a file and after applying a template.
                        if let Some(id) = formula.filter(|&id| {
                            replaced
                                && self.construction.is_free_scalar(id)
                                && !self.construction.has_slider_track(id)
                        }) {
                            let name = self.construction.label(id);
                            if let Some(style) =
                                Arc::make_mut(&mut self.file_object_styles).get_mut(name)
                            {
                                Arc::make_mut(style).untagged = false;
                            }
                        }
                        if let Some(id) = restores_slider {
                            self.show_restored_slider(id);
                        }
                        // A shown dependent number that is replaced by a
                        // constant acquires the default independent interval.
                        if let Some(id) = shown_formula.filter(|&id| {
                            replaced
                                && self.construction.is_free_scalar(id)
                                && !self.construction.has_slider_bounds(id)
                        }) {
                            let label = self.construction.label(id).to_owned();
                            self.show_slider(&label);
                            let step = formula_step.map(|s| s.to_string()).or_else(|| {
                                (numeric_step && self.construction.kind(id) == Kind::Angle)
                                    .then(|| "?".to_owned())
                            });
                            if let Some(step) = step {
                                let edit = Property::SliderStepText { label, step };
                                if edit.apply(&mut self.construction).is_ok() {
                                    self.log.record_saved_property(edit);
                                }
                            }
                        }
                        self.log.state_last_line(&self.construction);
                        self.log.apply_look_requests(&mut self.construction);
                        // The slider dialog writes the saved form of its
                        // angle and shows it (`setEuclidianVisible(true)`).
                        if added && !line.contains("$saved(") {
                            self.hide_typed_scalars(before);
                        }
                        if added {
                            self.put_new_objects_in_view(before);
                            self.style_new_objects(before);
                        }
                        if let Some(first) = first.filter(|_| added) {
                            self.boundary_outputs.record(
                                &self.construction,
                                &line,
                                first,
                                self.construction.len() - before,
                            );
                        }
                        if let Some(inputs) = previous_inputs.filter(|_| replaced) {
                            self.replace_slider_inputs(inputs);
                        }
                        if let Some(before) = redefinition.filter(|_| replaced) {
                            sets = self.sets_value(&before);
                            let label = self.construction.label(before.target).to_owned();
                            self.carry_equation_form(&label, before.kind, form);
                            self.order_redefinition(&before);
                        }
                        if let Some(first) = first.filter(|_| replaced) {
                            self.grow_boundary_outputs(std::iter::once(first));
                        }
                    }
                    if self.construction.step() != step_before {
                        self.log
                            .grow_after_step(&mut self.construction, &mut self.boundary_outputs);
                        self.settle_output_labels();
                    }
                    if let Some(id) = slider.filter(|_| mutated) {
                        self.grow_boundary_outputs(std::iter::once(id));
                    }
                    updated |= mutated;
                    redefined |= replaced;
                    if replaced && self.after_replace(rebuilds) {
                        self.lose_commands(&lost.unwrap_or_default());
                        if !sets {
                            self.keep_path_points(path_points.unwrap_or_default());
                        }
                    }
                }
                Err(e) => {
                    updated |= fills_cells;
                    failure = Some(e);
                    break;
                }
            }
        }
        let objects_added = self.construction.len() != n0;
        if objects_added || redefined {
            self.objects_changed();
        }
        let changed = objects_added || updated || redefined;
        match failure {
            Some(e) => {
                if changed {
                    self.construction.take_back_locus_drivers(n0);
                    match self.restore_presentation(
                        snapshot,
                        false,
                        file_object_styles,
                        label_presentation,
                    ) {
                        Ok(()) => {
                            if let Some(order) = order {
                                self.construction
                                    .restore_conic_intersection_order(&order, false);
                            }
                        }
                        Err(why) => self.keep_unrevertable(&why),
                    }
                    self.construction.go_to_step(start_step);
                }
                // The document is as it was: the group records no step.
                self.abandon_group(group);
                Err(e)
            }
            None => {
                if changed {
                    self.note_protocol_order(mid_step);
                    let in_gesture = self.gesture_open();
                    match &mut self.tool_use {
                        Some(t) if in_tool => t.changed = true,
                        _ if in_gesture => self.note_change(),
                        _ => {
                            let mut state = self.state_with_conic_order(snapshot, order);
                            state.file_object_styles = file_object_styles;
                            state.label_presentation = label_presentation;
                            self.record_undo(state);
                        }
                    }
                    self.version += 1;
                }
                self.fire_update_labels(&targets);
                self.end_group(group);
                Ok(())
            }
        }
    }

    /// After a rollback that failed: the change stays and cannot be undone.
    ///
    /// A rollback replays lines that all ran before, yet the replay can still
    /// fail: after a deletion an automatic label taken at the time may be free
    /// again (so a line names its outputs differently), and a line whose
    /// inputs are gone is skipped only when it made nothing. Replaying the
    /// same log fails the same way every time, so the step is not offered for
    /// undo (the older steps stay) and the redo steps, which no longer follow
    /// from this state, are dropped. The log holds only lines that
    /// succeeded; a failing command with several outputs may have left some
    /// of them in the construction, so it is rebuilt from that log once more
    /// (if that fails too, they stay until the document is reloaded).
    fn keep_unrevertable(&mut self, why: &str) {
        if self.construction.len() != self.replay(&self.log).map_or(usize::MAX, |r| r.0.len()) {
            let _ = self.restore(self.copy(&self.log));
        }
        self.undo.clear_redo();
        self.gesture = None;
        self.tool_use = None;
        self.version += 1;
        self.notice = Some(format!("Nie można cofnąć ostatniej zmiany: {why}"));
    }

    /// Replays `log` into a new construction, keeping the selection by label.
    /// If the replay fails the previous state stays and `notice` says why.
    fn restore(&mut self, log: Log) -> Result<(), String> {
        self.restore_state(log, false, None)
    }

    fn restore_state(
        &mut self,
        log: Log,
        snapshot: bool,
        file_object_styles: Option<FileObjectStyles>,
    ) -> Result<(), String> {
        self.restore_renamed(log, snapshot, file_object_styles, &[], None)
    }

    fn restore_presentation(
        &mut self,
        log: Log,
        snapshot: bool,
        styles: FileObjectStyles,
        presentation: Arc<LabelPresentation>,
    ) -> Result<(), String> {
        let current = std::mem::replace(&mut self.label_presentation, presentation);
        self.restore_state(log, snapshot, Some(styles))
            .inspect_err(|_| self.label_presentation = current)
    }

    /// `restore_state` where objects have other labels in `log`: `pairs` holds
    /// the old and the new ones, with no old one for an object that the edit
    /// changed, and `renamed` those of a turtle or a chart that goes on.
    fn restore_renamed(
        &mut self,
        log: Log,
        snapshot: bool,
        styles: Option<FileObjectStyles>,
        pairs: &[(String, String)],
        renamed: Option<(&str, &str)>,
    ) -> Result<(), String> {
        self.restore_accepted(log, snapshot, styles, pairs, renamed, |_, _, _| Ok(()))
    }

    /// `restore_renamed` when `accept` takes the replayed construction and its
    /// journal. When it does not, nothing changes.
    fn restore_accepted(
        &mut self,
        log: Log,
        snapshot: bool,
        file_object_styles: Option<FileObjectStyles>,
        pairs: &[(String, String)],
        renamed: Option<(&str, &str)>,
        accept: impl FnOnce(&mut Self, &mut Construction, &mut Log) -> Result<(), String>,
    ) -> Result<(), String> {
        #[cfg(test)]
        if let Some(e) = self.fail_rebuilds.clone() {
            self.notice = Some(format!("Nie można odtworzyć konstrukcji: {e}"));
            return Err(e);
        }
        let replayed = self.replay(&log).and_then(|(mut c, mut kept)| {
            if !snapshot {
                c.carry_tangents_from(&self.construction, pairs);
            }
            accept(self, &mut c, &mut kept).map(|()| (c, kept))
        });
        let (mut c, mut kept) = match replayed {
            Ok(r) => r,
            Err(e) => {
                self.notice = Some(format!("Nie można odtworzyć konstrukcji: {e}"));
                return Err(e);
            }
        };
        let mut published = Vec::new();
        if snapshot {
            // The first read retains the shown flag of a dependent
            // slider but drops its interval. The next one has no show tag.
            for id in c.ids().filter(|&id| c.is_undrawn_scalar_formula(id)) {
                let label = c.label(id);
                if !label.starts_with('\0') && !kept.hidden.contains(label) {
                    kept.hidden.insert(label.to_owned());
                }
            }
            if let Some(unbounded) = kept.without_formula_sliders(&c) {
                (c, kept) = self.replay(&unbounded)?;
            }
            if let Some((replayed, journal)) = kept.reread_fold_types(&c) {
                c = replayed;
                kept = journal;
            }
            if let Some(frozen) = kept.with_saved_functions(&c) {
                if let Ok((replayed, journal)) = self.replay(&frozen) {
                    c = replayed;
                    kept = journal;
                }
            }
            if let Some(seen) = kept.without_unseen(&c) {
                if let Ok((replayed, journal)) = self.replay(&seen) {
                    c = replayed;
                    kept = journal;
                }
            }
            for trace in Arc::make_mut(&mut kept.traces).values_mut() {
                trace.needs_reset = false;
            }
            published = kept.reset_snapshot_records(&mut c)?;
            kept.reset_inequality_helpers(&mut c);
            // An undo step loads the construction again (empty cells show).
            c.forget_blank_cells();
            geo_kernel::expr::with_evaluation_budget(
                geo_kernel::expr::MAX_EVALUATION_WORK,
                || self.read_detached_slider_inputs(&mut c, &mut kept),
            )?;
        }
        if let Some(styles) = file_object_styles {
            self.file_object_styles = styles;
        }
        if snapshot {
            self.detached_steps.clear();
        } else if !self.detached_steps.is_empty() {
            let names = crate::scriptlog::last_names(pairs);
            self.detached_steps = std::mem::take(&mut self.detached_steps)
                .into_iter()
                .filter_map(|(label, step)| {
                    let label = names.get(label.as_str()).copied().unwrap_or(&label);
                    c.id(label)
                        .filter(|&id| c.kind(id) == Kind::Point)
                        .map(|_| (label.to_owned(), step))
                })
                .collect();
        }
        let carried = protocol::carried_step(&self.construction, &c);
        if !snapshot {
            c.carry_turtles_from(&self.construction, renamed);
            c.carry_chart_parts_from(&self.construction, renamed);
        }
        let mut slots = Vec::new();
        if !snapshot {
            slots = self.boundary_outputs.slot_states(&self.construction);
            let names = crate::scriptlog::last_names(pairs);
            for state in &mut slots {
                if let Some(&name) = names.get(state.label.as_str()) {
                    name.clone_into(&mut state.label);
                }
            }
            // A new definition follows its inputs.
            let defined = |label: &str| {
                pairs
                    .iter()
                    .any(|(old, new)| old.is_empty() && new == label)
            };
            c.carry_unreached_readers_from(&self.construction, |label| {
                (!defined(label)).then(|| names.get(label).copied().unwrap_or(label))
            });
        }
        self.install_replay(c, kept, snapshot);
        let mut freed = Vec::new();
        let released =
            self.boundary_outputs
                .keep_slot_states(&mut self.construction, &slots, |label| {
                    freed.push(label.to_owned());
                });
        for label in freed {
            self.log
                .record_saved_property(Property::FreedListPoint { label });
        }
        if released {
            self.objects_changed();
        }
        self.present_restored_outputs(published);
        if snapshot {
            self.reset_undrawn_turtles();
            self.step_after_undo();
        } else {
            self.construction.go_to_step(carried);
        }
        Ok(())
    }

    fn install_replay(&mut self, mut c: Construction, mut kept: Log, snapshot: bool) {
        // A replay builds attachments against the default view. Carry the
        // live transform through both pin and unpin, including undo/redo.
        let pinned = |doc: &Construction| {
            doc.ids().any(|id| {
                doc.kind(id) == Kind::PenStroke && doc.attached_stroke_source(id).is_some()
            })
        };
        if c.holds_outputs() || pinned(&c) || pinned(&self.construction) {
            self.carry_view(&mut c);
        }
        if !snapshot {
            c.carry_cut_strokes_from(&self.construction);
        }
        // Ordinary replays keep the live frame. Undo and redo start at
        // a saved value, without carrying a later direction, accumulator
        // or the automatic stop of an increasing-once animation.
        if snapshot {
            c.keep_runtime_after_undo(&self.construction);
        } else {
            c.carry_animations_from(&self.construction);
        }
        let selected = self
            .selected
            .filter(|id| id.index() < self.construction.len())
            .map(|id| self.construction.label(id).to_owned());
        self.selected = selected.and_then(|l| c.id(&l));
        // A label can be reused later; it must not come back hidden, nor
        // with its label moved.
        kept.hidden.retain(|l| c.id(l).is_some());
        kept.protocol.breakpoints.retain(|l| c.id(l).is_some());
        kept.views.retain(|l| c.id(l).is_some());
        if kept.traces.keys().any(|l| c.id(l).is_none()) {
            Arc::make_mut(&mut kept.traces).retain(|l, _| c.id(l).is_some());
        }
        if self
            .label_presentation
            .offsets
            .keys()
            .chain(self.label_presentation.slider_animation.keys())
            .any(|l| c.id(l).is_none())
        {
            let presentation = Arc::make_mut(&mut self.label_presentation);
            presentation.offsets.retain(|l, _| c.id(l).is_some());
            presentation
                .slider_animation
                .retain(|l, _| c.id(l).is_some());
        }
        Self::prune_file_object_styles(&mut self.file_object_styles, &c);
        self.boundary_outputs = kept.boundary_outputs(&c);
        // The end of the read removes the points (`end_read_of_roots`).
        self.boundary_outputs.set_deferred(snapshot);
        self.construction = c;
        // the exceptions of a replay were reported when they happened
        self.construction.replace_update_exception(None);
        self.apply_options();
        self.objects_changed();
        self.log = kept;
        self.gesture = None;
        self.notice = None;
        self.version += 1;
        self.rebuilds += 1;
        self.release_outputs();
        // The next frame finds no change in a view that the replay took over.
        if self.construction.first_locus_view().is_some() {
            // Only an update removes a point.
            self.boundary_outputs.set_deferred(true);
            self.grow_after_sampling_view();
            self.boundary_outputs.set_deferred(snapshot);
        }
    }

    /// Gives `c`, which a replay made in the default view, the live one.
    fn carry_view(&self, c: &mut Construction) {
        let [xmin, xmax, ymin, ymax, xs, ys] = self.construction.view();
        c.set_view(xmin, xmax, ymin, ymax, xs, ys);
        c.set_second_view(self.construction.second_view());
        c.set_window_size(self.construction.window_size());
    }

    /// The same for the window in which the command that made `id` looks for
    /// its roots.
    fn carry_root_view(&self, c: &mut Construction, id: Id) {
        if matches!(c.def(id), Def::Analysis(def) if def.searches_view()) {
            if let Some([xmin, xmax, ymin, ymax, xs, ys]) = self.construction.first_locus_view() {
                c.set_locus_view(xmin, xmax, ymin, ymax, xs, ys);
            }
        }
    }

    /// The number of points that the root command of `id` has in `made`.
    fn root_points(made: &Construction, id: Id) -> usize {
        match made.def(id) {
            Def::Analysis(def) => def.output_count(made),
            Def::IntersectBoundary(def) if def.interval_index() == Some(0) => {
                let owned = |&other: &Id| made.output_owner(other) == Some(id);
                1 + made.ids_from(id.index() + 1).filter(owned).count()
            }
            _ => 1,
        }
    }

    fn prune_file_object_styles(styles: &mut FileObjectStyles, c: &Construction) {
        // Only another chart takes styles of bars and slices over.
        let lost_parts = |label: &str, style: &geo_import::export::ObjectStyle| {
            let tags = style.preserved.as_deref();
            tags.is_some_and(|tags| tags.has_chart_parts())
                && c.id(label).is_some_and(|id| !c.has_chart_parts(id))
        };
        let needs_pruning = styles.iter().any(|(label, style)| {
            c.id(label).is_none()
                || style
                    .preserved
                    .as_deref()
                    .is_some_and(|properties| properties.has_missing_start_point(c))
                || lost_parts(label, style)
        });
        if needs_pruning {
            Arc::make_mut(styles).retain(|label, style| {
                if c.id(label).is_none() {
                    return false;
                }
                if style
                    .preserved
                    .as_deref()
                    .is_some_and(|properties| properties.has_missing_start_point(c))
                {
                    Arc::make_mut(style)
                        .preserved
                        .as_deref_mut()
                        .expect("missing point in retained properties")
                        .detach_missing_start_points(c);
                }
                if lost_parts(label, style) {
                    if let Some(tags) = &mut Arc::make_mut(style).preserved {
                        tags.drop_chart_parts();
                    }
                }
                true
            });
        }
    }

    pub fn edit_spreadsheet_cell(
        &mut self,
        address: geo_kernel::spreadsheet::Address,
        input: &str,
    ) -> Result<(), String> {
        let result = self.edit_spreadsheet_cell_at(address, input);
        if result.is_ok() {
            if let Some(view) = &mut self.file_spreadsheet_view {
                view.grow_to(address);
            }
        }
        result
    }

    fn edit_spreadsheet_cell_at(
        &mut self,
        address: geo_kernel::spreadsheet::Address,
        input: &str,
    ) -> Result<(), String> {
        if input.is_empty() {
            let Some(id) = self.construction.spreadsheet_cell(address) else {
                return Ok(());
            };
            if self.protected(id) {
                return Ok(());
            }
            if self.holds_fixed_cell(id) {
                // The editor of an emptied cell stores no undo point.
                return self.sheet_step(|w| {
                    w.empty_held_cells(&[address])?;
                    if let Some(tool_use) = &mut w.tool_use {
                        tool_use.changed = false;
                    }
                    Ok(())
                });
            }
            return self.change_sheet(&SheetChange {
                clear: vec![address],
                ..Default::default()
            });
        }
        let typed = input.trim();
        if self.spreadsheet_grid().layout.equals_required
            && !typed.is_empty()
            && !typed.starts_with('=')
            && !(typed.starts_with('"') && typed.ends_with('"'))
            && !spreadsheet_number(typed)
        {
            // The text takes the look of a used cell like any other input.
            let quoted = geo_kernel::script::text::literal(typed);
            return self.define_spreadsheet_cell(address, &quoted);
        }
        let body = typed.strip_prefix('=').unwrap_or(typed).trim();
        // `prepareNewValue`: a cell named in another case (`a1`) is the
        // object itself, which takes the label of the edited cell.
        // `Construction.lookupLabel` takes an object with the exact label first.
        if self.construction.id(&address.label()).is_none() && self.construction.id(body).is_none()
        {
            if let Some(named) = geo_kernel::spreadsheet::Address::parse(&body.to_uppercase())
                .filter(|named| named.label() != body && named.label() != address.label())
            {
                if self.construction.id(&named.label()).is_some() {
                    return self.move_into_cell(&named.label(), address);
                }
            }
        }
        self.define_spreadsheet_cell(address, input)
    }

    /// Runs the edit of a cell. A used cell keeps its class and its look.
    fn define_spreadsheet_cell(
        &mut self,
        address: geo_kernel::spreadsheet::Address,
        input: &str,
    ) -> Result<(), String> {
        let typed = input.trim();
        let body = typed.strip_prefix('=').unwrap_or(typed).trim();
        let used = self.used_cell(address);
        let plain_line = self.holds_plain_line(address);
        // A number typed over a function or over a point that a command made
        // is a line of its own, which tells the class that it makes: the
        // journal can be replayed without the object that was there.
        let c = &self.construction;
        let kept_class = c
            .spreadsheet_cell(address)
            .filter(|&id| c.kind(id) != Kind::Point || !c.def(id).is_free())
            .and_then(|id| c.type_preserving_line(id, body));
        if let Some(line) = kept_class {
            self.run_line(&line)?;
            let label = address.label();
            let input = input.to_owned();
            let property = Property::CellInput { label, input };
            property.apply(&mut self.construction)?;
            self.log.record_saved_property(property);
        } else {
            self.run_line(&geo_kernel::spreadsheet::edit_line(address, input))?;
        }
        // The line stored the undo step, which these belong to.
        if let Some(used) = used {
            self.keep_cell_look(address, &used, input);
        }
        if plain_line {
            self.keep_plain_form(address);
        }
        Ok(())
    }

    /// Deletes an object and everything that depends on it, as one undo step.
    /// A line that created several objects (such as `Tangent`) is deleted as a
    /// whole: the kernel cannot keep one output of it.
    pub fn delete(&mut self, id: Id) -> bool {
        if id.index() >= self.construction.len() {
            return false;
        }
        let label = self.construction.label(id).to_owned();
        // the eraser gives a pen stroke back at undo
        self.keep_place(id, Self::rubbed_place);
        // An object the open tool use placed goes with the use.
        let deleted = self
            .outside_tool_use(|w| match w.construction.id(&label) {
                Some(_) if w.delete_label(&label) => Ok(()),
                Some(_) => Err(String::new()),
                None => Ok(()),
            })
            .is_ok();
        if deleted {
            // the step of the eraser's drag keeps the document
            self.rubbed_out();
        }
        deleted
    }

    /// A new definition of an object the kernel cannot replace in place
    /// (the output of a command or of a tool): the journal with the line in
    /// the place of the entry that made the object, replayed as one undo
    /// step, as `Construction.replace` builds the construction again. Any
    /// other refusal, or a line that cannot take that place, keeps `error`.
    /// A tool's line that failed with `error` because the kernel cannot
    /// redefine in place, run by building the journal again with it in the
    /// place of the old entry, inside the tool use (one undo step with what
    /// follows).
    pub fn redefine_rebuilding(&mut self, line: &str, error: String) -> Result<(), String> {
        let Some(target) = geo_kernel::script::assignment_target(&self.construction, line) else {
            return Err(error);
        };
        let label = self.construction.label(target).to_owned();
        self.begin_tool_use();
        let snapshot = self.copy(&self.log);
        let Some(next) = snapshot.replaced(&label, line) else {
            return Err(error);
        };
        if self.restore_redefined(next, target, line, true).is_err() {
            let _ = self.restore(snapshot);
            return Err(error);
        }
        self.construction.forget_blank_cells();
        if let Some(t) = self.tool_use.as_mut() {
            t.changed = true;
        }
        Ok(())
    }

    fn redefine_by_replay(&mut self, line: &str, error: String) -> Result<(), String> {
        if let Some(chart) = self.kept_chart(line).or_else(|| self.kept_points(line)) {
            // One undo step all the same, as for any other line.
            let label = self.construction.label(chart).to_owned();
            let group = self.begin_event_group();
            self.note_change();
            self.version += 1;
            self.fire_update_labels(&[label]);
            self.end_group(group);
            return Ok(());
        }
        let Some(target) = geo_kernel::script::assignment_target(&self.construction, line) else {
            return Err(error);
        };
        if let Some(refusal) = self.circular_refusal(target, line, &error) {
            return Err(refusal);
        }
        if !Self::requires_redefinition_replay(&error) {
            return Err(error);
        }
        let label = self.construction.label(target).to_owned();
        // Asked of the document as it is before the replay is tried.
        let detached = self.root_detached_by_refusal(target, line);
        let copied = self.root_copied_by_refusal(target);
        let inputs = self.new_inputs(target, line);
        if self.is_read_side(target) || self.regular_polygon_of(target).is_some() {
            return Err(self.fail_redefinition(target, &inputs));
        }
        let points = self.path_points();
        let form = self.construction.equation_form(target).cloned();
        let kind = self.construction.kind(target);
        let line = geo_kernel::script::frozen_freehand_line(&self.construction, line)
            .unwrap_or(line.into());
        let line = self
            .script_polygon_replacement(target, &line)?
            .unwrap_or(line);
        let line = self
            .log
            .new_definition(&mut self.construction, target, &line)
            .unwrap_or(line);
        let mut snapshot = self.copy(&self.log);
        // Construction.replace reloads the current values of random
        // commands that implement SetRandomValue.
        snapshot.record_random_values(&self.construction);
        let (line, slots) = match self.replaced_slots(target, &line) {
            Some((line, later)) => (line, Some(later)),
            None => (line, None),
        };
        let gathered = self.without_points_of(&snapshot, target, slots.is_some());
        let source = gathered.as_ref().unwrap_or(&snapshot);
        // What the new definition reads goes before the object in the protocol.
        let kept = self.log.rhs_of(&label) == line.split_once('=').map(|(_, rhs)| rhs.trim())
            || self.keeps_algorithm(target, &line);
        let is_read = !kept && self.has_children(target);
        let order = is_read
            .then(|| self.order_with_inputs(target, &inputs))
            .flatten();
        // Editing only constants keeps the algorithm and its input order.
        // Moving earlier sets ahead of it loses the counts a spline remembers.
        let unchanged = BTreeSet::new();
        let to_move = if kept { &unchanged } else { &inputs };
        let Some(nexts) = self.replacements(source, target, &line, to_move, order) else {
            return Err(self.fail_redefinition(target, &inputs));
        };
        // Construction.replace (112919f) builds the construction again from
        // XML when the object has an algorithm child. A slider that names the
        // object at an end is read there with the value it has, and the ends
        // of the new class cut it (GeoNumeric.resolveMinMax). The journal
        // has no line for a value that an old end set, so keep it here.
        let was_boolean = self.construction.kind(target) == Kind::Boolean;
        let end_values: Vec<(String, f64)> = if matches!(
            self.construction.kind(target),
            Kind::Boolean | Kind::Number | Kind::Angle
        ) {
            let c = &self.construction;
            c.ids()
                .filter(|&id| id != target && c.is_free_scalar(id) && c.has_slider_bounds(id))
                .filter(|&id| {
                    c.slider_boolean_inputs(id).contains(&Some(target))
                        || c.reads(id).contains(&target)
                })
                .filter_map(|id| match c.value(id) {
                    Value::Number(v) if v.is_finite() => Some((c.label(id).to_owned(), v)),
                    _ => None,
                })
                .collect()
        } else {
            Vec::new()
        };
        let redefinition = self.redefinition(Some(target));
        let untagged = self.untagged_readers(target);
        let locks = self.reader_locks(target);
        let group = self.begin_event_group();
        let before = self.state(snapshot);
        let mut by_slider = false;
        if let Err(refused) = self.restore_replaced(nexts, target, &line, true, &mut by_slider) {
            self.abandon_group(group);
            // The line is refused as before. Desktop 112919f restores the XML
            // it took after `prepareReplace` moved the root command behind
            // the second entry of its point: the point comes back free and
            // undefined, before its command (`root_detached_by_refusal`).
            if let Some(free) = detached.filter(|_| by_slider) {
                self.detach_refused_root(&free);
            } else if let Some((x, y)) = copied.filter(|_| by_slider) {
                // A root that has its value keeps the label: the free
                // element of the restored XML is the one that is renamed
                // (`root_copied_by_refusal`).
                self.copy_refused_root(&label, x, y);
            } else if by_slider || self.construction.read_only_by_sliders(target) {
                // `buildConstruction` reads the XML of the old construction
                // after the failure, as an undo does: a step without a value
                // becomes automatic.
                let notice = self.notice.take();
                let old = self.state(self.copy(&self.log));
                let _ = self.step_back(old, true);
                self.notice = notice;
            } else {
                return Err(refused.unwrap_or_else(|| self.fail_redefinition(target, &inputs)));
            }
            return Err(refused.unwrap_or(error));
        }
        self.read_again_by_default(&untagged);
        self.keep_reader_locks(locks);
        let had_children = redefinition
            .as_ref()
            .is_some_and(protocol::Redefinition::had_children);
        if is_read {
            // The input order is already in the replayed journal. Finish the
            // construction read just as place_redefinition does after a rebuild.
            self.view_ids = None;
            self.construction.read_slider_speed_inputs();
            self.end_read_of_roots(false);
        } else {
            self.order_replayed(redefinition, &label);
        }
        if let Some(later) = slots.filter(|_| !had_children) {
            self.boundary_outputs
                .replace_slots(&self.construction, &label, later);
        }
        self.keep_path_points(points);
        self.carry_equation_form(&label, kind, form);
        let class_changed = self
            .construction
            .id(&label)
            .is_some_and(|id| was_boolean != (self.construction.kind(id) == Kind::Boolean));
        for (name, value) in end_values.into_iter().filter(|_| class_changed) {
            let c = &self.construction;
            let Some(id) = c
                .id(&name)
                .filter(|&id| c.is_free_scalar(id) && c.has_slider_bounds(id))
            else {
                continue;
            };
            // A reversed interval leaves the number undefined, as the read does.
            let Value::Number(now) = c.value(id) else {
                continue;
            };
            let kept = c.clamp_slider(id, value);
            if kept != now && self.construction.set_number(id, kept).is_ok() {
                self.log.record_set(&name, Setting::Number(kept));
            }
        }
        // `Construction.replace` builds from the saved form: no cell stays empty.
        self.construction.forget_blank_cells();
        self.note_change_with(|_| before);
        if self.construction.id(&label).is_some() {
            self.fire_update_labels(&[label]);
        }
        self.end_group(group);
        Ok(())
    }

    /// The point that `line` defines by the command it has already, which
    /// `Construction.replace` leaves alone.
    fn kept_points(&self, line: &str) -> Option<Id> {
        let c = &self.construction;
        let target = geo_kernel::script::assignment_target(c, line)?;
        geo_kernel::script::slot_outputs(c, target)?;
        let label = c.label(target);
        let old = format!("{label} = {}", self.log.rhs_of(label)?);
        geo_kernel::script::writes_again(c, &old, line).then_some(target)
    }

    /// The line that puts a command which removes its points in the place of
    /// the one of `target`, with a name for each slot, and the names of the
    /// slots without a root.
    ///
    /// Reference 112919f: `AlgoGeoPointsFunction.updateLabelsFromOld` takes
    /// over the labels of the old points, and `resetLabels` puts the one of
    /// the line first (`B = Roots(f, 1, c)` over `A, B, C` gives `B, A, C`).
    /// The only label of an old command gives indexed ones
    /// (`LabelManager.setLabels`), of which the first point keeps its name.
    /// When something reads the target, the construction is built again from
    /// XML that names the first point alone, and the others with a root take
    /// default labels.
    fn replaced_slots(&self, target: Id, line: &str) -> Option<(String, Vec<(usize, String)>)> {
        let c = &self.construction;
        let old = geo_kernel::script::slot_outputs(c, target)?;
        let rhs = &line[find_top_level(line, '=')? + 1..];
        let (mut scratch, _) = self.log.rebuild().ok()?;
        self.carry_view(&mut scratch);
        let made = exec_definition(&mut scratch, &format!("Probe_ = {rhs}")).ok()??;
        geo_kernel::script::slot_outputs(&scratch, made)?;
        self.carry_root_view(&mut scratch, made);
        let found = Self::root_points(&scratch, made);
        let mut labels: Vec<String> = old
            .iter()
            .map(|id| match id {
                Some(id) if !c.is_freed_output(*id) => c.label(*id).to_owned(),
                _ => String::new(),
            })
            .collect();
        let first = c.label(target);
        let at = labels.iter().position(|label| label == first)?;
        labels.swap(0, at);
        if self.has_algorithm_child(target) {
            labels[1..].fill(String::new());
        } else if labels.len() == 1 {
            let prefix = first.split('_').next().unwrap_or(first);
            let mut used = HashMap::new();
            let is_free = |label: &str| c.id(label).is_none() || label == first;
            let mut index = || crate::scriptlog::clip::index_label(prefix, &mut used, is_free);
            labels.extend((0..found).map(|_| index()).skip(1));
        }
        let old: Vec<String> = labels.clone();
        let is_taken = |label: &str| {
            let gone = |id| {
                geo_kernel::script::slot_outputs(c, id)
                    .is_some_and(|slots| slots.contains(&Some(target)))
            };
            old.iter().any(|own| own == label) || c.id(label).is_some_and(|id| !gone(id))
        };
        let mut free = crate::labels::free_point_labels(is_taken);
        labels.resize(labels.len().max(found), String::new());
        for label in labels[..found].iter_mut().filter(|label| label.is_empty()) {
            *label = free.next()?;
        }
        drop(free);
        let mut later = Vec::new();
        for (slot, label) in labels.iter_mut().enumerate().skip(found) {
            later.push((slot, std::mem::take(label)));
        }
        Some((format!("{{{}}} ={rhs}", labels.join(", ")), later))
    }

    /// The journal `log` for a new definition of the point `target` of a
    /// command that removes its points: `Construction.replace` removes the
    /// command with all its points and what reads the other ones. With
    /// `family` the new command names those points again. `None` for every
    /// other object.
    fn without_points_of(&self, log: &Log, target: Id, family: bool) -> Option<Log> {
        let c = &self.construction;
        let slots = geo_kernel::script::slot_outputs(c, target)?;
        let points = || {
            slots
                .iter()
                .flatten()
                .copied()
                .filter(|&id| !c.is_freed_output(id))
        };
        let labels = points().map(|id| c.label(id).to_owned()).collect();
        let mut next = log.gathered(c.label(target), labels)?;
        if family {
            for point in points().filter(|&id| id != target) {
                for reader in c.direct_dependents(point) {
                    if !c.label(reader).starts_with('\0') {
                        next.remove(c.label(reader), c);
                    }
                }
            }
        }
        Some(next)
    }

    /// Makes the point that `free` names, the line of
    /// `root_detached_by_refusal`, a free point without a value before its
    /// root command, which keeps its other points
    /// (`Log::with_root_detached`), without an undo step
    /// ([`Self::restore_refused`]). The reference rebuilt its construction
    /// here too (`Construction.replace` read the XML it had taken), which
    /// stops the playing objects without a label. A journal that cannot be
    /// written or replayed that way leaves the document as the refusal left
    /// it.
    ///
    /// Desktop 112919f, measured after the refusal right behind the reload:
    /// an undo and a redo change nothing (the history has the one state of
    /// the file), and `SetValue(b, 13)` after them is what it is without
    /// them. An earlier measurement, in which the undo gave the dependent
    /// point again and `SetValue(b, 13)` then named the roots `A B D E`, was
    /// taken with a history that stored the refusal and is superseded.
    ///
    /// The reference still has the old name in the label list of its
    /// algorithm (`AlgoRootsPolynomial.updateLabels` asks for `labels[i]`),
    /// so that `SetValue(b, 13)` renames the free point to `C_{1}`, in the
    /// speed too, and names the roots `A B C D`.
    /// The journal has no place for a name that a vacant slot claims: the
    /// registry of the growing outputs keeps it until the next read
    /// (`BoundaryOutputs::claim_label`).
    fn detach_refused_root(&mut self, free: &str) {
        let Some((label, _)) = free.split_once('=') else {
            return;
        };
        let label = label.trim();
        let first = next_label(Kind::Point, |name| self.construction.id(name).is_some());
        // Asked of the command as it is before the point leaves it.
        let claim = self.slot_of_detached_root(label, &first);
        let snapshot = self.copy(&self.log);
        let Some(next) = snapshot.with_root_detached(label, &first) else {
            return;
        };
        if !self.restore_refused(snapshot, next) {
            return;
        }
        if let Some((owner, slot)) = claim {
            self.boundary_outputs
                .claim_label(&self.construction, &owner, slot, label);
        }
    }

    /// Puts a free point with the coordinates `(x, y)` of the root point
    /// `label` before its root command, under the next free indexed label
    /// (`Log::with_root_copied`), without an undo step
    /// ([`Self::restore_refused`]). `root_copied_by_refusal` has the
    /// measurement and the reason. A journal that cannot be written or
    /// replayed that way leaves the document as the refusal left it.
    fn copy_refused_root(&mut self, label: &str, x: f64, y: f64) {
        // `Construction.getIndexLabel`: the first free index of the prefix,
        // in neither of its two spellings below ten.
        let prefix = label.split('_').next().unwrap_or(label);
        let c = &self.construction;
        let Some(copy) = (1..=c.len() + 1)
            .map(|n| (n, format!("{prefix}_{{{n}}}")))
            .find(|(n, long)| {
                c.id(long).is_none() && (*n >= 10 || c.id(&format!("{prefix}_{n}")).is_none())
            })
            .map(|(_, long)| long)
        else {
            return;
        };
        let snapshot = self.copy(&self.log);
        let Some(next) = snapshot.with_root_copied(label, &copy, x, y) else {
            return;
        };
        self.restore_refused(snapshot, next);
    }

    /// Replays `next`, the journal of the construction that the reference
    /// restored after it refused a line, over the document of `snapshot`,
    /// and returns whether it is the document now. No undo step is recorded
    /// and the redo steps stay.
    ///
    /// Desktop 112919f. The input bar runs
    /// `processAlgebraCommand(..., storeUndo = true)`, which stores undo info
    /// only for a command that succeeded, so `FileAppState` has no
    /// checkpoint for the refusal: the history still ends at the state
    /// before it, and the redo list, which only a stored checkpoint prunes,
    /// is as it was. Measured: right after a reload (one state in the
    /// history) an undo and a redo change nothing; after `SetValue(b, 10)`
    /// the first undo takes the set back and the redo gives the state of the
    /// set, without what the refusal left.
    ///
    /// That is the change without a checkpoint this type already knows
    /// (`unstored_before`, as `without_checkpoint` leaves it): `undo` with
    /// nothing to take back leaves the document, an undo or a redo keeps the
    /// state before the refusal for the way back, and the next step that is
    /// stored starts there. A state that already waits is the older one and
    /// stays. On error the document and the history are unchanged.
    fn restore_refused(&mut self, snapshot: Log, next: Log) -> bool {
        let notice = self.notice.clone();
        // Update scripts of the replay record no step of their own.
        let group = self.begin_event_group();
        let before = self.state(snapshot);
        if self.restore(next).is_err() {
            self.abandon_group(group);
            // The refusal of the line is what the user is told.
            self.notice = notice;
            return false;
        }
        self.construction.forget_blank_cells();
        self.construction.clear_unlabelled_animations();
        if self.unstored_before.is_none() {
            // Style clicks that wait for their step start before it too.
            self.unstored_before = Some(self.style_before.take().unwrap_or(before));
            self.unstored_step = false;
        }
        // What the end of a recorded group does for the journal.
        let replaced = self.construction.take_replaced_tool_conditions();
        self.log
            .forget_tool_conditions(replaced.map(|id| self.construction.label(id)));
        // After the state is kept: the views a script moved go with it.
        self.abandon_group(group);
        true
    }

    /// The first point of the command of the root point `label`, by the
    /// label it has once the point is detached (`first` for the hidden point
    /// of an empty first slot, which `Log::with_root_detached` names so), and
    /// the slot of `label`: what its vacant slot is found by afterwards.
    fn slot_of_detached_root(&self, label: &str, first: &str) -> Option<(String, usize)> {
        let c = &self.construction;
        let id = c.id(label)?;
        let Def::Analysis(def) = c.def(id) else {
            return None;
        };
        let slot = def.removable_slot()?;
        let owner = c.output_owner(id).unwrap_or(id);
        let named = !c.is_freed_output(owner) && !c.label(owner).starts_with('\0');
        let owner = if named { c.label(owner) } else { first };
        Some((owner.to_owned(), slot))
    }

    fn requires_redefinition_replay(error: &str) -> bool {
        [
            "cannot be replaced in place",
            "cannot be installed in place",
            "a tool made other objects with it",
            "requires the original",
            "a replacement must have one visible output",
        ]
        .iter()
        .any(|refusal| error.contains(refusal))
    }

    /// Merges the point `from` into the point `into`: what read `from` reads
    /// `into` and `from` goes, in one undo step (`Construction.replace`, the
    /// release of a point dragged onto another by Attach / Detach). Refused
    /// when `into` depends on `from`.
    pub fn merge_point(&mut self, from: Id, into: Id) -> bool {
        let c = &self.construction;
        if from == into {
            return false;
        }
        let mut ancestors = std::collections::BTreeSet::new();
        let mut stack = vec![into];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            if id == from {
                return false;
            }
            ancestors.insert(c.label(id).to_owned());
            stack.extend(c.reads(id));
        }
        let target = from;
        let is_read = c.direct_dependents(from).next().is_some();
        let (from, into) = (c.label(from).to_owned(), c.label(into).to_owned());
        let snapshot = self.copy(&self.log);
        let Some(next) = snapshot.merged(&from, &into, &ancestors) else {
            return false;
        };
        // As in `lost_commands`.
        let seen = next.without_unseen(&self.construction);
        let next = seen.filter(|_| is_read).unwrap_or(next);
        let group = self.begin_event_group();
        let before = self.state(snapshot);
        let restored = self.restore_accepted(next, false, None, &[], None, |wb, c, log| {
            wb.check_released_labels(c, log)?;
            if let Some(old) = wb.construction.tangents_before(target) {
                c.read_tangents_from(&old, false);
            }
            Ok(())
        });
        if restored.is_err() {
            self.abandon_group(group);
            return false;
        }
        self.note_change_with(|_| before);
        self.end_group(group);
        true
    }

    fn delete_label(&mut self, label: &str) -> bool {
        self.settle_output_labels();
        if let Some(deleted) = self.delete_lost_root(label) {
            return deleted;
        }
        let mut snapshot = self.copy(&self.log);
        snapshot.record_random_values(&self.construction);
        let mut next = self.copy(&snapshot);
        // Where the entry about to go was, so the start points it froze on
        // the lines that stay are written at the same place again (GeoGebra
        // installed them on the lines themselves and keeps them when the
        // locus goes).
        let Some((at, made)) = next.define_entry(label) else {
            return false;
        };
        let made: Vec<String> = made.to_vec();
        // A deletion inside a gesture (the eraser's stroke) keeps it: the
        // whole stroke is one undo step.
        // Only the starts the deleted entry froze are written into the
        // journal: every locus that stays freezes its start again as its
        // own line replays. What is written survives every later rebuild
        // (further deletions, the undo and redo of them), exactly as the
        // construction being replaced had.
        let mut placed = 0;
        for (line, x, y, owner) in self.construction.frozen_line_starts() {
            if made.iter().any(|m| m == &owner) {
                next.keep_frozen_start(at + 1 + placed, &line, x, y);
                placed += 1;
            }
        }
        // a deletion moves nothing in the reference
        next.record_locus_points(&self.construction);
        if !next.remove(label, &self.construction) {
            return false;
        }
        let before = self.state(snapshot);
        let gesture = self.gesture.take();
        let restored = self.restore_after_removal(next);
        self.gesture = gesture;
        if restored.is_err() {
            return false;
        }
        self.note_change_with(|_| before);
        true
    }

    /// Deletes a point without a root that its command does without
    /// (`BoundaryOutputs::keeps_others`), with what reads it. `None` for
    /// every other object.
    fn delete_lost_root(&mut self, label: &str) -> Option<bool> {
        let c = &self.construction;
        let id = c.id(label)?;
        if !self.boundary_outputs.keeps_others(c, id) {
            return None;
        }
        let readers: Vec<String> = c
            .direct_dependents(id)
            .map(|reader| c.label(reader).to_owned())
            .collect();
        let mut snapshot = self.copy(&self.log);
        snapshot.record_random_values(c);
        let mut next = self.copy(&snapshot);
        for reader in &readers {
            if reader.starts_with('\0') || !next.remove(reader, c) {
                return None;
            }
        }
        let before = self.state(snapshot);
        if !readers.is_empty() && self.restore_after_removal(next).is_err() {
            return Some(false);
        }
        if let Some(id) = self.construction.id(label) {
            if self
                .boundary_outputs
                .free_lost_point(&mut self.construction, id)
            {
                let label = label.to_owned();
                self.log
                    .record_saved_property(Property::FreedListPoint { label });
            }
            self.objects_changed();
        }
        self.note_change_with(|_| before);
        Some(true)
    }

    /// Whether `undo` does something: a step to go back to, or the pending
    /// points of a tool use to take away.
    pub fn can_undo(&self) -> bool {
        self.style_before.is_some()
            || self.show_hide_pending()
            || self.tool_use_pending()
            || self.undo.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.undo.can_redo()
    }

    /// The undo steps stored so far; undo and redo leave the count.
    pub(crate) fn stored_steps(&self) -> u64 {
        self.undo.stored()
    }

    /// `App.setUnsaved` for a change that stores no undo step.
    pub fn mark_unsaved(&mut self) {
        self.unsaved_marks += 1;
    }

    pub(crate) fn unsaved_marks(&self) -> u64 {
        self.unsaved_marks
    }

    /// The undo and redo steps held.
    pub fn undo_depth(&self) -> (usize, usize) {
        self.undo.depth()
    }

    /// Steps back. In the middle of a tool use this only takes its pending
    /// points away and is no real undo (`Kernel.undo` calls
    /// `restoreStateForModeStarting`).
    pub fn undo(&mut self) -> bool {
        self.end_show_hide();
        self.finish_style_edits();
        if self.tool_use.is_some() {
            return self.cancel_tool_use();
        }
        if !self.undo.can_undo() {
            // a change that stored no checkpoint stays for the next step
            return false;
        }
        let action = self.undo.next_undo().filter(|s| s.is_action());
        if let Some(step) = action.cloned() {
            self.undo.undo(step.clone());
            self.set_places(&step, true);
            return true;
        }
        // the reference undoes by reading the file again: every object has
        // its list of views
        self.fresh_in_first_view.clear();
        let unstored = self.unstored_before.take();
        // what stored no checkpoint goes with the step, whatever it changed
        let whole = unstored.is_some();
        let mut current = unstored.unwrap_or_else(|| self.state(self.copy(&self.log)));
        if let Some(base) = self.take_trace_base().filter(|_| !whole) {
            current.log = base;
        }
        // A view-only step holds the very journal the document has, so the
        // state kept for redo is view-only too: it never replays either.
        current.view_only = self.undo.undo_is_view_only(|s| s.view_only);
        current.cas_only = self.undo.undo_is_view_only(|s| s.cas_only);
        if self.undo.undo_is_view_only(|s| s.defaults.is_some()) {
            current.defaults = Some(self.defaults.clone());
        }
        self.keep_decor(&mut current, |undo, has| undo.undo_is_view_only(has));
        self.stamp_decor(&mut current);
        current.drag = self.undo.next_undo().and_then(|s| s.drag.clone());
        let Some(prev) = self.undo.undo(current) else {
            return false;
        };
        if self.step_back(prev.clone(), whole).is_err() {
            // Put the stacks back exactly as they were: the step taken
            // above goes back as the redo state it was taken for.
            self.undo.redo(prev);
            return false;
        }
        if prev.drag.is_some() {
            // the pen strokes that the eraser took
            self.set_places(&prev, true);
        }
        true
    }

    /// Goes to the state `next` of a step: the journal is replayed — a
    /// `view_only` step changed no object and holds the very journal the
    /// document has, so it needs none unless `whole`, or a command that is not
    /// listed is lost — and the camera it names is handed to the window. On
    /// error the document stays as it was.
    fn step_back(&mut self, next: UndoState, whole: bool) -> Result<(), String> {
        // the step of a playing animation may be the one taken back
        self.forget_frame_step();
        self.frame_origin = None;
        let same_objects = !whole
            && (next.view_only || next.cas_only)
            // Even when the view changed alone, the objects can have
            // advanced to a different frame since that snapshot.
            && next.stopped.is_empty()
            && !self.construction.has_animations()
            && self.construction.animation_undo_values().is_empty()
            // The very first read of a formula slider can leave its
            // show flag set. A view or CAS step recorded after that read
            // omits the tag, but the earlier checkpoint still has it.
            && next.shown_formulas.is_empty()
            && !self.construction.ids().any(|id| {
                Self::has_unread_slider_inputs(&self.construction, id)
                    || self.construction.is_undrawn_scalar_formula(id) && self.show_flag(id)
            })
            && self.log.unseen_labels(&self.construction).is_empty();
        if same_objects {
            self.notice = None;
        } else {
            // the reference's undo step is a file: no deleted constant
            let log = next
                .log
                .with_tools(&self.log.tools)
                .without_deleted_constants()
                .read_angle_definitions(&self.construction);
            self.construction.replay_in(next.window);
            let (styles, labels) = (next.file_object_styles, next.label_presentation);
            let restored = self.restore_presentation(log, true, styles, labels);
            self.construction.replay_in(None);
            restored?;
            self.stored_window = next.window;
            self.construction
                .restore_animation_undo_values(&next.stopped);
            // Reading an undo file makes the list afresh. With no
            // <show>, GeoList.setParentAlgorithm shows a dependent list,
            // even if the clipboard initially hid its copy.
            let shown: Vec<_> = self
                .log
                .hidden
                .iter()
                .filter(|label| {
                    self.construction.id(label).is_some_and(|id| {
                        self.list_omits_show(id) && !self.construction.is_independent_list(id)
                    })
                })
                .cloned()
                .collect();
            for label in shown {
                self.log.hidden.remove(&label);
            }
            // the reference reads the step's file again: its proofs are
            // decided in the state the step restores
            self.construction.decide_proofs_again();
        }
        self.review_script_consent();
        // an undo step rebuilds the reference's construction from its XML
        // (`clearConstruction`), which stops what has no label
        self.construction.clear_unlabelled_animations();
        self.cas = next.cas;
        if let Some(defaults) = next.defaults {
            self.defaults = defaults;
        }
        self.restore_options(next.options);
        if !same_objects {
            if let Some(order) = next.conic_order {
                let changed = self
                    .construction
                    .restore_conic_intersection_order(&order, true);
                // Rereading a group of common tangents can give its
                // repeated inner line a first label after the initial replay.
                self.settle_output_labels();
                for property in changed {
                    self.log.record_saved_property(property);
                }
            }
        }
        self.restart_locus_copies();
        if !same_objects {
            self.construction
                .read_locus_reader_positions(&next.locus_points);
            self.restored_locus_points = Some((self.undo.position(), next.locus_points));
            // Undo and redo revisit the same stored XML. Going through
            // another checkpoint is not a second save of this one.
            for label in next.shown_formulas {
                if self
                    .construction
                    .id(&label)
                    .is_some_and(|id| self.construction.is_undrawn_scalar_formula(id))
                {
                    self.log.hidden.remove(&label);
                }
            }
            let c = &self.construction;
            let shown = c
                .ids()
                .filter(|&id| c.is_undrawn_scalar_formula(id))
                .map(|id| c.label(id))
                .filter(|label| !label.starts_with('\0') && !self.log.hidden.contains(label))
                .map(str::to_owned)
                .collect();
            self.restored_formula_shows = Some((self.undo.position(), shown));
        }
        self.restore_views(next.view, (next.camera, next.decor), next.other);
        self.read_untagged_looks();
        self.restore_number_drawings();
        // Undo reads the objects with the session defaults in force.
        // A visible slider added to an unopened view can still lack a track.
        self.draw_imported_sliders(&self.defaults.clone());
        if self.construction.forget_transient_slider_inputs() {
            self.release_outputs();
        }
        self.construction.reload_anonymous_placements();
        self.end_read_of_roots(false);
        self.construction.read_slider_speed_inputs();
        self.lock_freed_check_boxes();
        self.read_undo_increments()?;
        self.read_strokes_again();
        self.step_decor = Some(self.decors_now());
        Ok(())
    }

    // A Desktop checkpoint is the XML of the document, read again at undo
    // and redo. `GeoBoolean` starts with `checkboxFixed = true` and its
    // `getStyleXML` writes `<checkbox fixed="true"/>` for a locked box only,
    // so no checkpoint says that a box is free: every `GeoBoolean` is
    // locked again, whoever freed it. That is the lock row or the window,
    // a style no edit touched (`$checkboxStyle`, or a file that said
    // `<checkbox fixed="false"/>`), and the row of a Boolean value with a
    // definition, which has `checkboxFixed` too. A drag step sets places
    // and reads no XML (`set_places`), and a rebuild from the journal is no
    // file either: both leave the box free.
    fn lock_freed_check_boxes(&mut self) {
        let c = &self.construction;
        let edits: Vec<_> = c
            .ids()
            .filter(|&id| c.kind(id) == Kind::Boolean)
            .filter_map(|id| {
                let style = c.checkbox_style(id);
                (!style.fixed).then(|| Property::CheckboxStyle {
                    label: c.label(id).to_owned(),
                    style: geo_kernel::kernel::control::CheckboxStyle {
                        fixed: true,
                        ..style
                    },
                })
            })
            .collect();
        for edit in edits {
            if edit.apply(&mut self.construction).is_ok() {
                self.log.record_saved_property(edit);
                self.version += 1;
            }
        }
    }

    // A Desktop checkpoint reads the XML after restoring all numeric
    // values. No step attribute leaves a new angle at one degree. An
    // undefined expression instead selects automatic stepping. Record
    // that choice so further edits cannot reattach the old expression.
    fn read_undo_increments(&mut self) -> Result<(), String> {
        let c = &self.construction;
        let edits: Vec<_> = c
            .ids()
            .filter(|&id| c.has_slider_bounds(id))
            .filter_map(|id| {
                let step = if c.automatic_option(id) {
                    Some(c.default_slider_step(id)?)
                } else if c.fixed_slider_step(id).is_some_and(f64::is_nan) {
                    None
                } else {
                    return None;
                };
                Some(Property::SliderIncrement {
                    label: c.label(id).to_owned(),
                    step,
                })
            })
            .collect();
        for edit in edits {
            edit.apply(&mut self.construction)?;
            self.log.record_saved_property(edit);
        }
        Ok(())
    }

    /// Steps forward; a tool use in progress is cancelled first (its pending
    /// points were never a step that the redo steps follow from).
    pub fn redo(&mut self) -> bool {
        if !self.undo.can_redo() {
            return false;
        }
        self.cancel_tool_use();
        let action = self.undo.next_redo().filter(|s| s.is_action());
        if let Some(step) = action.cloned() {
            self.undo.redo(step.clone());
            self.set_places(&step, false);
            return true;
        }
        self.fresh_in_first_view.clear();
        let unstored = self.unstored_before.take();
        let whole = unstored.is_some();
        let mut current = unstored.unwrap_or_else(|| self.state(self.copy(&self.log)));
        // As in `undo`: the way back over a view-only step is view-only.
        current.view_only = self.undo.redo_is_view_only(|s| s.view_only);
        current.cas_only = self.undo.redo_is_view_only(|s| s.cas_only);
        if self.undo.redo_is_view_only(|s| s.defaults.is_some()) {
            current.defaults = Some(self.defaults.clone());
        }
        self.keep_decor(&mut current, |undo, has| undo.redo_is_view_only(has));
        self.stamp_decor(&mut current);
        current.drag = self.undo.next_redo().and_then(|s| s.drag.clone());
        let Some(next) = self.undo.redo(current) else {
            return false;
        };
        if self.step_back(next.clone(), whole).is_err() {
            // Put the stacks back exactly as they were: the redo step
            // taken above goes back where it came from.
            self.undo.undo(next);
            return false;
        }
        true
    }

    /// Marks the start of a drag: its moves become a single undo step.
    /// A tool use in progress does not finish: its points go first (see
    /// `outside_tool_use`).
    pub fn begin_gesture(&mut self) {
        self.finish_style_edits();
        self.cancel_tool_use();
        self.forget_view_before_drag();
        self.gesture = Some(Gesture {
            snapshot: self.copy(&self.log),
            conic_order: self.current_conic_order(),
            file_object_styles: self.file_object_styles.clone(),
            label_presentation: self.label_presentation.clone(),
            committed: false,
            drag: None,
            redo: None,
            stroke_cuts: self.construction.stroke_cuts(),
        });
    }

    /// Starts a gesture whose changes belong to the last step.
    pub fn begin_gesture_in_last_step(&mut self) {
        self.begin_gesture();
        if let Some(gesture) = &mut self.gesture {
            gesture.committed = true;
        }
    }

    pub fn end_gesture(&mut self) {
        if self.lost(self.gesture.as_ref().and_then(|g| g.drag.as_ref())) {
            return self.end_gesture_without_step();
        }
        self.store_places();
        self.gesture = None;
        self.forget_view_before_drag();
        self.release_trace();
    }

    /// Ends the drag in progress keeping its changes but not its undo step
    /// (the reference app's drag that stayed within the click threshold,
    /// spec F2; `interact::EVERY_DRAG_IS_A_STEP` off).
    pub fn end_gesture_without_step(&mut self) {
        if let Some(gesture) = self.gesture.take().filter(|g| g.committed) {
            // the undo of the next step takes the drag back too
            self.unstored_before = self.undo.discard_last();
            self.unstored_step = false;
            if let Some(redo) = gesture.redo {
                self.undo.put_redo(redo);
            }
        }
        self.release_trace();
    }

    /// Whether a drag's gesture is open (its moves become its one undo
    /// step). A drag that a pinch suspends and that then goes on opens a
    /// new one.
    pub fn gesture_open(&self) -> bool {
        self.gesture.is_some()
    }

    /// The camera of the drawing, as the window reports it every frame, so
    /// that every undo step carries the view it began from (the reference
    /// app's undo state holds the view settings, spec F3).
    pub fn set_camera(&mut self, camera: Camera) {
        // The window has yet to take over the view a script set.
        if !self.script_view.waits() {
            self.camera = Some(camera);
        }
    }

    /// The camera as the window last reported it.
    pub fn camera(&self) -> Option<Camera> {
        self.camera
    }

    /// Records one undo step for a view change that changed no object: the
    /// journal stays as it is and the step brings the camera `before` back
    /// (`OwnerRules::view_changes_are_steps`; the reference app stores view
    /// changes lazily, spec F3). A view that ended where it began is no
    /// step. A run of them never evicts a construction step
    /// (`Undo::record_view`).
    pub fn record_view_step(&mut self, before: Camera) {
        self.finish_style_edits();
        if self.camera.is_some_and(|now| now != before) {
            let mut state = self.state(self.copy(&self.log));
            state.camera = Some(before);
            self.record_view_undo(state);
            self.step_decor = Some(self.decors_now());
        }
    }

    /// Records the step of a change of the view alone. What stored no
    /// checkpoint before it goes with it, as with every step.
    fn record_view_undo(&mut self, mut before: UndoState) {
        let unstored = self.unstored_before.take();
        self.unstored_step = unstored.is_some();
        if let Some(mut before) = unstored {
            self.stamp_decor(&mut before);
            self.undo.record(before);
        } else {
            before.view_only = true;
            self.stamp_decor(&mut before);
            self.undo.record_view(before, |s| s.view_only);
        }
    }

    /// Records one undo step for the axes or the grid of the view the
    /// document is at, shown or hidden by the style bar or the menu
    /// (`processAxes`, `showAxesCmd` store undo info): `before` comes back
    /// on undo.
    pub fn record_decor_step(&mut self, before: crate::app::Decor, now: crate::app::Decor) {
        self.finish_style_edits();
        if before == now {
            return;
        }
        let mut state = self.state(self.copy(&self.log));
        state.decor = Some(before);
        self.record_view_undo(state);
        if before.axes != now.axes {
            self.set_axes_options(now.axes);
        }
        self.set_decor(now);
        self.step_decor = Some(self.decors_now());
    }

    /// The camera that an undo or redo step restored, once: the window
    /// takes it over as the view it draws.
    pub fn take_restored_view(&mut self) -> Option<Camera> {
        self.take_factor_zoom();
        self.script_view.taken();
        self.restored_view.take()
    }

    /// Abandons the drag in progress and restores the state before it.
    pub fn cancel_gesture(&mut self) {
        let Some(g) = self.gesture.take() else {
            return;
        };
        self.forget_deferred_scripts();
        self.restore_view_before_drag();
        if g.committed {
            // The drag's undo step goes either way: on success the drag is
            // gone, on failure it stays but could not be undone either.
            // Without redo steps of its own it went on with an older step.
            if let Some(redo) = g.redo {
                self.discard_last_step();
                self.undo.put_redo(redo);
            }
            match self.restore_presentation(
                g.snapshot,
                false,
                g.file_object_styles,
                g.label_presentation,
            ) {
                Ok(()) => {
                    if let Some(order) = g.conic_order {
                        self.construction.restore_tangent_order(&order, false);
                    }
                    self.construction.set_stroke_cuts(&g.stroke_cuts);
                }
                Err(why) => self.keep_unrevertable(&why),
            }
        }
    }

    /// Records the undo step for a change that is about to be logged.
    fn note_change(&mut self) {
        self.note_change_with(|w| w.state(w.copy(&w.log)));
    }

    /// Records the first change of the gesture, or one standalone step.
    fn note_change_with(&mut self, before: impl FnOnce(&Self) -> UndoState) {
        match &self.gesture {
            Some(g) if !g.committed => {
                let snapshot = self.copy(&g.snapshot);
                let mut state = self.state_with_conic_order(snapshot, g.conic_order.clone());
                state.file_object_styles = g.file_object_styles.clone();
                state.label_presentation = g.label_presentation.clone();
                let redo = self.undo.take_redo();
                self.record_undo(state);
                if let Some(g) = &mut self.gesture {
                    g.committed = true;
                    g.redo = Some(redo);
                }
            }
            Some(_) => {}
            None => {
                let before = before(self);
                self.record_undo(before);
            }
        }
    }

    /// The polygon whose command also made the segment `id` (one of its
    /// sides, `Segment(A, B, poly)` in the reference), if any.
    pub fn polygon_of_side(&self, id: Id) -> Option<Id> {
        let c = &self.construction;
        if id.index() >= c.len() || c.kind(id) != Kind::Segment {
            return None;
        }
        let label = c.label(id);
        self.log
            .multi_output()
            .find(|g| g[0] != label && g.iter().any(|l| l == label))
            .and_then(|g| c.id(&g[0]))
            .filter(|&p| c.kind(p) == Kind::Polygon)
    }

    /// Selected sides and generated vertices owned by a selected polygon.
    pub fn selected_polygon_outputs(
        &self,
        selected: &BTreeSet<Id>,
        work_left: &mut usize,
    ) -> Option<BTreeSet<Id>> {
        self.log
            .selected_polygon_outputs(self.construction(), selected, work_left)
    }

    pub fn is_visible(&self, id: Id) -> bool {
        if id.index() >= self.construction.len() {
            return true;
        }
        self.can_draw(id)
            && (self.log.is_visible(&self.construction, id)
                || self.shown_by_show_hide(self.construction.label(id)))
    }

    fn can_draw(&self, id: Id) -> bool {
        if self.construction.number_off_drawing(id) {
            return false;
        }
        // `GeoSegment.showInEuclidianView` suppresses a zero-width segment
        // even when its show flag or condition is true.
        if self.construction.kind(id) == Kind::Segment
            && self.construction.drawing_style(id).line_thickness == 0
        {
            return false;
        }
        // GeoBoolean.showInEuclidianView only draws independent checkboxes.
        if self.construction.kind(id) == Kind::Boolean
            && self.construction.checkbox_position(id).is_none()
        {
            return false;
        }
        // GeoNumeric.resolveMinMax makes a slider with coincident bounds
        // undrawable until the bounds separate again.
        if self.construction.kind(id).is_number()
            && matches!(self.construction.slider_bounds(id), [Some(min), Some(max)] if min == max)
        {
            return false;
        }
        if self
            .construction
            .image(id)
            .is_some_and(|image| image.name.is_empty())
        {
            return false;
        }
        self.construction.available_at_step(id)
    }

    /// `ContextMenuGeoElementD.addForAllItems` tests the first object's
    /// `isEuclidianToggleable`. Unlike the properties panel it allows a
    /// locked box plot. The check mark reflects the saved show flag.
    pub(crate) fn menu_show_flag(&self, id: Id) -> Option<bool> {
        let c = &self.construction;
        if !c.exists(id)
            || !self.can_draw(id)
            || (c.kind(id) == Kind::Number && !c.has_slider_bounds(id) && !c.is_drawn_number(id))
            || self.log.condition_source(c.label(id)).is_some()
            || c.tool_condition(id).is_some()
            || !self.is_euclidian_showable(id)
        {
            return None;
        }
        Some(self.show_flag(id))
    }

    /// Visibility of a drawable, as reported by GeoElement.isEuclidianVisible.
    pub fn is_euclidian_visible(&self, id: Id) -> bool {
        id.index() < self.construction.len()
            && self.is_visible(id)
            && self.is_euclidian_showable(id)
    }

    fn is_euclidian_showable(&self, id: Id) -> bool {
        let c = &self.construction;
        if let Some(drawable) = c
            .inherited_scalar_drawing(id)
            .filter(|_| !c.has_slider_track(id))
        {
            return drawable && matches!(c.value(id), Value::Number(v) if v.is_finite());
        }
        match (c.kind(id), c.value(id)) {
            (Kind::ImplicitCurve, _) => true,
            (Kind::List, value) => {
                value.is_defined()
                    && (crate::widget::is_drop_down(c, id)
                        || c.elements(id)
                            .is_some_and(|list| self.list_has_drawable_members(list)))
            }
            (Kind::Angle, Value::Number(n))
                if matches!(c.def(id), Def::Expr(_)) || c.def(id).free_scalar().is_some() =>
            {
                n.is_finite() && c.has_slider_bounds(id)
            }
            (Kind::Number, Value::Number(n)) => {
                n.is_finite()
                    && (c.has_slider_bounds(id)
                        || c.is_function_area(id)
                        || c.chart(id).is_some()
                        || matches!(
                            c.def(id),
                            Def::Measure(geo_kernel::algo::measure::MeasureDef::Slope(_))
                        ))
            }
            (_, Value::FunctionNVar) if c.is_plane_inequality(id) => c.draws_inequality(id),
            (_, Value::Vector { x, y }) => x.is_finite() && y.is_finite(),
            (_, Value::HomogeneousPoint { z, .. }) => z != 0.0,
            (_, value) => value.is_defined(),
        }
    }

    /// Only drawable lists have a show flag in Desktop XML. Use the same
    /// check for the clipboard, history and the graphics view.
    fn list_omits_show(&self, id: Id) -> bool {
        let c = &self.construction;
        c.kind(id) == Kind::List
            && !crate::widget::is_drop_down(c, id)
            && c.elements(id)
                .is_some_and(|list| !self.list_has_drawable_members(list))
    }

    fn list_has_drawable_members(&self, list: geo_kernel::expr::List<'_>) -> bool {
        use geo_kernel::expr::Element;
        let c = &self.construction;
        let mut pending = vec![list];
        while let Some(list) = pending.pop() {
            for (index, element) in list.iter().enumerate() {
                let object = list.object(index);
                match element {
                    Element::Value(Kind::Number, _) => {
                        // GeoNumeric.isDrawable recognizes labelled independent
                        // numbers, but GeoList excludes a visible slider.
                        if !object.is_some_and(|id| {
                            c.def(id).is_free() && !(c.has_slider_bounds(id) && self.is_visible(id))
                        }) {
                            return false;
                        }
                    }
                    Element::Value(Kind::Boolean | Kind::Button | Kind::InputBox, _) => {
                        return false;
                    }
                    Element::List(nested)
                        if !object.is_some_and(|id| crate::widget::is_drop_down(c, id)) =>
                    {
                        pending.push(nested);
                    }
                    _ => {}
                }
            }
        }
        true
    }

    /// `GeoElement.isSetEuclidianVisible`: the show flag of the graphics
    /// view itself, not whether a condition or the current view lets the
    /// object show. The Fix checkbox reads this one.
    /// It also stays while the construction step does not reach the object,
    /// which only `can_draw` asks for (the recording `typed-step-before`).
    pub fn show_flag(&self, id: Id) -> bool {
        if id.index() >= self.construction.len() || !self.construction.exists(id) {
            return false;
        }
        let label = self.construction.label(id);
        !self.log.hidden.contains(label) || self.shown_by_show_hide(label)
    }

    /// Booleans, numbers without an interval and free lists begin hidden
    /// (the constructors of `GeoBoolean`, `GeoNumeric` and `GeoList`).
    fn hide_typed_scalars(&mut self, from: usize) {
        let c = &self.construction;
        self.log.hide_new_booleans(c, from);
        let hidden: Vec<String> = c
            .ids()
            .skip(from)
            .filter(|&id| {
                !c.label(id).starts_with('\0')
                    && (c.is_independent_list(id)
                        || (c.def(id).free_scalar().is_some() || c.is_undrawn_scalar_formula(id))
                            && !c.has_slider_track(id))
            })
            .map(|id| c.label(id).to_owned())
            .collect();
        for label in hidden {
            self.log.hidden.insert(label);
        }
    }

    /// Shows or hides an object in the drawing, as one undo step.
    pub fn toggle_visible(&mut self, id: Id) {
        if id.index() >= self.construction.len() {
            return;
        }
        let label = self.construction.label(id).to_owned();
        if self.hide_shown(&label) {
            return;
        }
        let _ = self.outside_tool_use(|w| {
            // An object the open tool use placed went with it.
            if w.construction.id(&label).is_some() {
                w.record_undo(w.state(w.copy(&w.log)));
                if w.log.hidden.remove(&label) {
                    if let Some(id) = w.construction.id(&label) {
                        w.give_checkbox_position(id);
                    }
                    w.show_slider(&label);
                } else {
                    w.log.hidden.insert(label);
                }
            }
            Ok(())
        });
    }

    fn visible_checkboxes(&self, except: Option<Id>) -> usize {
        let c = &self.construction;
        c.ids()
            .filter(|&other| {
                Some(other) != except
                    && c.checkbox_position(other).is_some()
                    && self.is_visible(other)
            })
            .count()
    }

    fn give_checkbox_position(&mut self, id: Id) {
        if self.construction.checkbox_position(id).is_some() {
            self.position_new_checkbox(id, self.visible_checkboxes(Some(id)));
        }
    }

    fn position_new_checkbox(&mut self, id: Id, visible: usize) {
        let c = &self.construction;
        let mut style = c.checkbox_style(id);
        if style.position.is_some_and(|position| position != [0, 0]) {
            return;
        }
        let y = 5 + 30 * visible;
        style.position = Some([5, (y / 400 * 10 + y % 400) as i32]);
        let property = Property::CheckboxStyle {
            label: c.label(id).to_owned(),
            style,
        };
        if property.apply(&mut self.construction).is_ok() {
            self.log.record_saved_property(property);
        }
    }

    // When a formerly undefined slider is shown again, an inactive
    // MyDouble gets a default endpoint. A live, undefined GeoNumeric
    // stays in place. GeoNumeric.setEuclidianVisible rounds outwards.
    fn show_restored_slider(&mut self, id: Id) {
        let c = &self.construction;
        let Value::Number(value) = c.value(id) else {
            return;
        };
        // The file reader can install an unnamed expression for
        // infinity. A named endpoint still needs its live reference.
        let constants = c.slider_constant_bounds(id);
        let literals = c.slider_literal_bounds(id);
        let missing: [bool; 2] = std::array::from_fn(|i| {
            constants[i].is_some_and(f64::is_infinite)
                || literals[i].is_some_and(f64::is_nan) && c.copied_slider_bounds(id)
        });
        if !value.is_finite() || !missing.contains(&true) {
            return;
        }
        let [lo, hi] = self.default_slider_bounds(c.kind(id) == Kind::Angle);
        let mut bounds = c.slider_bound_sources(id);
        if missing[0] {
            bounds[0] = Some(lo.min(value.floor()).to_string());
        }
        if missing[1] {
            bounds[1] = Some(hi.max(value.ceil()).to_string());
        }
        let edit = Property::SliderBounds {
            label: c.label(id).to_owned(),
            bounds,
        };
        if edit.apply(&mut self.construction).is_ok() {
            self.log.record_saved_property(edit);
        }
    }

    /// `GeoNumeric.setEuclidianVisible`: a free number or angle that is
    /// shown becomes a slider with the interval of the default number or
    /// angle, extended around its value.
    fn show_slider(&mut self, label: &str) {
        let c = &self.construction;
        let Some(id) = c.id(label) else {
            return;
        };
        if c.slider_interval(id).is_some() {
            self.initialise_slider_drawing(id);
            return;
        }
        let Some(value) = c.def(id).free_scalar() else {
            return;
        };
        let angle = c.kind(id) == Kind::Angle;
        if !value.is_finite() {
            return;
        }
        let [min, max] = geo_import::convert::extend_slider_interval(
            value,
            angle,
            self.default_slider_bounds(angle),
        );
        let property = Property::SliderBounds {
            label: label.to_owned(),
            bounds: [Some(min.to_string()), Some(max.to_string())],
        };
        // part of the step of showing it
        if property.apply(&mut self.construction).is_ok() {
            self.log.record_saved_property(property);
            let styles = self.defaults.clone();
            let kind = crate::defaults::kind_of(&self.construction, id);
            if let Some(style) = styles
                .style(kind)
                .filter(|_| !angle && !styles.is_factory())
            {
                for field in [
                    Field::Thickness,
                    Field::LineOpacity,
                    Field::SliderWidth,
                    Field::SliderHorizontal,
                ] {
                    if let Some(value) = crate::defaults::value(style, field) {
                        self.style_property(id, field, &value);
                    }
                }
            }
        }
        self.initialise_slider_drawing(id);
    }

    pub fn toggle_label(&mut self, id: Id) {
        self.toggle_label_in_mode(id);
        self.finish_style_edits();
    }

    pub(crate) fn toggle_label_in_mode(&mut self, id: Id) {
        let c = self.construction();
        if id.index() >= c.len() || matches!(c.kind(id), Kind::Locus | Kind::PenStroke) {
            return;
        }
        let mut style = c.drawing_style(id);
        style.show_label = !style.show_label;
        style.label_edited = true;
        self.edit_drawing_style(id, style);
    }

    fn edit_drawing_style(&mut self, id: Id, style: geo_kernel::kernel::DrawingStyle) {
        if style == self.construction.drawing_style(id) {
            return;
        }
        self.begin_style_edits();
        let label = self.construction.label(id).to_owned();
        self.construction.set_drawing_style(id, style);
        self.log
            .record_saved_property(Property::DrawingStyle { label, style });
        self.version += 1;
    }

    /// Keeps the state before the first of the edits that
    /// `finish_style_edits` stores as one step.
    fn begin_style_edits(&mut self) {
        if self.style_before.is_none() {
            self.style_before = Some(self.state(self.copy(&self.log)));
            self.undo.clear_redo();
        }
    }

    pub(crate) fn finish_style_edits(&mut self) {
        if let Some(before) = self.style_before.take() {
            self.store_step(before);
        }
    }

    /// Where the step of a change made at `before` starts: there, or where
    /// the changes before it that stored no checkpoint start.
    fn start_of_step(&mut self, before: UndoState) -> UndoState {
        let unstored = self.unstored_before.take();
        self.unstored_step = unstored.is_some();
        match unstored {
            // only the change itself knows the default styles it replaced
            Some(unstored) => UndoState {
                defaults: unstored.defaults.or(before.defaults),
                ..unstored
            },
            None => before,
        }
    }

    /// Stores the step of a change made at `before`.
    fn store_step(&mut self, before: UndoState) {
        let mut before = self.start_of_step(before);
        self.stamp_decor(&mut before);
        self.undo.record(before);
        self.step_decor = Some(self.decors_now());
    }

    /// Makes a step of what is in none yet (`Kernel.storeUndoInfo`). For the
    /// replay of recordings that store one after an event.
    pub fn store_undo_point(&mut self) {
        // A caller can explicitly checkpoint the result of a batch of
        // frames (GoldenGenerator). An ordinary timer tick never does.
        let moved = self.frame_origin.as_ref().is_some_and(|(at, values)| {
            *at == self.undo.position() && *values != self.construction.animation_undo_values()
        });
        if self.unstored_before.is_some() || moved {
            let now = self.state(self.copy(&self.log));
            self.store_step(now);
        }
    }

    /// Runs `change` as the reference runs a change that stores no
    /// checkpoint: the next step starts before it, and undo takes it back
    /// with the step before.
    pub(crate) fn without_checkpoint<T>(&mut self, change: impl FnOnce(&mut Self) -> T) -> T {
        self.show_hide_before_step();
        let before = self
            .unstored_before
            .take()
            .or_else(|| self.style_before.take())
            .unwrap_or_else(|| self.state(self.copy(&self.log)));
        let depth = self.undo.depth().0;
        let redo = self.undo.take_redo();
        let out = change(self);
        if self.undo.depth().0 > depth {
            self.undo.discard_last();
        }
        // only a stored checkpoint forgets what was undone
        self.undo.put_redo(redo);
        self.unstored_before = Some(before);
        out
    }

    /// Drops the newest undo step; the change before it that stored no
    /// checkpoint waits again for the next step.
    fn discard_last_step(&mut self) {
        let last = self.undo.discard_last();
        if std::mem::take(&mut self.unstored_step) {
            self.unstored_before = last;
        }
    }

    fn record_undo(&mut self, mut before: UndoState) {
        self.stored_window = self.construction.shown_view();
        self.log.record_locus_points(&self.construction);
        self.log.record_random_values(&self.construction);
        self.show_hide_before_step();
        if let Some(style) = self.style_before.take() {
            // The reference stores no checkpoint for the clicks of the label
            // and visual style tools: the next step starts before them.
            self.unstored_before.get_or_insert(style);
        }
        if self.in_script_group && self.gesture.as_ref().is_none_or(|g| g.committed) {
            // The group of a script records its one step when it ends, and
            // a drag that has recorded its step covers what scripts change.
            return;
        }
        if let Some(base) = self.take_trace_base() {
            before.log = base;
        }
        self.store_step(before);
    }

    pub fn move_point(&mut self, id: Id, x: f64, y: f64) -> bool {
        self.try_move_point(id, x, y).unwrap_or(false)
    }

    /// A valid move can project to the same point on the path. Report
    /// that case separately from an invalid move or a non-movable point.
    pub fn try_move_point(&mut self, id: Id, x: f64, y: f64) -> Option<bool> {
        self.put_point(id, x, y, false, false)
    }

    /// A drag step of the point `id` to `(x, y)`. The reference updates the
    /// cascade at every step (`movePointWithOffset`), so the update scripts
    /// run also when the point stays where it was.
    pub fn drag_point(&mut self, id: Id, x: f64, y: f64) -> bool {
        self.put_point(id, x, y, false, true).unwrap_or(false)
    }

    /// Puts a point that the open tool use placed at `(x, y)` (a point on a
    /// path created where the pointer was), as part of that use.
    pub fn move_pending_point(&mut self, id: Id, x: f64, y: f64) -> bool {
        self.begin_tool_use();
        self.set_point(id, x, y, true)
    }

    fn set_point(&mut self, id: Id, x: f64, y: f64, in_tool: bool) -> bool {
        self.put_point(id, x, y, in_tool, false).unwrap_or(false)
    }

    /// Sets a point; with `update_same` a point that stays where it was
    /// still delivers its update event.
    fn put_point(
        &mut self,
        id: Id,
        x: f64,
        y: f64,
        in_tool: bool,
        update_same: bool,
    ) -> Option<bool> {
        if !in_tool && self.tool_use_pending() {
            // A drag is not part of the use: the use does not finish. The
            // point may be one of its own, gone with it.
            let label = self.construction.label(id).to_owned();
            self.cancel_tool_use();
            match self.construction.id(&label) {
                Some(again) if again == id => {}
                _ => return None,
            }
        }
        if id.index() >= self.construction.len() {
            return None;
        }
        if !in_tool {
            self.keep_place(id, Self::value_place);
        }
        let (x, y) = self.construction.unmeasured_path(id).unwrap_or((x, y));
        // Compared by bits, as the kernel does: `0` to `-0` is a change.
        let bits = |v: Value| match v {
            Value::Point { x, y } | Value::Vector { x, y } => Some([x, y, 1.0].map(f64::to_bits)),
            Value::HomogeneousPoint { x, y, z } => Some([x, y, z].map(f64::to_bits)),
            _ => None,
        };
        // An undefined graph point can still have an x coordinate. The
        // XML snapshot changes when it moves along the undefined part.
        let position = |c: &Construction| {
            bits(c.stored_value(id)).or_else(|| {
                if !matches!(c.def(id), Def::Path(geo_kernel::algo::path::PathDef::On { path }) if c.kind(path) == Kind::Function) {
                    return None;
                }
                let (x, y, z) = c.path_state(id)?.coords();
                Some([x, y, z].map(f64::to_bits))
            })
        };
        let old = position(&self.construction);
        let same = old == Some([x, y, 1.0].map(f64::to_bits));
        // Such an update of a point that stays is a change, as for a number.
        let settles = self.construction.update_settles(id);
        let order = self.before_geometry_change();
        let Ok(recomputed) = self.construction.move_point(id, x, y) else {
            return None;
        };
        // A point on a path goes where the kernel projects the position: it
        // may stay where it was. The cascade of a point that stays can still
        // change values (a kept distribution is shown again): no step of the
        // undo list, but what is cached by the version is out of date.
        if !settles && (same || position(&self.construction) == old) {
            // A projection that ends at its starting point can still
            // simplify the condition shared by the graph's other points.
            // Keep it for replay without adding a separate undo step.
            if self.construction.last_update_requires_replay()
                && matches!(self.construction.def(id), Def::Path(geo_kernel::algo::path::PathDef::On { path }) if self.construction.conditional_graph(path))
            {
                let label = self.construction.label(id);
                self.log
                    .record_update(&self.construction, label, Setting::Point(x, y));
            }
            if recomputed > 0 {
                self.version += 1;
            }
            if update_same && !in_tool {
                self.update_unchanged(id);
            }
            return Some(false);
        }
        // The journal does not have the move yet: the undo step is taken
        // from it as it is.
        let at = self.log.len();
        let group = match &mut self.tool_use {
            Some(t) if in_tool => {
                t.changed = true;
                None
            }
            _ => self.note_geometry_change(order),
        };
        let label = self.construction.label(id).to_owned();
        self.log.before_new_draws(at, |log| {
            log.record_update(&self.construction, &label, Setting::Point(x, y))
        });
        if recomputed > 0 {
            self.grow_boundary_outputs(std::iter::once(id));
        }
        self.version += 1;
        self.trace_updates(&[id]);
        self.trace_moved = Some(label);
        self.fire_update(&[id]);
        self.end_group(group);
        Some(true)
    }

    fn grow_boundary_outputs(&mut self, changed: impl Iterator<Item = Id> + Clone) {
        self.grow_outputs(changed);
    }

    /// What the end of a read does to the outputs of the root commands
    /// (`BoundaryOutputs::end_read`).
    pub(super) fn end_read_of_roots(&mut self, file: bool) {
        let mut changes = Vec::new();
        let (released, gone) =
            self.boundary_outputs
                .end_read(&mut self.construction, file, |change| changes.push(change));
        for change in changes {
            let c = &mut self.construction;
            match change {
                SlotChange::Line(id, line) => {
                    self.log.record_definition(c, c.len(), Some(id), &line);
                }
                SlotChange::Freed(label) => self
                    .log
                    .record_saved_property(Property::FreedListPoint { label }),
            }
        }
        // The hidden points of such a command go with the next rebuild.
        for &first in &gone {
            self.log.forget_command(&self.construction, first);
        }
        if released || !gone.is_empty() {
            self.objects_changed();
        }
    }

    fn grow_outputs(&mut self, changed: impl Iterator<Item = Id> + Clone) {
        let before = self.construction.len();
        let (relabelled, changes) = self.log.grow_boundary_outputs(
            &mut self.construction,
            &mut self.boundary_outputs,
            changed,
        );
        self.follow_output_labels(&changes);
        if relabelled || self.construction.len() != before {
            self.objects_changed();
            // The rows of the existing outputs may name another line now.
            self.rows_at = None;
        }
    }

    /// The point that `rhs` (such as `Intersect(c, f, 2)`) would make now,
    /// without adding it: the line runs on the construction and is rolled
    /// back at once. `None` when it fails or makes no defined point.
    pub fn probe_point(&mut self, rhs: &str) -> Option<(f64, f64)> {
        self.probe_points(rhs).first().copied().flatten()
    }

    /// [`Self::probe_point`] for each output of `rhs`.
    pub(crate) fn probe_points(&mut self, rhs: &str) -> Vec<Option<(f64, f64)>> {
        let c = &mut self.construction;
        let at = c.checkpoint();
        let before = c.len();
        let made = geo_kernel::script::exec(c, &format!("Probe_ = {rhs}")).is_ok();
        let point = |id| match c.value(id) {
            Value::Point { x, y } if made && x.is_finite() && y.is_finite() => Some((x, y)),
            _ => None,
        };
        let points = c.ids().skip(before).map(point).collect();
        // A checkpoint taken just above, with nothing moved since: the
        // rollback cannot be refused.
        let _ = c.rollback(at);
        points
    }

    /// Translates the free points `ids` by `(dx, dy)` within the drag in
    /// progress (`GeoPoint.movePoint` without an end position: a coordinate
    /// that moved by more than `Kernel.MIN_PRECISION` is cleaned at the
    /// fifth decimal, `checkDecimalFraction`). Returns whether anything
    /// moved.
    pub fn translate(&mut self, ids: &[Id], (dx, dy): (f64, f64)) -> bool {
        const MIN_PRECISION: f64 = 1e-5;
        let free = |c: &Construction, id: Id| {
            id.index() < c.len()
                && (matches!(c.def(id), Def::FreePoint { .. })
                    || crate::interact::free_vector(c, id))
        };
        if self.tool_use_pending() && ids.iter().any(|&id| free(&self.construction, id)) {
            self.cancel_tool_use();
        }

        let mut positions = Vec::new();
        for &id in ids {
            if !free(&self.construction, id) {
                continue;
            }
            let (Value::Point { x, y } | Value::Vector { x, y }) = self.construction.value(id)
            else {
                continue;
            };
            let (mut x1, mut y1) = (x + dx, y + dy);
            if dx.abs() > MIN_PRECISION {
                x1 = check_decimal_fraction(x1);
            }
            if dy.abs() > MIN_PRECISION {
                y1 = check_decimal_fraction(y1);
            }
            if x1.is_finite()
                && y1.is_finite()
                && (x.to_bits() != x1.to_bits() || y.to_bits() != y1.to_bits())
            {
                positions.push((id, x1, y1));
            }
        }
        self.move_free_points(&positions)
    }

    pub fn rotate(&mut self, id: Id, center: (f64, f64), angle: f64) -> bool {
        if angle == 0.0 || !angle.is_finite() {
            return false;
        }
        let c = self.construction();
        if crate::interact::turns_itself(c, id) {
            return self.turn(id, center, angle);
        }
        let Some(points) = crate::interact::rotation_points(c, id) else {
            return false;
        };
        let (sin, cos) = angle.sin_cos();
        let positions: Vec<_> = points
            .into_iter()
            .filter_map(|point| {
                let Value::Point { x, y } = c.value(point) else {
                    return None;
                };
                let dx = x - center.0;
                let dy = y - center.1;
                let nx = center.0 + dx * cos - dy * sin;
                let ny = center.1 + dx * sin + dy * cos;
                (nx.is_finite() && ny.is_finite() && (nx != x || ny != y))
                    .then_some((point, nx, ny))
            })
            .collect();
        self.move_free_points(&positions)
    }

    /// Turns an independent object by its own definition within the drag
    /// in progress (`rotateElement`): a free vector takes new coordinates,
    /// a line or conic given by an equation new coefficients.
    fn turn(&mut self, id: Id, center: (f64, f64), angle: f64) -> bool {
        if id.index() >= self.construction.len() {
            return false;
        }
        let order = self.before_geometry_change();
        let Ok(recomputed) = self.construction.turn(id, angle, center) else {
            return false;
        };
        let c = &self.construction;
        let setting = match c.value(id) {
            Value::Vector { x, y } => Setting::Point(x, y),
            Value::Image => match image_corners(c, id) {
                Some(corners) => Setting::ImageCorners(corners),
                None => return false,
            },
            _ => match Setting::coefficients(c, id) {
                Some(setting) => setting,
                None => return false,
            },
        };
        let at = self.log.len();
        let group = self.note_geometry_change(order);
        let label = self.construction.label(id).to_owned();
        self.log.before_new_draws(at, |log| {
            log.record_update(&self.construction, &label, setting)
        });
        if recomputed > 0 {
            self.grow_boundary_outputs(std::iter::once(id));
        }
        self.version += 1;
        self.trace_updates(&[id]);
        self.fire_update(&[id]);
        self.end_group(group);
        true
    }

    /// Move the two points of a two-finger line grab as one update.
    pub(crate) fn move_paired_points(&mut self, points: [(Id, f64, f64); 2]) -> bool {
        self.move_free_points(&points)
    }

    fn move_free_points(&mut self, positions: &[(Id, f64, f64)]) -> bool {
        if positions.is_empty() {
            return false;
        }
        for &(id, ..) in positions {
            self.keep_place(id, Self::value_place);
        }
        let order = self.before_geometry_change();
        let Ok(recomputed) = self.construction.move_points(positions) else {
            return false;
        };
        let at = self.log.len();
        let group = self.note_geometry_change(order);
        self.log.before_new_draws(at, |log| {
            log.record_move_points(&self.construction, positions)
        });
        if recomputed > 0 {
            self.grow_boundary_outputs(positions.iter().map(|&(id, _, _)| id));
        }
        self.version += 1;
        let moved: Vec<Id> = positions.iter().map(|&(id, _, _)| id).collect();
        self.trace_updates(&moved);
        self.fire_update(&positions.iter().map(|&(id, _, _)| id).collect::<Vec<_>>());
        self.end_group(group);
        true
    }

    /// The offset of the label of `id` from its place, in pixels.
    pub fn label_offset(&self, id: Id) -> Option<(f64, f64)> {
        if id.index() >= self.construction.len() {
            return None;
        }
        let old = self
            .label_presentation
            .offsets
            .get(self.construction.label(id))
            .copied();
        let [x, y] = self.construction.appearance(id).label_offset;
        if x.is_none() && y.is_none() {
            return old;
        }
        let (old_x, old_y) = old.unwrap_or_default();
        Some((x.map_or(old_x, f64::from), y.map_or(old_y, f64::from)))
    }

    /// Moves the label of `id` to `offset` pixels from its place; no undo
    /// step (`EuclidianController.moveLabel`).
    pub fn set_label_offset(&mut self, id: Id, offset: (f64, f64)) {
        if id.index() >= self.construction.len() {
            return;
        }
        if !self.in_script_group && self.gesture.as_ref().is_some_and(|g| g.drag.is_some()) {
            self.leave_out_of_steps();
        }
        let label = self.construction.label(id).to_owned();
        let style = self.construction.appearance(id);
        // the offset of a button is its place
        let button = self.construction.kind(id) == Kind::Button;
        if button || style.label_offset.iter().any(Option::is_some) {
            let mut style = style.clone();
            style.label_offset = [Some(offset.0.round() as i32), Some(offset.1.round() as i32)];
            let property = geo_kernel::script::saved::Property::Appearance {
                label,
                style: Box::new(style),
            };
            property
                .apply(&mut self.construction)
                .expect("moving a label does not change a color channel");
            self.log.record_saved_property(property);
        } else if offset == (0.0, 0.0) {
            Arc::make_mut(&mut self.label_presentation)
                .offsets
                .remove(&label);
        } else {
            Arc::make_mut(&mut self.label_presentation)
                .offsets
                .insert(label, offset);
        }
    }

    /// Moves a text while keeping the other presentation properties and its definition.
    pub fn move_text(&mut self, id: Id, movement: TextMove) {
        self.keep_place(id, Self::text_place);
        let Some(style) = self
            .construction
            .text_presentation(id)
            .filter(|s| !self.construction.appearance(id).fixed.unwrap_or(s.fixed))
        else {
            return;
        };
        let (position, offset) = match (movement, style.position) {
            (TextMove::World { x, y }, TextPosition::Origin | TextPosition::World { .. })
                if x.is_finite() && y.is_finite() =>
            {
                let old = match style.position {
                    TextPosition::World { x, y } => (x, y),
                    _ => (0.0, 0.0),
                };
                if (x, y) == old {
                    return;
                }
                (Some(TextPosition::World { x, y }), None)
            }
            (TextMove::Screen { x, y }, TextPosition::Screen { x: old_x, y: old_y }) => {
                let (x, y) = (f64::from(x), f64::from(y));
                if (x, y) == (old_x, old_y) {
                    return;
                }
                (Some(TextPosition::Screen { x, y }), None)
            }
            (TextMove::Offset(offset), TextPosition::Point(_)) if offset != style.offset => {
                (None, Some(offset))
            }
            _ => return,
        };
        self.place_text(id, position, offset);
    }

    fn place_text(
        &mut self,
        id: Id,
        position: Option<TextPosition<&str>>,
        offset: Option<[i32; 2]>,
    ) {
        let label = self.construction.label(id).to_owned();
        let props = TextProperties {
            label: &label,
            overrides: TextOverrides {
                position,
                offset,
                ..TextOverrides::default()
            },
        };
        if props.apply(&mut self.construction).is_ok() {
            self.note_change();
            self.log.record_text_properties(props);
        }
    }

    /// Moves the slider track without changing the slider's number.
    pub fn move_slider(&mut self, id: Id, (x, y): (f64, f64)) {
        self.keep_place(id, Self::track_place);
        let style = self.construction.slider_style(id);
        if style.fixed
            || self.construction.slider_interval(id).is_none()
            || !x.is_finite()
            || !y.is_finite()
        {
            return;
        }
        let position = if style.absolute {
            (x.round().max(0.0), y.round().max(0.0))
        } else {
            (x, y)
        };
        if position == self.construction.slider_position(id, style) {
            return;
        }
        self.place_slider(id, Some(position));
    }

    fn place_slider(&mut self, id: Id, position: Option<(f64, f64)>) {
        let mut style = self.construction.slider_style(id).clone();
        style.position = position;
        self.note_change();
        self.construction.set_slider_style(id, style.clone());
        self.log
            .record_saved_property(geo_kernel::script::saved::Property::SliderStyle {
                label: self.construction.label(id).to_owned(),
                style,
            });
        self.version += 1;
    }

    /// Moves an unlocked checkbox without toggling it or its dependents.
    pub fn move_checkbox(&mut self, id: Id, position: [i32; 2]) {
        let mut style = self.construction.checkbox_style(id);
        let [x, y] = position.map(f64::from);
        if style.fixed
            || self
                .construction
                .checkbox_position(id)
                .is_none_or(|p| p == (x, y))
        {
            return;
        }
        self.keep_place(id, Self::check_box_place);
        style.position = Some(position);
        self.note_change();
        self.construction.set_checkbox_style(id, style);
        self.log
            .record_saved_property(geo_kernel::script::saved::Property::CheckboxStyle {
                label: self.construction.label(id).to_owned(),
                style,
            });
        self.version += 1;
    }

    /// Updates both axes of a button placement in the current drag's undo step.
    pub fn move_button(&mut self, id: Id, x: f64, y: f64, screen: bool) {
        self.keep_place(id, Self::look_place);
        let anchored = crate::start_point::tag(&self.construction, id).is_some();
        let (x, y) = if screen {
            (x.round(), y.round())
        } else {
            (x, y)
        };
        let _ = self.edit_appearance(id, |style| {
            if anchored {
                style.file_tags.insert(
                    "startPoint".into(),
                    crate::widget::anchor_attributes(screen, (x, y)),
                );
            } else {
                style.label_offset = [Some(x as i32), Some(y as i32)];
            }
        });
    }

    pub fn set_number(&mut self, id: Id, v: f64) -> bool {
        self.put_number(id, v, true)
    }

    /// The original literal no longer describes the value in the file.
    /// Keep a previous checkpoint's copy for undo.
    fn discard_number_literal(&mut self, id: Id, label: &str) {
        let c = &self.construction;
        let scalar = c.is_free_scalar(id) && !c.number_off_drawing(id);
        let Some(old) = self.file_object_styles.get(label) else {
            return;
        };
        if !old.literal_expression
            && (!scalar || (!old.untagged && old.layer.is_some() && old.label_mode.is_some()))
        {
            return;
        }
        let styles = Arc::make_mut(&mut self.file_object_styles);
        let style = Arc::make_mut(styles.get_mut(label).expect("existing number style"));
        style.literal_expression = false;
        // A numeric definition can suppress these tags. A set makes
        // the number simple again, with its current drawing defaults.
        if scalar {
            let drawing = c.drawing_style(id);
            style.untagged = false;
            style.show_label.get_or_insert(drawing.show_label);
            style.views.get_or_insert(0);
            style.layer.get_or_insert(drawing.layer);
            style
                .label_mode
                .get_or_insert(geo_kernel::kernel::appearance::default_label_mode(c, id));
        }
    }

    /// Sets a number. The `fire` flag runs its update scripts.
    fn put_number(&mut self, id: Id, v: f64, fire: bool) -> bool {
        if id.index() >= self.construction.len() {
            return false;
        }
        self.keep_place(id, Self::value_place);
        if fire && self.has_immediate_root_update(id) {
            return self.put_number_with_root_update(id, v, false);
        }
        // Compared by bits, as the kernel does. A number that still has the
        // exact decimal it was typed with loses it on any set, which can
        // change what reads it in the last bits even when the value stays:
        // that set is a change too, and it goes into the journal.
        // The reference computes the cascade again even then, which a
        // distribution command whose last build failed shows.
        let same = matches!(self.construction.value(id), Value::Number(old) if old.to_bits() == v.to_bits())
            && self.construction.expression(id).is_none()
            && self.construction.construction_source(id).is_none()
            // The XML reader can leave the number past a lone bound.
            // A subsequent set has to clamp it, even at the same value.
            && self.construction.clamp_slider(id, v).to_bits() == v.to_bits()
            && !self.construction.same_value_update_recomputes(id);
        if same {
            self.construction.update_again(&[id]);
            return false;
        }
        if self.tool_use_pending() {
            // Not part of the open tool use (its points come after every
            // number): the use does not finish.
            self.cancel_tool_use();
        }
        // A slider that stays at the end of its interval does not change,
        // and a replay of the journal records nothing for it either.
        // An explicitly widened MyDouble stays infinite in memory
        // until XML omits that end. Only a value set after that read
        // completes the track immediately.
        let restore = matches!(self.construction.value(id),Value::Number(n) if n.is_infinite())
            && self.construction.typed_slider_source(id).is_none()
            && self.construction.has_slider_track(id)
            && self.show_flag(id);
        let order = self.before_geometry_change();
        let Ok(Some(recomputed)) = self.construction.set_number_if_changed(id, v) else {
            return false;
        };
        let at = self.log.len();
        let group = self.note_geometry_change(order);
        let label = self.construction.label(id).to_owned();
        self.discard_number_literal(id, &label);
        self.log.before_new_draws(at, |log| {
            log.record_update(&self.construction, &label, Setting::Number(v))
        });
        if restore {
            self.show_restored_slider(id);
        }
        if recomputed > 0 {
            self.grow_boundary_outputs(std::iter::once(id));
        }
        self.version += 1;
        self.trace_updates(&[id]);
        self.trace_moved = Some(label);
        if fire {
            self.fire_update(&[id]);
        }
        self.end_group(group);
        true
    }

    fn put_number_with_root_update(&mut self, id: Id, value: f64, notify_unchanged: bool) -> bool {
        let settles = self.construction.update_settles(id);
        let Ok(changed) = self.construction.begin_number_update(id, value) else {
            return false;
        };
        let changed = changed || settles;
        let splines = self.construction.has_splines();
        if !changed && !notify_unchanged {
            return false;
        }
        let group = self.begin_event_group();
        let label = self.construction.label(id).to_owned();
        if changed {
            self.note_change();
            self.discard_number_literal(id, &label);
            if splines {
                self.log.record_set_apart(&label, Setting::Number(value));
            } else {
                self.log.record_set(&label, Setting::Number(value));
            }
            self.version += 1;
            self.trace_moved = Some(label.clone());
        }
        self.run_root_update(&label);
        // The script may rebuild the construction. Find the root again.
        if let Some(id) = self.construction.id(&label) {
            let recomputed = self.construction.finish_number_update(id);
            if changed && splines && !self.construction.last_update_requires_replay() {
                self.log.merge_last_set(&label);
            }
            if recomputed > 0 {
                self.grow_boundary_outputs(std::iter::once(id));
            }
            self.trace_updates(&[id]);
            self.fire_dependent_updates(id);
        }
        self.end_group(group);
        changed
    }

    /// Whether a slider of the construction is playing.
    pub fn is_animating(&self) -> bool {
        self.construction.is_animating()
    }

    /// Whether the reference draws its play button: an object with a
    /// constant speed plays (`needToShowAnimationButton`). One whose speed
    /// is a number object or an expression has no button.
    pub fn has_animation(&self) -> bool {
        self.construction.needs_animation_button()
    }

    /// Plays or pauses the animation, as the reference's play button does
    /// (`AnimationManager.startAnimation` and `stopAnimation`). Pausing
    /// keeps every slider where it is; playing goes on from there.
    pub fn set_animation_running(&mut self, running: bool) {
        self.construction.set_animation_running(running);
        self.forget_frame_step();
        self.version += 1;
    }

    /// One animation frame of the playing sliders at `frame_rate` frames per
    /// second (`AnimationManager.sliderStep`). The values are not journaled,
    /// as the reference does not store animation frames as undo steps; what
    /// the update scripts of a frame change is (see `frame_events`).
    /// Returns whether a value changed.
    pub fn animate(&mut self, frame_rate: f64) -> bool {
        if self.construction.is_animating()
            && self
                .frame_origin
                .as_ref()
                .is_none_or(|(at, _)| *at != self.undo.position())
        {
            self.frame_origin = Some((
                self.undo.position(),
                self.construction.animation_undo_values(),
            ));
        }
        if self.scripts_run() {
            return self.animate_with_scripts(frame_rate);
        }
        let changed = self.construction.animate(frame_rate);
        if changed {
            self.settle_output_labels();
            self.version += 1;
            self.trace_frame();
        }
        changed
    }

    pub fn set_boolean(&mut self, id: Id, value: bool) -> bool {
        self.put_boolean(id, value, false)
    }

    /// `SetValue` of a free Boolean (`GeoBoolean.set`, 112919f). Its
    /// `setValue` starts with `setDefinition(null)`, so the first set of a
    /// Boolean that still has its literal (`k = false`) changes the file
    /// and is an undo step even when the value stays. Once the literal is
    /// gone a set to the same value changes nothing, as before.
    pub(crate) fn set_boolean_value(&mut self, id: Id, value: bool) -> bool {
        self.put_boolean(id, value, true)
    }

    /// Whether the free Boolean `id` is saved with its `<expression>`: the
    /// literal typed in this document, or the one of its file.
    pub(crate) fn has_boolean_literal(&self, id: Id) -> bool {
        let c = &self.construction;
        id.index() < c.len()
            && matches!(c.def(id), geo_kernel::Def::Boolean(_))
            && (c.has_boolean_literal(id)
                || self
                    .file_object_styles
                    .get(c.label(id))
                    .is_some_and(|style| style.literal_expression))
    }

    /// The literal of a file no longer describes the Boolean. A style
    /// without one is left as it was read; the copy of a previous
    /// checkpoint is kept for undo.
    pub(crate) fn discard_boolean_literal(&mut self, label: &str) {
        if !self
            .file_object_styles
            .get(label)
            .is_some_and(|style| style.literal_expression)
        {
            return;
        }
        let styles = Arc::make_mut(&mut self.file_object_styles);
        if let Some(style) = styles.get_mut(label) {
            Arc::make_mut(style).literal_expression = false;
        }
    }

    /// `discards`: a same-value set still drops a literal (`SetValue`).
    fn put_boolean(&mut self, id: Id, value: bool, discards: bool) -> bool {
        if id.index() >= self.construction.len() {
            return false;
        }
        if self.construction.value(id) == Value::Bool(value)
            && !self.construction.same_value_update_recomputes(id)
            && !(discards && self.has_boolean_literal(id))
        {
            self.construction.update_again(&[id]);
            return false;
        }
        if self.tool_use_pending() {
            self.cancel_tool_use();
        }
        let order = self.before_geometry_change();
        let Ok(recomputed) = self.construction.set_boolean(id, value) else {
            return false;
        };
        let at = self.log.len();
        let group = self.note_geometry_change(order);
        let label = self.construction.label(id).to_owned();
        self.discard_boolean_literal(&label);
        self.log.before_new_draws(at, |log| {
            log.record_update(&self.construction, &label, Setting::Boolean(value))
        });
        if recomputed > 0 {
            self.grow_boundary_outputs(std::iter::once(id));
        }
        self.version += 1;
        self.trace_updates(&[id]);
        self.fire_update(&[id]);
        self.end_group(group);
        true
    }
}

#[cfg(test)]
mod animation_tests;
#[cfg(test)]
mod bare_group_tests;
#[cfg(test)]
mod cell_lock_tests;
#[cfg(test)]
mod cell_look_tests;
mod cell_looks;
#[cfg(test)]
mod chart_argument_tests;
#[cfg(test)]
mod chart_copy_tests;
#[cfg(test)]
mod chart_fill_tests;
#[cfg(test)]
mod chart_part_edits_tests;
mod chart_parts;
#[cfg(test)]
mod chart_parts_tests;
#[cfg(test)]
mod chart_redefinition_tests;
#[cfg(test)]
mod chart_size_tests;
#[cfg(test)]
mod chart_style_copy_tests;
pub mod clipboard;
#[cfg(test)]
mod command_name_tests;
#[cfg(test)]
mod control_character_tests;
mod customtools;
mod defaults;
#[cfg(test)]
mod defaults_tests;
#[cfg(test)]
mod detached_slider_tests;
mod detached_steps;
mod drag;
mod editor;
#[cfg(test)]
mod equation_cell_tests;
mod file;
#[cfg(test)]
mod file_tests;
mod fill_lines;
#[cfg(test)]
mod fill_tests;
mod fonts;
#[cfg(test)]
mod freed_slot_tests;
mod image_placement;
mod images;
mod input_box;
pub use input_box::editor_add_degree;
#[cfg(test)]
mod kept_look_tests;
pub mod keys;
mod late;
#[cfg(test)]
mod late_edit_tests;
#[cfg(test)]
mod late_file_tests;
#[cfg(test)]
mod late_line_tests;
#[cfg(test)]
mod late_reader_tests;
#[cfg(test)]
mod late_tests;
#[cfg(test)]
mod locus_copy_tests;
#[cfg(test)]
mod locus_driver_tests;
#[cfg(test)]
mod locus_tests;
#[cfg(test)]
mod nested_command_tests;
#[cfg(test)]
mod number_show_tests;
mod options;
#[cfg(test)]
mod options_tests;
#[cfg(test)]
mod output_slot_tests;
mod pen_trace;
mod properties;
mod protocol;
mod redefine;
pub(crate) use redefine::frozen_object;
mod relation_proof;
pub use relation_proof::RelationProof;
mod rows;
pub use rows::AlgebraGroup;
mod script;
mod script_file;
#[cfg(test)]
mod script_file_tests;
mod sheet;
mod show_hide;
#[cfg(test)]
mod spline_update_tests;
pub use script::get_time::set_local_offset;
pub use script::MAX_DEFERRED as MAX_DEFERRED_SCRIPT_EVENTS;
pub use script::{Consent, ObjectScript, EVENTS as SCRIPT_EVENTS, MAX_SCRIPT_BYTES};
pub use script::{PictureFormat, PictureRequest, PictureTarget};
#[cfg(test)]
mod eraser_events_tests;
#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod redefinition_tests;
#[cfg(test)]
mod reopened_tests;
#[cfg(test)]
mod row_order_tests;
#[cfg(test)]
mod row_size_tests;
#[cfg(test)]
mod save_refusal_tests;
#[cfg(test)]
mod saved_tag_tests;
#[cfg(test)]
mod single_slot_tests;
#[cfg(test)]
mod stated_slot_tests;
#[cfg(test)]
mod tangent_pair_tests;
mod template;
#[cfg(test)]
mod template_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_rounding_tests;
mod trace;
#[cfg(test)]
mod trace_tests;
#[cfg(test)]
mod typed_command_tests;
#[cfg(test)]
mod undefined_group_tests;
#[cfg(test)]
mod undo_after_drag_tests;
#[cfg(test)]
mod undo_of_dragged_kinds_tests;
#[cfg(test)]
mod undo_of_strokes_tests;
#[cfg(test)]
mod unlabelled_equation_tests;
#[cfg(test)]
mod unseen_group_tests;
mod vector_drag;
#[cfg(test)]
mod vector_drag_tests;
mod vector_polygon;
mod views;
#[cfg(test)]
mod views_tests;
mod visual_style;
#[cfg(test)]
mod visual_style_tests;
#[cfg(test)]
mod waiting_group_tests;
mod window;

/// `RelativeCopy.isNumber`: digits with a sign or point, an optional
/// exponent after `E`, and a trailing degree or percent sign.
fn spreadsheet_number(text: &str) -> bool {
    let text = text.trim();
    let text = text.strip_suffix(['°', '%']).unwrap_or(text);
    let standard = |part: &str| {
        let mut chars = part.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if !(first.is_ascii_digit() || matches!(first, '.' | '-' | '+' | '\u{2212}')) {
            return false;
        }
        let mut points = usize::from(first == '.');
        for ch in chars {
            if ch == '.' {
                points += 1;
            } else if !ch.is_ascii_digit() {
                return false;
            }
        }
        points < 2
    };
    // Java's `split` drops trailing empty parts.
    let mut parts: Vec<&str> = text.split('E').collect();
    while parts.len() > 1 && parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    match parts.as_slice() {
        [number] => standard(number),
        [mantissa, exponent] => standard(mantissa) && standard(exponent),
        _ => false,
    }
}

/// The corners of an image placed by coordinates, as the journal keeps
/// them after a turn.
fn image_corners(c: &Construction, id: Id) -> Option<[[f64; 2]; 3]> {
    use geo_kernel::kernel::image::{ImageCorner, ImagePlacement};
    let ImagePlacement::World { corners, .. } = c.image(id)?.placement else {
        return None;
    };
    let mut out = [[0.0; 2]; 3];
    for (slot, corner) in out.iter_mut().zip(corners) {
        let Some(ImageCorner::Coordinates(xy)) = corner else {
            return None;
        };
        *slot = xy;
    }
    Some(out)
}
