// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/toolbar/ToolBar.java (the tool groups)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The construction tools as a state machine, with no UI types.
//!
//! A click on the drawing area is reported as [`ToolState::click`]. The state
//! remembers the objects picked so far; after the last pick it returns the
//! script lines to run, exactly as if the user had typed them. A click on
//! empty space places a new point first ([`Outcome::Place`]), which the
//! window keeps as a pending point of the tool use until the use completes
//! (one undo step) or is cancelled (the point goes). Tools that need
//! a number (a radius, an angle, a factor) first return
//! [`Outcome::AskNumber`]; the answer goes to [`ToolState::finish_number`].
//! A tool whose picks come from a selection rectangle instead of clicks
//! finishes through [`ToolState::finish_rectangle`].

mod custom;
pub mod freehand;
pub mod measure;
mod recipe;

pub(crate) use recipe::{cut_arg_rank, cut_of, cuts, cuts_single, intersection_pair, Cut};

use crate::describe::exact;
use crate::labels::{complex_label, next_label};
use geo_kernel::kernel::tools::Tool as CustomTool;
use geo_kernel::kernel::Kind;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Relation,
    RigidPolygon,
    SegmentFixed,
    AngleFixed,
    Extremum,
    Roots,
    PointOnObject,
    ComplexNumber,
    AttachDetach,
    Move,
    Point,
    Intersect,
    Midpoint,
    Line,
    Segment,
    Ray,
    Vector,
    VectorFromPoint,
    Perpendicular,
    Parallel,
    Bisector,
    AngleBisector,
    Tangents,
    Polar,
    FitLine,
    Polygon,
    RegularPolygon,
    Polyline,
    VectorPolygon,
    Circle,
    CircleRadius,
    Circle3,
    Semicircle,
    CircularArc,
    CircumcircularArc,
    CircularSector,
    CircumcircularSector,
    Compasses,
    Ellipse,
    Hyperbola,
    Parabola,
    Conic5,
    Angle,
    Distance,
    Area,
    Slope,
    Locus,
    CreateList,
    ReflectLine,
    ReflectPoint,
    ReflectCircle,
    Rotate,
    Translate,
    Dilate,
    Slider,
    Checkbox,
    InputBox,
    Button,
    Text,
    PenStroke,
    FreehandShape,
    FreehandFunction,
    FunctionInspector,
    Image,
    MoveRotate,
    ShowHideLabel,
    CopyVisualStyle,
    MoveView,
    ZoomIn,
    ZoomOut,
    ShowHide,
    Delete,
    /// A custom tool of the document, by its number there.
    Custom(u32),
}

/// The tool groups of the toolbar, in the order of the reference toolbar.
pub const GROUPS: &[&[Tool]] = &[
    &[
        Tool::Move,
        Tool::MoveRotate,
        Tool::FreehandShape,
        Tool::FreehandFunction,
    ],
    &[
        Tool::Point,
        Tool::PointOnObject,
        Tool::Intersect,
        Tool::Midpoint,
        Tool::AttachDetach,
        Tool::ComplexNumber,
    ],
    &[
        Tool::Line,
        Tool::Segment,
        Tool::SegmentFixed,
        Tool::Ray,
        Tool::Vector,
        Tool::VectorFromPoint,
    ],
    &[
        Tool::Perpendicular,
        Tool::Parallel,
        Tool::Bisector,
        Tool::AngleBisector,
        Tool::Tangents,
        Tool::Polar,
        Tool::FitLine,
    ],
    &[
        Tool::Polygon,
        Tool::RigidPolygon,
        Tool::RegularPolygon,
        Tool::Polyline,
        Tool::VectorPolygon,
    ],
    &[
        Tool::Circle,
        Tool::CircleRadius,
        Tool::Compasses,
        Tool::Circle3,
        Tool::Semicircle,
        Tool::CircularArc,
        Tool::CircumcircularArc,
        Tool::CircularSector,
        Tool::CircumcircularSector,
    ],
    &[Tool::Ellipse, Tool::Hyperbola, Tool::Parabola, Tool::Conic5],
    &[
        Tool::Angle,
        Tool::AngleFixed,
        Tool::Relation,
        Tool::Extremum,
        Tool::Roots,
        Tool::Distance,
        Tool::Area,
        Tool::Slope,
        Tool::CreateList,
        Tool::Locus,
        Tool::FunctionInspector,
    ],
    &[
        Tool::ReflectLine,
        Tool::ReflectPoint,
        Tool::ReflectCircle,
        Tool::Rotate,
        Tool::Translate,
        Tool::Dilate,
    ],
    &[
        Tool::Slider,
        Tool::Checkbox,
        Tool::Button,
        Tool::InputBox,
        Tool::Text,
        Tool::Image,
        Tool::PenStroke,
    ],
    &[
        Tool::MoveView,
        Tool::ZoomIn,
        Tool::ZoomOut,
        Tool::ShowHide,
        Tool::ShowHideLabel,
        Tool::CopyVisualStyle,
        Tool::Delete,
    ],
];

