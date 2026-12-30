//! The state of the window: the document, the camera, the active tool, the
//! input row and the open panels, and what a finished tool or the input row
//! does to them. The window (`geo-app`) draws it and feeds it input.

use crate::errors;
use crate::geom::Rect;
use crate::gesture::Gesture;
use crate::interact::{Drag, Hold, ViewTransform};
use crate::keyboard::Keyboard;
use crate::layout::{Overlays, Regions};
use crate::metrics::Metrics;
use crate::options::{Opt, Plane};
use crate::properties::EditError;
use crate::snap::Snap;
use crate::text::{self, Label};
use crate::tools::{Outcome, Tool, ToolState};
use crate::view::Camera;
use crate::workbench::Workbench;
use geo_kernel::kernel::Id;
use std::cell::RefCell;

/// Which parts of the plane decoration are shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decor {
    pub grid: bool,
    pub axes: bool,
}

impl Decor {
    pub fn for_document(wb: &Workbench) -> Self {
        let axes = Plane::of(wb.options())
            .shown_axes()
            .into_iter()
            .any(|axis| axis);
        wb.file_view()
            .map_or(Self { grid: true, axes }, |view| Self {
                grid: view.grid,
                axes: view.axes.into_iter().any(|axis| axis),
            })
    }
}

/// A change of view requested outside the drawing code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewRequest {
    /// The view a document opens with.
    Initial,
    Standard,
    /// Fit all objects.
    Fit,
    /// What the dimensions of the options dialog say.
    Show(crate::view::Camera),
}

/// Rules where the window differs or once differed from the reference app,
/// one named switch each. `OURS` is what the window runs; it follows the
/// reference in every switch but `undefined_result_notice`. `REFERENCE` is
/// kept for the tests that compare with its observed behaviour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnerRules {
    /// `hit::SIDE_TAKES_THE_POLYGON`.
    pub side_takes_the_polygon: bool,
    /// `interact::REFUSED_DRAG_NOTICE`.
    pub refused_drag_notice: bool,
    /// With the touch profile the window says so when a finished tool made
    /// only undefined objects, of which the drawing shows nothing. The
    /// reference app says nothing, and neither does the desktop profile.
    pub undefined_result_notice: bool,
    /// `interact::EVERY_DRAG_IS_A_STEP`.
    pub every_drag_is_a_step: bool,
    /// Every view change is one undo step right after its gesture (spec
    /// F3). The reference app stores view changes lazily: a drag's at its
    /// release, a run of wheel or keyboard zooms at the next canvas press
    /// (the wheel alone adds no step), a zoom-tool click's when the tool
    /// is left, and a zoom button's never.
    pub view_changes_are_steps: bool,
    /// The wheel zooms by one fixed `camera::WHEEL_ZOOM_FACTOR` per event,
    /// whatever its delta (`wrapMouseWheelMoved`). Ours keeps the zoom
    /// proportional to the scroll amount (spec D2), x1.1 a notch.
    pub wheel_zoom_fixed_per_event: bool,
    /// The dead bands of a pinch: the reference app's zoom step waits for
    /// 10 px of changed finger distance and its pan for 5 px of a moved
    /// midpoint (`twoTouchMoveCommon`). Ours tracks the fingers exactly
    /// (spec H4).
    pub pinch_bands: crate::camera::PinchBands,
    /// A pan locks to one axis — within the first 40 px of the drag a move
    /// of more than 5 px within ±25° of an axis locks that axis until the
    /// other component exceeds 50 px (`SnapController`, spec D13). Ours
    /// keeps both axes free.
    pub pan_axis_lock: bool,
    /// The smallest and largest scale the view allows (spec D15).
    pub scale_limits: crate::view::ScaleLimits,
}

impl OwnerRules {
    pub const OURS: OwnerRules = OwnerRules {
        side_takes_the_polygon: crate::hit::SIDE_TAKES_THE_POLYGON,
        refused_drag_notice: crate::interact::REFUSED_DRAG_NOTICE,
        undefined_result_notice: true,
        every_drag_is_a_step: crate::interact::EVERY_DRAG_IS_A_STEP,
        view_changes_are_steps: false,
        wheel_zoom_fixed_per_event: true,
        pinch_bands: crate::camera::PinchBands::REFERENCE,
        pan_axis_lock: true,
        scale_limits: crate::view::ScaleLimits::REFERENCE,
    };
    pub const REFERENCE: OwnerRules = OwnerRules {
        side_takes_the_polygon: false,
        refused_drag_notice: false,
        undefined_result_notice: false,
        every_drag_is_a_step: false,
        view_changes_are_steps: false,
        wheel_zoom_fixed_per_event: true,
        pinch_bands: crate::camera::PinchBands::REFERENCE,
        pan_axis_lock: true,
        scale_limits: crate::view::ScaleLimits::REFERENCE,
    };
}

/// An active edit of a linked canvas input box.
pub struct InputBoxEdit {
    pub label: String,
    pub text: String,
    pub request_focus: bool,
    pub changed: bool,
}

/// The redefine dialog a double click opens (`DialogManagerD
/// .showRedefineDialog`): the object's name description as the title and
/// its redefine string (`getRedefineString(false, true)`) to edit.
pub struct RedefineDialog {
    pub object: Id,
    pub title: String,
    pub text: String,
    pub error: Option<String>,
    pub inline: bool,
    original: String,
    head: String,
    definition: geo_kernel::Def,
    rebuilds: u64,
}

pub(crate) struct PointDefinitionDraft {
    input: String,
    pub(crate) point: Id,
    definition: geo_kernel::Def,
    rebuilds: u64,
}

