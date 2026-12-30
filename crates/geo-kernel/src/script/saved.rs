//! Journal properties that are restored after the named objects exist.

use super::{object, split_call};
use crate::algo::calculus::NanCasState;
use crate::kernel::control::{
    decode_bytes, decode_scripts, decode_text, encode_scripts, encode_text, CheckboxStyle,
    ControlScript, InputBoxStyle, NumberRounding, SliderLabel, SliderStyle,
};
use crate::kernel::image::{RasterAsset, MAX_ASSET_BYTES};
use crate::kernel::tools::Tool;
use crate::kernel::{appearance::Appearance, DrawingStyle, EquationForm};
use crate::{Construction, Kind};
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum Property {
    /// The saved XML type of a variable-degree equation.
    EquationType {
        label: String,
        kind: Kind,
    },
    ResetCircleRecords,
    ResetPathProjections,
    ResetGraphGuards,
    SettleConicIntersections,
    ResetArcRecords,
    ResetCommandVariables,
    ResetTransposeFlags,
    ResetTransformOutputs,
    RestoreEmptyOutputLabels,
    ResetDistributionCaches,
    ResetTextBoxes,
    CasSymbol {
        label: String,
        parameter: String,
        previous: String,
    },
    NanCasResult {
        label: String,
        key: String,
        state: NanCasState,
    },
    FunctionValue {
        label: String,
        variable: String,
        body: String,
    },
    ImageAsset {
        name: Arc<str>,
        asset: Arc<RasterAsset>,
    },
    /// A custom tool of the document.
    Tool(Arc<Tool>),
    DrawingStyle {
        label: String,
        style: DrawingStyle,
    },
    Appearance {
        label: String,
        style: Box<Appearance>,
    },
    EquationForm {
        label: String,
        form: EquationForm,
    },
    NumberRounding(NumberRounding),
    /// The window and the scales of the graphics view of the file: the
    /// commands after it find the roots that lie in this view.
    SamplingView([f64; 6]),
    /// The rounding of a dependent text (`<decimals>`, `<significantfigures>`).
    TextRounding {
        label: String,
        rounding: NumberRounding,
    },
    CellInput {
        label: String,
        input: String,
    },
    /// The objects in cells are auxiliary (`setAuxiliaryObject(true)`): the
    /// one field of its [`Appearance`] that every cell has. The names of
    /// objects that are gone do nothing.
    Auxiliary {
        labels: Vec<String>,
    },
    SliderLabel {
        label: String,
        presentation: SliderLabel,
    },
    /// The first class remembered by a list when it becomes empty.
    ListType {
        label: String,
        kind: Kind,
    },
    CurveProjection {
        label: String,
        x: f64,
        y: f64,
    },
    ClosestCircleAngle {
        label: String,
        angle: f64,
    },
    /// The line `ax + by + c = 0` of the first tangent of a pair, which tells
    /// the order of the pair after all moves of the journal.
    FirstTangent {
        label: String,
        line: [f64; 3],
    },
    /// The four lines of a common tangent command, in output order.
    CommonTangents {
        label: String,
        lines: Box<[[f64; 3]; 4]>,
    },
    /// A free number that is the arbitrary constant of a CAS answer, for
    /// the next command to take (`arbitraryConstant` of `<slider>`).
    ArbitraryConstant {
        label: String,
        detached: bool,
    },
    /// The last value of an arbitrary constant the user deleted while its
    /// solution stayed, for the next command to read. Only the session
    /// keeps it: the reference's files and undo steps have no such number.
    DeletedArbitraryConstant {
        value: f64,
    },
    /// The first output of `Point(list)` the user deleted while its later
    /// outputs stay (`AlgoPointsFromList.remove`): it loses its label and
    /// stays as the hidden owner of the others. Also a point without a root
    /// that a command removed at the end of a read or beside a deletion.
    FreedListPoint {
        label: String,
    },
    ReadFrequencyTable {
        label: String,
    },
    UndefinedValue {
        label: String,
    },
    /// Read the independent expression that supplied a slider value.
    ReadSliderDefinition {
        label: String,
    },
    /// Deleting an endpoint leaves the slider's typed constant intact,
    /// even if that constant exceeds its now literal interval.
    RetainedSliderDefinition {
        label: String,
        source: String,
    },
    /// A slider may still have the value from before its only defined
    /// endpoint moved. Deleting a listener does not set the number.
    RetainedSliderValue {
        label: String,
        value: f64,
    },
    /// Whether intersections with the segment, ray, arc or sector may lie
    /// outside it (`<outlyingIntersections>`).
    OutlyingIntersections {
        label: String,
        allowed: bool,
    },
    RegularVertex {
        label: String,
        x: f64,
        y: f64,
    },
    /// The coordinates of a turtle; its path is not saved.
    TurtleCoords {
        label: String,
        x: f64,
        y: f64,
    },
    /// Where a point on a path that a custom tool made was dragged to.
    PathPoint {
        label: String,
        x: f64,
        y: f64,
    },
    SliderBounds {
        label: String,
        bounds: [Option<String>; 2],
    },
    SliderIncrement {
        label: String,
        step: Option<f64>,
    },
    /// The algorithm of an automatic angle step survived its input.
    DetachedAngleStep {
        label: String,
    },
    /// The increment of a slider as typed, e.g. `5°`
    /// (`AnimationStepModel.applyChanges`).
    SliderStepText {
        label: String,
        step: String,
    },
    /// The step is already fixed. Keep it even if its value is
    /// currently undefined. The XML reader decides on automatic
    /// stepping once, after all slider values have been restored.
    RetainedSliderStep {
        label: String,
        step: String,
    },
    SliderOptions {
        label: String,
        options: [String; 2],
    },
    SliderStyle {
        label: String,
        style: SliderStyle,
    },
    InputBoxStyle {
        label: String,
        style: InputBoxStyle,
    },
    InputBoxDraft {
        label: String,
        input: Option<String>,
    },
    /// An input box of an older file linked to the object its `<linkedGeo>`
    /// names, once the construction was read (`processLinkedGeoList`).
    InputBoxLink {
        label: String,
        linked: String,
    },
    CheckboxStyle {
        label: String,
        style: CheckboxStyle,
    },
    ObjectScripts {
        label: String,
        scripts: Vec<ControlScript>,
    },
    /// The animation of a slider or of a point on a path that a file saved
    /// as playing; `running` when the file also started the timer
    /// (`<startAnimation>`).
    SliderAnimation {
        label: String,
        step: Option<f64>,
        speed: f64,
        mode: u8,
        running: bool,
        /// The speed as an expression or a number object, read again on
        /// every frame; `None` while `speed` is the constant.
        speed_source: Option<String>,
        /// The increment as an expression; `None` while `step` holds it.
        step_source: Option<String>,
    },
    /// Whether a slider jumps to random values (`GeoNumeric.setRandom`).
    SliderRandom {
        label: String,
        random: bool,
    },
    /// The numbers a random command at the root of an object drew, kept
    /// when the document loads (`SetRandomValue.setRandomValue`).
    RandomValues {
        label: String,
        values: Vec<f64>,
    },
    /// An update that changes objects although what they read stays the same,
    /// or that a spline ended with an exception (see [`crate::SplineFault`]).
    Update {
        /// The object whose cascade it was, or `None` for the update of the
        /// whole construction.
        below: Option<String>,
        /// The numbers of the random sliders and commands after it.
        drawn: Vec<(String, Vec<f64>)>,
    },
}