impl Tool {
    /// Every tool, group by group.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn all() -> impl Iterator<Item = Tool> {
        GROUPS.iter().flat_map(|g| g.iter().copied())
    }

    /// The index of the group the tool belongs to.
    pub fn group(self) -> usize {
        GROUPS
            .iter()
            .position(|g| g.contains(&self))
            // the custom tools follow the groups
            .unwrap_or(GROUPS.len() - 1)
    }

    /// The tool's name in the drop-down list and the tooltip.
    pub fn caption(self) -> &'static str {
        crate::text::tool_caption(self)
    }

    pub fn draws_stroke(self) -> bool {
        matches!(
            self,
            Self::PenStroke | Self::FreehandShape | Self::FreehandFunction
        )
    }

    /// The transformation tools: a point they place on empty space is an
    /// undo step of its own, before the image, as in the reference
    /// recordings (`tool_reflect_point_new_point`; a point placed by the
    /// last click of a translation is a step of its own too).
    pub fn is_transform(self) -> bool {
        matches!(
            self,
            Tool::ReflectPoint
                | Tool::ReflectLine
                | Tool::ReflectCircle
                | Tool::Rotate
                | Tool::Translate
                | Tool::Dilate
        )
    }

    /// Tools that act on the view or on whole objects instead of building
    /// something from picks.
    pub fn is_direct(self) -> bool {
        matches!(
            self,
            Tool::Move
                | Tool::Slider
                | Tool::Checkbox
                | Tool::InputBox
                | Tool::Button
                | Tool::CreateList
                | Tool::Text
                | Tool::PenStroke
                | Tool::MoveView
                | Tool::ZoomIn
                | Tool::ZoomOut
                | Tool::ShowHide
                | Tool::Delete
                | Tool::MoveRotate
                | Tool::FreehandShape
                | Tool::FreehandFunction
                | Tool::FunctionInspector
                | Tool::Image
                | Tool::ShowHideLabel
                | Tool::CopyVisualStyle
                | Tool::AttachDetach
                | Tool::Relation
        )
    }
}

pub(crate) fn locus_pick_is_valid(
    c: &geo_kernel::Construction,
    first: Option<&Pick>,
    id: geo_kernel::Id,
) -> bool {
    match first {
        Some(first) => c
            .id(first.label())
            .is_some_and(|first| c.can_trace_locus(first, id) || c.can_trace_locus(id, first)),
        None => (c.kind(id) == Kind::Point && !c.def(id).is_free()) || c.has_slider_bounds(id),
    }
}

pub(crate) const MAX_RIGID_VERTICES: usize = 1000;

pub const MAX_PLACED_TEXT_CHARS: usize = 4096;
pub const MAX_BUTTON_SCRIPT_CHARS: usize = 4096;

/// One click's contribution to a tool: an object of the construction (a
/// point placed by the click is added before it is picked).
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Object { label: String, kind: Kind },
}

impl Pick {
    pub fn kind(&self) -> Kind {
        let Pick::Object { kind, .. } = self;
        *kind
    }

    pub fn label(&self) -> &str {
        let Pick::Object { label, .. } = self;
        label
    }
}

/// The number a tool asks for before it can finish.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberRequest {
    /// The dialog's title.
    pub title: &'static str,
    /// What the field holds.
    pub prompt: &'static str,
    pub default: f64,
    /// The value is an angle typed in degrees.
    pub degrees: bool,
}

/// What the slider dialog sets (`SliderDialogD`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderOptions {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// The length of the track in pixels.
    pub width: f64,
    pub fixed: bool,
    pub integer: bool,
    /// An angle slider (`rbAngle`): `min`, `max` and `step` in radians.
    pub angle: bool,
}

impl SliderOptions {
    /// The interval of an integer slider (`rbInteger`: 1 to 30 by 1).
    pub const INTEGER: (f64, f64, f64) = (1.0, 30.0, 1.0);
    /// The interval of a number slider (`GeoNumeric.DEFAULT_SLIDER_MIN`,
    /// `_MAX`, `_INCREMENT`).
    pub const NUMBER: (f64, f64, f64) = (-5.0, 5.0, 0.1);
    /// The interval of an angle slider in degrees (`GeoAngle.DEFAULT_SLIDER_MIN_ANGLE`,
    /// `_MAX_ANGLE`, `_INCREMENT_ANGLE`).
    pub const ANGLE_DEGREES: (f64, f64, f64) = (0.0, 360.0, 1.0);
    /// `GeoNumeric.DEFAULT_SLIDER_WIDTH_PIXEL_ANGLE`.
    pub const ANGLE_WIDTH: f64 = 180.0;
}

impl Default for SliderOptions {
    fn default() -> Self {
        let (min, max, step) = Self::NUMBER;
        Self {
            min,
            max,
            step,
            // `GeoNumeric.DEFAULT_SLIDER_WIDTH_PIXEL`; the default number is not fixed.
            width: 200.0,
            fixed: false,
            integer: false,
            angle: false,
        }
    }
}

/// What a click did.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The pick was taken; more are needed.
    Pending,
    /// The picks changed without finishing the tool use.
    SelectionChanged,
    /// Run these script lines as one change.
    Run(Vec<String>),
    /// Compare objects without changing the construction.
    Relation(Vec<String>),
    /// Copy an existing polygon using the current view's offset.
    RigidCopy(String),
    /// Build a vector polygon, positioning each vertex relative to the first.
    VectorPolygon { picks: Vec<Pick>, copy_offset: f64 },
    /// Add this new point (a pending point of the tool use), put it at
    /// `at` when given (a point on a path goes where the pointer was), then
    /// go on with `then`.
    Place {
        line: String,
        at: Option<(f64, f64)>,
        /// The directive that makes the new point a complex number.
        style: Option<String>,
        then: Box<Outcome>,
    },
    /// The picks are complete; ask for a number, then call
    /// [`ToolState::finish_number`].
    AskNumber(NumberRequest),
    /// Delete the object (and its dependents).
    Delete(String),
    /// Show or hide the object.
    ToggleVisible(String),
    /// Select this existing object (the point tool clicked on a point).
    Select(String),
    /// Nothing happened: the click was not something the tool can use.
    Ignored,
}