pub struct App {
    pub wb: Workbench,
    pub(crate) views: crate::view_state::ViewStates,
    /// `Workbench::layout_changes` as the panels last saw it.
    pub(crate) seen_layout: u64,
    pub show_cas: bool,
    pub show_spreadsheet: bool,
    pub spreadsheet_editor: Option<crate::spreadsheet::Editor>,
    pub protocol: crate::protocol::Panel,
    pub spreadsheet_analysis:
        Result<Option<crate::spreadsheet::Analysis>, crate::spreadsheet::AnalysisError>,
    pub(crate) spreadsheet_document_generation: u64,
    pub cas_editor: Option<crate::cas::Editor>,
    /// The owner's rules where the window differs from the reference app.
    pub rules: OwnerRules,
    /// `None` until the first frame, when the size of the area is known.
    pub camera: Option<Camera>,
    /// Time of the last camera-driven locus update.
    pub locus_sample_time: Option<f64>,
    /// Time of the last slider animation frame, `None` while nothing plays.
    pub animation_time: Option<f64>,
    /// The frame rate the animation timer paces itself at, from 6 to 30:
    /// only 80% of the time goes into the frames that changed something
    /// (`AnimationManager.adaptFrameRate`).
    pub animation_frame_rate: Option<f64>,
    /// When the animation frame being drawn started.
    pub animation_frame_start: Option<std::time::Instant>,
    /// The work of the last animation frame, its step and the drawing of
    /// the view.
    pub animation_work: Option<std::time::Duration>,
    pub view_request: Option<ViewRequest>,
    pub drag: Option<Drag>,
    /// The move tool's press fell on one of several selected objects.
    pub press_multiple: bool,
    /// Alt was held at the move tool's press.
    pub press_alt: bool,
    /// Shift without Ctrl was held at the last press (`isShiftDown`).
    pub press_shift: bool,
    /// The last press was of the secondary button (`isRightClick`).
    pub press_secondary: bool,
    /// The last primary press fell on the box of a drop-down list, which
    /// takes the press in every tool (`wrapMousePressed`: `getComboBoxHit`).
    pub press_drop_down: bool,
    /// The pointer automaton of the graphics view.
    pub gesture: Gesture,
    /// The sizes of the input profile chosen at start.
    pub metrics: Metrics,
    pub tool: ToolState,
    /// The tool each toolbar group shows (the last one chosen in it).
    pub toolbar: crate::toolbar::Toolbar,
    pub input: String,
    pub(crate) point_definition_draft: Option<PointDefinitionDraft>,
    pub redefine: Option<RedefineDialog>,
    /// The open context menu.
    pub context_menu: Option<crate::context_menu::ContextMenu>,
    pub rename: Option<crate::context_menu::RenameDialog>,
    /// Shift+F10 asked for a context menu; the window places it.
    pub context_menu_request: bool,
    /// The panel Ctrl+Tab gave the focus to.
    pub focused_panel: Option<i32>,
    /// The formula bar of the spreadsheet has the focus while no text of
    /// it is edited: the keys go to the grid, as to a `JTable`.
    pub spreadsheet_grid_focus: bool,
    /// The scroll offset of the spreadsheet grid, as the file saves it.
    pub spreadsheet_scroll: crate::geom::Point,
    /// The saved scroll offset to put into the grid on its next frame.
    pub spreadsheet_scroll_pending: Option<crate::geom::Point>,
    pub input_error: Option<String>,
    pub tool_error: Option<String>,
    pub relation_report: Option<Vec<geo_kernel::algo::predicate::RelationReport>>,
    /// The objects the relation report compares, in the order picked.
    pub relation_labels: Vec<String>,
    /// The symbolic result of each row of the report after "More…"
    /// (`Relation.getExpandedRow`).
    pub relation_details: Vec<Option<String>>,
    pub load_error: Option<String>,
    pub save_error: Option<String>,
    /// Path being edited in the Save As dialog.
    pub save_path: Option<String>,
    /// The objects the script written last does not hold as they are.
    pub script_changes: Vec<String>,
    /// Path of the document opened into this window.
    pub source_path: Option<std::path::PathBuf>,
    /// The File menu and what it waits for.
    pub files: crate::files::Files,
    pub decor: Decor,
    /// The object under the pointer in the drawing area.
    pub hovered: Option<Id>,
    pub focus_input: bool,
    pub focus_point_definition: bool,
    /// The input row's cursor (in characters), kept while the on-screen
    /// keyboard takes the focus for a moment.
    pub input_cursor: usize,
    /// Put the input row's cursor here when it next has the focus.
    pub cursor_request: Option<usize>,
    pub keyboard: Keyboard,
    /// The graphics style bar is open.
    pub style_bar: bool,
    pub properties: Option<crate::properties::Dialog>,
    pub options: Option<crate::options::Dialog>,
    /// The window copies the active view as a picture in this frame.
    pub copy_view: bool,
    /// Where the preferences are kept, if the window was given a place.
    pub preferences: Option<crate::preferences::Store>,
    pub property_selection: crate::selection::Labels,
    /// What the notice of an undefined result speaks of: the objects, and the
    /// `Workbench::rebuilds` in which their ids are good.
    undefined_result: Option<(u64, Vec<Id>)>,
    /// The copied objects; a document that is loaded leaves them.
    pub clipboard: Option<crate::workbench::clipboard::Clipboard>,
    /// The last press was in the spreadsheet: the clipboard and the keys of
    /// the selected objects are the spreadsheet's.
    pub spreadsheet_focus: bool,
    /// How often the traces were erased by hand.
    pub trace_erasures: u64,
    /// Reused storage for the selected objects of a frame.
    pub selection_buffer: Vec<Id>,
    /// The text of the number dialog.
    pub number_text: String,
    pub control_fields: [String; 3],
    /// The slider dialog's choices beside its interval: an integer slider,
    /// the width of the track (text) and whether the slider is fixed.
    pub slider_integer: bool,
    /// An angle slider (`rbAngle`), its interval typed in degrees.
    pub slider_angle: bool,
    /// The rotation dialog's clockwise choice (`AngleInputDialogD`:
    /// `rbClockWise`); each dialog starts counterclockwise.
    pub rotate_clockwise: bool,
    /// The rotation dialog's first text: the last accepted angle that ends
    /// with a degree sign (`InputDialogRotateD.defaultRotateAngle`).
    pub rotate_angle_text: String,
    pub slider_width: String,
    pub slider_fixed: bool,
    /// The objects the checkbox dialog will hide with its checkbox
    /// (`CheckboxCreationDialog`: the selected objects and those added).
    pub checkbox_targets: Vec<String>,
    pub control_focus: bool,
    /// The LaTeX box of the text dialog, and whether typing may still tick
    /// it (`TextInputDialogD.mayDetectLaTeX`).
    pub text_latex: bool,
    pub text_detect_latex: bool,
    pub inspector: Option<crate::editor::Inspector>,
    pub image_request: Option<crate::editor::ImageRequest>,
    pub image_path: String,
    pub(crate) style_source: Option<String>,
    pub rotation_center: Option<String>,
    pub press_rotation: Option<Drag>,
    /// The stroke being drawn: the points of the pen in pixels of the
    /// drawing (`EuclidianPen.penPoints`), or the samples of a freehand tool
    /// in the coordinates of the drawing.
    pub pen_samples: Vec<(f64, f64)>,
    pub pen_started: f64,
    /// The last pen object, its view, document revision and completion time.
    pub pen_group: Option<(Id, crate::views::ViewId, u64, f64)>,
    /// The label and current contents of the active canvas editor.
    pub input_box_edit: Option<InputBoxEdit>,
    /// Where the regions were in the last frame.
    pub regions: Regions,
    /// The widgets over the graphics view in the last frame.
    pub overlays: Overlays,
    /// The buttons of the construction over the graphics view in the last frame.
    pub button_overlays: Overlays,
    /// `Workbench::rebuilds` as the drawing last saw it.
    pub seen_rebuilds: u64,
    /// The drawing area and its transform as last painted, and as they were
    /// when the primary button went down: a press is hit-tested against
    /// what the user saw, even if the area changes in that frame.
    pub view: Option<(Rect, ViewTransform)>,
    pub press_view: Option<(Rect, ViewTransform)>,
    /// The slider grip the pointer hit, held even if its knob subsequently moves.
    pub press_slider: Option<Drag>,
    /// What the press of the move tool took of a free vector: the start
    /// point it made can lie farther from the pointer than the head.
    pub press_vector: Option<Drag>,
    /// The press of the move tool took hold of an object.
    pub press_object: bool,
    /// The press of the move tool is one that selects several objects
    /// (`App.hasMultipleSelectModifier`): it takes hold of nothing, and a
    /// click selects the object too or deselects it.
    pub press_adds: bool,
    /// What the construction tool's press did, until its release.
    pub tool_press: Option<crate::toolpress::ToolPress>,
    /// The delete tool's drag is erasing (spec E11).
    pub erasing: bool,
    /// The top left corner of the eraser's square in the area, once the drag
    /// erased (`EuclidianView.deletionRectangle`).
    pub eraser_square: Option<(f64, f64)>,
    /// The view change in progress, for its undo step
    /// (`OwnerRules::view_changes_are_steps`).
    pub view_gesture: crate::camera::ViewGesture,
    /// Two fingers pinched the view in the last frame (the frame's zoom is
    /// the pinch's).
    pub pinching: bool,
    /// The pointer was over the drawing area in the last frame: leaving it
    /// stores a pending view step under the reference's rule
    /// (`wrapMouseExited`).
    pub pointer_on_canvas: bool,
    /// The size in points of the texts of the interface, which the window
    /// sets from the program's option every frame.
    pub gui_font: f32,
    /// The places of the pointers that can pinch — the touches by their
    /// id, the mouse as `MOUSE` — in the area's own whole pixels, for the
    /// pinch's own rule (`camera::Pinch` measures the fingers).
    pub fingers: std::collections::BTreeMap<crate::gesture::PointerId, (f64, f64)>,
    /// The pinch in progress (`twoTouchStart` .. `twoTouchEnd`), while
    /// two fingers hold the view.
    pub pinch: Option<crate::camera::Pinch>,
    pub touch_target: Option<crate::camera::TouchTarget>,
    /// An axis the current drag rescales (`camera::axis_scale`), with the
    /// world value the press grabbed on it.
    pub axis: Option<crate::camera::AxisDrag>,
    /// The rectangle the drag in progress pulls out of the drawing: the
    /// zoom in tool's, or the selection rectangle of a tool that takes what
    /// it encloses (`rectangle::Rectangle`).
    pub rectangle: Option<crate::rectangle::Rectangle>,
    /// The move tool's selection rectangle that selected objects, still
    /// shown until the next press: a transformation or the fit line tool
    /// chosen meanwhile takes it as its input (`setMode` with
    /// `usesSelectionRectangleAsInput`), with the view it was drawn in.
    pub kept_rectangle: Option<(crate::interact::ViewTransform, crate::rectangle::Selection)>,
    /// The zoom factor the keyboard asked for (Ctrl + plus / minus), about
    /// the last pointer position (spec D14).
    pub key_zoom: Option<f64>,
    /// How the keyboard asked to move or stretch the view.
    pub key_view: Option<crate::shortcuts::KeyView>,
    /// A text field had the keyboard in the previous frame.
    pub was_typing: bool,
    /// The dialog that exports an animated GIF.
    pub animation_export: Option<crate::animation_export::Dialog>,
    /// The dialog that makes or manages custom tools.
    pub tool_dialog: Option<crate::tool_dialog::Dialog>,
    /// Where the labels were painted in the last frame, in the area's
    /// coordinates and painting order (the buffer is reused).
    pub label_rects: RefCell<Vec<(Id, Rect)>>,
    /// The painted bodies of text objects, in the area's coordinates.
    pub text_rects: RefCell<Vec<(Id, Rect)>>,
    /// Reused storage for this frame's visible InputBox rectangles.
    pub input_box_rects: Vec<(Id, Rect)>,
    /// The drop-down list whose options are open under its box.
    pub open_drop_down: Option<Id>,
    /// The zoom tool that clicked, the view before its first click and the
    /// document it was of (`toggleModeChangedKernel`): stored as one undo
    /// step when the tool is left (`endOfMode`).
    pub zoom_clicks: Option<(Tool, Camera, u64)>,
    /// Active view, start and target camera, and start time for a factor zoom.
    pub script_zoom: Option<(Camera, Camera, f64)>,
}