impl Property {
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::DrawingStyle { label, .. }
            | Self::Appearance { label, .. }
            | Self::EquationForm { label, .. }
            | Self::TextRounding { label, .. }
            | Self::CurveProjection { label, .. }
            | Self::ClosestCircleAngle { label, .. }
            | Self::EquationType { label, .. }
            | Self::ListType { label, .. }
            | Self::FirstTangent { label, .. }
            | Self::CommonTangents { label, .. }
            | Self::OutlyingIntersections { label, .. }
            | Self::ArbitraryConstant { label, .. }
            | Self::RegularVertex { label, .. }
            | Self::TurtleCoords { label, .. }
            | Self::PathPoint { label, .. }
            | Self::CellInput { label, .. }
            | Self::SliderBounds { label, .. }
            | Self::SliderLabel { label, .. }
            | Self::SliderIncrement { label, .. }
            | Self::DetachedAngleStep { label }
            | Self::RetainedSliderStep { label, .. }
            | Self::SliderStepText { label, .. }
            | Self::SliderOptions { label, .. }
            | Self::SliderStyle { label, .. }
            | Self::InputBoxStyle { label, .. }
            | Self::InputBoxDraft { label, .. }
            | Self::InputBoxLink { label, .. }
            | Self::CheckboxStyle { label, .. }
            | Self::ObjectScripts { label, .. }
            | Self::SliderAnimation { label, .. }
            | Self::SliderRandom { label, .. }
            | Self::RandomValues { label, .. }
            | Self::CasSymbol { label, .. }
            | Self::NanCasResult { label, .. }
            | Self::FunctionValue { label, .. } => Some(label),
            Self::ReadFrequencyTable { label }
            | Self::UndefinedValue { label }
            | Self::ReadSliderDefinition { label }
            | Self::RetainedSliderDefinition { label, .. }
            | Self::RetainedSliderValue { label, .. } => Some(label),
            Self::ImageAsset { .. }
            | Self::Tool(_)
            | Self::Auxiliary { .. }
            | Self::Update { .. }
            | Self::NumberRounding(_)
            | Self::SamplingView(_)
            | Self::DeletedArbitraryConstant { .. }
            | Self::FreedListPoint { .. }
            | Self::ResetCircleRecords
            | Self::ResetPathProjections
            | Self::ResetGraphGuards
            | Self::SettleConicIntersections
            | Self::ResetArcRecords
            | Self::ResetCommandVariables
            | Self::ResetTransposeFlags
            | Self::ResetTransformOutputs
            | Self::RestoreEmptyOutputLabels
            | Self::ResetDistributionCaches
            | Self::ResetTextBoxes => None,
        }
    }

    pub fn apply(&self, c: &mut Construction) -> Result<(), String> {
        match self {
            Self::CasSymbol {
                label,
                parameter,
                previous,
            } => {
                let source = object(c, label)?;
                let coefficient = object(c, parameter)?;
                c.keep_cas_symbol(source, coefficient, previous);
                Ok(())
            }
            Self::NanCasResult { label, key, state } => {
                let id = object(c, label)?;
                c.replay_nan_cas(id, key, *state);
                Ok(())
            }
            Self::FunctionValue {
                label,
                variable,
                body,
            } => {
                let id = object(c, label)?;
                c.assign_function_value(id, variable, body).map(drop)
            }
            Self::ResetGraphGuards => {
                c.reset_graph_guards();
                Ok(())
            }
            Self::ResetPathProjections => {
                c.reset_path_projections();
                Ok(())
            }
            Self::ResetCircleRecords => {
                c.reset_circle_records();
                Ok(())
            }
            Self::SettleConicIntersections => {
                c.settle_conic_intersections();
                Ok(())
            }
            Self::ResetArcRecords => {
                c.reset_arc_records();
                Ok(())
            }
            Self::ResetCommandVariables => c.reset_command_variables().map(drop),
            Self::ResetTransposeFlags => {
                c.reset_transpose_flags();
                Ok(())
            }
            Self::ResetTransformOutputs => c.apply_saved_transform_reset().map(|_| ()),
            Self::RestoreEmptyOutputLabels => {
                c.replay_empty_output_labels();
                Ok(())
            }
            Self::ResetDistributionCaches => {
                c.reset_distribution_caches();
                Ok(())
            }
            Self::ResetTextBoxes => {
                c.reset_text_boxes();
                Ok(())
            }
            Self::Tool(tool) => c.add_tool(tool.clone()),
            Self::ImageAsset { name, asset } => c.register_image_asset(name.clone(), asset.clone()),
            Self::DrawingStyle { label, style } => {
                c.set_drawing_style(object(c, label)?, *style);
                Ok(())
            }
            Self::CellInput { label, input } => {
                use crate::spreadsheet::{Address, LIMIT, MAX_INPUT_BYTES};
                if input.len() > MAX_INPUT_BYTES {
                    return Err(LIMIT.into());
                }
                let address = Address::parse(label).ok_or("invalid cell address")?;
                let id = c
                    .spreadsheet_cell(address)
                    .ok_or("missing spreadsheet cell")?;
                c.remember_cell_input(id, input);
                Ok(())
            }
            Self::Appearance { label, style } => {
                c.set_appearance(object(c, label)?, (**style).clone())
            }
            Self::Auxiliary { labels } => {
                for label in labels {
                    if let Some(id) = c.id(label) {
                        c.set_auxiliary(id);
                    }
                }
                Ok(())
            }
            Self::EquationForm { label, form } => c
                .set_equation_form(object(c, label)?, form.clone())
                .map(|_| ())
                .map_err(|e| e.to_string()),
            Self::NumberRounding(rounding) => {
                c.set_number_rounding(*rounding);
                Ok(())
            }
            &Self::SamplingView(saved) => {
                let [xmin, xmax, ymin, ymax, xscale, yscale] = c.replayed_view.unwrap_or(saved);
                c.set_locus_view(xmin, xmax, ymin, ymax, xscale, yscale);
                Ok(())
            }
            Self::TextRounding { label, rounding } => c.apply_text_properties(
                object(c, label)?,
                crate::kernel::text::TextOverrides {
                    rounding: Some(*rounding),
                    ..Default::default()
                },
            ),
            Self::SliderLabel {
                label,
                presentation,
            } => {
                c.set_slider_label(object(c, label)?, presentation.clone());
                Ok(())
            }
            Self::CurveProjection { label, x, y } => c
                .read_curve_projection(object(c, label)?, *x, *y)
                .map_err(|e| e.to_string()),
            Self::ClosestCircleAngle { label, angle } => c
                .restore_closest_circle_angle(object(c, label)?, *angle)
                .map_err(|e| e.to_string()),
            Self::EquationType { label, kind } => {
                let id = object(c, label)?;
                if c.restore_equation_type(id, *kind) || c.kind(id) == *kind {
                    Ok(())
                } else {
                    Err("the saved type does not match the equation".to_owned())
                }
            }
            Self::ListType { label, kind } => {
                let id = object(c, label)?;
                if c.kind(id) != Kind::List {
                    return Err("a list type requires a list".into());
                }
                c.read_list_type(id, *kind);
                Ok(())
            }
            Self::CommonTangents { label, lines } => {
                c.read_common_tangents(object(c, label)?, **lines);
                Ok(())
            }
            Self::FirstTangent { label, line } => {
                c.read_tangent_order(object(c, label)?, *line);
                Ok(())
            }
            Self::ArbitraryConstant { label, detached } => c
                .restore_saved_constant(object(c, label)?, *detached)
                .map_err(|e| e.to_string()),
            Self::DeletedArbitraryConstant { value } => {
                c.restore_deleted_arbitrary_constant(*value);
                Ok(())
            }
            Self::FreedListPoint { label } => c
                .free_list_point(object(c, label)?)
                .map_err(|e| e.to_string()),
            Self::ReadFrequencyTable { label } => {
                c.read_frequency_table(object(c, label)?);
                Ok(())
            }
            Self::ReadSliderDefinition { label } => {
                c.read_slider_definition(object(c, label)?);
                Ok(())
            }
            Self::RetainedSliderDefinition { label, source } => {
                let id = object(c, label)?;
                c.retain_slider_definition(id, source)
            }
            Self::RetainedSliderValue { label, value } => {
                let id = object(c, label)?;
                c.retain_slider_value(id, *value)
            }
            Self::UndefinedValue { label } => {
                let id = object(c, label)?;
                c.set_undefined_until_computed(id)
                    .ok_or("object is missing")?;
                Ok(())
            }
            Self::OutlyingIntersections { label, allowed } => c
                .set_allow_outlying_intersections(object(c, label)?, *allowed)
                .map(|_| ())
                .map_err(|e| e.to_string()),
            Self::RegularVertex { label, x, y } => c
                .restore_regular_vertex(object(c, label)?, *x, *y)
                .map_err(|e| e.to_string()),
            Self::TurtleCoords { label, x, y } => c.restore_turtle(object(c, label)?, *x, *y),
            Self::PathPoint { label, x, y } => {
                let id = object(c, label)?;
                let def = c.def(id);
                if !matches!(def, crate::kernel::Def::Path(_)) && c.path_state(id).is_none() {
                    return Err(format!("`{label}` is not a point on a path"));
                }
                if x.is_nan()
                    || y.is_nan()
                    || !(x.is_finite() && y.is_finite()
                        || matches!(
                            def,
                            crate::kernel::Def::Path(crate::algo::path::PathDef::On { .. })
                        ))
                {
                    let _ = c.set_undefined_until_computed(id);
                    return Ok(());
                }
                c.move_point(id, *x, *y)
                    .map(drop)
                    .map_err(|e| e.to_string())
            }
            Self::SliderBounds { label, bounds } => {
                let id = object(c, label)?;
                let [min, max] = bounds;
                c.restore_slider_bounds(id, [min.as_deref(), max.as_deref()])
            }
            Self::SliderIncrement { label, step } => {
                let id = object(c, label)?;
                if !c.has_slider_bounds(id) || step.is_some_and(|v| !v.is_finite() || v <= 0.0) {
                    return Err("invalid slider increment".into());
                }
                c.set_slider_increment(id, *step);
                Ok(())
            }
            Self::DetachedAngleStep { label } => {
                let id = object(c, label)?;
                if !c.has_slider_bounds(id) || c.kind(id) != Kind::Angle {
                    return Err("expected an angle slider".into());
                }
                c.detach_automatic_angle_step(id);
                Ok(())
            }
            Self::RetainedSliderStep { label, step } => {
                let id = object(c, label)?;
                c.install_animation_step(id, step, true)
            }
            Self::SliderStepText { label, step } => {
                let id = object(c, label)?;
                c.set_animation_step(id, step)
            }
            Self::SliderOptions { label, options } => {
                let id = object(c, label)?;
                c.set_slider_command_options(id, options.each_ref().map(String::as_str))
            }
            Self::SliderStyle { label, style } => {
                let id = object(c, label)?;
                // a free angle is a slider too (`GeoAngle` is a `GeoNumeric`)
                if c.def(id).free_scalar().is_none() {
                    return Err("slider style needs a free number".into());
                }
                c.set_slider_style(id, style.clone());
                Ok(())
            }
            Self::InputBoxStyle { label, style } => {
                let id = object(c, label)?;
                if !matches!(c.def(id), crate::Def::InputBox(_)) {
                    return Err("input box style needs an input box".into());
                }
                c.set_input_box_style(id, *style);
                Ok(())
            }
            Self::InputBoxDraft { label, input } => {
                let id = object(c, label)?;
                c.set_input_box_draft(id, input.as_deref())
            }
            Self::InputBoxLink { label, linked } => {
                let id = object(c, label)?;
                let linked = object(c, linked)?;
                c.link_input_box(id, linked)
            }
            Self::CheckboxStyle { label, style } => {
                let id = object(c, label)?;
                // Every `GeoBoolean` has `checkboxFixed`, also one with a
                // definition: the menu of the object switches it
                // (`ContextMenuGeoElement.fixCheckboxCmd`).
                if c.kind(id) != crate::Kind::Boolean {
                    return Err("checkbox style needs a boolean".into());
                }
                c.set_checkbox_style(id, *style);
                Ok(())
            }
            Self::ObjectScripts { label, scripts } => {
                c.object_scripts.insert(label.clone(), scripts.clone());
                Ok(())
            }
            Self::SliderAnimation {
                label,
                step,
                speed,
                mode,
                running,
                speed_source,
                step_source,
            } => {
                use crate::kernel::animation::{Animation, AnimationMode};
                let id = object(c, label)?;
                if c.def(id).free_scalar().is_none()
                    && !matches!(
                        c.def(id),
                        crate::Def::Path(crate::algo::path::PathDef::On { .. })
                    )
                {
                    return Err("an animation needs a free number or a point on a path".into());
                }
                let mode = AnimationMode::from_code(i64::from(*mode));
                c.restore_animation(id, Animation::saved(*step, *speed, mode, true), *running);
                // The reader of a saved file evaluates the expressions of the
                // speed and the increment (`processAnimationSpeedList`); one
                // that is no number (any more) leaves the default.
                if let Some(source) = speed_source.as_deref() {
                    let _ = c.set_playback_speed(id, source);
                }
                if let Some(source) = step_source.as_deref().filter(|_| step.is_none()) {
                    if c.def(id).free_scalar().is_some() {
                        // The step text the animation options keep, and the
                        // expression the slider stays live through.
                        let _ = c.set_animation_step(id, source);
                        c.restore_animation_step_source(id, source);
                    }
                }
                Ok(())
            }
            Self::SliderRandom { label, random } => {
                let id = object(c, label)?;
                c.set_slider_random(id, *random)
                    .then_some(())
                    .ok_or_else(|| "a random slider needs a free number".into())
            }
            Self::RandomValues { label, values } => {
                let id = object(c, label)?;
                c.set_random_root_values(id, values, true)
                    .then_some(())
                    .ok_or_else(|| "random values need a random command".into())
            }
            Self::Update { below, drawn } => {
                // An object that was deleted since takes no numbers.
                let drawn: Vec<_> = drawn
                    .iter()
                    .filter_map(|(label, values)| Some((c.id(label)?, values.as_slice())))
                    .collect();
                match (below.as_deref(), drawn.as_slice()) {
                    (None, _) => c.repeat_update(&drawn),
                    (Some(_), &[(id, values)]) => c.repeat_random_update(id, values),
                    (Some(label), _) => {
                        if let Some(id) = c.id(label) {
                            c.update_below(id);
                        }
                    }
                }
                Ok(())
            }
        }
    }

    /// Keep each endpoint that can be restored when the other fails to load
    /// or used an object that has since been deleted.
    pub fn restore(self, c: &mut Construction) -> (Option<Self>, Vec<String>) {
        match self.apply(c) {
            Ok(()) => (Some(self), Vec::new()),
            Err(error) => {
                if let Self::Appearance { label, style } = &self {
                    if let Some(id) = c.id(label) {
                        c.restore_appearance(id, (**style).clone());
                        let kept = Self::Appearance {
                            label: label.clone(),
                            style: Box::new(c.appearance(id).clone()),
                        };
                        return (Some(kept), vec![error]);
                    }
                }
                let Self::SliderBounds {
                    label,
                    bounds: [Some(min), Some(max)],
                } = self
                else {
                    return (None, vec![error]);
                };
                let mut restored = None;
                let mut errors = Vec::new();
                for (endpoint, bounds) in [
                    ("minimum", [Some(min), None]),
                    ("maximum", [None, Some(max)]),
                ] {
                    let side = Self::SliderBounds {
                        label: label.clone(),
                        bounds,
                    };
                    match side.apply(c) {
                        Ok(()) => restored = Some(side),
                        Err(error) => errors.push(format!("{endpoint}: {error}")),
                    }
                }
                (restored, errors)
            }
        }
    }
}