/// What a new point made by a click is (`EuclidianController.getNewPoint`,
/// chosen by the window from what lies under the pointer).
#[derive(Clone, Debug, PartialEq)]
pub enum NewPoint {
    /// A free point at `(x, y)`, already captured to the grid.
    Free(f64, f64),
    /// `Point(path)`, put at `(x, y)` (the kernel projects it onto the path).
    OnPath { path: String, x: f64, y: f64 },
    /// `PointIn(region)` at the pointer.
    InRegion { region: String, x: f64, y: f64 },
    /// `Intersect(a, b)`, or `Intersect(a, b, n)` for one of two points.
    Intersection {
        a: String,
        b: String,
        index: Option<u8>,
    },
    /// The crossings that `line` makes and names, of which the pointer hits
    /// `hit`.
    Crossing { line: String, hit: Option<String> },
}

/// The line that makes a new point, where the point is put, and the line
/// that styles it.
type Placement = (String, Option<(f64, f64)>, Option<String>);

/// Whether a construction tool makes a new point on the objects under the
/// pointer (on a path, or at the crossing of two) rather than a free one:
/// the reference's `createNewPointForModePoint` and
/// `createNewPointForModeOther` allow paths and intersections; the angle and
/// midpoint tools (`createNewPoint(hits, false, false, ...)`) and the
/// perpendicular and parallel tools before a line is picked do not.
pub fn new_points_on_objects(tool: Tool, picks: &[Pick]) -> bool {
    match tool {
        Tool::Point
        | Tool::PointOnObject
        | Tool::ComplexNumber
        | Tool::SegmentFixed
        | Tool::Line
        | Tool::Segment
        | Tool::Ray
        | Tool::Vector
        | Tool::Circle
        | Tool::CircleRadius
        | Tool::Circle3
        | Tool::Semicircle
        | Tool::CircularArc
        | Tool::CircumcircularArc
        | Tool::CircularSector
        | Tool::CircumcircularSector
        | Tool::Ellipse
        | Tool::Hyperbola
        | Tool::Conic5
        | Tool::Polyline
        | Tool::Polygon
        | Tool::Custom(_)
        | Tool::RegularPolygon => true,
        Tool::Compasses => picks
            .iter()
            .any(|p| matches!(p.kind(), Kind::Circle | Kind::Segment)),
        Tool::Perpendicular | Tool::Parallel => picks
            .iter()
            .any(|p| matches!(p.kind(), Kind::Line | Kind::Segment)),
        _ => false,
    }
}

/// Whether the tool makes its object from a press, a drag and a release as
/// well as from two clicks: the release is the second point
/// (`EuclidianController.isModeCreatingObjectsByDrag`).
pub fn creates_by_drag(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Line
            | Tool::Segment
            | Tool::Ray
            | Tool::Vector
            | Tool::Circle
            | Tool::Semicircle
            | Tool::RegularPolygon
    )
}

#[derive(Clone, Debug)]
pub struct ToolState {
    tool: Tool,
    picks: Vec<Pick>,
    /// The other objects a transformation's selection rectangle chose; the
    /// first one is the first pick (`processSelectionRectangleForTransformations`).
    group: Vec<Pick>,
    /// Set while the dialog for the number is open.
    asking: Option<NumberRequest>,
    control_at: Option<(f64, f64)>,
    text_anchor: Option<String>,
    attachment_region: bool,
    recent_attachment: Option<(f64, f64)>,
    /// The picks are what the last step left in the tool.
    left_over: bool,
    /// The point picked first is the centre of the rotation, whatever point
    /// is clicked next (`rotateByAngle`: `getSelectedPointList`).
    centered: bool,
    pub(super) custom: Option<Arc<CustomTool>>,
}

impl ToolState {
    pub fn new(tool: Tool) -> Self {
        ToolState {
            tool,
            picks: Vec::new(),
            group: Vec::new(),
            asking: None,
            control_at: None,
            text_anchor: None,
            attachment_region: false,
            recent_attachment: None,
            left_over: false,
            centered: false,
            custom: None,
        }
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// Switches tool and drops any half-finished picks.
    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.reset();
    }

    /// The picks made so far (for drawing a preview).
    pub fn picks(&self) -> &[Pick] {
        &self.picks
    }

    /// The picks to draw as the reference draws selected objects, with the
    /// others of a selection rectangle (`addToSelectionList`:
    /// `addSelectedGeo`). None once the dialog for the number is open:
    /// what opens it has taken them (`getSelectedPoints` and its siblings
    /// clear as they read). A custom tool keeps them until it runs
    /// (`ModeMacro.macroProcess`).
    pub fn highlighted_picks(&self) -> impl Iterator<Item = &Pick> {
        let collecting =
            !self.left_over && (self.asking.is_none() || matches!(self.tool, Tool::Custom(_)));
        self.picks
            .iter()
            .chain(&self.group)
            .filter(move |_| collecting)
    }

    /// Leaves `pick` alone picked, as a selection rectangle that selected
    /// one object of what it enclosed does (`addToSelectionList` with too
    /// many objects: `chooseGeo`); the tool waits for the rest.
    pub fn keep_only(&mut self, pick: Pick) {
        self.reset();
        self.picks.push(pick);
    }

    /// Replaces the picks by `picks`.
    pub(crate) fn hold(&mut self, picks: Vec<Pick>) {
        self.reset();
        self.picks = picks;
    }

    /// Leaves `picks` in the tool after a step that did not take them
    /// (`getSelectedConicsND` empties the list of the conics alone): they
    /// count at the next click, but the selection is empty, and undo takes
    /// the step back.
    pub(crate) fn leave(&mut self, picks: Vec<Pick>) {
        self.hold(picks);
        self.left_over = !self.picks.is_empty();
    }

    /// Whether the rotation tool has its centre and takes no other point.
    pub(crate) fn is_centered(&self) -> bool {
        self.centered
    }

    /// Whether the picks are those of [`Self::leave`].
    pub(crate) fn has_left_over(&self) -> bool {
        self.left_over
    }