impl App {
    /// How new and dragged free points are captured to the grid at
    /// `xscale` / `yscale` pixels per unit (on while the grid or the axes
    /// are shown; each axis captures by its own step).
    pub fn snap(&self, xscale: f64, yscale: f64) -> Snap {
        Snap::with_options(
            &self.metrics,
            [xscale, yscale],
            self.decor.grid || self.decor.axes,
            Opt::PointCapturing.code(self.wb.options()),
            &Plane::of(self.wb.options()),
        )
    }

    /// Whether a dialog has the keyboard and the pointer.
    pub fn modal(&self) -> bool {
        self.properties.is_some()
            || self.options.is_some()
            || self.rename.is_some()
            || self.wb.script_error().is_some()
    }

    /// The borders of the view: left, right, bottom, top.
    pub fn view_borders(&self) -> Option<[f64; 4]> {
        let v = self.view.as_ref()?.1.view();
        Some([v.xmin, v.xmax, v.ymin, v.ymax])
    }

    /// Moves one border of the view (`OptionsEuclidianD`, "Dimensions").
    /// A border that names an object makes the view follow it, as the
    /// reference's min/max objects do.
    pub fn set_view_border(&mut self, at: usize, raw: &str) -> Result<(), EditError> {
        let mut borders = self.view_borders().ok_or(EditError::InvalidValue)?;
        let value = crate::options::expression(raw)
            .or_else(|| self.wb.construction().numeric_value(raw))
            .ok_or(EditError::InvalidValue)?;
        *borders.get_mut(at).ok_or(EditError::InvalidValue)? = value;
        let [xmin, xmax, ymin, ymax] = borders;
        let (rect, _) = self.view.as_ref().ok_or(EditError::InvalidValue)?;
        let limits = self.rules.scale_limits;
        let scales = [
            f64::from(rect.width()) / (xmax - xmin),
            f64::from(rect.height()) / (ymax - ymin),
        ];
        if scales
            .iter()
            .any(|&s| !(limits.min..=limits.max).contains(&s))
        {
            return Err(EditError::InvalidValue);
        }
        let mut camera = crate::view::Camera {
            cx: (xmin + xmax) / 2.0,
            cy: (ymin + ymax) / 2.0,
            xscale: scales[0],
            yscale: scales[1],
        };
        // a locked ratio widens the narrower side about the centre
        // (`updateBounds`), here rather than after the step is recorded
        if let Some(ratio) = Plane::of(self.wb.options()).ratio {
            camera.lock_ratio(ratio, limits);
        }
        // The four objects of the view, in the saved order
        // (xMin, yMin, xMax, yMax): those saved, or the numbers now.
        let saved = self
            .wb
            .options()
            .view_bounds(geo_import::options::Section::View);
        let mut sources = match saved {
            Some(bounds) => bounds.map(str::to_owned),
            None => [xmin, ymin, xmax, ymax].map(|value| value.to_string()),
        };
        sources[[0, 2, 1, 3][at]] = raw.trim().to_owned();
        self.wb.store_view_bounds(sources);
        self.view_request = Some(ViewRequest::Show(camera));
        Ok(())
    }

    /// Whether the axes keep a ratio of their own (`isLockedAxesRatio`):
    /// the ratio field is then disabled.
    pub fn axes_ratio_locked(&self) -> bool {
        Plane::of(self.wb.options()).ratio.is_some()
    }

    /// Gives the axes a ratio (`setCoordSystem` of "xAxis : yAxis").
    /// Refused while the ratio is locked, whose field the reference
    /// disables.
    pub fn set_axes_ratio(&mut self, raw: &str) -> Result<(), EditError> {
        if self.axes_ratio_locked() {
            return Err(EditError::InvalidValue);
        }
        let ratio = crate::options::ratio(raw).ok_or(EditError::InvalidValue)?;
        let mut camera = self.camera.ok_or(EditError::InvalidValue)?;
        let limits = self.rules.scale_limits;
        if !(limits.min..=limits.max).contains(&(camera.xscale * ratio)) {
            return Err(EditError::InvalidValue);
        }
        camera.lock_ratio(ratio, limits);
        self.view_request = Some(ViewRequest::Show(camera));
        Ok(())
    }

    pub fn new(wb: Workbench, load_error: Option<String>) -> Self {
        let decor = Decor::for_document(&wb);
        let show_cas = wb.cas_visible_on_open();
        let show_spreadsheet = wb
            .spreadsheet_view()
            .and_then(|view| view.visible)
            .unwrap_or(false);
        // `ViewMenuApplicationD.initItems`: shown on start when the program
        // says so
        let keyboard = Keyboard {
            open: wb.option_value(crate::options::Opt::KeyboardShow) == "true",
            ..Keyboard::default()
        };
        let mut app = App {
            spreadsheet_document_generation: wb.document_generation,
            views: crate::view_state::ViewStates::at(wb.view_at()),
            seen_layout: 0,
            wb,
            show_cas,
            show_spreadsheet,
            spreadsheet_editor: None,
            protocol: Default::default(),
            spreadsheet_analysis: Ok(None),
            cas_editor: None,
            rules: OwnerRules::OURS,
            camera: None,
            locus_sample_time: None,
            animation_time: None,
            animation_frame_rate: None,
            animation_frame_start: None,
            animation_work: None,
            view_request: Some(ViewRequest::Initial),
            drag: None,
            press_multiple: false,
            press_alt: false,
            press_shift: false,
            press_secondary: false,
            press_drop_down: false,
            gesture: Gesture::new(&Metrics::desktop()),
            metrics: Metrics::desktop(),
            tool: ToolState::new(Tool::Move),
            toolbar: Default::default(),
            input: String::new(),
            point_definition_draft: None,
            redefine: None,
            context_menu: None,
            rename: None,
            context_menu_request: false,
            focused_panel: None,
            spreadsheet_grid_focus: false,
            spreadsheet_scroll: crate::geom::Point::new(0.0, 0.0),
            spreadsheet_scroll_pending: None,
            input_error: None,
            tool_error: None,
            relation_report: None,
            relation_labels: Vec::new(),
            relation_details: Vec::new(),
            load_error,
            save_error: None,
            save_path: None,
            script_changes: Vec::new(),
            source_path: None,
            files: Default::default(),
            decor,
            hovered: None,
            focus_input: false,
            focus_point_definition: false,
            input_cursor: 0,
            cursor_request: None,
            keyboard,
            style_bar: false,
            properties: None,
            options: None,
            copy_view: false,
            preferences: None,
            property_selection: Default::default(),
            undefined_result: None,
            clipboard: None,
            spreadsheet_focus: false,
            trace_erasures: 0,
            selection_buffer: Vec::new(),
            number_text: String::new(),
            control_fields: Default::default(),
            slider_integer: false,
            slider_angle: false,
            rotate_clockwise: false,
            rotate_angle_text: "45°".to_owned(),
            slider_width: String::new(),
            slider_fixed: false,
            checkbox_targets: Vec::new(),
            control_focus: false,
            text_latex: false,
            text_detect_latex: true,
            inspector: None,
            image_request: None,
            image_path: String::new(),
            style_source: None,
            rotation_center: None,
            press_rotation: None,
            pen_samples: Vec::new(),
            pen_started: 0.0,
            pen_group: None,
            input_box_edit: None,
            regions: Regions::new(Rect::ZERO, false, &Metrics::desktop()),
            overlays: Overlays::new(),
            button_overlays: Overlays::new(),
            seen_rebuilds: 0,
            view: None,
            press_view: None,
            press_slider: None,
            press_vector: None,
            press_object: false,
            press_adds: false,
            tool_press: None,
            erasing: false,
            eraser_square: None,
            view_gesture: crate::camera::ViewGesture::default(),
            pinching: false,
            pointer_on_canvas: false,
            gui_font: crate::metrics::GUI_FONT,
            fingers: std::collections::BTreeMap::new(),
            pinch: None,
            touch_target: None,
            axis: None,
            rectangle: None,
            kept_rectangle: None,
            key_zoom: None,
            key_view: None,
            was_typing: false,
            animation_export: None,
            tool_dialog: None,
            label_rects: RefCell::new(Vec::new()),
            text_rects: RefCell::new(Vec::new()),
            input_box_rects: Vec::new(),
            open_drop_down: None,
            zoom_clicks: None,
            script_zoom: None,
        };
        app.reset_views();
        app
    }