impl fmt::Display for Property {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FunctionValue {
                label,
                variable,
                body,
            } => write!(
                f,
                "$functionValue({}, {}, {})",
                encode_text(label),
                encode_text(variable),
                encode_text(body)
            ),
            Self::ResetGraphGuards => f.write_str("$resetGraphGuards()"),
            Self::ResetPathProjections => f.write_str("$resetPathProjections()"),
            Self::ResetCircleRecords => f.write_str("$resetCircleRecords()"),
            Self::SettleConicIntersections => f.write_str("$settleConicIntersections()"),
            Self::ResetArcRecords => f.write_str("$resetArcRecords()"),
            Self::ResetCommandVariables => f.write_str("$resetCommandVariables()"),
            Self::CasSymbol {
                label,
                parameter,
                previous,
            } => write!(
                f,
                "$casSymbol({}, {}, {})",
                encode_text(label),
                encode_text(parameter),
                encode_text(previous)
            ),
            Self::NanCasResult { label, key, state } => write!(
                f,
                "$nanCasResult({}, {}, {})",
                encode_text(label),
                encode_text(key),
                match state {
                    NanCasState::Pending => "false",
                    NanCasState::Restored => "true",
                    NanCasState::Inactive => "inactive",
                }
            ),
            Self::ResetTransposeFlags => f.write_str("$resetTransposeFlags()"),
            Self::ResetTransformOutputs => f.write_str("$resetTransformOutputs()"),
            Self::RestoreEmptyOutputLabels => f.write_str("$restoreEmptyOutputLabels()"),
            Self::ResetDistributionCaches => f.write_str("$resetDistributionCaches()"),
            Self::ResetTextBoxes => f.write_str("$resetTextBoxes()"),
            Self::Tool(tool) => tool.fmt(f),
            Self::ImageAsset { name, asset } => {
                write!(f, "$imageAsset({}, _", encode_text(name))?;
                for byte in asset.bytes() {
                    write!(f, "{byte:02x}")?;
                }
                f.write_str(")")
            }
            Self::DrawingStyle { label, style } => {
                write!(
                    f,
                    "$drawingStyle({}, {}, {}, {}",
                    encode_text(label),
                    style.layer,
                    style.show_label,
                    style.line_thickness
                )?;
                if let Some([r, g, b]) = style.color {
                    write!(f, ", rgb{r:02x}{g:02x}{b:02x}")?;
                }
                if style.sector_outline_only {
                    f.write_str(", outline")?;
                }
                if style.label_edited {
                    f.write_str(", editedLabel")?;
                }
                f.write_str(")")
            }
            Self::CellInput { label, input } => {
                write!(f, "$cellInput({label}, {})", encode_text(input))
            }
            Self::Auxiliary { labels } => write!(f, "$auxiliary({})", labels.join(", ")),
            Self::Appearance { label, style } => {
                let json = serde_json::to_string(style).map_err(|_| fmt::Error)?;
                write!(
                    f,
                    "$objectAppearance({}, {})",
                    encode_text(label),
                    encode_text(&json)
                )
            }
            Self::EquationForm { label, form } => {
                let parameter = match form {
                    EquationForm::Parametric(parameter) => parameter,
                    _ => "",
                };
                write!(
                    f,
                    "$equationForm({}, {}, {})",
                    encode_text(label),
                    form.xml_style(),
                    encode_text(parameter)
                )
            }
            Self::NumberRounding(rounding) => {
                let (mode, digits) = match rounding {
                    NumberRounding::Decimals(digits) => ("decimals", digits),
                    NumberRounding::SignificantFigures(digits) => ("figures", digits),
                };
                write!(f, "$numberRounding({mode}, {digits})")
            }
            Self::SamplingView([xmin, xmax, ymin, ymax, xscale, yscale]) => write!(
                f,
                "$samplingView({xmin}, {xmax}, {ymin}, {ymax}, {xscale}, {yscale})"
            ),
            Self::TextRounding { label, rounding } => {
                let (mode, digits) = match rounding {
                    NumberRounding::Decimals(digits) => ("decimals", digits),
                    NumberRounding::SignificantFigures(digits) => ("figures", digits),
                };
                write!(f, "$textRounding({}, {mode}, {digits})", encode_text(label))
            }
            Self::SliderLabel {
                label,
                presentation,
            } => write!(
                f,
                "$sliderLabel({}, {}, {})",
                encode_text(label),
                presentation.mode,
                encode_text(&presentation.caption),
            ),
            Self::ListType { label, kind } => {
                let name = kind.list_type_name().ok_or(fmt::Error)?;
                write!(f, "$listType({}, {name})", encode_text(label))
            }
            Self::CurveProjection { label, x, y } => {
                write!(f, "$curveProjection({}, {x:?}, {y:?})", encode_text(label))
            }
            Self::ClosestCircleAngle { label, angle } => {
                write!(f, "$closestCircleAngle({}, {angle:?})", encode_text(label))
            }
            Self::CommonTangents { label, lines } => {
                write!(f, "$commonTangents({}", encode_text(label))?;
                for [a, b, c] in lines.iter() {
                    write!(f, ", {a:?}, {b:?}, {c:?}")?;
                }
                write!(f, ")")
            }
            Self::FirstTangent { label, line } => {
                let [x, y, z] = line;
                write!(
                    f,
                    "$firstTangent({}, {x:?}, {y:?}, {z:?})",
                    encode_text(label)
                )
            }
            Self::ArbitraryConstant { label, detached } => {
                let mode = if *detached { ", detached" } else { "" };
                write!(f, "$arbitraryConstant({}{mode})", encode_text(label))
            }
            Self::DeletedArbitraryConstant { value } => {
                write!(f, "$deletedArbitraryConstant({value:?})")
            }
            Self::FreedListPoint { label } => {
                write!(f, "$freedListPoint({})", encode_text(label))
            }
            Self::ReadFrequencyTable { label } => {
                write!(f, "$readFrequencyTable({})", encode_text(label))
            }
            Self::EquationType { label, kind } => {
                let name = match kind {
                    Kind::Line => "line",
                    Kind::Conic => "conic",
                    Kind::ImplicitCurve => "implicitpoly",
                    _ => return Err(fmt::Error),
                };
                write!(f, "$equationType({}, {name})", encode_text(label))
            }
            Self::ReadSliderDefinition { label } => {
                write!(f, "$readSliderDefinition({})", encode_text(label))
            }
            Self::RetainedSliderDefinition { label, source } => write!(
                f,
                "$retainedSliderDefinition({}, {})",
                encode_text(label),
                encode_text(source)
            ),
            Self::RetainedSliderValue { label, value } => {
                write!(f, "$retainedSliderValue({}, {value})", encode_text(label))
            }
            Self::UndefinedValue { label } => write!(f, "$undefinedValue({})", encode_text(label)),
            Self::OutlyingIntersections { label, allowed } => {
                write!(
                    f,
                    "$outlyingIntersections({}, {allowed})",
                    encode_text(label)
                )
            }
            Self::RegularVertex { label, x, y } => {
                write!(f, "$regularVertex({}, {x:?}, {y:?})", encode_text(label))
            }
            Self::TurtleCoords { label, x, y } => {
                write!(f, "$turtleCoords({}, {x:?}, {y:?})", encode_text(label))
            }
            Self::PathPoint { label, x, y } => {
                write!(f, "$pathPoint({}, {x:?}, {y:?})", encode_text(label))
            }
            Self::SliderBounds {
                label,
                bounds: [min, max],
            } => {
                let field = |source: &Option<String>| {
                    source.as_deref().map_or_else(|| "_".into(), encode_text)
                };
                write!(
                    f,
                    "$sliderBounds({}, {}, {})",
                    encode_text(label),
                    field(min),
                    field(max)
                )
            }
            Self::SliderAnimation {
                label,
                step,
                speed,
                mode,
                running,
                speed_source,
                step_source,
            } => {
                write!(
                    f,
                    "$sliderAnimation({}, {}, {speed:?}, {mode}, {running}",
                    encode_text(label),
                    step.map_or_else(|| "_".into(), |s| format!("{s:?}"))
                )?;
                if speed_source.is_some() || step_source.is_some() {
                    let expression = |source: &Option<String>| {
                        source.as_deref().map_or_else(|| "_".into(), encode_text)
                    };
                    write!(f, ", {}", expression(speed_source))?;
                    if let Some(step) = step_source {
                        write!(f, ", {}", encode_text(step))?;
                    }
                }
                f.write_str(")")
            }
            Self::SliderRandom { label, random } => {
                write!(f, "$sliderRandom({}, {random})", encode_text(label))
            }
            Self::RandomValues { label, values } => {
                write!(f, "$randomValues({}", encode_text(label))?;
                for v in values {
                    write!(f, ", {v:?}")?;
                }
                f.write_str(")")
            }
            Self::Update { below, drawn } => {
                let below = below.as_deref().map_or_else(|| "_".into(), encode_text);
                write!(f, "$update({below}")?;
                for (label, values) in drawn {
                    write!(f, ", {}, {}", encode_text(label), values.len())?;
                    for v in values {
                        write!(f, ", {v:?}")?;
                    }
                }
                f.write_str(")")
            }
            Self::SliderIncrement { label, step } => write!(
                f,
                "$sliderIncrement({}, {})",
                encode_text(label),
                step.map_or_else(|| "_".into(), |step| format!("{step:?}"))
            ),
            Self::DetachedAngleStep { label } => {
                write!(f, "$sliderIncrement({}, dependent)", encode_text(label))
            }
            Self::RetainedSliderStep { label, step } => write!(
                f,
                "$retainedSliderStep({}, {})",
                encode_text(label),
                encode_text(step)
            ),
            Self::SliderStepText { label, step } => write!(
                f,
                "$sliderStepText({}, {})",
                encode_text(label),
                encode_text(step)
            ),
            Self::SliderOptions {
                label,
                options: [step, speed],
            } => write!(
                f,
                "$sliderOptions({}, {}, {})",
                encode_text(label),
                encode_text(step),
                encode_text(speed)
            ),
            Self::SliderStyle { label, style } => {
                let field = |v: Option<f64>| v.map_or_else(|| "_".into(), |v| format!("{v:?}"));
                let (x, y) = style.position.unzip();
                write!(
                    f,
                    "$sliderStyle({}, {}, {}, {}, {:?}, {}, {}, {}, {})",
                    encode_text(label),
                    style.absolute,
                    field(x),
                    field(y),
                    style.width,
                    style.horizontal,
                    style.fixed,
                    field(style.knob_size),
                    style
                        .step_expression
                        .as_deref()
                        .map_or_else(|| field(style.step), encode_text),
                )
            }
            Self::InputBoxStyle { label, style } => {
                let [x, y] = style.position;
                write!(
                    f,
                    "$inputBoxStyle({}, {x}, {y}, {}{})",
                    encode_text(label),
                    style.length,
                    if style.independent {
                        ", independent"
                    } else {
                        ""
                    }
                )
            }
            Self::InputBoxDraft { label, input } => write!(
                f,
                "$inputBoxDraft({}, {})",
                encode_text(label),
                input.as_deref().map_or_else(|| "_".to_owned(), encode_text),
            ),
            Self::InputBoxLink { label, linked } => write!(
                f,
                "$linkInputBox({}, {})",
                encode_text(label),
                encode_text(linked)
            ),
            Self::CheckboxStyle { label, style } => {
                let field = |v: Option<i32>| v.map_or_else(|| "_".into(), |v| v.to_string());
                let (x, y) = style.position.map(|[x, y]| (x, y)).unzip();
                write!(
                    f,
                    "$checkboxStyle({}, {}, {}, {})",
                    encode_text(label),
                    field(x),
                    field(y),
                    style.fixed,
                )
            }
            Self::ObjectScripts { label, scripts } => {
                write!(f, "$objectScripts({}", encode_text(label))?;
                for field in encode_scripts(scripts) {
                    write!(f, ", {field}")?;
                }
                f.write_str(")")
            }
        }
    }
}