    /// Adds `pick` to the picks.
    pub(crate) fn add_pick(&mut self, pick: Pick) {
        self.left_over = false;
        self.picks.push(pick);
    }

    /// The number the tool waits for, if any.
    pub fn asking(&self) -> Option<NumberRequest> {
        self.asking
    }

    /// The canvas location the open slider or checkbox dialog will use.
    pub fn control_request(&self) -> Option<(f64, f64)> {
        self.control_at
    }

    pub fn begin_control(&mut self, at: (f64, f64)) {
        if matches!(
            self.tool,
            Tool::Slider | Tool::Checkbox | Tool::InputBox | Tool::Button | Tool::Text
        ) && self.control_at.is_none()
        {
            self.control_at = Some(at);
        }
    }

    pub fn begin_text(&mut self, at: (f64, f64), anchor: Option<&str>) {
        if self.tool == Tool::Text && self.control_at.is_none() {
            self.begin_control(at);
            self.text_anchor = anchor.map(str::to_owned);
        }
    }

    pub fn finish_slider(
        &mut self,
        min: f64,
        max: f64,
        step: f64,
        taken: impl Fn(&str) -> bool,
    ) -> Outcome {
        self.finish_slider_with(
            SliderOptions {
                min,
                max,
                step,
                ..SliderOptions::default()
            },
            taken,
        )
    }

    /// The slider of the dialog (`SliderDialogD`): a number, an angle
    /// (`rbAngle`: a free angle named `α`, `β`, ... at 45°) or an integer
    /// (`rbInteger`: named `n`, `i`, `j`, ...), its interval and increment,
    /// the width of its track in pixels and whether it is fixed.
    pub fn finish_slider_with(
        &mut self,
        options: SliderOptions,
        taken: impl Fn(&str) -> bool,
    ) -> Outcome {
        use geo_kernel::kernel::control::SliderStyle;
        use geo_kernel::script::saved::Property;

        let SliderOptions {
            min,
            max,
            step,
            width,
            fixed,
            integer,
            angle,
        } = options;
        if self.tool != Tool::Slider
            || !(min.is_finite() && max.is_finite() && min < max && step.is_finite() && step > 0.0)
            || !(width.is_finite() && width > 0.0)
        {
            return Outcome::Ignored;
        }
        let Some(position) = self.control_at.take() else {
            return Outcome::Ignored;
        };
        let label = if angle {
            crate::labels::next_greek(taken)
        } else if integer {
            crate::labels::next_integer_label(taken)
        } else {
            next_label(Kind::Number, taken)
        };
        let mut lines = Vec::with_capacity(3);
        if angle {
            // `angle.setValue(45 * Math.PI / 180)`, an unbounded angle style
            let value = (45.0 * std::f64::consts::PI / 180.0).clamp(min, max);
            lines.push(format!(
                "{label} = $saved({value:?} rad, {}°)",
                value.to_degrees()
            ));
            lines.push(
                Property::SliderBounds {
                    label: label.clone(),
                    bounds: [Some(format!("{min:?}")), Some(format!("{max:?}"))],
                }
                .to_string(),
            );
        } else {
            let value = 1.0_f64.clamp(min, max);
            lines.push(format!("{label} = $slider({value}, {min}, {max})"));
        }
        let style = Property::SliderStyle {
            label,
            style: SliderStyle {
                position: Some(position),
                step: Some(step),
                width,
                fixed,
                ..SliderStyle::default()
            },
        };
        lines.push(style.to_string());
        Outcome::Run(lines)
    }

    pub fn finish_checkbox(&mut self, caption: &str, taken: impl Fn(&str) -> bool) -> Outcome {
        self.finish_checkbox_for(caption, &[], taken)
    }

    /// A checkbox that decides whether `hidden` are drawn
    /// (`CheckboxCreationDialog.apply`: `setShowObjectCondition` of each
    /// object of the list).
    pub fn finish_checkbox_for(
        &mut self,
        caption: &str,
        hidden: &[String],
        taken: impl Fn(&str) -> bool,
    ) -> Outcome {
        use geo_kernel::kernel::control::{encode_text, CheckboxStyle};
        use geo_kernel::script::saved::Property;

        if self.tool != Tool::Checkbox {
            return Outcome::Ignored;
        }
        let Some((x, y)) = self.control_at.take() else {
            return Outcome::Ignored;
        };
        let label = next_label(Kind::Boolean, taken);
        let definition = format!("{label} = $checkBox(true, {})", encode_text(caption));
        let conditions = hidden
            .iter()
            .map(|object| format!("SetConditionToShowObject({object}, {label})"));
        let mut lines: Vec<String> = std::iter::once(definition).chain(conditions).collect();
        let style = Property::CheckboxStyle {
            label,
            style: CheckboxStyle {
                position: Some([x as i32, y as i32]),
                // A new `GeoBoolean` is a fixed checkbox (`checkboxFixed`).
                fixed: true,
            },
        };
        lines.push(style.to_string());
        Outcome::Run(lines)
    }

    pub fn finish_input_box(
        &mut self,
        caption: &str,
        linked: Option<&str>,
        taken: impl Fn(&str) -> bool,
    ) -> Outcome {
        use geo_kernel::kernel::control::{bounded_input_box_text, encode_text, InputBoxStyle};
        use geo_kernel::script::saved::Property;

        if self.tool != Tool::InputBox {
            return Outcome::Ignored;
        }
        let Some((x, y)) = self.control_at.take() else {
            return Outcome::Ignored;
        };
        let label = next_label(Kind::InputBox, taken);
        let caption = encode_text(bounded_input_box_text(caption));
        let linked = linked.unwrap_or_default();
        let definition = format!("{label} = $inputBox({linked}, {caption})");
        // a new box has the symbolic editor (`GeoInputBox`)
        let symbolic = format!("$symbolic({label}, true)");
        let style = Property::InputBoxStyle {
            label,
            style: InputBoxStyle {
                position: [x as i32, y as i32],
                ..InputBoxStyle::default()
            },
        };
        Outcome::Run(vec![definition, symbolic, style.to_string()])
    }