    /// The object whose label was painted at `(sx, sy)` in the area in the
    /// last frame, the first in painting order
    /// (`EuclidianView.getLabelHit`: `labelRectangle.contains`, no
    /// threshold).
    pub fn label_at(&self, (sx, sy): (f64, f64)) -> Option<Id> {
        let p = crate::geom::Point::new(sx as f32, sy as f32);
        self.label_rects
            .borrow()
            .iter()
            .find(|(id, r)| id.index() < self.wb.construction().len() && r.contains(p))
            .map(|&(id, _)| id)
    }

    /// The selected text under the pointer, or the topmost text there.
    pub fn text_at(
        &self,
        (sx, sy): (f64, f64),
        selected: Option<Id>,
        accept: impl Fn(Id) -> bool,
    ) -> Option<Id> {
        let (x, y) = (sx.trunc() as f32, sy.trunc() as f32);
        let rects = self.text_rects.borrow();
        let mut hits = rects.iter().rev().filter_map(|&(id, r)| {
            (r.left() <= x && x < r.right() && r.top() <= y && y < r.bottom() && accept(id))
                .then_some(id)
        });
        let top = hits.next()?;
        selected
            .filter(|&id| id == top || hits.any(|hit| hit == id))
            .or(Some(top))
    }

    /// Whether a drag moves an object, a label or a slider: the reference is
    /// in its Move mode then, whatever tool is chosen
    /// (`EuclidianView.setMode` returns when the mode stays).
    pub fn drags_object(&self) -> bool {
        self.drag
            .is_some_and(|drag| !matches!(drag.hold(), Hold::Rotation { .. }))
    }

    /// Whether the Move tool holds an object that did not move yet: Escape
    /// changes nothing then either.
    pub fn holds_object(&self) -> bool {
        self.tool.tool() == Tool::Move
            && self.press_object
            && self.gesture.pressed()
            && !self.gesture.dragging()
    }

    /// Abandons the drag in progress: the point or the object goes back, or
    /// the label (whose drag is no undo step) gets its old offset back.
    pub fn cancel_drag(&mut self) {
        if let Some(drag) = self.drag.take() {
            if let Hold::Label { old, .. } = drag.hold() {
                self.wb.set_label_offset(drag.id(), old);
            }
            self.wb.cancel_gesture();
        }
    }

    /// The object that a drag or a press on a slider holds is gone, or a
    /// script lets go of it: the step of what it did ends here.
    pub fn drop_drag(&mut self) {
        self.press_vector = None;
        let dragged = self.drag.take().is_some();
        if self.press_slider.take().is_some() || dragged {
            self.wb.end_gesture();
        }
    }

    /// Chooses the input profile (for example the touch one).
    pub fn set_metrics(&mut self, metrics: Metrics) {
        self.metrics = metrics;
        self.gesture = Gesture::new(&metrics);
        self.gesture.set_pan_lock(self.rules.pan_axis_lock);
    }

    pub fn open_properties(&mut self, id: Id) {
        let c = self.wb.construction();
        if self.property_selection.contains(c.label(id)) {
            self.properties = crate::properties::Dialog::open(
                &self.wb,
                self.property_selection
                    .iter()
                    .filter_map(|label| c.id(label)),
            );
        } else {
            self.properties = crate::properties::Dialog::open(&self.wb, [id]);
        }
    }

    /// Starts an edit of a point's definition through the input row.
    pub fn edit_point_definition(&mut self, id: Id) {
        let c = self.wb.construction();
        if !c.def(id).is_free() || c.appearance(id).fixed == Some(true) {
            return;
        }
        let label = c.label(id);
        let Some(definition) = self.wb.definition(label) else {
            return;
        };
        if label.len().saturating_add(definition.len()) > crate::tools::MAX_PLACED_TEXT_CHARS {
            return;
        }
        let definition = self.wb.shown_definition(label).unwrap_or_default();
        let input = match (c.def(id), c.construction_source(id), c.value(id)) {
            (geo_kernel::Def::FreePoint { .. }, None, geo_kernel::Value::Point { x, y }) => {
                format!("{label} = ({x}, {y})")
            }
            _ => match self.wb.redefinition_head(label) {
                Some(head) => format!("{head} {definition}"),
                None => format!("{label} = {definition}"),
            },
        };
        if input.len() > crate::tools::MAX_PLACED_TEXT_CHARS {
            return;
        }
        self.point_definition_draft = Some(PointDefinitionDraft {
            input: input.clone(),
            point: id,
            definition: c.def(id),
            rebuilds: self.wb.rebuilds(),
        });
        self.input = input;
        self.input_error = None;
        self.cursor_request = Some(self.input.chars().count());
        self.focus_point_definition = true;
    }

    /// A double click on an object (`EuclidianController.handleDoubleClick`):
    /// the move tool, then the properties of a slider or the redefine dialog
    /// of an object that can be redefined.
    pub fn double_click_object(&mut self, id: Id) {
        if self.tool.tool().draws_stroke()
            || matches!(
                self.tool.tool(),
                Tool::Line
                    | Tool::Segment
                    | Tool::Ray
                    | Tool::Vector
                    | Tool::Circle
                    | Tool::Semicircle
                    | Tool::RegularPolygon
            )
        {
            return;
        }
        let label = self.wb.construction().label(id).to_owned();
        self.select_only(None);
        self.select_tool(Tool::Move);
        let c = self.wb.construction();
        let Some(id) = c.id(&label) else {
            return;
        };
        if crate::properties::is_slider(c, id) {
            self.open_properties(id);
            return;
        }
        self.open_redefine(id);
    }