/// Load a raster declaration before normalizing or copying the script line.
pub fn load_image_asset(
    c: &mut Construction,
    raw: &str,
) -> Option<Result<Option<Property>, String>> {
    let raw = raw.trim_start().strip_prefix("$imageAsset(")?;
    Some((|| {
        let body = raw.split_once('#').map_or(raw, |(body, _)| body).trim_end();
        let (name, bytes) = body
            .strip_suffix(')')
            .and_then(|body| body.split_once(','))
            .ok_or("invalid saved image asset")?;
        let (name, bytes) = (name.trim(), bytes.trim());
        if name.len() > 2 * 65535 + 1 || bytes.len() as u64 > 2 * MAX_ASSET_BYTES + 1 {
            return Err("image asset is too large".into());
        }
        c.reserve_image_input(((bytes.len() + name.len()) / 2) as u64)?;
        let name: Arc<str> = decode_text(name)?.into();
        let asset = c.decode_image_asset(name.clone(), decode_bytes(bytes)?)?;
        Ok(asset.map(|asset| Property::ImageAsset { name, asset }))
    })())
}

pub fn parse(line: &str) -> Option<Result<Property, String>> {
    if let Some(tool) = Tool::parse(line) {
        return Some(tool.map(|tool| Property::Tool(Arc::new(tool))));
    }
    if line == "$resetGraphGuards()" {
        return Some(Ok(Property::ResetGraphGuards));
    }
    if line == "$resetPathProjections()" {
        return Some(Ok(Property::ResetPathProjections));
    }
    if line == "$resetCircleRecords()" {
        return Some(Ok(Property::ResetCircleRecords));
    }
    if line == "$settleConicIntersections()" {
        return Some(Ok(Property::SettleConicIntersections));
    }
    if line == "$resetArcRecords()" {
        return Some(Ok(Property::ResetArcRecords));
    }
    if line == "$resetCommandVariables()" {
        return Some(Ok(Property::ResetCommandVariables));
    }
    if line == "$resetTransposeFlags()" {
        return Some(Ok(Property::ResetTransposeFlags));
    }
    if line == "$resetTransformOutputs()" {
        return Some(Ok(Property::ResetTransformOutputs));
    }
    if line == "$restoreEmptyOutputLabels()" {
        return Some(Ok(Property::RestoreEmptyOutputLabels));
    }
    if line == "$resetDistributionCaches()" {
        return Some(Ok(Property::ResetDistributionCaches));
    }
    if line == "$resetTextBoxes()" {
        return Some(Ok(Property::ResetTextBoxes));
    }
    if !line.starts_with("$sliderBounds(")
        && !line.starts_with("$casSymbol(")
        && !line.starts_with("$nanCasResult(")
        && !line.starts_with("$functionValue(")
        && !line.starts_with("$sliderAnimation(")
        && !line.starts_with("$sliderRandom(")
        && !line.starts_with("$randomValues(")
        && !line.starts_with("$update(")
        && !line.starts_with("$numberRounding(")
        && !line.starts_with("$samplingView(")
        && !line.starts_with("$textRounding(")
        && !line.starts_with("$sliderLabel(")
        && !line.starts_with("$sliderStyle(")
        && !line.starts_with("$turtleCoords(")
        && !line.starts_with("$sliderIncrement(")
        && !line.starts_with("$retainedSliderStep(")
        && !line.starts_with("$sliderStepText(")
        && !line.starts_with("$sliderOptions(")
        && !line.starts_with("$checkboxStyle(")
        && !line.starts_with("$inputBoxStyle(")
        && !line.starts_with("$inputBoxDraft(")
        && !line.starts_with("$linkInputBox(")
        && !line.starts_with("$objectScripts(")
        && !line.starts_with("$drawingStyle(")
        && !line.starts_with("$objectAppearance(")
        && !line.starts_with("$equationType(")
        && !line.starts_with("$equationForm(")
        && !line.starts_with("$cellInput(")
        && !line.starts_with("$auxiliary(")
        && !line.starts_with("$curveProjection(")
        && !line.starts_with("$closestCircleAngle(")
        && !line.starts_with("$listType(")
        && !line.starts_with("$firstTangent(")
        && !line.starts_with("$commonTangents(")
        && !line.starts_with("$outlyingIntersections(")
        && !line.starts_with("$arbitraryConstant(")
        && !line.starts_with("$deletedArbitraryConstant(")
        && !line.starts_with("$freedListPoint(")
        && !line.starts_with("$readFrequencyTable(")
        && !line.starts_with("$readSliderDefinition(")
        && !line.starts_with("$retainedSliderDefinition(")
        && !line.starts_with("$retainedSliderValue(")
        && !line.starts_with("$undefinedValue(")
        && !line.starts_with("$regularVertex(")
        && !line.starts_with("$pathPoint(")
    {
        return None;
    }
    Some((|| {
        let (form, args) = split_call(line).ok_or("invalid saved property")?;
        match (form, args.as_slice()) {
            ("$casSymbol", [label, parameter, previous]) => {
                if [label, parameter, previous]
                    .iter()
                    .any(|name| name.len() > 8193)
                {
                    return Err("invalid CAS parameter".into());
                }
                Ok(Property::CasSymbol {
                    label: decode_text(label)?,
                    parameter: decode_text(parameter)?,
                    previous: decode_text(previous)?,
                })
            }
            ("$nanCasResult", [label, key, restored]) => {
                if key.len() > 2 * crate::algo::calculus::MAX_CAS_KEY_BYTES + 1 {
                    return Err("CAS key is too long".into());
                }
                Ok(Property::NanCasResult {
                    label: decode_text(label)?,
                    key: decode_text(key)?,
                    state: match *restored {
                        "false" => NanCasState::Pending,
                        "true" => NanCasState::Restored,
                        "inactive" => NanCasState::Inactive,
                        _ => return Err("invalid CAS cache state".into()),
                    },
                })
            }
            ("$functionValue", [label, variable, body]) => {
                if variable.len() > 8193 || body.len() > 8193 {
                    return Err("invalid function value".into());
                }
                Ok(Property::FunctionValue {
                    label: decode_text(label)?,
                    variable: decode_text(variable)?,
                    body: decode_text(body)?,
                })
            }
            ("$objectAppearance", [label, json]) => {
                if json.len() > 32_768 {
                    return Err("object appearance is too large".into());
                }
                let style = serde_json::from_str(&decode_text(json)?)
                    .map_err(|err| format!("invalid object appearance: {err}"))?;
                Ok(Property::Appearance {
                    label: decode_text(label)?,
                    style,
                })
            }
            ("$equationForm", [label, form, parameter]) => {
                let parameter = decode_text(parameter)?;
                let form = EquationForm::from_xml(form, Some(&parameter))
                    .ok_or("invalid equation form")?;
                Ok(Property::EquationForm {
                    label: decode_text(label)?,
                    form,
                })
            }
            ("$auxiliary", labels) => Ok(Property::Auxiliary {
                labels: labels.iter().map(|&label| label.to_owned()).collect(),
            }),
            ("$cellInput", [label, input]) => {
                if input.len() > 2 * crate::spreadsheet::MAX_INPUT_BYTES + 1 {
                    return Err(crate::spreadsheet::LIMIT.into());
                }
                Ok(Property::CellInput {
                    label: (*label).to_owned(),
                    input: decode_text(input)?,
                })
            }
            ("$drawingStyle", [label, layer, shown, thickness, rest @ ..]) => {
                let (rest, label_edited) = match rest {
                    [fields @ .., "editedLabel"] => (fields, true),
                    _ => (rest, false),
                };
                let (rest, sector_outline_only) = match rest {
                    [fields @ .., "outline"] => (fields, true),
                    _ => (rest, false),
                };
                let color = match rest {
                    [] => None,
                    [rgb] => {
                        let rgb = rgb
                            .strip_prefix("rgb")
                            .filter(|rgb| rgb.len() == 6)
                            .ok_or("invalid drawing color")?;
                        let value =
                            u32::from_str_radix(rgb, 16).map_err(|_| "invalid drawing color")?;
                        let [_, r, g, b] = value.to_be_bytes();
                        Some([r, g, b])
                    }
                    _ => return Err("invalid drawing style".into()),
                };
                let style = DrawingStyle {
                    layer: layer.parse().map_err(|_| "invalid drawing layer")?,
                    show_label: shown.parse().map_err(|_| "invalid label visibility")?,
                    label_edited,
                    line_thickness: thickness.parse().map_err(|_| "invalid line thickness")?,
                    color,
                    sector_outline_only,
                };
                Ok(Property::DrawingStyle {
                    label: decode_text(label)?,
                    style,
                })
            }
            ("$numberRounding", [mode, digits]) => {
                let digits = digits.parse().map_err(|_| "invalid rounding precision")?;
                Ok(Property::NumberRounding(match *mode {
                    "decimals" => NumberRounding::Decimals(digits),
                    "figures" => NumberRounding::SignificantFigures(digits),
                    _ => return Err("invalid number rounding mode".into()),
                }))
            }
            ("$samplingView", view) if view.len() == 6 => {
                let mut bounds = [0.0; 6];
                for (bound, source) in bounds.iter_mut().zip(view) {
                    *bound = source.parse().map_err(|_| "invalid sampling view")?;
                }
                Ok(Property::SamplingView(bounds))
            }
            ("$textRounding", [label, mode, digits]) => {
                let digits = digits.parse().map_err(|_| "invalid rounding precision")?;
                Ok(Property::TextRounding {
                    label: decode_text(label)?,
                    rounding: match *mode {
                        "decimals" => NumberRounding::Decimals(digits),
                        "figures" => NumberRounding::SignificantFigures(digits),
                        _ => return Err("invalid number rounding mode".into()),
                    },
                })
            }
            ("$sliderLabel", [label, mode, caption]) => Ok(Property::SliderLabel {
                label: decode_text(label)?,
                presentation: SliderLabel {
                    mode: mode.parse().map_err(|_| "invalid slider label mode")?,
                    caption: decode_text(caption)?.into(),
                },
            }),
            ("$curveProjection", [label, x, y]) => Ok(Property::CurveProjection {
                label: decode_text(label)?,
                x: x.parse().map_err(|_| "invalid projection coordinate")?,
                y: y.parse().map_err(|_| "invalid projection coordinate")?,
            }),
            ("$closestCircleAngle", [label, angle]) => Ok(Property::ClosestCircleAngle {
                label: decode_text(label)?,
                angle: angle.parse().map_err(|_| "invalid closest-circle angle")?,
            }),
            ("$listType", [label, name]) => Ok(Property::ListType {
                label: decode_text(label)?,
                kind: Kind::from_list_type(name).ok_or("invalid list type")?,
            }),
            ("$commonTangents", [label, values @ ..]) if values.len() == 12 => {
                let mut lines = Box::new([[0.0; 3]; 4]);
                for (value, part) in lines.iter_mut().flatten().zip(values) {
                    *value = part.parse().map_err(|_| "invalid common tangent")?;
                }
                Ok(Property::CommonTangents {
                    label: decode_text(label)?,
                    lines,
                })
            }
            ("$firstTangent", [label, x, y, z]) => {
                let number = |part: &str| part.parse().map_err(|_| "invalid tangent".to_owned());
                Ok(Property::FirstTangent {
                    label: decode_text(label)?,
                    line: [number(x)?, number(y)?, number(z)?],
                })
            }
            ("$arbitraryConstant", [label]) => Ok(Property::ArbitraryConstant {
                label: decode_text(label)?,
                detached: false,
            }),
            ("$arbitraryConstant", [label, "detached"]) => Ok(Property::ArbitraryConstant {
                label: decode_text(label)?,
                detached: true,
            }),
            ("$freedListPoint", [label]) => Ok(Property::FreedListPoint {
                label: decode_text(label)?,
            }),
            ("$readFrequencyTable", [label]) => Ok(Property::ReadFrequencyTable {
                label: decode_text(label)?,
            }),
            ("$equationType", [label, kind]) => Ok(Property::EquationType {
                label: decode_text(label)?,
                kind: match *kind {
                    "line" => Kind::Line,
                    "conic" => Kind::Conic,
                    "implicitpoly" => Kind::ImplicitCurve,
                    _ => return Err("invalid equation type".to_owned()),
                },
            }),
            ("$retainedSliderDefinition", [label, source]) => {
                Ok(Property::RetainedSliderDefinition {
                    label: decode_text(label)?,
                    source: decode_text(source)?,
                })
            }
            ("$readSliderDefinition", [label]) => Ok(Property::ReadSliderDefinition {
                label: decode_text(label)?,
            }),
            ("$retainedSliderValue", [label, value]) => Ok(Property::RetainedSliderValue {
                label: decode_text(label)?,
                value: value.parse().map_err(|_| "invalid retained slider value")?,
            }),
            ("$undefinedValue", [label]) => Ok(Property::UndefinedValue {
                label: decode_text(label)?,
            }),
            ("$deletedArbitraryConstant", [value]) => Ok(Property::DeletedArbitraryConstant {
                value: value.parse().map_err(|_| "invalid arbitrary constant")?,
            }),
            ("$outlyingIntersections", [label, allowed]) => Ok(Property::OutlyingIntersections {
                label: decode_text(label)?,
                allowed: allowed
                    .parse()
                    .map_err(|_| "invalid outlying intersections flag")?,
            }),
            ("$regularVertex", [label, x, y]) => Ok(Property::RegularVertex {
                label: decode_text(label)?,
                x: x.parse().map_err(|_| "invalid vertex x coordinate")?,
                y: y.parse().map_err(|_| "invalid vertex y coordinate")?,
            }),
            ("$turtleCoords", [label, x, y]) => Ok(Property::TurtleCoords {
                label: decode_text(label)?,
                x: x.parse().map_err(|_| "invalid turtle x coordinate")?,
                y: y.parse().map_err(|_| "invalid turtle y coordinate")?,
            }),
            ("$pathPoint", [label, x, y]) => Ok(Property::PathPoint {
                label: decode_text(label)?,
                x: x.parse().map_err(|_| "invalid point x coordinate")?,
                y: y.parse().map_err(|_| "invalid point y coordinate")?,
            }),
            ("$sliderBounds", [label, min, max]) => {
                let bound = |field| (field != "_").then(|| decode_text(field)).transpose();
                Ok(Property::SliderBounds {
                    label: decode_text(label)?,
                    bounds: [bound(*min)?, bound(*max)?],
                })
            }
            ("$sliderIncrement", [label, "dependent"]) => Ok(Property::DetachedAngleStep {
                label: decode_text(label)?,
            }),
            ("$sliderIncrement", [label, step]) => Ok(Property::SliderIncrement {
                label: decode_text(label)?,
                step: (*step != "_")
                    .then(|| step.parse::<f64>().map_err(|_| "invalid slider increment"))
                    .transpose()?,
            }),
            ("$retainedSliderStep", [label, step]) => Ok(Property::RetainedSliderStep {
                label: decode_text(label)?,
                step: decode_text(step)?,
            }),
            ("$sliderStepText", [label, step]) => Ok(Property::SliderStepText {
                label: decode_text(label)?,
                step: decode_text(step)?,
            }),
            ("$sliderOptions", [label, step, speed]) => Ok(Property::SliderOptions {
                label: decode_text(label)?,
                options: [decode_text(step)?, decode_text(speed)?],
            }),
            ("$sliderStyle", [label, absolute, x, y, width, horizontal, fixed, knob, step]) => {
                let number = |field: &str| {
                    field
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or("invalid slider number")
                };
                let optional = |field: &str| (field != "_").then(|| number(field)).transpose();
                let flag = |field: &str| field.parse::<bool>().map_err(|_| "invalid slider flag");
                Ok(Property::SliderStyle {
                    label: decode_text(label)?,
                    style: SliderStyle {
                        absolute: flag(absolute)?,
                        position: optional(x)?.zip(optional(y)?),
                        width: number(width)?,
                        horizontal: flag(horizontal)?,
                        fixed: flag(fixed)?,
                        knob_size: optional(knob)?,
                        step: if step.starts_with('_') {
                            None
                        } else {
                            optional(step)?
                        },
                        step_expression: (step.starts_with('_') && *step != "_")
                            .then(|| decode_text(step).map(Arc::from))
                            .transpose()?,
                    },
                })
            }
            ("$inputBoxStyle", [label, x, y, length, tail @ ..])
                if tail.is_empty() || tail == ["independent"] =>
            {
                let integer =
                    |field: &str| field.parse::<i32>().map_err(|_| "invalid input box style");
                Ok(Property::InputBoxStyle {
                    label: decode_text(label)?,
                    style: InputBoxStyle {
                        independent: !tail.is_empty(),
                        position: [integer(x)?, integer(y)?],
                        length: integer(length)?,
                    },
                })
            }
            ("$inputBoxDraft", [label, input]) => Ok(Property::InputBoxDraft {
                label: decode_text(label)?,
                input: (*input != "_").then(|| decode_text(input)).transpose()?,
            }),
            ("$linkInputBox", [label, linked]) => Ok(Property::InputBoxLink {
                label: decode_text(label)?,
                linked: decode_text(linked)?,
            }),
            ("$checkboxStyle", [label, x, y, fixed]) => {
                let coordinate = |field: &str| {
                    (field != "_")
                        .then(|| field.parse::<i32>())
                        .transpose()
                        .map_err(|_| "invalid checkbox coordinate")
                };
                Ok(Property::CheckboxStyle {
                    label: decode_text(label)?,
                    style: CheckboxStyle {
                        position: coordinate(x)?.zip(coordinate(y)?).map(|(x, y)| [x, y]),
                        fixed: fixed.parse().map_err(|_| "invalid checkbox flag")?,
                    },
                })
            }
            ("$sliderAnimation", [label, step, speed, mode, running, sources @ ..]) => {
                let number = |field: &str| -> Result<f64, String> {
                    field
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| "invalid animation number".into())
                };
                let expression = |field: &str| -> Result<Option<String>, String> {
                    if field == "_" {
                        Ok(None)
                    } else {
                        decode_text(field).map(Some)
                    }
                };
                let (speed_source, step_source) = match sources {
                    [] => (None, None),
                    [speed] => (expression(speed)?, None),
                    [speed, step] => (expression(speed)?, expression(step)?),
                    _ => return Err("$sliderAnimation takes 5 to 7 arguments".into()),
                };
                Ok(Property::SliderAnimation {
                    label: decode_text(label)?,
                    step: (*step != "_").then(|| number(step)).transpose()?,
                    speed: number(speed)?,
                    mode: mode.parse().map_err(|_| "invalid animation mode")?,
                    running: running.parse().map_err(|_| "invalid animation state")?,
                    speed_source,
                    step_source,
                })
            }
            ("$sliderRandom", [label, random]) => Ok(Property::SliderRandom {
                label: decode_text(label)?,
                random: random.parse().map_err(|_| "invalid random slider flag")?,
            }),
            ("$randomValues", [label, values @ ..]) => Ok(Property::RandomValues {
                label: decode_text(label)?,
                values: values
                    .iter()
                    .map(|v| v.parse::<f64>().map_err(|_| "invalid random value"))
                    .collect::<Result<_, _>>()?,
            }),
            ("$update", [below, rest @ ..]) => {
                let mut rest = rest;
                let mut drawn = Vec::new();
                while let [label, count, tail @ ..] = rest {
                    let count = count.parse().map_err(|_| "invalid count of numbers")?;
                    let (values, tail) = tail
                        .split_at_checked(count)
                        .ok_or("missing random values")?;
                    let values = values
                        .iter()
                        .map(|v| v.parse::<f64>().map_err(|_| "invalid random value"))
                        .collect::<Result<_, _>>()?;
                    drawn.push((decode_text(label)?, values));
                    rest = tail;
                }
                if !rest.is_empty() {
                    return Err("missing random values".into());
                }
                Ok(Property::Update {
                    below: (*below != "_").then(|| decode_text(below)).transpose()?,
                    drawn,
                })
            }
            ("$objectScripts", [label, scripts @ ..]) => Ok(Property::ObjectScripts {
                label: decode_text(label)?,
                scripts: decode_scripts(scripts)?,
            }),
            _ => Err("invalid saved property fields".into()),
        }
    })())
}