    /// A button with a click script (`ButtonDialogModel.apply`).
    pub fn finish_button(
        &mut self,
        caption: &str,
        script: &str,
        taken: impl Fn(&str) -> bool,
    ) -> Outcome {
        use geo_kernel::kernel::appearance::Appearance;
        use geo_kernel::kernel::control::{
            encode_scripts, encode_text, ControlScript, CLICK, GGBSCRIPT,
        };
        use geo_kernel::script::saved::Property;

        if self.tool != Tool::Button {
            return Outcome::Ignored;
        }
        let Some((x, y)) = self.control_at.take() else {
            return Outcome::Ignored;
        };
        let label = crate::labels::next_numbered("button", taken);
        // a script with calls of the applet is JavaScript: kept, never run
        let language = match script.contains("ggbApplet.") {
            true => "javascript",
            false => GGBSCRIPT,
        };
        let scripts = (!script.trim().is_empty()).then(|| ControlScript {
            language: language.to_owned(),
            event: CLICK.to_owned(),
            text: script.to_owned(),
        });
        let fields: Vec<String> = std::iter::once(encode_text(caption.trim()))
            .chain(encode_scripts(scripts.as_slice()))
            .collect();
        let definition = format!("{label} = $button({})", fields.join(", "));
        let style = Property::Appearance {
            label,
            style: Box::new(Appearance {
                fixed: Some(true),
                label_offset: [Some(x as i32), Some(y as i32)],
                ..Appearance::default()
            }),
        };
        Outcome::Run(vec![definition, style.to_string()])
    }

    /// `TextInputHandler.processInput`: a text without quotes is a plain
    /// text, or the text of the object it names (`(a) + ""`); one with
    /// quotes is an expression. `latex` is the dialog's LaTeX box, which
    /// also gives a serif font (`TextBuilder`).
    pub fn finish_text(
        &mut self,
        text: &str,
        latex: bool,
        taken: impl Fn(&str) -> bool,
    ) -> Outcome {
        use geo_kernel::kernel::text::{TextFont, TextOverrides, TextPosition};
        use geo_kernel::script::text::{literal, Properties};

        if self.tool != Tool::Text || text.trim().is_empty() {
            return Outcome::Ignored;
        }
        let Some((x, y)) = self.control_at.take() else {
            return Outcome::Ignored;
        };
        let text = text
            .char_indices()
            .nth(MAX_PLACED_TEXT_CHARS)
            .map_or(text, |(at, _)| &text[..at]);
        let definition = if text.contains('"') {
            text.replace("\n\"", "\"\n")
        } else if taken(text.trim()) {
            format!("({}) + \"\"", text.trim())
        } else {
            literal(text)
        };
        if definition == "\"\"" {
            return Outcome::Ignored;
        }
        let label = next_label(Kind::Text, taken);
        let anchor = self.text_anchor.take();
        let properties = Properties {
            label: &label,
            overrides: TextOverrides {
                position: Some(
                    anchor
                        .as_deref()
                        .map_or(TextPosition::World { x, y }, TextPosition::Point),
                ),
                latex: latex.then_some(true),
                font: latex.then(|| TextFont {
                    serif: true,
                    ..TextFont::default()
                }),
                ..TextOverrides::default()
            },
        };
        Outcome::Run(vec![
            format!("{label} = {definition}"),
            properties.to_string(),
        ])
    }

    fn picked(&self, label: &str) -> bool {
        self.picks
            .iter()
            .any(|p| matches!(p, Pick::Object { label: l, .. } if l == label))
    }

    /// Whether picking `label` again completes the chain of vertices.
    pub(crate) fn closes_on(&self, label: &str) -> bool {
        matches!(
            self.tool,
            Tool::Polygon | Tool::Polyline | Tool::VectorPolygon | Tool::RigidPolygon
        ) && self.picks.len() >= 3
            && matches!(self.picks.first(), Some(Pick::Object { label: l, .. }) if l == label)
    }

    fn kinds(&self) -> Vec<Kind> {
        self.picks.iter().map(Pick::kind).collect()
    }

    /// Whether the next click may pick or deselect an existing object.
    pub fn accepts_object(&self, label: &str, kind: Kind) -> bool {
        match self.tool {
            Tool::Move | Tool::MoveView | Tool::ZoomIn | Tool::ZoomOut => false,
            Tool::Delete | Tool::ShowHide | Tool::ShowHideLabel | Tool::CopyVisualStyle => true,
            Tool::FunctionInspector => kind == Kind::Function,
            Tool::Image | Tool::MoveRotate => kind == Kind::Point,
            _ if self.asking.is_some() => false,
            _ if self.picked(label) => true,
            // With a group, what the first pick was cannot change role: the
            // next pick is the centre or the mirror.
            Tool::Rotate if self.has_group() => kind == Kind::Point,
            Tool::Rotate if self.centered && kind == Kind::Point => false,
            Tool::ReflectLine if self.has_group() => recipe::line_like(Some(kind)),
            Tool::Custom(_) => self.custom_accepts(kind),
            tool => recipe::accepts(tool, &self.kinds(), Some(kind)),
        }
    }

    /// Whether the next click may create a new point on empty space.
    pub fn accepts_new_point(&self) -> bool {
        if matches!(self.tool, Tool::Custom(_)) {
            return self.asking.is_none() && self.custom_accepts(Kind::Point);
        }
        !self.tool.is_direct()
            && self.asking.is_none()
            && recipe::accepts(self.tool, &self.kinds(), None)
    }