    /// Opens the redefine dialog of `id` unless it is fixed, a free
    /// Boolean, a button or a drop-down list (`handleDoubleClick`).
    pub fn open_redefine(&mut self, id: Id) {
        use geo_kernel::{Def, Kind, Value};
        let c = self.wb.construction();
        let fixed = match c.text_presentation(id) {
            Some(style) => c.appearance(id).fixed.unwrap_or(style.fixed),
            None => c.appearance(id).fixed.unwrap_or(false),
        };
        let kind = c.kind(id);
        if fixed
            || (kind == Kind::Boolean && c.def(id).is_free())
            || matches!(kind, Kind::Button | Kind::InputBox)
            || crate::widget::is_drop_down(c, id)
        {
            return;
        }
        let label = c.label(id);
        let Some(head) = self.wb.redefinition_head(label) else {
            return;
        };
        let text = match (c.def(id), c.construction_source(id), c.value(id)) {
            (Def::FreePoint { .. }, None, Value::Point { x, y }) => {
                format!("({x}, {y})")
            }
            _ => match self.wb.shown_definition(label) {
                Some(definition) => definition,
                None => return,
            },
        };
        if text.len().saturating_add(head.len()) > crate::tools::MAX_PLACED_TEXT_CHARS {
            return;
        }
        let title = format!("{} {label}", crate::tooltip::type_name(c, id));
        self.redefine = Some(RedefineDialog {
            object: id,
            title,
            original: text.clone(),
            text,
            error: None,
            inline: false,
            head,
            definition: c.def(id),
            rebuilds: self.wb.rebuilds(),
        });
    }

    /// A rebuild can reuse the dialog's object slot for an unrelated object.
    pub fn dismiss_stale_redefine(&mut self) {
        if self.redefine.as_ref().is_some_and(|dialog| {
            dialog.rebuilds != self.wb.rebuilds()
                || dialog.object.index() >= self.wb.construction().len()
        }) {
            self.redefine = None;
        }
    }

    /// OK of the redefine dialog (`RedefineInputHandler.processInput`): the
    /// unchanged text closes it, a failed redefinition keeps it open.
    pub fn submit_redefine(&mut self) {
        self.dismiss_stale_redefine();
        let Some(dialog) = self.redefine.as_ref() else {
            return;
        };
        if dialog.text == dialog.original
            && dialog.definition == self.wb.construction().def(dialog.object)
        {
            self.redefine = None;
            return;
        }
        let line = format!("{} {}", dialog.head, dialog.text);
        let forced = self.wb.point_redefinition(&line);
        match self.wb.run_redefinition(forced.as_deref().unwrap_or(&line)) {
            Ok(()) => self.redefine = None,
            Err(e) => {
                if let Some(dialog) = self.redefine.as_mut() {
                    dialog.error = Some(errors::polish(&e));
                }
            }
        }
    }

    /// Apply of the redefine dialog: redefines and keeps the dialog open
    /// on the new definition (`setGeoElement(newGeo)`, `oldString = input`).
    pub fn apply_redefine(&mut self) {
        self.dismiss_stale_redefine();
        let Some(dialog) = self.redefine.as_ref() else {
            return;
        };
        let label = self.wb.construction().label(dialog.object).to_owned();
        let text = dialog.text.clone();
        self.submit_redefine();
        if self.redefine.is_none() {
            if let Some(id) = self.wb.construction().id(&label) {
                self.open_redefine(id);
            }
            if let Some(dialog) = self.redefine.as_mut() {
                dialog.text = text;
            }
        }
    }

    /// Takes over what scripts set of the view: the axes, the grid and the
    /// selection; the camera is returned for the drawing.
    pub fn take_script_view(&mut self) -> Option<crate::view::Camera> {
        if let Some((reports, labels)) = self.wb.take_script_relation() {
            self.relation_details = vec![None; reports.len()];
            self.relation_report = Some(reports);
            self.relation_labels = labels;
        }
        if let Some(decor) = self.wb.take_restored_decor() {
            self.decor = decor;
        }
        if self.wb.take_script_drag_cancellation() {
            self.drop_drag();
        }
        if let Some(labels) = self.wb.take_script_selection() {
            let last = labels.last().and_then(|l| self.wb.construction().id(l));
            self.select_only(last);
            if labels.len() > 1 {
                self.property_selection = labels
                    .into_iter()
                    .take(crate::properties::MAX_EDIT_TARGETS)
                    .collect();
                self.prune_property_selection();
            }
        }
        match self.wb.take_script_properties_request() {
            Some(true) => {
                self.properties = crate::properties::Dialog::open(&self.wb, self.selected_ids());
                if self.properties.is_none() {
                    self.options = Some(crate::options::Dialog {
                        page: crate::options::Page::Graphics,
                        view: Some(self.wb.active_view()),
                        ..Default::default()
                    });
                }
            }
            Some(false) => {
                self.properties = None;
                if self
                    .options
                    .as_ref()
                    .is_some_and(|dialog| dialog.page == crate::options::Page::Graphics)
                {
                    self.options = None;
                }
            }
            None => {}
        }
        self.wb.take_restored_view()
    }

    /// Replaces the algebra selection with a single object, or clears it.
    pub fn select_only(&mut self, id: Option<Id>) {
        self.property_selection.clear();
        self.wb.selected = id;
    }

    pub fn delete_object(&mut self, id: Id) -> bool {
        if !self.wb.delete_or_set_undefined(id) {
            return false;
        }
        self.kept_rectangle = None;
        self.prune_property_selection();
        true
    }

    pub(crate) fn prune_property_selection(&mut self) {
        let c = self.wb.construction();
        self.property_selection
            .retain(|label| c.id(label).is_some());
    }

    pub fn select_algebra_object(&mut self, id: Id, extend: bool) {
        let c = self.wb.construction();
        let label = c.label(id);
        if !extend {
            let selected = self.wb.selected == Some(id) && self.property_selection.len() <= 1;
            self.select_only((!selected).then_some(id));
            return;
        }
        // A selected axis has no object properties to edit with the new selection.
        if let Some(previous) = self.wb.selected.filter(|id| id.index() < c.len()) {
            self.property_selection.insert(c.label(previous).to_owned());
        }
        if !self.property_selection.remove(label) {
            if self.property_selection.len() > crate::properties::MAX_EDIT_TARGETS {
                return;
            }
            self.property_selection.insert(label.to_owned());
            self.wb.selected = Some(id);
        } else {
            self.wb.selected = self.property_selection.last().and_then(|label| c.id(label));
        }
    }

    /// Sets the rules the window runs by (`OwnerRules`) and what follows
    /// them elsewhere: the pointer automaton keeps the reference app's pan
    /// axis lock while the rules ask for it.
    pub fn set_rules(&mut self, rules: OwnerRules) {
        self.rules = rules;
        self.wb.scale_limits = rules.scale_limits;
        self.gesture.set_pan_lock(rules.pan_axis_lock);
    }

    /// The metrics with the toolbar grown for the size of the interface's
    /// texts ([`Metrics::for_gui_font`]).
    pub fn tool_metrics(&self) -> Metrics {
        self.metrics.for_gui_font(self.gui_font)
    }

    /// Shows or hides the axes or the grid as one undo step, as the style
    /// bar and the menu of the reference do (`processAxes`, `showAxesCmd`).
    pub fn set_decor_as_step(&mut self, decor: Decor) {
        let before = std::mem::replace(&mut self.decor, decor);
        self.wb.record_decor_step(before, decor);
    }

    /// Makes `tool` the active tool and the one its group shows. A tool use
    /// in progress ends unfinished: its pending points go
    /// (`EuclidianController.initNewMode`).
    pub fn select_tool(&mut self, tool: Tool) {
        let kept = self.kept_rectangle.take();
        // only the move tool hands its selection on (`setMode`, `keepSelectionWhenSet`)
        let selected = match self.tool.tool() {
            Tool::Move => self.selected_ids(),
            _ => Vec::new(),
        };
        self.reset_tool();
        self.property_selection.clear();
        match tool {
            Tool::Custom(uid) => match self.wb.custom_tool_by_uid(uid) {
                Some(custom) => self.tool.set_custom(custom),
                None => self.tool.set_tool(Tool::Move),
            },
            tool => self.tool.set_tool(tool),
        }
        if let Some((t, selection)) = kept {
            self.take_kept_rectangle(tool, &t, &selection);
        }
        // The pen tool takes a pen of its own: the freehand pen and the
        // pieces it kept are gone (`switchPreviewableForInitNewMode`).
        if tool == Tool::PenStroke {
            self.wb.forget_freehand_edges();
        }
        if tool == Tool::ShowHideLabel {
            if let Some(id) = self.wb.selected.take() {
                self.wb.without_checkpoint(|wb| wb.toggle_label(id));
            }
        }
        if tool == Tool::ShowHide {
            self.wb.selected = None;
            self.wb.begin_show_hide(&selected);
        }
        self.toolbar.pick(crate::toolbar::Item::Tool(tool));
        self.tool_error = None;
        self.settle_zoom_clicks();
    }