/// The snapshot marker records which command operands use saved argument semantics.
pub const INLINE_ARGUMENTS: &str = "# inline arguments: ";

pub fn inline_argument_positions(comment: &str) -> Option<&str> {
    Some(
        comment
            .strip_prefix(INLINE_ARGUMENTS)?
            .split('#')
            .next()?
            .trim(),
    )
}

/// Turn an older wrapped command into its source and the affected operand indices.
pub(super) fn command_with_inline_arguments(rhs: &str) -> Option<(String, Vec<usize>)> {
    if !rhs.contains("$arg(") {
        return None;
    }
    let (command, mut args) = split_call(rhs)?;
    let mut inline = Vec::new();
    for (index, arg) in args.iter_mut().enumerate() {
        if let Some(inner) = arg
            .strip_prefix("$arg(")
            .and_then(|arg| arg.strip_suffix(')'))
        {
            *arg = inner.trim();
            inline.push(index + 1);
        }
    }
    (!inline.is_empty()).then(|| (format!("{command}({})", args.join(", ")), inline))
}

/// Write a definition as ordinary command text with a replay annotation.
pub fn mark_inline_arguments(line: String) -> String {
    if !line.contains("$arg(") {
        return line;
    }
    let (body, comment) = super::split_comment(&line);
    if comment.is_some() {
        return line;
    }
    let Some((label, rhs)) = body.split_once('=') else {
        return line;
    };
    let Some((call, inline)) = command_with_inline_arguments(rhs.trim()) else {
        return line;
    };
    use std::fmt::Write as _;
    let mut source = format!("{} = {call} {INLINE_ARGUMENTS}", label.trim_end());
    for (index, position) in inline.into_iter().enumerate() {
        if index > 0 {
            source.push(' ');
        }
        let _ = write!(source, "{position}");
    }
    source
}

pub(super) fn lower_marked_arguments(line: &str, positions: &str) -> Result<String, String> {
    let (label, rhs) = line
        .split_once('=')
        .ok_or("inline arguments need a definition")?;
    let (command, args) = split_call(rhs.trim()).ok_or("inline arguments need a command call")?;
    let mut wrapped = vec![false; args.len()];
    if positions.is_empty() {
        return Err("missing inline argument positions".into());
    }
    for position in positions.split_whitespace() {
        let slot = position
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1));
        let mark = slot
            .and_then(|index| wrapped.get_mut(index))
            .ok_or("invalid inline argument position")?;
        *mark = true;
    }
    let args: Vec<_> = args
        .into_iter()
        .zip(wrapped)
        .map(|(arg, wrapped)| {
            if wrapped {
                format!("$arg({arg})")
            } else {
                arg.to_owned()
            }
        })
        .collect();
    Ok(format!(
        "{} = {command}({})",
        label.trim_end(),
        args.join(", ")
    ))
}