    /// The transformation modes make a new point only where nothing but a
    /// polygon lies under the pointer (`hits.removePolygons()`, then
    /// `createNewPoint` when the hits are empty).
    fn new_point_on_empty_space_only(&self) -> bool {
        matches!(
            self.tool,
            Tool::ReflectPoint
                | Tool::ReflectLine
                | Tool::ReflectCircle
                | Tool::Rotate
                | Tool::Translate
        )
    }

    /// A one-line Polish hint for what the next click should be.
    pub fn hint(&self) -> &'static str {
        crate::text::hint(recipe::hint(self.tool, &self.kinds()))
    }

    fn has_group(&self) -> bool {
        !self.group.is_empty() && self.picks.len() == 1
    }

    /// Whether the transformation tool may take a selection rectangle now
    /// (`allowSelectionRectangle`; the translation not once the first point
    /// of its vector is picked).
    pub fn takes_selection_rectangle(&self) -> bool {
        match self.tool {
            Tool::ReflectPoint
            | Tool::ReflectLine
            | Tool::ReflectCircle
            | Tool::Rotate
            | Tool::Dilate => self.asking.is_none(),
            Tool::Translate => self.asking.is_none() && self.picks.len() < 2,
            _ => false,
        }
    }

    /// Whether the transformation tool takes an object of `kind` as the
    /// object to transform (`TestGeo.TRANSFORMABLE`, `DILATEABLE`).
    pub(crate) fn transforms(&self, kind: Kind) -> bool {
        recipe::accepts(self.tool, &[], Some(kind))
    }

    /// Takes the transformable objects a selection rectangle chose: the
    /// first is picked, the others are transformed with it.
    pub(crate) fn set_group(&mut self, mut picks: Vec<Pick>) {
        self.reset();
        if picks.is_empty() {
            return;
        }
        self.group = picks.split_off(1);
        self.picks = picks;
    }

    /// Forgets the picks (after an error, on Escape, or a cancelled dialog).
    pub fn reset(&mut self) {
        self.picks.clear();
        self.group.clear();
        self.asking = None;
        self.control_at = None;
        self.text_anchor = None;
        self.attachment_region = false;
        self.recent_attachment = None;
        self.left_over = false;
        self.centered = false;
    }

    /// Handles a click. `hit` is the existing object under the pointer that
    /// the tool may use (see [`Self::accepts_object`]), `world` the position
    /// a new point takes (already captured to the grid, see `snap`), kept at
    /// full precision (the reference app stores what `transformCoords` gives
    /// and only prints two decimals), `is_taken` tells whether a label is in
    /// use.
    ///
    /// A click that lands on an existing point never creates a new point: it
    /// picks the point if the tool can use it, and is ignored otherwise.
    pub fn click(
        &mut self,
        hit: Option<(&str, Kind)>,
        world: (f64, f64),
        is_taken: &dyn Fn(&str) -> bool,
    ) -> Outcome {
        self.click_with(hit, &NewPoint::Free(world.0, world.1), is_taken)
    }

    /// [`Self::click`] where a new point is `new_point`.
    pub fn click_with(
        &mut self,
        hit: Option<(&str, Kind)>,
        new_point: &NewPoint,
        is_taken: &dyn Fn(&str) -> bool,
    ) -> Outcome {
        match (self.tool, hit) {
            (Tool::Move | Tool::MoveView | Tool::ZoomIn | Tool::ZoomOut, _) => {
                return Outcome::Ignored
            }
            // `ModeDeleteLocus.process` deletes no picture
            (Tool::Delete, Some((_, Kind::Image))) => return Outcome::Ignored,
            (Tool::Delete, Some((label, _))) => return Outcome::Delete(label.to_owned()),
            (Tool::ShowHide, Some((label, _))) => return Outcome::ToggleVisible(label.to_owned()),
            (Tool::Delete | Tool::ShowHide, None) => return Outcome::Ignored,
            (
                Tool::Point | Tool::PointOnObject | Tool::ComplexNumber,
                Some((label, Kind::Point)),
            ) => return Outcome::Select(label.to_owned()),
            (Tool::AttachDetach, _) => return Outcome::Ignored,
            _ if self.asking.is_some() => return Outcome::Ignored,
            _ => {}
        }
        if let Some((label, kind)) = hit {
            if self.tool == Tool::Area && matches!(kind, Kind::Polygon | Kind::Arc) {
                return Outcome::Ignored;
            }
            if self.tool == Tool::RigidPolygon && kind == Kind::Polygon && self.picks.is_empty() {
                return Outcome::RigidCopy(label.to_owned());
            }
            if self.tool == Tool::VectorPolygon && kind == Kind::Polygon {
                self.picks = vec![Pick::Object {
                    label: label.to_owned(),
                    kind,
                }];
                return self.build(None, is_taken);
            }
            let compass_center =
                self.tool == Tool::Compasses && self.picks.len() == 2 && kind == Kind::Point;
            if !self.closes_on(label) && !compass_center {
                // `dilateFromPoint` takes the point as its own centre
                let center = self.tool == Tool::Dilate && kind == Kind::Point;
                let picked = self.picks.iter().position(|pick| pick.label() == label);
                if let Some(i) = picked.filter(|_| !center) {
                    if self.group.is_empty() && self.stays_picked(kind) {
                        self.centered = self.tool == Tool::Rotate && kind == Kind::Point;
                        return Outcome::Ignored;
                    }
                    self.centered = false;
                    self.picks.remove(i);
                    // the others of a selection rectangle stay picked
                    if i == 0 && !self.group.is_empty() {
                        self.picks.insert(0, self.group.remove(0));
                    }
                    return Outcome::SelectionChanged;
                }
            }
        }
        // A point placed on empty space (or on an object the tool cannot
        // take) is added to the construction at once, as a pending point of
        // the tool use (the window runs it so): cancelling the tool takes it
        // away again.
        let (pick, place) = match hit {
            Some((label, kind)) if self.accepts_object(label, kind) => (
                Pick::Object {
                    label: label.to_owned(),
                    kind,
                },
                None,
            ),
            _ if self.accepts_new_point()
                && !matches!(hit, Some((_, Kind::Point)))
                && !(self.new_point_on_empty_space_only()
                    && hit.is_some_and(|(_, kind)| kind != Kind::Polygon)) =>
            {
                let (label, placement) = self.placement(new_point, is_taken);
                let kind = Kind::Point;
                (Pick::Object { label, kind }, Some(placement))
            }
            _ => return self.custom_number().unwrap_or(Outcome::Ignored),
        };
        let closes = matches!(&pick, Pick::Object { label, .. } if self.closes_on(label));
        let then = if closes {
            self.build(None, is_taken)
        } else {
            self.add_pick(pick);
            if let Some(then) = self.custom_next() {
                return match place {
                    Some((line, at, style)) => Outcome::Place {
                        line,
                        at,
                        style,
                        then: Box::new(then),
                    },
                    None => then,
                };
            }
            match recipe::finish(self.tool, &self.kinds()) {
                None => Outcome::Pending,
                Some(recipe::Finish::Ask(request)) => {
                    self.asking = Some(request);
                    Outcome::AskNumber(request)
                }
                Some(recipe::Finish::Now) => self.build(None, is_taken),
            }
        };
        match place {
            Some((line, at, style)) => Outcome::Place {
                line,
                at,
                style,
                then: Box::new(then),
            },
            None => then,
        }
    }

    /// Whether a click on a picked object of `kind`, hit alone, leaves it
    /// picked: the tool looks for one only while it has none.
    fn stays_picked(&self, kind: Kind) -> bool {
        match self.tool {
            Tool::Polar => kind == Kind::Vector,
            Tool::Parallel | Tool::Perpendicular => kind == Kind::Function,
            // The first object of a transformation. A click on the point or
            // the circle makes it the mirror as well, which ends the tool; a
            // point that is translated becomes the start of the vector.
            Tool::Rotate => !self.centered,
            Tool::Dilate | Tool::ReflectPoint => kind != Kind::Point,
            Tool::ReflectCircle => recipe::cut_of(kind) != Some(recipe::Cut::Conic),
            Tool::Translate => !matches!(kind, Kind::Point | Kind::Vector),
            _ => false,
        }
    }

    /// The label of the point to pick of `new_point`, and what makes it.
    fn placement(
        &self,
        new_point: &NewPoint,
        is_taken: &dyn Fn(&str) -> bool,
    ) -> (String, Placement) {
        // an intersection is no complex number (`createNewPointND`)
        let complex = self.tool == Tool::ComplexNumber
            && !matches!(
                new_point,
                NewPoint::Intersection { .. } | NewPoint::Crossing { .. }
            );
        let taken = |l: &str| is_taken(l) || self.picked(l);
        let label = if complex {
            complex_label(taken)
        } else {
            next_label(Kind::Point, taken)
        };
        let (rhs, at) = match new_point {
            // a pair named like a vector would be one
            NewPoint::Free(x, y) => (
                format!(
                    "{}({}, {})",
                    if complex { "$point" } else { "" },
                    exact(*x),
                    exact(*y)
                ),
                None,
            ),
            NewPoint::OnPath { path, x, y } => (format!("Point({path})"), Some((*x, *y))),
            NewPoint::InRegion { region, x, y } => (format!("PointIn({region})"), Some((*x, *y))),
            NewPoint::Intersection { a, b, index: None } => (format!("Intersect({a}, {b})"), None),
            NewPoint::Intersection {
                a,
                b,
                index: Some(n),
            } => (format!("Intersect({a}, {b}, {n})"), None),
            NewPoint::Crossing { line, hit } => {
                return (hit.clone().unwrap_or(label), (line.clone(), None, None));
            }
        };
        let style = complex.then(|| format!("$coordStyle({label}, complex)"));
        (label.clone(), (format!("{label} = {rhs}"), at, style))
    }

    /// Makes `new_point` without picking it.
    pub(crate) fn place_only(
        &self,
        new_point: &NewPoint,
        is_taken: &dyn Fn(&str) -> bool,
    ) -> Outcome {
        let (_, (line, at, style)) = self.placement(new_point, is_taken);
        Outcome::Place {
            line,
            at,
            style,
            then: Box::new(Outcome::Pending),
        }
    }

    /// Ends the selection rectangle of a tool with the `picks` it enclosed
    /// (`EuclidianController.processSelectionRectangle`, which clears the
    /// selection before it adds the hits): they replace the picks made by
    /// clicks, and the tool either finishes from them at once or is left
    /// with nothing picked.
    pub fn finish_rectangle(
        &mut self,
        picks: Vec<Pick>,
        is_taken: &dyn Fn(&str) -> bool,
    ) -> Outcome {
        self.picks = picks;
        if !matches!(
            recipe::finish(self.tool, &self.kinds()),
            Some(recipe::Finish::Now)
        ) {
            self.picks.clear();
            return Outcome::Ignored;
        }
        match self.build(None, is_taken) {
            Outcome::Pending => Outcome::Ignored,
            outcome => outcome,
        }
    }

    /// The final lines of the tool from its picks, which are then dropped.
    /// The picked labels count as taken: a point placed by this very click
    /// is not in the construction yet.
    fn build(&mut self, number: Option<(f64, &str)>, is_taken: &dyn Fn(&str) -> bool) -> Outcome {
        let mut picks = std::mem::take(&mut self.picks);
        if matches!(self.tool, Tool::Parallel | Tool::Perpendicular) && picks.len() > 2 {
            // `parallel` takes the line or the vector, and keeps the function
            let function = picks.iter().position(|pick| pick.kind() == Kind::Function);
            let function = function.map(|at| picks.remove(at));
            self.leave(function.into_iter().collect());
        }
        if self.tool == Tool::Relation {
            return Outcome::Relation(picks.iter().map(|p| p.label().to_owned()).collect());
        }
        if self.tool == Tool::VectorPolygon {
            return Outcome::VectorPolygon {
                picks,
                copy_offset: 0.0,
            };
        }
        let group = std::mem::take(&mut self.group);
        let taken = |l: &str| {
            is_taken(l)
                || picks.iter().any(|p| p.label() == l)
                || group.iter().any(|p| p.label() == l)
        };
        let (value, literal) = (number.map(|n| n.0), number.map(|n| n.1));
        let mut lines = recipe::build(self.tool, &picks, value, literal, &taken);
        if !group.is_empty() && !lines.is_empty() {
            self.build_group(&mut lines, &picks, &group, number, &taken);
        }
        if lines.is_empty() {
            // The point tool: the placed point was all it makes.
            Outcome::Pending
        } else {
            Outcome::Run(lines)
        }
    }

    /// The results for the other objects of a selection rectangle, with
    /// the rest of the picks of the first (`mirrorAtPoint`, `rotateByAngle`
    /// and the others loop over the selected objects). The number and the
    /// vector of two points that the first result made are shared, and an
    /// object that is itself the mirror or the centre is skipped.
    fn build_group(
        &self,
        lines: &mut Vec<String>,
        picks: &[Pick],
        group: &[Pick],
        number: Option<(f64, &str)>,
        is_taken: &dyn Fn(&str) -> bool,
    ) {
        let first_label = |lines: &[String]| {
            let (label, _) = lines.first()?.split_once(" = ")?;
            Some(label.to_owned())
        };
        let rest: Vec<Pick> = match self.tool {
            Tool::Translate if picks.len() == 3 => match first_label(lines) {
                Some(label) => vec![Pick::Object {
                    label,
                    kind: Kind::Vector,
                }],
                None => return,
            },
            _ => picks[1..].to_vec(),
        };
        for member in group {
            if rest.iter().any(|p| p.label() == member.label()) {
                continue;
            }
            let made: Vec<String> = lines
                .iter()
                .filter_map(|l| Some(l.split_once(" = ")?.0.to_owned()))
                .collect();
            let taken = |l: &str| is_taken(l) || made.iter().any(|m| m == l);
            let mut member_picks = vec![member.clone()];
            member_picks.extend(rest.iter().cloned());
            lines.extend(recipe::build(
                self.tool,
                &member_picks,
                number.map(|n| n.0),
                number.map(|n| n.1),
                &taken,
            ));
        }
    }

    pub fn valid_number(&self, value: f64) -> bool {
        value.is_finite() && (self.tool != Tool::SegmentFixed || value >= 0.0)
    }

    pub(crate) fn set_attachment_pick(&mut self, pick: Pick, region: bool) -> Outcome {
        self.attachment_region = region;
        if self.picked(pick.label()) {
            self.picks.clear();
            Outcome::SelectionChanged
        } else {
            self.picks.push(pick);
            Outcome::Pending
        }
    }

    pub(crate) fn attachment_region(&self) -> bool {
        self.attachment_region
    }

    pub(crate) fn remember_attachment(&mut self, pos: (f64, f64)) {
        self.recent_attachment = Some(pos);
    }

    pub(crate) fn attachment_at(&self, pos: (f64, f64)) -> bool {
        self.recent_attachment == Some(pos)
    }

    pub(crate) fn observe_attachment_pointer(&mut self, pos: (f64, f64)) {
        if !self.attachment_at(pos) {
            self.recent_attachment = None;
        }
    }

    /// Completes a tool that asked for a number. `value` is in the unit the
    /// request named (degrees for angles). Returns [`Outcome::Ignored`] when
    /// the tool was not waiting.
    pub fn finish_number(&mut self, value: f64, is_taken: &dyn Fn(&str) -> bool) -> Outcome {
        self.finish_number_text(value, None, is_taken)
    }

    /// [`Self::finish_number`] with the text the dialog read. Regular
    /// Polygon, Circle with Centre and Radius, Rotate and Dilate put the
    /// text into the command as typed, unnamed (`NumberInputHandler
    /// .processInput`, `DialogManager.rotateObject`). Custom tools keep the
    /// expression prepared by the dialog as their argument.
    pub fn finish_number_text(
        &mut self,
        value: f64,
        text: Option<&str>,
        is_taken: &dyn Fn(&str) -> bool,
    ) -> Outcome {
        if !self.valid_number(value) {
            return Outcome::Ignored;
        }
        let Some(request) = self.asking.take() else {
            return Outcome::Ignored;
        };
        if matches!(self.tool, Tool::Custom(_)) {
            return self.custom_value(value, request.degrees, text);
        }
        let typed = matches!(
            self.tool,
            Tool::RegularPolygon | Tool::CircleRadius | Tool::Rotate | Tool::Dilate
        );
        // the number as the command takes it, with no name of its own
        let literal = match text.map(str::trim).filter(|t| typed && !t.is_empty()) {
            Some(text) => text.to_owned(),
            None if request.degrees => format!("{value}°"),
            None => value.to_string(),
        };
        let value = if request.degrees {
            value.to_radians()
        } else {
            value
        };
        self.build(Some((value, &literal)), is_taken)
    }
}

#[cfg(test)]
mod tests;