    /// A click of the show/hide tool on a shown axis hides it at once
    /// (`showHideObject`: `GeoAxis`); the last shown axis takes the axes
    /// away.
    pub fn show_hide_axis(&mut self, x_axis: bool) -> bool {
        use crate::options::{Opt, Plane};
        let i = usize::from(!x_axis);
        let shown = Plane::of(self.wb.options()).shown_axes();
        if !self.decor.axes || !shown[i] {
            return false;
        }
        let option = if x_axis { Opt::XShow } else { Opt::YShow };
        if !self.wb.show_hide_axis(option) {
            return false;
        }
        if !shown[1 - i] {
            self.decor.axes = false;
            self.wb.set_decor(self.decor);
        }
        true
    }

    /// The show/hide tool shows the hidden objects while it is active and
    /// hides its selection when it is left by any way (`initNewMode`,
    /// `endOfMode`).
    pub fn settle_show_hide(&mut self) {
        match (
            self.tool.tool() == Tool::ShowHide,
            self.wb.show_hide_active(),
        ) {
            (true, false) => self.wb.begin_show_hide(&[]),
            (false, true) => self.wb.end_show_hide(),
            _ => {}
        }
    }

    /// `endOfMode`: the clicks of a zoom tool that was left become one undo
    /// step (`storeUndoInfo` when `toggleModeChangedKernel`).
    pub fn settle_zoom_clicks(&mut self) {
        if let Some((tool, before, document)) = self.zoom_clicks {
            if self.tool.tool() != tool {
                self.zoom_clicks = None;
                // a document opened since has a view of its own
                if document == self.wb.document_generation {
                    self.wb.record_view_step(before);
                }
            }
        }
    }

    /// Drops the picks that are no longer in the construction. The tool keeps
    /// the others, so an undo takes back its use and not the deletion; a
    /// transformation or a request for a number does not go on without one.
    pub fn drop_lost_picks(&mut self) {
        let c = self.wb.construction();
        let picks = self.tool.picks();
        let mut kept = picks.to_vec();
        kept.retain(|pick| c.id(pick.label()).is_some());
        if kept.len() == picks.len() {
            return;
        }
        let whole = self.tool.tool().is_transform() || self.tool.asking().is_some();
        if whole || kept.is_empty() {
            self.reset_tool();
        } else {
            self.tool.hold(kept);
        }
    }

    /// Ends the use of the active tool unfinished: its picks are dropped and
    /// the points it placed are taken away, with no undo step (Escape, a
    /// tool switch, a cancelled number dialog, a failed final step;
    /// `Kernel.restoreStateForInitNewMode`).
    pub fn reset_tool(&mut self) {
        self.drop_undefined_result_notice();
        self.wb.end_show_hide();
        self.wb.finish_style_edits();
        self.style_source = None;
        self.rotation_center = None;
        self.press_rotation = None;
        self.image_request = None;
        self.pen_samples.clear();
        self.pen_group = None;
        self.relation_report = None;
        self.relation_details.clear();
        self.tool.reset();
        self.tool_press = None;
        // A rectangle the tool was dragging out is abandoned with it.
        self.rectangle = None;
        // So is the move tool's kept rectangle (Escape, redo).
        self.kept_rectangle = None;
        self.wb.cancel_tool_use();
        // An eraser stroke stops here (the reference's drag goes to the new
        // mode's handler); what it deleted so far stays as one undo step
        // (`storeUndoAfterDrag` runs at the release whatever the mode).
        if self.erasing {
            self.erasing = false;
            self.eraser_square = None;
            self.wb.end_gesture();
        }
    }

    /// Undo from the toolbar or the keyboard. In the middle of a tool use it
    /// only takes the use back: the pending points go and the picks are
    /// dropped, and no step is undone (`Kernel.undo`,
    /// `restoreStateForModeStarting`).
    pub fn undo(&mut self) -> bool {
        if self.tool_in_use() || self.wb.tool_use_pending() {
            self.reset_tool();
            return true;
        }
        let cut = self.property_selection.take_cut(self.wb.version());
        if self.tool.has_left_over() {
            self.tool.reset();
        }
        if self.wb.undo() {
            self.kept_rectangle = None;
            if let Some(labels) = cut {
                // UndoManager recalls selected names after reading the file.
                let ids: Vec<_> = labels
                    .iter()
                    .filter_map(|name| self.wb.construction().id(name))
                    .collect();
                self.select_objects(&ids);
            } else {
                self.prune_property_selection();
            }
            self.cancel_cas_edit();
            self.reload_spreadsheet_selection();
            return true;
        }
        false
    }

    /// Redo; a tool use in progress ends unfinished first.
    pub fn redo(&mut self) -> bool {
        if !self.wb.can_redo() {
            return false;
        }
        self.reset_tool();
        if self.wb.redo() {
            self.prune_property_selection();
            self.cancel_cas_edit();
            self.reload_spreadsheet_selection();
            return true;
        }
        false
    }

    /// Reads the numeric dialog in its displayed units.
    pub fn tool_number_value(&self) -> Option<f64> {
        if self.number_text.len() > 4096 {
            return None;
        }
        if let Some(value) = parse_number(&self.number_text) {
            return Some(value);
        }
        let (number, angle) =
            geo_kernel::expr::dialog_number(self.wb.construction(), &self.number_text)?;
        let degrees = self.tool.asking().is_some_and(|request| request.degrees);
        Some(if angle && degrees {
            number.to_degrees()
        } else {
            number
        })
    }

    /// An unnamed custom-tool input keeps the dependencies of its expression.
    pub fn custom_number_source(&self, value: f64) -> String {
        let source = self.number_text.trim();
        let degrees = self.tool.asking().is_some_and(|request| request.degrees);
        if parse_number(source).is_some() {
            return if degrees || source.ends_with('°') {
                format!("{value}°")
            } else {
                value.to_string()
            };
        }
        let is_angle = geo_kernel::expr::dialog_number(self.wb.construction(), source)
            .is_some_and(|(_, angle)| angle);
        if degrees && !is_angle {
            format!("({source})°")
        } else {
            source.to_owned()
        }
    }

    /// Whether undo has something to do: a step, or a tool use to take back.
    pub fn can_undo(&self) -> bool {
        self.tool_in_use() || self.wb.can_undo()
    }

    /// The active tool holds picks or waits for its number.
    fn tool_in_use(&self) -> bool {
        !(self.tool.picks().is_empty() || self.tool.has_left_over())
            || self.tool.asking().is_some()
            || self.tool.control_request().is_some()
            || self.image_request.is_some()
    }

    /// Leaves the active tool for the move tool, clears the selection and
    /// closes the style bar: Escape, or the close button of the tool hint.
    pub fn leave_tool(&mut self) {
        self.select_tool(Tool::Move);
        self.select_only(None);
        self.set_style_bar(false);
    }

    pub fn set_style_bar(&mut self, shown: bool) {
        if self.style_bar != shown {
            self.style_bar = shown;
            self.wb.set_view_style_bar(shown);
        }
    }

    /// Replaces the draft with a new input, such as a recalled history entry.
    pub fn set_input_draft(&mut self, input: String) {
        self.input = input;
        self.point_definition_draft = None;
    }

    /// Runs the input row's text.
    pub fn submit_input(&mut self) {
        // A move can change a free point's definition while the draft is open.
        // A rebuild can also replace its ID. In either case submit the draft.
        let unchanged = self.point_definition_draft.as_ref().is_some_and(|draft| {
            let c = self.wb.construction();
            draft.input == self.input
                && draft.rebuilds == self.wb.rebuilds()
                && draft.point.index() < c.len()
                && draft.definition == c.def(draft.point)
        });
        let result = if unchanged {
            Ok(())
        } else if let Some(args) = input_relation_arguments(&self.input) {
            self.wb
                .run_relation_input(&self.input, &args)
                .map(|(reports, labels)| {
                    self.relation_details = vec![None; reports.len()];
                    self.relation_report = Some(reports);
                    self.relation_labels = labels;
                })
        } else {
            let forced = self
                .point_definition_draft
                .as_ref()
                .and_then(|_| self.wb.point_redefinition(&self.input));
            self.wb
                .run_input_line(forced.as_deref().unwrap_or(&self.input))
        };
        match result {
            Ok(()) => {
                // A tool use that does not finish ends (its points went
                // with it, `Workbench::run_lines`); a failed line changes
                // nothing, the use goes on.
                self.tool.reset();
                self.tool_press = None;
                self.drop_undefined_result_notice();
                self.set_input_draft(String::new());
                self.input_cursor = 0;
                self.input_error = None;
                self.select_only(None);
            }
            Err(e) => self.input_error = Some(errors::polish(&e)),
        }
        self.focus_input = true;
    }

    /// Runs what a tool's pick asks for. The lines of a construction tool
    /// run inside its tool use; once the tool holds no picks any more (it
    /// made its object) the use is one undo step
    /// (`EuclidianController.processMode` stores the undo info when the
    /// kernel changed). A failed step ends the use unfinished.
    pub fn apply_outcome(&mut self, outcome: Outcome) {
        let keeps_tool_open = matches!(outcome, Outcome::SelectionChanged | Outcome::Ignored);
        // A point that the tool places is selected in its own way.
        let picked_an_object = matches!(outcome, Outcome::Pending | Outcome::AskNumber(_));
        self.apply_pick(outcome);
        if picked_an_object {
            self.deselect_all_but_picks();
        }
        if !keeps_tool_open && !self.tool_in_use() {
            self.wb.end_tool_use();
        }
    }

    /// Says that nothing shows when every object made since the construction
    /// had `before` of them is undefined (`OwnerRules::undefined_result_notice`).
    /// The points the picks placed are no results and came before. A message
    /// that waits to be read stays.
    fn note_undefined_result(&mut self, before: usize) {
        if self.metrics.hover || !self.rules.undefined_result_notice {
            return;
        }
        let c = self.wb.construction();
        let made: Vec<Id> = c
            .ids_from(before)
            .filter(|&id| !crate::scriptlog::is_internal(c, id))
            .collect();
        if made.is_empty() || made.iter().any(|&id| c.value(id).is_defined()) {
            return;
        }
        let text = text::label(Label::ToolResultUndefined);
        if *self.wb.notice.get_or_insert_with(|| text.to_owned()) == *text {
            self.undefined_result = Some((self.wb.rebuilds(), made));
        }
    }

    /// Takes the notice of an undefined result away once it is no longer
    /// true: a new value defined one of the objects it speaks of, or a
    /// rebuild replaced them all. The window asks before it draws the notice.
    pub fn settle_undefined_result_notice(&mut self) {
        let Some((rebuilds, made)) = &self.undefined_result else {
            return;
        };
        let c = self.wb.construction();
        let shows = |&id: &Id| !c.exists(id) || c.value(id).is_defined();
        if *rebuilds != self.wb.rebuilds() || made.iter().any(shows) {
            self.drop_undefined_result_notice();
        }
    }

    /// Takes the notice of an undefined result away, and no other.
    pub(crate) fn drop_undefined_result_notice(&mut self) {
        self.undefined_result = None;
        if self.wb.notice.as_deref() == Some(text::label(Label::ToolResultUndefined)) {
            self.wb.notice = None;
        }
    }

    pub(crate) fn apply_pick(&mut self, outcome: Outcome) {
        let before = self.wb.construction().len();
        match outcome {
            Outcome::Place {
                line,
                at,
                style,
                then,
            } => match self
                .wb
                .run_tool_lines(&std::iter::once(line).chain(style).collect::<Vec<_>>())
            {
                Ok(()) => {
                    self.tool_error = None;
                    let new = self.wb.construction().ids().last();
                    if let (Some(id), Some((x, y))) = (new, at) {
                        self.wb.move_pending_point(id, x, y);
                    }
                    self.select_only(new);
                    if self.tool.tool() == Tool::SegmentFixed || self.tool.tool().is_transform() {
                        self.wb.end_tool_use();
                    }
                    self.apply_pick(*then);
                }
                Err(e) => {
                    self.tool_error = Some(errors::polish(&e));
                    self.reset_tool();
                }
            },
            Outcome::Run(lines) if self.tool.custom().is_some() => {
                let lines: Vec<String> = lines
                    .into_iter()
                    .map(|line| self.wb.with_tool_labels(line))
                    .collect();
                match self.wb.run_tool_lines(&lines) {
                    Ok(()) => {
                        self.tool_error = None;
                        self.select_only(None);
                        self.note_undefined_result(before);
                    }
                    Err(e) => {
                        self.tool_error = Some(errors::polish(&e));
                        self.reset_tool();
                    }
                }
            }
            Outcome::Run(lines) => match self.wb.run_tool_lines(&lines) {
                Ok(()) => {
                    self.tool_error = None;
                    let c = self.wb.construction();
                    // The lines of a command that is not listed cannot be selected.
                    let listed =
                        |id: &Id| !c.awaits_first_label(c.output_owner(*id).unwrap_or(*id));
                    let id = c.ids().last().filter(listed);
                    self.select_only(if self.tool.tool() == Tool::Segment {
                        None
                    } else {
                        id
                    });
                    self.note_undefined_result(before);
                }
                Err(e) => {
                    self.tool_error = Some(errors::polish(&e));
                    self.reset_tool();
                }
            },
            Outcome::VectorPolygon { picks, copy_offset } => {
                match self.wb.make_vector_polygon(&picks, copy_offset) {
                    Ok(id) => {
                        self.tool_error = None;
                        self.select_only(Some(id));
                        self.note_undefined_result(before);
                    }
                    Err(e) => {
                        self.tool_error = Some(errors::polish(&e));
                        self.reset_tool();
                    }
                }
            }
            Outcome::Relation(labels) => {
                let c = self.wb.construction();
                self.relation_report = labels
                    .iter()
                    .map(|label| c.id(label))
                    .collect::<Option<Vec<_>>>()
                    .and_then(|ids| c.compare_many(&ids));
                self.relation_details =
                    vec![None; self.relation_report.as_ref().map_or(0, Vec::len)];
                self.relation_labels = labels;
            }
            Outcome::RigidCopy(_) => unreachable!("polygon copy resolves its view before applying"),
            Outcome::AskNumber(request) => {
                // `InputDialogRotateD`, `InputDialogRegularPolygonD` ("4"),
                // `InputDialogRadiusD` and `InputDialogDilateD` (empty)
                self.number_text = match self.tool.tool() {
                    Tool::Rotate => self.rotate_angle_text.clone(),
                    Tool::RegularPolygon => "4".to_owned(),
                    Tool::CircleRadius | Tool::Dilate => String::new(),
                    Tool::Custom(_) if request.degrees => "45°".to_owned(),
                    Tool::Custom(_) => String::new(),
                    _ => crate::describe::n2(request.default),
                };
                self.rotate_clockwise = false;
                self.tool_error = None;
            }
            Outcome::Delete(label) => {
                if let Some(id) = self.wb.construction().id(&label) {
                    if !self.delete_object(id) {
                        self.wb.keep_fixed_cell(id);
                    }
                }
                self.tool_error = None;
            }
            Outcome::ToggleVisible(label) => {
                if let Some(id) = self.wb.construction().id(&label) {
                    self.wb.show_hide_click(id);
                }
            }
            Outcome::Select(label) => {
                let id = self.wb.construction().id(&label);
                self.select_only(id);
                self.tool_error = None;
            }
            Outcome::SelectionChanged => {
                self.select_only(None);
                self.tool_error = None;
            }
            Outcome::Pending => self.tool_error = None,
            Outcome::Ignored => {}
        }
    }
}

fn input_relation_arguments(input: &str) -> Option<Vec<&str>> {
    let input = geo_kernel::script::split_comment(input).0.trim();
    let command = input
        .split_once(['=', ':'])
        .filter(|(label, _)| geo_kernel::script::assignment_label(input) == Some(label.trim()))
        .map_or(input, |(_, rhs)| rhs.trim());
    let ("Relation", args) = geo_kernel::script::split_call(command)? else {
        return None;
    };
    Some(args)
}

/// A number typed by a person: a decimal comma is accepted, a degree sign
/// is ignored.
pub fn parse_number(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches('°').trim().replace(',', ".");
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::parse_number;

    #[test]
    fn a_scripted_relation_opens_the_dialog_without_adding_a_row() {
        let mut app = app("A = (0, 0)\nB = (1, 0)\nL = {A, (x(B), 0)}");
        app.wb.set_scripts_allowed(true);
        app.wb.attach_script("A", "click", "Relation(L)").unwrap();
        let before = app.wb.construction().len();
        let undo = app.wb.undo_depth();
        assert!(!app.wb.click("A", None).unwrap());
        app.take_script_view();
        assert!(app
            .relation_report
            .as_ref()
            .is_some_and(|rows| !rows.is_empty()));
        assert!(app.relation_labels.is_empty());
        assert_eq!(app.wb.construction().len(), before);
        assert_eq!(app.wb.undo_depth(), undo);
    }

    #[test]
    fn typed_relation_opens_the_dialog_without_adding_a_row() {
        let mut app = app("A = (0, 0)\nB = (1, 0)\nC = (2, 0)\nL = {A, B, C}");
        let before = app.wb.construction().len();
        // a step each, as every typed line (the recording `typed-relation`)
        for (steps, (command, labels)) in (1..).zip([
            ("Relation(A, B)", vec!["A", "B"]),
            ("Relation(L)", vec!["A", "B", "C"]),
            ("Relation(A, (2, 0))", Vec::new()),
        ]) {
            app.set_input_draft(command.into());
            app.submit_input();
            assert!(app
                .relation_report
                .as_ref()
                .is_some_and(|rows| !rows.is_empty()));
            assert_eq!(app.relation_labels, labels);
            assert_eq!(app.wb.construction().len(), before);
            assert_eq!(app.wb.undo_depth(), (steps, 0));
        }
        app.set_input_draft("Relation(A)".into());
        app.submit_input();
        assert!(app.input_error.is_some());
        assert_eq!(app.wb.undo_depth(), (3, 0));
        assert!(app.undo());
        assert_eq!(app.wb.construction().len(), before);
    }

    #[test]
    fn point_definition_edit_caps_the_input_copy() {
        let mut app = super::App::new(crate::workbench::Workbench::default(), None);
        let padding = " ".repeat(crate::tools::MAX_PLACED_TEXT_CHARS);
        app.wb.load_script(&format!("A = (1,{padding}2)")).unwrap();
        let id = app.wb.construction().id("A").unwrap();
        app.edit_point_definition(id);
        assert!(app.input.is_empty());
        assert!(!app.focus_point_definition);
    }

    #[test]
    fn point_definition_draft_can_be_submitted_after_the_point_moves_again() {
        let mut wb = crate::workbench::Workbench::default();
        wb.load_script("A = (3, 2)").unwrap();
        let id = wb.construction().id("A").unwrap();
        let mut app = super::App::new(wb, None);
        app.edit_point_definition(id);
        assert_eq!(app.input, "A = (3, 2)");
        assert!(app.wb.move_point(id, 5.0, 5.0));
        app.submit_input();
        let c = app.wb.construction();
        assert_eq!(
            c.value(c.id("A").unwrap()),
            geo_kernel::Value::Point { x: 3.0, y: 2.0 }
        );
        assert_eq!(app.wb.undo_depth(), (2, 0));
    }

    fn app(script: &str) -> super::App {
        let mut wb = crate::workbench::Workbench::default();
        wb.load_script(script).unwrap();
        super::App::new(wb, None)
    }

    #[test]
    fn a_double_click_opens_the_redefine_dialog_in_the_move_tool() {
        // `EuclidianController.handleDoubleClick`, `getRedefineString`
        let mut app = app("A = (1, 1)\nB = (4, 1)\nM = Midpoint(A, B)\nf(x) = x^2");
        app.select_tool(crate::tools::Tool::Midpoint);
        let id = app.wb.construction().id("A").unwrap();
        app.double_click_object(id);
        assert_eq!(app.tool.tool(), crate::tools::Tool::Move);
        let dialog = app.redefine.as_ref().unwrap();
        assert_eq!(
            (dialog.title.as_str(), dialog.text.as_str()),
            ("Punkt A", "(1, 1)")
        );
        // the unchanged text closes the dialog without a step
        let depth = app.wb.undo_depth();
        app.submit_redefine();
        assert!(app.redefine.is_none());
        assert_eq!(app.wb.undo_depth(), depth);
        let m = app.wb.construction().id("M").unwrap();
        app.double_click_object(m);
        assert_eq!(app.redefine.as_ref().unwrap().text, "Midpoint(A, B)");
        app.redefine.as_mut().unwrap().text = "(2, 5)".to_owned();
        app.submit_redefine();
        assert!(app.redefine.is_none());
        let c = app.wb.construction();
        let m = c.id("M").unwrap();
        assert!(c.def(m).is_free());
        assert_eq!(c.value(m), geo_kernel::Value::Point { x: 2.0, y: 5.0 });
        let f = c.id("f").unwrap();
        app.double_click_object(f);
        app.redefine.as_mut().unwrap().text = "2x".to_owned();
        app.apply_redefine();
        // Apply keeps the dialog on the new definition
        assert_eq!(app.redefine.as_ref().unwrap().text, "2x");
        assert_eq!(app.wb.definition("f"), Some("2x"));
    }

    #[test]
    fn stale_redefine_actions_leave_undo_and_reused_ids_alone() {
        for apply in [true, false] {
            let mut app = app("A = (1, 1)");
            app.wb.run_input_line("B = (2, 2)").unwrap();
            let id = app.wb.construction().id("B").unwrap();
            app.open_redefine(id);
            app.redefine.as_mut().unwrap().text = "(9, 9)".to_owned();
            assert!(app.undo());
            if !apply {
                app.wb.run_input_line("C = (3, 3)").unwrap();
                assert_eq!(app.wb.construction().id("C"), Some(id));
            }
            let before = app.wb.snapshot_text();
            let depth = app.wb.undo_depth();
            if apply {
                app.apply_redefine();
            } else {
                app.submit_redefine();
            }
            assert!(app.redefine.is_none());
            assert_eq!(app.wb.snapshot_text(), before);
            assert_eq!(app.wb.undo_depth(), depth);
        }
    }

    #[test]
    fn a_failed_redefinition_keeps_the_dialog_open() {
        let mut app = app("A = (1, 1)");
        app.double_click_object(app.wb.construction().id("A").unwrap());
        app.redefine.as_mut().unwrap().text = "(1, ".to_owned();
        app.submit_redefine();
        assert!(app.redefine.as_ref().unwrap().error.is_some());
    }

    #[test]
    fn a_double_click_skips_fixed_objects_and_opens_the_properties_of_a_slider() {
        let mut app = app("A = (1, 1)\na = Slider(0, 5)");
        app.wb.run_input_line("SetFixed(A, true)").unwrap();
        app.double_click_object(app.wb.construction().id("A").unwrap());
        assert!(app.redefine.is_none());
        let a = app.wb.construction().id("a").unwrap();
        app.double_click_object(a);
        assert!(app.redefine.is_none());
        assert!(app.properties.is_some());
        // a creating drag ignores the double click (`isModeCreatingObjectsByDrag`)
        let mut app = super::App::new(crate::workbench::Workbench::default(), None);
        app.wb.load_script("A = (1, 1)").unwrap();
        app.select_tool(crate::tools::Tool::Segment);
        app.double_click_object(app.wb.construction().id("A").unwrap());
        assert!(app.redefine.is_none());
        assert_eq!(app.tool.tool(), crate::tools::Tool::Segment);
    }

    #[test]
    fn typed_numbers_accept_a_comma_and_a_degree_sign() {
        assert_eq!(parse_number(" 2,5 "), Some(2.5));
        assert_eq!(parse_number("45°"), Some(45.0));
        assert_eq!(parse_number("-3"), Some(-3.0));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number("inf"), None);
    }
}
